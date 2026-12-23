//! Policy binding between the daemon's deadline calculation and its child.

use std::path::Path;

use anyhow::{ensure, Result};

use super::child;
use super::{JobRecord, JobResult, BUDGET_POLICY_ENV};
use crate::fs::session_files::load_session_exact;
use crate::models::session::SessionType;
use crate::models::stage::Stage;
use crate::verify::criteria::CachePolicy;

/// Forward cache restrictions to contract and impact runs, which otherwise use their own defaults.
pub(super) fn explicit_policy(policy: CachePolicy) -> Option<CachePolicy> {
    (policy != CachePolicy::Use).then_some(policy)
}

/// A merge resolver's check neither reads nor stores the pass cache. The cache
/// keys on content, so a stored pass would answer the Complete job of the
/// session a handback starts, and `land_stage_merge` runs no gate of its own.
pub(super) fn check_cache_policy(work_dir: &Path, record: &JobRecord) -> Result<CachePolicy> {
    if asked_by_resolver(work_dir, record)? {
        return Ok(CachePolicy::Bypass);
    }
    Ok(record.cache)
}

fn asked_by_resolver(work_dir: &Path, record: &JobRecord) -> Result<bool> {
    let session = load_session_exact(work_dir, &record.session_id)?;
    Ok(session.is_some_and(|session| session.session_type == SessionType::Merge))
}

/// The outcome label of the test-integrity gate a full check runs.
pub(super) const INTEGRITY_LABEL: &str = "test-integrity";
/// The outcome label of the review gate a merge resolver's full check runs.
pub(super) const REVIEW_LABEL: &str = "review-gate";

/// The completion gates a full check reports by label, none for a stage they
/// do not cover: test integrity, and for a merge resolver the review gate,
/// which its landing runs too. A stage session reads its due files from
/// `loom stage review status`: its rounds come after its checks.
pub(super) fn fingerprint_gates(
    work_dir: &Path,
    record: &JobRecord,
    stage: &Stage,
) -> Result<Vec<(&'static str, Result<()>)>> {
    let integrity = crate::daemon::check_integrity_gate(work_dir, stage);
    let review = if asked_by_resolver(work_dir, record)? {
        crate::daemon::check_review_gate(work_dir, stage)
    } else {
        None
    };
    Ok([(INTEGRITY_LABEL, integrity), (REVIEW_LABEL, review)]
        .into_iter()
        .filter_map(|(label, checked)| Some((label, checked?)))
        .collect())
}

/// Refuse changed verification inputs before the child starts any checks.
pub(crate) fn run_job_bound(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    expected_policy: &str,
) -> Result<JobResult> {
    child::load_running(work_dir, stage_id, job_id)?;
    let stage = crate::fs::stage_store::load_stage(stage_id, work_dir)?;
    let actual = crate::handoff::completion::policy::effective_policy_hash(&stage, work_dir)?;
    ensure!(
        expected_policy == actual,
        "verification policy changed after the host deadline was calculated"
    );
    child::run_job(work_dir, stage_id, job_id)
}

/// Recheck after a pipeline loads its own stage, before it executes commands.
pub(super) fn ensure_bound_stage(stage: &Stage, work_dir: &Path) -> Result<()> {
    if let Ok(expected) = std::env::var(BUDGET_POLICY_ENV) {
        let actual = crate::handoff::completion::policy::effective_policy_hash(stage, work_dir)?;
        ensure!(
            expected == actual,
            "verification policy changed before the host job executed"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use chrono::Utc;
    use tempfile::TempDir;

    use super::{check_cache_policy, explicit_policy, CachePolicy, JobRecord};
    use crate::fs::session_files::save_session;
    use crate::host_verify::submit::submit;
    use crate::host_verify::tests_submit::{queued, request, HEAD_A};
    use crate::models::session::Session;

    fn job_for(work_dir: &Path, session: &Session) -> JobRecord {
        save_session(session, work_dir).unwrap();
        let mut request = request("r1", HEAD_A, false);
        request.session_id = &session.id;
        queued(submit(work_dir, &request, Utc::now()).unwrap())
    }

    #[test]
    fn explicit_policy_passes_refresh_and_bypass_through() {
        assert_eq!(explicit_policy(CachePolicy::Use), None);
        for policy in [CachePolicy::Refresh, CachePolicy::Bypass] {
            assert_eq!(explicit_policy(policy), Some(policy));
        }
    }

    #[test]
    fn a_merge_job_bypasses_whatever_it_asked() {
        let work = TempDir::new().unwrap();
        let session = Session::new_merge("loom/stage-a".into(), "main".into());
        let mut record = job_for(work.path(), &session);
        for policy in [CachePolicy::Use, CachePolicy::Refresh, CachePolicy::Bypass] {
            record.cache = policy;
            assert_eq!(
                check_cache_policy(work.path(), &record).unwrap(),
                CachePolicy::Bypass
            );
        }
    }

    #[test]
    fn a_job_keeps_the_policy_its_session_asked() {
        let work = TempDir::new().unwrap();
        let mut record = job_for(work.path(), &Session::new());
        for policy in [CachePolicy::Use, CachePolicy::Refresh, CachePolicy::Bypass] {
            record.cache = policy;
            assert_eq!(check_cache_policy(work.path(), &record).unwrap(), policy);
        }
    }
}

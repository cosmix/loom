//! Unit tests for the unproven-parser suffix in `wait_report::write_marks`.

use std::path::Path;
use std::time::Duration;

use chrono::Utc;
use tempfile::TempDir;

use super::super::child::SUMMARY_MAX_BYTES;
use super::super::results::{save_run_facts, CriterionFact, RunClass, RunFacts};
use super::super::wait::{WaitOutcome, WaitSite};
use super::super::{
    new_job_id, CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin,
};
use super::report;
use crate::testrun::UNPROVEN_RERUN_MARK;
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "stage-a";
const HEAD: &str = "0123456789abcdef";

fn job_record(job_id: &str, passed: bool) -> JobRecord {
    let now = Utc::now();
    JobRecord {
        id: job_id.to_string(),
        submission_order: 1,
        stage_id: STAGE.to_string(),
        session_id: "session-a".to_string(),
        kind: JobKind::Check,
        head: HEAD.to_string(),
        tree_digest: "digest".to_string(),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state: if passed {
            JobState::Passed
        } else {
            JobState::Failed
        },
        requests: Vec::new(),
        queued_at: now,
        started_at: Some(now),
        finished_at: Some(now),
        pid: None,
        detail: None,
    }
}

fn wait_site(work_dir: &Path) -> WaitSite<'_> {
    WaitSite {
        work_dir,
        stage_id: STAGE,
        session_id: "session-a",
        checkout: work_dir,
        knowledge: false,
        kind: JobKind::Check,
        cache: CachePolicy::Use,
        criteria: None,
        contracts: None,
        at_base: false,
        scratch_dir: work_dir,
        budget: Duration::ZERO,
    }
}

fn render_one(
    work_dir: &Path,
    passed: bool,
    summary: String,
    origin: RunOrigin,
    unproven: bool,
) -> String {
    let job_id = new_job_id();
    let record = job_record(&job_id, passed);
    let facts = RunFacts {
        class: RunClass::Continued,
        criteria: vec![CriterionFact {
            label: "acceptance-0".to_string(),
            held_pass: false,
            by_name: Some(1),
            unproven,
        }],
    };
    save_run_facts(work_dir, STAGE, &job_id, &facts).expect("save run facts");
    let criteria = vec![CriterionOutcome {
        label: "acceptance-0".to_string(),
        passed,
        summary,
        log: None,
        duration_ms: Some(10),
        origin: Some(origin),
    }];
    let result = JobResult {
        job_id,
        head: HEAD.to_string(),
        passed,
        criteria,
        error: None,
        policy_hash: None,
    };
    let mut out = Vec::new();
    let outcome = WaitOutcome::Finished(Box::new(record), Some(result));
    report(&wait_site(work_dir), HEAD, &outcome, &mut out).expect("render report");
    String::from_utf8(out).expect("utf8 report")
}

fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "missing line `{expected}` in:\n{text}"
    );
}

#[test]
fn a_marked_outcome_prints_its_suffix() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();

    let passed = render_one(root, true, "  ✓ passed: check".into(), RunOrigin::Ran, true);
    assert_line(&passed, "✓ acceptance-0 (rerun by name, unproven parser)");

    let failed = render_one(
        root,
        false,
        "  ✗ FAILED: check".into(),
        RunOrigin::Ran,
        true,
    );
    assert_line(&failed, "✗ acceptance-0 (rerun by name, unproven parser)");

    let quoted = format!("  ✗ FAILED: check\n{UNPROVEN_RERUN_MARK}");
    let unmarked = render_one(root, false, quoted, RunOrigin::Ran, false);
    assert_line(&unmarked, "✗ acceptance-0");
    assert!(!unmarked.contains("unproven parser)"), "{unmarked}");

    let long = "x".repeat(SUMMARY_MAX_BYTES);
    let capped = render_one(root, true, long, RunOrigin::Ran, true);
    assert_line(&capped, "✓ acceptance-0 (rerun by name, unproven parser)");

    let kept = render_one(root, true, "  ✓ held".into(), RunOrigin::Kept, false);
    assert_line(&kept, "✓ acceptance-0 (kept)");
}

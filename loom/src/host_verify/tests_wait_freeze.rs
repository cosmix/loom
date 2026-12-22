//! A finished freeze job outlives its request state until the caller releases
//! it: only the daemon's application of the job decides the freeze.

use std::path::PathBuf;
use std::time::Duration;

use chrono::Utc;
use tempfile::TempDir;

use super::super::wait_state::state_path;
use crate::fs::stage_store::save_stage;
use crate::fs::work_dir::WorkDir;
use crate::host_verify::digest::freeze_digest;
use crate::host_verify::store::{save_current, save_result};
use crate::host_verify::tests_wait::fixture;
use crate::host_verify::wait::{
    exit_code, pending_request_id, release, wait_or_request, WaitOutcome, WaitSite,
};
use crate::host_verify::{CriterionOutcome, JobKind, JobRecord, JobResult, JobState};
use crate::relay::HostJobRequest;
use crate::test_git::commit_file;
use crate::utils::sha256_hex;
use crate::verify::contracts::freeze::FreezeBinding;
use crate::verify::contracts::test_support::{
    contract_stage, contract_worktree, shell_contract_worktree, write_files, CONTRACT_FILE,
};
use crate::verify::criteria::CachePolicy;

const JOB: &str = "44444444444444444444444444444444";

struct FreezeFixture {
    _temp: TempDir,
    work_dir: PathBuf,
    checkout: PathBuf,
    project_dir: PathBuf,
    scratch: PathBuf,
    contract: &'static str,
    harness: &'static str,
    implementation: &'static str,
}

impl FreezeFixture {
    fn new(python: bool) -> Self {
        let temp = TempDir::new().unwrap();
        let repo = temp.path().join("repo");
        let mut stage = contract_stage("s1", "session-1");
        let (checkout, contract, harness, implementation) = if python {
            let checkout = shell_contract_worktree(&repo, "s1");
            let contract = "tests/test_contract.py";
            write_files(
                &checkout.join("pkg"),
                &[
                    ("pytest.ini", "[pytest]\n"),
                    (contract, "def test_rejects_x():\n    assert False\n"),
                    ("app/service.py", "ready = False\n"),
                ],
            );
            stage.contracts[0].file = contract.into();
            stage.contracts[0].runner = Some("pytest".into());
            stage.contracts[0].test = Some(format!("{contract}::test_rejects_x"));
            stage.working_dir = Some("pkg".into());
            let harness = "tests/support/helper.py";
            (checkout, contract, harness, "app/service.py")
        } else {
            (
                contract_worktree(&repo, "s1"),
                CONTRACT_FILE,
                "tests/support/helper.rs",
                "src/lib.rs",
            )
        };
        let project_dir = checkout.join(stage.working_dir.as_deref().unwrap_or("."));
        write_files(&project_dir, &[(harness, "")]);
        stage.harness = vec![harness.to_string()];
        let workspace = WorkDir::new(&repo).unwrap();
        workspace.adopt_existing().unwrap();
        save_stage(&stage, workspace.root()).unwrap();
        let scratch = temp.path().join("scratch");
        std::fs::create_dir(&scratch).unwrap();
        Self {
            work_dir: workspace.root().to_path_buf(),
            checkout,
            project_dir,
            scratch,
            contract,
            harness,
            implementation,
            _temp: temp,
        }
    }

    fn site(&self) -> WaitSite<'_> {
        WaitSite {
            work_dir: &self.work_dir,
            stage_id: "s1",
            session_id: "session-1",
            checkout: &self.checkout,
            knowledge: false,
            kind: JobKind::Freeze,
            cache: CachePolicy::Use,
            criteria: None,
            contracts: None,
            scratch_dir: &self.scratch,
            budget: Duration::ZERO,
            at_base: false,
        }
    }
}

fn call(site: &WaitSite<'_>, id: &str) -> (WaitOutcome, String, Option<HostJobRequest>) {
    let mut out = Vec::new();
    let mut sent = None;
    let mut relay = |request: &HostJobRequest| {
        assert!(sent.replace(request.clone()).is_none());
        Ok(id.to_string())
    };
    let outcome = wait_or_request(site, &mut relay, &mut out).unwrap();
    (outcome, String::from_utf8(out).unwrap(), sent)
}

/// Request "r1" for the site, then leave a job in `state` that holds it,
/// with a failing criterion when `state` is `Failed`.
fn finished(site: &WaitSite<'_>, state: JobState) -> JobRecord {
    let (_, text, request) = call(site, "r1");
    let request = request.unwrap_or_else(|| panic!("{text}"));
    let record = JobRecord {
        id: JOB.to_string(),
        submission_order: 0,
        stage_id: site.stage_id.to_string(),
        session_id: site.session_id.to_string(),
        kind: site.kind,
        head: request.head,
        tree_digest: request.tree_digest,
        cache: request.cache,
        criteria: request.criteria,
        contracts: request.contracts,
        state,
        requests: vec!["r1".to_string()],
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
        at_base: request.at_base,
    };
    save_current(site.work_dir, &record).unwrap();
    let criteria = vec![CriterionOutcome {
        label: "format".to_string(),
        passed: state == JobState::Passed,
        summary: "src/lib.rs needs formatting".to_string(),
        log: None,
        duration_ms: None,
        origin: None,
    }];
    let result = JobResult {
        job_id: record.id.clone(),
        head: record.head.clone(),
        passed: state == JobState::Passed,
        criteria,
        error: None,
        policy_hash: None,
    };
    save_result(site.work_dir, site.stage_id, &result).unwrap();
    record
}

#[test]
fn a_failed_freeze_job_is_reported_and_keeps_its_request_state() {
    for python in [false, true] {
        let fx = FreezeFixture::new(python);
        let site = fx.site();
        let record = finished(&site, JobState::Failed);

        let (outcome, text, _) = call(&site, "r1");
        assert!(matches!(&outcome, WaitOutcome::Finished(job, _) if job.id == record.id));
        assert_eq!(exit_code(&outcome), 1);
        assert!(text.starts_with("Host job: failed (freeze, "), "{text}");
        assert!(text.contains("src/lib.rs needs formatting"), "{text}");
        let path = state_path(&site).unwrap();
        assert!(path.is_file());

        release(&site, &record).unwrap();
        assert!(!path.exists());
    }
}

#[test]
fn a_passed_freeze_job_is_reported_and_keeps_its_request_state() {
    for python in [false, true] {
        let fx = FreezeFixture::new(python);
        let site = fx.site();
        finished(&site, JobState::Passed);

        let (outcome, text, _) = call(&site, "r1");
        assert_eq!(exit_code(&outcome), 0);
        assert!(text.starts_with("Host job: passed (freeze, "), "{text}");
        assert!(state_path(&site).unwrap().is_file());
    }
}

#[test]
fn a_stopped_freeze_job_and_other_kinds_clear_the_state_as_before() {
    for python in [false, true] {
        let freeze = FreezeFixture::new(python);
        let site = freeze.site();
        finished(&site, JobState::Interrupted);
        let (outcome, _, _) = call(&site, "r1");
        assert_eq!(exit_code(&outcome), 4);
        assert!(!state_path(&site).unwrap().exists());
    }

    let fx = fixture();
    for kind in [JobKind::Check, JobKind::Complete] {
        let site = WaitSite {
            kind,
            ..fx.site(Duration::ZERO, false)
        };
        finished(&site, JobState::Failed);
        call(&site, "r1");
        assert!(!state_path(&site).unwrap().exists());
    }
}

#[test]
fn pending_request_id_names_the_state_a_call_would_follow() {
    for python in [false, true] {
        let fx = FreezeFixture::new(python);
        let site = fx.site();
        assert_eq!(pending_request_id(&site).unwrap(), None);

        call(&site, "r1");
        assert_eq!(pending_request_id(&site).unwrap().as_deref(), Some("r1"));

        write_files(&fx.project_dir, &[(fx.contract, "\n")]);
        assert_eq!(pending_request_id(&site).unwrap(), None);
    }
}

#[test]
fn a_second_freeze_call_follows_the_request_after_an_edit_elsewhere() {
    for python in [false, true] {
        let fx = FreezeFixture::new(python);
        let site = fx.site();
        let (outcome, text, sent) = call(&site, "r1");
        assert!(matches!(outcome, WaitOutcome::Requested { request_id } if request_id == "r1"));
        let request = sent.unwrap_or_else(|| panic!("{text}"));
        assert_eq!(
            request.tree_digest,
            freeze_digest(site.work_dir, site.stage_id, site.checkout).unwrap()
        );
        let base = crate::host_verify::digest::head(site.checkout).unwrap();
        let binding = FreezeBinding {
            base,
            files: [fx.contract, fx.harness]
                .into_iter()
                .map(|path| {
                    let bytes = std::fs::read(fx.project_dir.join(path)).unwrap();
                    (path.to_string(), sha256_hex(&bytes))
                })
                .collect(),
            ..FreezeBinding::default()
        };
        assert_eq!(request.head, binding.base);
        assert_eq!(request.tree_digest, binding.digest().unwrap());

        let implementation = if python {
            "ready = True\n"
        } else {
            "pub fn ready() {}\n"
        };
        write_files(&fx.project_dir, &[(fx.implementation, implementation)]);
        let (outcome, text, sent) = call(&site, "r2");
        assert!(matches!(outcome, WaitOutcome::Pending { .. }), "{text}");
        assert!(sent.is_none(), "{text}");
        assert_eq!(pending_request_id(&site).unwrap().as_deref(), Some("r1"));

        commit_file(
            &fx.project_dir,
            fx.implementation,
            implementation,
            "implementation",
        );
        let (outcome, text, sent) = call(&site, "r3");
        assert!(matches!(outcome, WaitOutcome::Pending { .. }), "{text}");
        assert!(sent.is_none(), "{text}");
        assert_eq!(pending_request_id(&site).unwrap().as_deref(), Some("r1"));
    }
}

#[test]
fn a_freeze_call_after_a_contract_edit_is_a_new_request() {
    for python in [false, true] {
        let fx = FreezeFixture::new(python);
        let site = fx.site();
        let (_, text, sent) = call(&site, "r1");
        let first = sent.unwrap_or_else(|| panic!("{text}"));

        write_files(&fx.project_dir, &[(fx.contract, "\n")]);
        let (_, text, sent) = call(&site, "r2");
        let second = sent.unwrap_or_else(|| panic!("{text}"));
        assert_ne!(second.tree_digest, first.tree_digest);

        write_files(&fx.project_dir, &[(fx.harness, "\n")]);
        let (_, text, sent) = call(&site, "r3");
        let third = sent.unwrap_or_else(|| panic!("{text}"));
        assert_ne!(third.tree_digest, second.tree_digest);
    }
}

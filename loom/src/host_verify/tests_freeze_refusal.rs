//! Applying a refused freeze records the writer's return or the dispute for
//! the next tick. The stage keeps executing.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;

use serial_test::serial;

use super::apply::Applied;
use super::freeze::{apply_freeze_result, REPORTS_FILE};
use super::runner::DAEMON_STOPPED;
use super::tests_freeze::{
    confinement_unavailable, refused_with, verdicts, Fixture, HARNESS, STAGE,
};
use super::{store, CriterionOutcome, JobRecord, JobResult, JobState};
use crate::daemon::ContractRunReport;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::stage::StageStatus;
use crate::plan::schema::ContractSpec;
use crate::stage_service::contracts::{locate, read_files};
use crate::test_git::git;
use crate::utils::sha256_hex;
use crate::verify::contracts::changes::stage_base;
use crate::verify::contracts::freeze::judge_prepared_result;
use crate::verify::contracts::freeze_red_contract_tests::{BASE_REFUSAL, BUILD_REJECTIONS};
use crate::verify::contracts::refusal::{daemon_refusal, RefusalSource, INFRASTRUCTURE_PREFIX};
use crate::verify::contracts::test_support::{red_reports, CONTRACT_FILE};

/// The refusal was recorded for the job's session with a problem naming
/// `naming`, and the stage keeps executing with nothing frozen. Returns the
/// recorded problems.
fn assert_recorded(fx: &Fixture, applied: Applied, naming: &str) -> Vec<String> {
    let message = refused_with(applied);
    assert!(message.contains(naming), "{message}");
    assert_eq!(
        fx.status(),
        StageStatus::Executing,
        "a refusal parks nothing"
    );
    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.review_reason, None);
    assert!(!fx.frozen());
    let record = daemon_refusal(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(record.session_id, fx.session_id);
    assert_eq!(record.source, RefusalSource::Daemon);
    assert_eq!(record.declined, None);
    assert!(
        record
            .problems
            .iter()
            .any(|problem| problem.contains(naming)),
        "{:?}",
        record.problems
    );
    record.problems
}

fn assert_infrastructure(problems: &[String]) {
    assert!(
        problems[0].starts_with(INFRASTRUCTURE_PREFIX),
        "{problems:?}"
    );
}

fn assert_not_infrastructure(problems: &[String]) {
    assert!(
        problems
            .iter()
            .all(|p| !p.starts_with(INFRASTRUCTURE_PREFIX)),
        "{problems:?}"
    );
}

/// A passed job whose reports bind the worktree as it stands now, carrying
/// `reports`: its application gets past the binding check without a run.
fn passed_job(fx: &Fixture, reports: &[ContractRunReport]) -> JobRecord {
    let record = fx.job(JobState::Passed);
    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    let site = locate(&fx.work_dir, &stage).unwrap();
    let files: BTreeMap<_, _> = read_files(&site, &stage)
        .unwrap()
        .into_iter()
        .map(|(path, bytes)| (path, sha256_hex(&bytes)))
        .collect();
    let binding = serde_json::json!({
        "binding": {
            "base": stage_base(&site.git, &fx.work_dir).unwrap(),
            "files": files,
        },
        "contracts_digest": sha256_hex(&serde_json::to_vec(&stage.contracts).unwrap()),
        "reports": reports,
    });
    let bytes = serde_json::to_vec(&binding).unwrap();
    store::save_job_file(&fx.work_dir, STAGE, &record.id, REPORTS_FILE, &bytes).unwrap();
    record
}

fn failed_outcome(label: &str, summary: &str) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed: false,
        summary: summary.to_string(),
        log: None,
        duration_ms: None,
        origin: None,
    }
}

fn failed_job(
    fx: &Fixture,
    order: u64,
    criteria: Vec<CriterionOutcome>,
    error: Option<&str>,
) -> JobRecord {
    let mut record = fx.job(JobState::Failed);
    record.submission_order = order;
    let result = JobResult {
        job_id: record.id.clone(),
        head: record.head.clone(),
        passed: false,
        criteria,
        error: error.map(str::to_string),
        policy_hash: None,
    };
    store::save_result(&fx.work_dir, STAGE, &result).unwrap();
    record
}

fn assert_route(fx: &Fixture, record: &JobRecord, naming: &str, returned: u32) -> Vec<String> {
    let applied = fx.apply(record);
    let Applied::FreezeRefused(message) = &applied else {
        panic!("expected a freeze refusal: {applied:?}");
    };
    let prefix = if returned == 0 {
        "filed as a freeze-refusal dispute: ".to_string()
    } else {
        format!("returned to the contract writer ({returned} of 3)")
    };
    assert!(message.starts_with(&prefix), "{message}");
    let problems = assert_recorded(fx, applied, naming);
    assert_eq!(
        daemon_refusal(&fx.work_dir, STAGE)
            .unwrap()
            .unwrap()
            .returned,
        returned
    );
    problems
}

#[test]
#[serial]
fn the_build_refusal_counts_as_a_static_return() {
    let fx = Fixture::new("exit 1");
    for (index, fixture) in BUILD_REJECTIONS.iter().enumerate() {
        let contract = fixture.contract();
        let message = judge_prepared_result(
            &contract,
            Some(fixture.adapter()),
            &fixture.run(),
            |_| {},
            false,
        )
        .judged
        .unwrap_err();
        let criteria = vec![failed_outcome(
            &format!("contract:{}", contract.id),
            &message,
        )];
        let record = failed_job(&fx, [1, 2, 3][index], criteria, None);
        let problems = assert_route(&fx, &record, BASE_REFUSAL, [1, 2, 0][index]);
        assert_not_infrastructure(&problems);
        assert!(
            problems
                .iter()
                .any(|line| line.contains(fixture.diagnostic)),
            "{problems:?}"
        );
    }
}

/// Each contract keeps its sentence and the end of its output, where the
/// compiler's verdict is.
#[test]
#[serial]
fn the_build_refusals_of_two_contracts_are_recorded_whole() {
    let fx = Fixture::new("exit 1");
    let fixture = &BUILD_REJECTIONS[0];
    let refusal = |id: &str| {
        let contract = ContractSpec {
            id: id.to_string(),
            ..fixture.contract()
        };
        let mut run = fixture.run();
        for line in 0..60 {
            let filler = "\x1b[31mfiller\x1b[0m ".repeat(8);
            run.stderr.push_str(&format!("{filler}{line}\n"));
        }
        run.stderr.push_str(&format!("the last line of {id}\n"));
        let judged = judge_prepared_result(&contract, Some(fixture.adapter()), &run, |_| {}, false);
        // The job's own bound on an outcome's summary.
        let label = format!("contract:{id}");
        super::freeze::outcome(label, false, &judged.judged.unwrap_err())
    };
    let criteria = vec![refusal("first"), refusal("second")];
    let record = failed_job(&fx, 1, criteria, None);
    let problems = assert_route(&fx, &record, BASE_REFUSAL, 1).join("\n");
    for id in ["first", "second"] {
        let header = format!("contract:{id}: contract `{id}` {BASE_REFUSAL}");
        assert!(problems.contains(&header), "{id}: {problems}");
        let end = format!("the last line of {id}");
        assert!(problems.contains(&end), "{id}: {problems}");
    }
}

#[test]
fn the_build_refusal_strips_control_characters() {
    for fixture in BUILD_REJECTIONS {
        let mut run = fixture.run();
        run.stderr
            .push_str("\n\x1b[31mquoted\x1b[0m\0 diagnostic\n");
        let message = judge_prepared_result(
            &fixture.contract(),
            Some(fixture.adapter()),
            &run,
            |_| {},
            false,
        )
        .judged
        .unwrap_err();
        assert!(
            message.contains("quoted") && message.contains("diagnostic"),
            "{message}"
        );
        assert!(!message.contains(['\x1b', '\0']), "{message:?}");
    }
}

#[test]
#[serial]
fn a_build_refusal_beside_a_failed_dependency_check_is_not_static() {
    let fx = Fixture::new("exit 1");
    let criteria = vec![
        failed_outcome("contract:rejects-x", BASE_REFUSAL),
        failed_outcome("dependencies", "dependency check failed"),
    ];
    let record = failed_job(&fx, 1, criteria, None);
    let problems = assert_route(&fx, &record, BASE_REFUSAL, 0);
    assert_not_infrastructure(&problems);
}

#[test]
#[serial]
fn a_timed_out_contract_run_is_returned_for_a_rerun() {
    const TIMEOUT: &str = "contract `rejects-x` did not finish within 300 s";
    const RERUN: &str = "the base checkout keeps what this run built: run the freeze again";
    let fx = Fixture::new("exit 1");
    let timed_out = || failed_outcome("contract:rejects-x", TIMEOUT);
    let record = failed_job(&fx, 1, vec![timed_out()], None);
    let problems = assert_route(&fx, &record, TIMEOUT, 1);
    assert_infrastructure(&problems);
    assert!(problems[0].contains(RERUN), "{problems:?}");

    let format = failed_outcome("format", "contract file needs formatting");
    let record = failed_job(&fx, 2, vec![timed_out(), format], None);
    let problems = assert_route(&fx, &record, TIMEOUT, 2);
    assert_not_infrastructure(&problems);

    drop(fx);
    let fx = Fixture::new("exit 1");
    let green = failed_outcome(
        "contract:rejects-y",
        "contract passes before implementation",
    );
    let record = failed_job(&fx, 1, vec![timed_out(), green], None);
    let problems = assert_route(&fx, &record, TIMEOUT, 0);
    assert_not_infrastructure(&problems);
}

#[test]
#[serial]
fn a_moved_file_refusal_is_returned_to_the_writer() {
    let fx = Fixture::new("exit 1");
    let cases = [
        (1, "worktree changed during the run: the contract files changed during the freeze: tests/x_contract.rs", 1),
        (2, "a contract run changed bound files in the base checkout: tests/x_contract.rs", 2),
    ];
    for (order, error, returned) in cases {
        let record = failed_job(&fx, order, Vec::new(), Some(error));
        let problems = assert_route(&fx, &record, error, returned);
        assert_not_infrastructure(&problems);
    }

    drop(fx);
    let fx = Fixture::new("exit 1");
    let error = "the run stopped";
    let record = failed_job(&fx, 1, Vec::new(), Some(error));
    let problems = assert_route(&fx, &record, error, 0);
    assert_not_infrastructure(&problems);
}

#[test]
#[serial]
fn a_missing_base_is_returned_for_a_rerun() {
    let fx = Fixture::new("exit 1");
    let error = "the stage's base 0123456789ab could not be provisioned: checkout failed";
    let record = failed_job(&fx, 1, Vec::new(), Some(error));
    let problems = assert_route(&fx, &record, error, 1);
    assert_infrastructure(&problems);
}

#[test]
#[serial]
fn a_green_contract_fails_and_records_a_refusal_naming_it() {
    if confinement_unavailable("a_green_contract_fails_and_records_a_refusal_naming_it") {
        return;
    }
    let fx = Fixture::new("true");
    let (record, result) = fx.run(fx.job(JobState::Running));
    assert_eq!(record.state, JobState::Failed);
    assert_eq!(verdicts(&result)[0], ("contract:rejects-x", false));
    let problems = assert_recorded(&fx, fx.apply(&record), "rejects-x");
    assert_not_infrastructure(&problems);
}

#[test]
#[serial]
fn contract_files_changed_after_a_passing_run_record_a_refusal() {
    let fx = Fixture::new("exit 1");
    let record = passed_job(&fx, &red_reports());
    std::fs::write(fx.worktree.join(CONTRACT_FILE), "#[test]\nfn y() {}\n").unwrap();
    let problems = assert_recorded(&fx, fx.apply(&record), CONTRACT_FILE);
    assert_not_infrastructure(&problems);
}

#[test]
#[serial]
fn a_commit_after_a_passing_run_is_still_frozen() {
    let fx = Fixture::new("exit 1");
    let record = passed_job(&fx, &red_reports());
    std::fs::write(fx.worktree.join("README.md"), "implementation\n").unwrap();
    git(&fx.worktree, &["add", "README.md"]);
    git(
        &fx.worktree,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-q",
            "-m",
            "later",
        ],
    );
    let applied = fx.apply(&record);
    assert!(
        matches!(applied, Applied::FreezeAccepted { files: 2 }),
        "{applied:?}"
    );
    assert!(fx.frozen());
}

#[test]
#[serial]
fn a_contract_command_amended_after_a_passing_run_records_a_refusal() {
    let fx = Fixture::new("exit 1");
    let record = passed_job(&fx, &red_reports());
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.contracts[0].test = Some("exit 2".to_string());
        Ok(())
    })
    .unwrap();
    assert_recorded(&fx, fx.apply(&record), "contract definitions changed");
}

#[test]
#[serial]
fn a_job_cancelled_by_the_daemon_shutdown_records_an_infrastructure_refusal() {
    let fx = Fixture::new("exit 1");
    let mut record = fx.job(JobState::Cancelled);
    record.detail = Some(DAEMON_STOPPED.to_string());
    let problems = assert_recorded(
        &fx,
        fx.apply(&record),
        "the daemon stopped during the contract run",
    );
    assert_infrastructure(&problems);
}

#[test]
#[serial]
fn an_interrupted_run_records_an_infrastructure_refusal() {
    let fx = Fixture::new("exit 1");
    let mut record = fx.job(JobState::Interrupted);
    record.detail = Some("the daemon restarted during the run".to_string());
    let problems = assert_recorded(&fx, fx.apply(&record), "daemon restarted");
    assert_infrastructure(&problems);
}

#[test]
#[serial]
fn a_failed_run_with_its_detail_only_is_no_infrastructure_refusal() {
    let fx = Fixture::new("exit 1");
    let mut record = fx.job(JobState::Failed);
    record.detail = Some("deadline of 1 s passed".to_string());
    let problems = assert_recorded(&fx, fx.apply(&record), "deadline of");
    assert_not_infrastructure(&problems);
}

#[test]
#[serial]
fn a_passed_run_whose_reports_cannot_be_read_records_an_infrastructure_refusal() {
    let fx = Fixture::new("exit 1");
    let record = fx.job(JobState::Passed);
    store::save_job_file(&fx.work_dir, STAGE, &record.id, REPORTS_FILE, b"{not json").unwrap();
    let problems = assert_recorded(&fx, fx.apply(&record), "reports cannot be read");
    assert_infrastructure(&problems);
}

/// The record is the retried step: a refusal that cannot be written is an
/// `Err`, which the host-job tick applies again.
#[test]
#[serial]
fn a_refusal_that_cannot_be_recorded_is_an_error() {
    // SAFETY: `geteuid` has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let fx = Fixture::new("exit 1");
    let mut record = fx.job(JobState::Failed);
    record.detail = Some(format!("{HARNESS} vanished"));
    let dir = fx.work_dir.join("contracts").join(STAGE);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();

    let applied = apply_freeze_result(&fx.work_dir, &record);

    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(applied.is_err(), "{applied:?}");
    assert_eq!(daemon_refusal(&fx.work_dir, STAGE).unwrap(), None);
    assert_eq!(fx.status(), StageStatus::Executing);
    assert_recorded(&fx, fx.apply(&record), "vanished");
}

/// The daemon refuses to freeze a passing run whose binding still holds:
/// its answer is the refusal on record.
#[test]
#[serial]
fn a_passing_run_the_daemon_will_not_freeze_records_its_answer() {
    let fx = Fixture::new("exit 1");
    let mut reports = red_reports();
    reports[0].outcome = "passed".to_string();
    let record = passed_job(&fx, &reports);
    let problems = assert_recorded(&fx, fx.apply(&record), "frozen only while it fails");
    assert_not_infrastructure(&problems);
}

/// A changed file the writer named to forge a line of loom's refusal is one
/// problem, its name escaped, and no problem starts with the forged text.
#[cfg(target_os = "linux")]
#[test]
#[serial]
fn a_file_name_with_a_newline_is_one_problem() {
    let fx = Fixture::new("exit 1");
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.harness.push("notes/*".to_string());
        Ok(())
    })
    .unwrap();
    let record = passed_job(&fx, &red_reports());
    let notes = fx.worktree.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("a\nFORGED: contract 0 cannot pass"), "").unwrap();
    let problems = assert_recorded(&fx, fx.apply(&record), "FORGED");
    let naming: Vec<&String> = problems.iter().filter(|p| p.contains("FORGED")).collect();
    assert_eq!(naming.len(), 1, "{problems:?}");
    assert!(naming[0].contains("notes/a\\\\nFORGED"), "{problems:?}");
    assert!(
        problems.iter().all(|p| !p.starts_with("FORGED")),
        "{problems:?}"
    );
    assert_infrastructure(&problems);
}

/// A passed run whose stage cannot be read is no one's fault.
#[test]
#[serial]
fn a_passed_run_whose_stage_cannot_be_read_records_an_infrastructure_refusal() {
    // SAFETY: `geteuid` has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let fx = Fixture::new("exit 1");
    let record = passed_job(&fx, &red_reports());
    let stages = fx.work_dir.join("stages");
    std::fs::set_permissions(&stages, std::fs::Permissions::from_mode(0o000)).unwrap();

    let applied = apply_freeze_result(&fx.work_dir, &record);

    std::fs::set_permissions(&stages, std::fs::Permissions::from_mode(0o755)).unwrap();
    let naming = "cannot be checked against its contract run";
    let problems = assert_recorded(&fx, applied.unwrap(), naming);
    assert_infrastructure(&problems);
}

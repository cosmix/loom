//! Tests for which criteria a host child runs: a check's selection, and the
//! recorded passes a completion holds from an earlier check. Each
//! starts loom's real confinement, so each is serial and skips where it
//! cannot start.

use serial_test::serial;

use super::store;
use super::tests_child::{confinement_unavailable, git, labels_and_verdicts, Fixture, STAGE};
use super::{JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::fs::session_files::save_session;
use crate::fs::stage_store::save_stage;
use crate::models::session::Session;
use crate::models::stage::{Stage, StageType};
use crate::verify::criteria::CachePolicy;

#[test]
#[serial]
fn a_waiting_selection_reuses_the_pass_the_running_check_stored() {
    if confinement_unavailable("a_waiting_selection_reuses_the_pass_the_running_check_stored") {
        return;
    }
    let fx = Fixture::new(&["true", "printf second"], StageType::Standard);
    let mut first = fx.job(JobState::Running, CachePolicy::Use);
    first.criteria = Some(vec![0]);
    store::save_current(&fx.work_dir, &first).unwrap();
    assert!(fx.run(&first).passed);
    let mut next = fx.job(JobState::Running, CachePolicy::Use);
    next.criteria = Some(vec![0, 1]);
    store::save_current(&fx.work_dir, &next).unwrap();
    let result = fx.run(&next);
    assert!(result.passed, "{result:?}");
    let held = result
        .criteria
        .iter()
        .find(|c| c.label == "acceptance-0")
        .unwrap();
    assert_eq!(held.origin, Some(RunOrigin::Kept));
    assert_eq!(held.log, None);
    let ran = result
        .criteria
        .iter()
        .find(|c| c.label == "acceptance-1")
        .unwrap();
    assert_eq!(ran.origin, Some(RunOrigin::Ran));
    assert!(ran.log.is_some());
}

#[test]
#[serial]
fn a_check_with_a_selection_runs_only_its_criteria() {
    if confinement_unavailable("a_check_with_a_selection_runs_only_its_criteria") {
        return;
    }
    let fx = Fixture::new(&["false", "true", "false"], StageType::Standard);
    let mut record = fx.job(JobState::Running, CachePolicy::Use);
    record.criteria = Some(vec![1]);
    store::save_current(&fx.work_dir, &record).unwrap();

    let result = fx.run(&record);

    assert!(result.passed, "{result:?}");
    assert_eq!(labels_and_verdicts(&result), [("acceptance-1", true)]);
}

#[test]
#[serial]
fn a_complete_after_a_passing_check_holds_every_recorded_pass() {
    if confinement_unavailable("a_complete_after_a_passing_check_holds_every_recorded_pass") {
        return;
    }
    let fx = Fixture::new(
        &["test -f .gitignore", "test -s .gitignore"],
        StageType::Standard,
    );
    assert!(fx.run(&fx.job(JobState::Running, CachePolicy::Use)).passed);
    let completion = complete(&fx);

    assert_every_acceptance_held(&fx, &completion, &fx.run(&completion));
}

/// A completion runs on a commit whose content a check passed uncommitted:
/// the stage record holds the check's passes across the new HEAD.
#[test]
#[serial]
fn a_complete_on_the_commit_of_a_checked_dirty_tree_holds_every_recorded_pass() {
    if confinement_unavailable(
        "a_complete_on_the_commit_of_a_checked_dirty_tree_holds_every_recorded_pass",
    ) {
        return;
    }
    let fx = Fixture::new(
        &["test -s notes.txt", "grep -q edited notes.txt"],
        StageType::Standard,
    );
    // A second Standard record: a sole standard stage's completion confirms.
    let peer = Stage {
        id: "stage-b".to_string(),
        name: "stage-b".to_string(),
        stage_type: StageType::Standard,
        ..Default::default()
    };
    save_stage(&peer, &fx.work_dir).unwrap();
    std::fs::write(fx.worktree.join("notes.txt"), "edited\n").unwrap();
    assert!(fx.run(&fx.job(JobState::Running, CachePolicy::Use)).passed);
    git(&fx.worktree, &["add", "notes.txt"]);
    git(&fx.worktree, &["commit", "-q", "-m", "checked content"]);
    let completion = complete(&fx);

    assert_every_acceptance_held(&fx, &completion, &fx.run(&completion));
}

/// Make the fixture's job session a merge resolver.
fn resolver_session(fx: &Fixture, id: &str) {
    let mut session = Session::new_merge(format!("loom/{STAGE}"), "main".to_string());
    session.id = id.to_string();
    save_session(&session, &fx.work_dir).unwrap();
}

#[test]
#[serial]
fn a_resolvers_check_records_a_pass_for_completion_without_caching_it() {
    if confinement_unavailable("a_resolvers_check_records_a_pass_for_completion_without_caching_it")
    {
        return;
    }
    let fx = Fixture::new(&["test -f .gitignore"], StageType::Standard);
    let mut check = fx.job(JobState::Running, CachePolicy::Use);
    check.session_id = "session-resolver".into();
    resolver_session(&fx, &check.session_id);
    store::save_current(&fx.work_dir, &check).unwrap();
    let check_result = fx.run(&check);
    assert!(check_result.passed, "{check_result:?}");
    assert_eq!(check_result.criteria[0].origin, Some(RunOrigin::Ran));
    assert!(!fx.work_dir.join("acceptance-cache").exists());
    let completion = complete(&fx);

    let result = fx.run(&completion);

    let acceptance = result
        .criteria
        .iter()
        .find(|outcome| outcome.label == "acceptance-0")
        .expect("the criterion's outcome");
    assert_eq!(acceptance.origin, Some(RunOrigin::Kept));
    assert_eq!(acceptance.log, None);
}

#[test]
#[serial]
fn a_resolvers_check_reads_no_pass_another_session_stored() {
    if confinement_unavailable("a_resolvers_check_reads_no_pass_another_session_stored") {
        return;
    }
    let fx = Fixture::new(&["test -f .gitignore"], StageType::Standard);
    let stage_check = fx.job(JobState::Running, CachePolicy::Use);
    assert!(fx.run(&stage_check).passed);
    let held = fx.run(&fx.job(JobState::Running, CachePolicy::Use));
    assert_eq!(held.criteria[0].origin, Some(RunOrigin::Kept), "{held:?}");
    let mut check = fx.job(JobState::Running, CachePolicy::Use);
    check.session_id = "session-resolver".into();
    resolver_session(&fx, &check.session_id);
    store::save_current(&fx.work_dir, &check).unwrap();

    let result = fx.run(&check);

    assert!(result.passed, "{result:?}");
    assert_eq!(
        result.criteria[0].origin,
        Some(RunOrigin::Ran),
        "{result:?}"
    );
}

fn complete(fx: &Fixture) -> JobRecord {
    let mut completion = fx.job(JobState::Running, CachePolicy::Use);
    completion.kind = JobKind::Complete;
    store::save_current(&fx.work_dir, &completion).unwrap();
    completion
}

fn assert_every_acceptance_held(fx: &Fixture, completion: &JobRecord, result: &JobResult) {
    let acceptance: Vec<_> = result
        .criteria
        .iter()
        .filter(|outcome| outcome.label.starts_with("acceptance-"))
        .collect();
    assert_eq!(acceptance.len(), 2, "{result:?}");
    for outcome in acceptance {
        assert_eq!(outcome.origin, Some(RunOrigin::Kept), "{outcome:?}");
        assert!(outcome.passed, "{outcome:?}");
        assert_eq!(outcome.log, None);
    }
    let groups = store::load_groups(&fx.work_dir, STAGE, &completion.id).unwrap();
    assert!(
        groups.is_empty(),
        "the completion spawned criteria: {groups:?}"
    );
}

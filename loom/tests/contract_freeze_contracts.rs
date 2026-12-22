//! Contracts of stage `contract-freeze`: a freeze proves red at the stage's
//! base in a checkout of its own, its request and its record cover only the
//! writer's files, and a contract that does not build is red only for a stage
//! with no standard-stage dependency.

#[path = "fixtures/contract_freeze/mod.rs"]
mod fixture;

use fixture::{runnable, Contract, Fixture, Project, Source, CONTRACT_ID, MISSING_SYMBOL};
use loom::host_verify::wait::WaitOutcome;
use loom::host_verify::{CriterionOutcome, JobResult, JobState};
use loom::models::stage::StageType;
use serial_test::serial;

/// The first sentence of the refusal of a contract that does not build.
const NO_BUILD_AT_BASE: &str = "does not build at the stage's base, and this stage has a base";

/// The refusal went back to the writer, as the first of its session.
const RETURNED: &str = "returned to the contract writer (1 of 3)";

fn contract_outcome(result: &JobResult) -> &CriterionOutcome {
    let label = format!("contract:{CONTRACT_ID}");
    let mut outcomes = result.criteria.iter();
    outcomes
        .find(|outcome| outcome.label == label)
        .unwrap_or_else(|| panic!("the job judged no contract: {result:?}"))
}

/// A later call of the freeze command relays nothing and waits for `fx`'s job.
fn assert_follows(fx: &Fixture, after: &str) {
    let (relayed, outcome) = fx.call("another");
    assert_eq!(relayed, None, "{:?}: {after}", fx.project);
    assert!(
        matches!(&outcome, WaitOutcome::Pending { since: Some(_), .. }),
        "{:?}: {after}: the call follows the running job, got {outcome:?}",
        fx.project
    );
}

fn assert_no_control_characters(text: &str) {
    let control = |c: &char| c.is_control() && !matches!(c, '\n' | '\t');
    let found: Vec<char> = text.chars().filter(control).collect();
    assert!(found.is_empty(), "{found:?} in {text:?}");
}

#[test]
#[serial]
fn freeze_binds_only_writer_files() {
    for project in [Project::Pytest, Project::Cargo] {
        if !runnable(project, "freeze_binds_only_writer_files") {
            continue;
        }
        let fx = Fixture::new(project, Contract::Unbuilt);
        let request = fx.request();
        assert_eq!(request.head, fx.base, "the request names the merge base");
        let running = fx.start(&request);

        fx.implement(Source::Implemented);
        assert_follows(&fx, "an edit outside the writer's files");
        fx.commit(project.source_file());
        assert_follows(&fx, "a commit of the stage session");

        let (record, result) = fx.run(running);
        assert_eq!(result.error, None, "{project:?}");
        assert_eq!(record.state, JobState::Passed, "{project:?}: {result:?}");
        let (relayed, outcome) = fx.call("another");
        assert_eq!(relayed, None, "{project:?}: the finished job answers");
        assert!(
            matches!(&outcome, WaitOutcome::Finished(job, _) if job.id == record.id),
            "{project:?}: {outcome:?}"
        );
        let freeze = fx.frozen(&record, &result);
        let mut paths: Vec<&str> = freeze.files.iter().map(|file| file.path.as_str()).collect();
        paths.sort_unstable();
        let mut expected = [project.contract_file(), project.harness_file()];
        expected.sort_unstable();
        assert_eq!(paths, expected, "{project:?}");
        assert_eq!(freeze.base, fx.base, "{project:?}");
    }
}

#[test]
#[serial]
fn passes_on_worktree_fails_at_base_is_red() {
    for project in [Project::Pytest, Project::Cargo] {
        if !runnable(project, "passes_on_worktree_fails_at_base_is_red") {
            continue;
        }
        for source in [Source::Implemented, Source::HalfWritten] {
            let fx = Fixture::new(project, Contract::Unbuilt);
            fx.implement(source);
            let (record, result) = fx.freeze();
            let freeze = fx.frozen(&record, &result);
            let [contract] = freeze.contracts.as_slice() else {
                panic!("{project:?}, {source:?}: {:?}", freeze.contracts);
            };
            assert_eq!(contract.outcome, "failed", "{project:?}, {source:?}");
        }

        // The control: the base holds this behaviour and the worktree broke it.
        // Only a checkout of the base that was built and ran the test passes.
        let fx = Fixture::new(project, Contract::HeldAtBase);
        fx.implement(Source::Implemented);
        let (record, result) = fx.freeze();
        assert_eq!(result.error, None, "{project:?}");
        let outcome = contract_outcome(&result);
        assert!(!outcome.passed, "{project:?}: {outcome:?}");
        assert!(
            outcome.summary.contains("passes before implementation"),
            "{project:?}: {}",
            outcome.summary
        );
        fx.refused(&record);
        assert!(fx.freeze_record().is_none(), "{project:?}");
    }
}

#[test]
#[serial]
fn build_failed_refused_with_base() {
    for project in [Project::Pytest, Project::Cargo, Project::Go] {
        if !runnable(project, "build_failed_refused_with_base") {
            continue;
        }
        let standard = Some(StageType::Standard);
        let fx = Fixture::with_dependency(project, Contract::MissingSymbol, standard);
        fx.implement(Source::Implemented);
        let (record, result) = fx.freeze();
        assert_eq!(result.error, None, "{project:?}");
        assert_eq!(record.state, JobState::Failed, "{project:?}: {result:?}");
        let outcome = contract_outcome(&result);
        assert!(!outcome.passed, "{project:?}: {outcome:?}");
        let (sentence, output) = outcome
            .summary
            .split_once(NO_BUILD_AT_BASE)
            .unwrap_or_else(|| panic!("{project:?}: {}", outcome.summary));
        assert!(sentence.contains(CONTRACT_ID), "{project:?}: {sentence}");
        assert!(output.contains(MISSING_SYMBOL), "{project:?}: {output}");
        assert_no_control_characters(&outcome.summary);

        let message = fx.refused(&record);
        assert!(message.contains(RETURNED), "{project:?}: {message}");
        assert!(message.contains(NO_BUILD_AT_BASE), "{project:?}: {message}");
        assert_no_control_characters(&message);
        assert_eq!(fx.refusal().returned, 1, "{project:?}: no dispute is filed");
        assert!(fx.freeze_record().is_none(), "{project:?}");
    }
}

#[test]
#[serial]
fn build_failed_red_without_base() {
    for project in [Project::Pytest, Project::Cargo, Project::Go] {
        if !runnable(project, "build_failed_red_without_base") {
            continue;
        }
        for dependency in [None, Some(StageType::Knowledge)] {
            let fx = Fixture::with_dependency(project, Contract::MissingSymbol, dependency);
            // The worktree holds the symbol, so only a run at the base fails to build.
            fx.implement(Source::Implemented);
            let (record, result) = fx.freeze();
            let freeze = fx.frozen(&record, &result);
            let [contract] = freeze.contracts.as_slice() else {
                panic!("{project:?}, {dependency:?}: {:?}", freeze.contracts);
            };
            assert_eq!(
                contract.outcome, "build_failed",
                "{project:?}, {dependency:?}"
            );
        }
    }
}

#[test]
#[serial]
fn a_moved_bound_file_voids_the_freeze() {
    for project in [Project::Pytest, Project::Cargo] {
        if !runnable(project, "a_moved_bound_file_voids_the_freeze") {
            continue;
        }
        let fx = Fixture::new(project, Contract::Unbuilt);
        let file = project.contract_file();
        // The contract edits the worktree's copy of its own file while it runs:
        // after the job read that file and before the job ends.
        let target = fx.worktree.join(file);
        let body = project.contract_appending_to(target.to_str().expect("a UTF-8 path"));
        fx.write(file, &body);

        let (record, result) = fx.freeze();
        let moved = std::fs::read_to_string(&target).expect("read the contract file");
        assert_ne!(
            moved, body,
            "{project:?}: the contract never ran: {result:?}"
        );
        let error = result.error.clone().unwrap_or_default();
        let (_, paths) = error
            .split_once("the contract files changed during the freeze:")
            .unwrap_or_else(|| panic!("{project:?}: {result:?}"));
        assert!(paths.contains(file), "{project:?}: {error}");
        assert!(
            !fx.has_reports(&record),
            "{project:?}: no reports are saved"
        );

        let message = fx.refused(&record);
        assert!(message.contains(RETURNED), "{project:?}: {message}");
        assert_eq!(fx.refusal().returned, 1, "{project:?}: no dispute is filed");
        assert!(fx.freeze_record().is_none(), "{project:?}");
        assert_checkout_is_restored(&fx);
    }
}

fn assert_checkout_is_restored(fx: &Fixture) {
    let checkout = fx.freeze_checkout();
    for file in [fx.project.contract_file(), fx.project.harness_file()] {
        let left = checkout.join(file).symlink_metadata();
        assert!(left.is_err(), "{:?}: {file} is still there", fx.project);
    }
    for (path, blob) in fx.base_blobs() {
        let bytes = std::fs::read(checkout.join(&path)).unwrap_or_default();
        assert_eq!(
            bytes, blob,
            "{:?}: {path} differs from the base",
            fx.project
        );
    }
}

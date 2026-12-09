//! Contracts of kept passes recorded by check jobs, through the host job
//! (`child::run_job`). The stage's commands run unconfined
//! (`command_confinement: inherit`); every test is serial, because the fixture
//! pins `HOME` (`CacheEnv`), which is process-wide.
//!
//! Criterion `n` is `sh run.sh c<n> <check>`: the committed script appends to
//! a counter outside the checkout, so a count says how often `n` really ran.
//! The counter's path stays inside the script: the pass cache refuses a command
//! naming a path outside the checkout, and such a criterion is never kept.

use std::fs;

use serial_test::serial;
use tempfile::TempDir;

use super::child::run_job;
use super::tests_complete_support::{git, Fixture, STAGE};
use super::{store, CriterionOutcome, JobKind, JobResult, JobState, RunOrigin};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType};

struct Counting {
    fx: Fixture,
    counters: TempDir,
}

impl Counting {
    /// A version 2 standard stage whose criterion `n` counts its runs, then
    /// runs `checks[n]`.
    fn new(checks: &[&str]) -> Self {
        let fx = Fixture::new(StageType::Standard, 2);
        let counters = TempDir::new().expect("counter dir");
        let script = format!(
            "printf x >> '{}'/\"$1\"\nshift\n\"$@\"\n",
            counters.path().display()
        );
        let counting = Self { fx, counters };
        counting.commit("run.sh", &script);
        update_stage(STAGE, &counting.fx.work_dir, |stage| {
            stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
            stage.acceptance = checks
                .iter()
                .enumerate()
                .map(|(n, check)| AcceptanceCriterion::Simple(format!("sh run.sh c{n} {check}")))
                .collect();
            Ok(())
        })
        .expect("set the acceptance criteria");
        counting
    }

    fn commit(&self, name: &str, content: &str) {
        fs::write(self.fx.worktree.join(name), content).expect("write a worktree file");
        git(&self.fx.worktree, &["add", name]);
        git(&self.fx.worktree, &["commit", "-q", "-m", name]);
    }

    /// Run a job of `kind`, over `criteria` when `Some`.
    fn job(&self, kind: JobKind, criteria: Option<Vec<usize>>) -> JobResult {
        let mut record = self.fx.record(kind, JobState::Running);
        record.criteria = criteria;
        store::save_current(&self.fx.work_dir, &record).expect("save the record");
        run_job(&self.fx.work_dir, STAGE, &record.id).expect("run_job")
    }

    /// How often each of the first `n` criteria has run.
    fn runs(&self, n: usize) -> Vec<usize> {
        (0..n)
            .map(|index| {
                let counter = self.counters.path().join(format!("c{index}"));
                fs::read(counter).map_or(0, |bytes| bytes.len())
            })
            .collect()
    }
}

/// The outcome of acceptance criterion `index`.
fn acceptance(result: &JobResult, index: usize) -> &CriterionOutcome {
    let label = format!("acceptance-{index}");
    result
        .criteria
        .iter()
        .find(|outcome| outcome.label == label)
        .unwrap_or_else(|| panic!("no outcome for {label}: {result:?}"))
}

#[test]
#[serial]
fn a_check_pass_is_held_by_a_completion_while_another_criterion_fails() {
    let counting = Counting::new(&["true", "test -f never-created"]);
    let check = counting.job(JobKind::Check, None);
    assert_eq!(counting.runs(2), [1, 1], "{check:?}");

    counting.commit("unrelated.txt", "unrelated\n");
    let completion = counting.job(JobKind::Complete, None);

    assert_eq!(counting.runs(2), [1, 2], "{completion:?}");
    let held = acceptance(&completion, 0);
    assert!(held.passed, "{held:?}");
    assert_eq!(held.origin, Some(RunOrigin::Kept), "{held:?}");
    let failing = acceptance(&completion, 1);
    assert!(!failing.passed, "{failing:?}");
    assert_eq!(failing.origin, Some(RunOrigin::Ran), "{failing:?}");
}

#[test]
#[serial]
fn a_criterion_check_keeps_the_passes_it_did_not_select() {
    let counting = Counting::new(&["true", "true", "test -f never-created"]);
    let full = counting.job(JobKind::Check, None);
    assert_eq!(counting.runs(3), [1, 1, 1], "{full:?}");

    counting.commit("unrelated.txt", "unrelated\n");
    let subset = counting.job(JobKind::Check, Some(vec![1]));
    assert_eq!(counting.runs(3), [1, 2, 1], "{subset:?}");

    let completion = counting.job(JobKind::Complete, None);
    for index in [0, 1] {
        let outcome = acceptance(&completion, index);
        assert!(outcome.passed, "{outcome:?}");
        assert_eq!(outcome.origin, Some(RunOrigin::Kept), "{outcome:?}");
    }
    let runs = counting.runs(3);
    assert_eq!((runs[0], runs[1]), (1, 2), "{completion:?}");
    assert!(!acceptance(&completion, 2).passed, "{completion:?}");
}

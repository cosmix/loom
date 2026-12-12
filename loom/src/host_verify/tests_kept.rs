//! Kept passes through the host job (`child::run_job`). The stage's commands
//! run unconfined (`command_confinement: inherit`), so no test here skips
//! where loom's confinement cannot start; every one is serial, because its
//! fixture pins `HOME` (`CacheEnv`), which is process-wide.
//!
//! Criterion `n` is `sh run.sh c<n> <check>`: the committed script appends to
//! a counter outside the checkout, so a count says how often `n` really ran.
//! The counter's path stays inside the script: the pass cache refuses a command
//! naming a path outside the checkout, and such a criterion is never kept.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serial_test::serial;
use tempfile::TempDir;

use super::child::{run_job, JobTree, Progress};
use super::child_complete::run_completion_acceptance;
use super::tests_complete_support::{git, Fixture, STAGE};
use super::RunOrigin::{self, Kept as KeptOrigin, Ran};
use super::{store, CriterionOutcome, JobKind, JobRecord, JobResult, JobState};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType};
use crate::verify::criteria::CachePolicy;

struct Kept {
    fx: Fixture,
    counters: TempDir,
}

impl Kept {
    fn new(checks: &[&str]) -> Self {
        Self::of(StageType::Standard, 2, checks)
    }

    fn of(stage_type: StageType, plan_version: u32, checks: &[&str]) -> Self {
        let fx = Fixture::new(stage_type, plan_version);
        let counters = TempDir::new().expect("counter dir");
        let script = format!(
            "printf x >> '{}'/\"$1\"\nshift\n\"$@\"\n",
            counters.path().display()
        );
        let kept = Self { fx, counters };
        kept.commit("run.sh", &script);
        kept.set_acceptance(checks);
        kept
    }

    fn set_acceptance(&self, checks: &[&str]) {
        update_stage(STAGE, &self.fx.work_dir, |stage| {
            stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
            stage.acceptance = checks
                .iter()
                .enumerate()
                .map(|(n, check)| AcceptanceCriterion::Simple(format!("sh run.sh c{n} {check}")))
                .collect();
            Ok(())
        })
        .expect("set the acceptance criteria");
    }

    fn commit(&self, name: &str, content: &str) {
        fs::write(self.fx.worktree.join(name), content).expect("write a worktree file");
        git(&self.fx.worktree, &["add", name]);
        git(&self.fx.worktree, &["commit", "-q", "-m", name]);
    }

    /// Commit the file a `test -f <name>` criterion looks for.
    fn fix(&self, name: &str) {
        self.commit(name, "fixed\n");
    }

    fn job(&self) -> JobResult {
        self.job_with(|_| {})
    }

    fn job_with(&self, change: impl FnOnce(&mut JobRecord)) -> JobResult {
        let mut record = self.fx.record(JobKind::Complete, JobState::Running);
        change(&mut record);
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

    /// Run a check, of `criteria` when `Some`.
    fn check(&self, criteria: Option<Vec<usize>>) -> JobResult {
        self.job_with(|record| {
            record.kind = JobKind::Check;
            record.criteria = criteria;
        })
    }

    fn kept_file(&self) -> PathBuf {
        self.fx
            .work_dir
            .join("verification")
            .join(STAGE)
            .join("kept.json")
    }

    /// The indexes of the stored passes; none without a ledger.
    fn stored(&self) -> Vec<usize> {
        store::load_kept(&self.fx.work_dir, STAGE)
            .expect("load the kept passes")
            .map_or_else(Vec::new, |kept| kept.passes.keys().copied().collect())
    }
}

fn acceptance(result: &JobResult) -> Vec<&CriterionOutcome> {
    result
        .criteria
        .iter()
        .filter(|outcome| outcome.label.starts_with("acceptance-"))
        .collect()
}

/// `(index, passed, origin)` of each acceptance outcome, in recorded order.
fn summary(result: &JobResult) -> Vec<(usize, bool, RunOrigin)> {
    acceptance(result)
        .iter()
        .map(|outcome| {
            let index = outcome.label.trim_start_matches("acceptance-");
            let origin = outcome.origin.expect("an acceptance outcome has an origin");
            (index.parse().expect("an index"), outcome.passed, origin)
        })
        .collect()
}

#[test]
#[serial]
fn passes_are_kept_while_another_criterion_fails_and_run_before_a_pass() {
    let kept = Kept::new(&["true", "test -f a", "test -f b"]);
    let first = kept.job();
    assert!(!first.passed, "{first:?}");
    assert_eq!(kept.runs(3), [1, 1, 1]);

    kept.fix("a");
    let second = kept.job();
    assert_eq!(kept.runs(3), [1, 2, 2], "{second:?}");
    assert_eq!(
        summary(&second),
        [(1, true, Ran), (2, false, Ran), (0, true, KeptOrigin)]
    );
    let held = acceptance(&second)[2];
    assert_eq!((held.duration_ms, held.log.as_deref()), (None, None));
    assert_eq!(
        held.summary,
        "  ✓ passed (kept while another check fails): sh run.sh c0 true"
    );

    kept.fix("b");
    let third = kept.job();
    assert!(third.passed, "{third:?}");
    assert_eq!(kept.runs(3), [2, 3, 3]);
    assert_eq!(
        summary(&third),
        [(2, true, Ran), (0, true, Ran), (1, true, Ran)]
    );
    assert!(acceptance(&third).iter().all(|o| o.duration_ms.is_some()));
}

#[test]
#[serial]
fn a_kept_pass_the_fix_broke_fails_the_confirmation() {
    let kept = Kept::new(&["test ! -f flag", "test -f flag"]);
    assert!(!kept.job().passed);

    kept.fix("flag");
    let second = kept.job();

    assert!(!second.passed, "{second:?}");
    assert_eq!(kept.runs(2), [2, 2]);
    assert_eq!(summary(&second), [(1, true, Ran), (0, false, Ran)]);
}

#[test]
#[serial]
fn a_fixed_criterion_and_its_confirmed_neighbour_pass_the_job() {
    let kept = Kept::new(&["true", "test -f fixed"]);
    assert!(!kept.job().passed);

    kept.fix("fixed");
    let second = kept.job();

    assert!(second.passed, "{second:?}");
    assert_eq!(kept.runs(2), [2, 2]);
    assert_eq!(summary(&second), [(1, true, Ran), (0, true, Ran)]);
}

/// Criterion 1 never passes, so criterion 0 runs in a second job only when its
/// pass is not kept.
fn runs_of_the_passing_criterion_after(second: impl FnOnce(&Kept) -> JobResult) -> usize {
    let kept = Kept::new(&["true", "test -f never"]);
    assert!(!kept.job().passed);
    let result = second(&kept);
    assert!(!result.passed, "{result:?}");
    kept.runs(1)[0]
}

#[test]
#[serial]
fn an_unchanged_retry_keeps_the_pass() {
    assert_eq!(runs_of_the_passing_criterion_after(Kept::job), 1);
}

#[test]
#[serial]
fn another_session_keeps_nothing() {
    let runs = runs_of_the_passing_criterion_after(|kept| {
        kept.job_with(|record| record.session_id = "session-b".to_string())
    });
    assert_eq!(runs, 2);
}

#[test]
#[serial]
fn a_changed_command_keeps_nothing() {
    let runs = runs_of_the_passing_criterion_after(|kept| {
        kept.set_acceptance(&["true again", "test -f never"]);
        kept.job()
    });
    assert_eq!(runs, 2);
}

#[test]
#[serial]
fn a_completion_without_the_cache_keeps_nothing() {
    let runs = runs_of_the_passing_criterion_after(|kept| {
        kept.job_with(|record| record.cache = CachePolicy::Refresh)
    });
    assert_eq!(runs, 2);
}

#[test]
#[serial]
fn a_pass_that_failed_without_the_cache_is_not_kept_afterwards() {
    let kept = Kept::new(&["test ! -f flag", "test -f never"]);
    assert!(!kept.job().passed);
    kept.fix("flag");
    let refreshed = kept.job_with(|record| record.cache = CachePolicy::Refresh);
    assert!(!refreshed.passed);
    assert!(!kept.kept_file().exists());

    let third = kept.job();

    assert_eq!(kept.runs(2), [3, 3]);
    assert_eq!(summary(&third), [(0, false, Ran), (1, false, Ran)]);
}

#[test]
#[serial]
fn a_verdict_completion_leaves_nothing_kept() {
    let kept = Kept::new(&["true", "test -f never"]);
    assert!(!kept.job().passed);
    assert!(kept.kept_file().exists());
    let verdict = kept.job_with(|record| record.kind = JobKind::VerdictComplete);
    assert!(!verdict.passed);
    assert!(!kept.kept_file().exists());

    let third = kept.job();

    assert_eq!(kept.runs(2), [3, 3]);
    assert_eq!(summary(&third), [(0, true, Ran), (1, false, Ran)]);
}

#[test]
#[serial]
fn a_criterion_held_in_a_failed_run_runs_in_the_verdict_completion() {
    let kept = Kept::new(&["true", "test -f never"]);
    assert!(!kept.job().passed);
    let held = kept.job();
    assert!(!held.passed);
    assert_eq!(summary(&held), [(1, false, Ran), (0, true, KeptOrigin)]);
    assert_eq!(kept.runs(1)[0], 1);

    let verdict = kept.job_with(|record| record.kind = JobKind::VerdictComplete);

    assert!(
        summary(&verdict).contains(&(0, true, Ran)),
        "{:?}",
        summary(&verdict)
    );
    assert_eq!(kept.runs(1)[0], 2);
}

/// A run that stores nothing forgets the passes even when it stops before
/// acceptance, here on a head that is not the worktree's.
#[test]
#[serial]
fn an_ineligible_completion_stopped_before_acceptance_leaves_nothing_kept() {
    let ineligible: [fn(&mut JobRecord); 2] = [
        |record| record.cache = CachePolicy::Refresh,
        |record| record.kind = JobKind::VerdictComplete,
    ];
    for change in ineligible {
        let kept = Kept::new(&["true", "test -f never"]);
        assert!(!kept.job().passed);
        assert!(kept.kept_file().exists());
        let stopped = kept.job_with(|record| {
            change(record);
            record.head = "0".repeat(40);
        });
        assert!(acceptance(&stopped).is_empty(), "{stopped:?}");

        let third = kept.job();

        assert_eq!(summary(&third), [(0, true, Ran), (1, false, Ran)]);
        assert_eq!(kept.runs(2), [2, 2]);
    }
}

#[test]
#[serial]
fn a_check_stores_its_passes_and_a_later_failing_completion_holds_them() {
    let kept = Kept::new(&["true", "test -f never"]);
    let check = kept.check(None);
    assert_eq!(kept.runs(2), [1, 1], "{check:?}");
    assert_eq!(kept.stored(), [0]);

    let completion = kept.job();

    assert!(!completion.passed, "{completion:?}");
    assert_eq!(kept.runs(2), [1, 2]);
    assert_eq!(
        summary(&completion),
        [(1, false, Ran), (0, true, KeptOrigin)]
    );
}

#[test]
#[serial]
fn a_passing_check_then_an_unrelated_commit_runs_every_criterion_at_completion() {
    let kept = Kept::new(&["true", "true"]);
    let check = kept.check(None);
    assert_eq!(kept.stored(), [0, 1], "{check:?}");
    kept.commit("unrelated.txt", "unrelated\n");

    let completion = kept.job();

    assert!(completion.passed, "{completion:?}");
    assert_eq!(kept.runs(2), [2, 2]);
    assert_eq!(summary(&completion), [(0, true, Ran), (1, true, Ran)]);
}

#[test]
#[serial]
fn a_check_with_a_stored_pass_still_runs_that_criterion() {
    let kept = Kept::new(&["true", "test -f never"]);
    kept.check(None);
    assert_eq!(kept.stored(), [0]);

    let check = kept.check(None);

    assert_eq!(kept.runs(2), [2, 2], "{check:?}");
    assert_eq!(kept.stored(), [0]);
}

#[test]
#[serial]
fn a_check_in_which_one_criterion_fails_removes_its_pass_and_keeps_the_others() {
    let kept = Kept::new(&["true", "test ! -f flag", "true"]);
    kept.check(None);
    assert_eq!(kept.stored(), [0, 1, 2]);
    kept.fix("flag");

    let check = kept.check(None);

    assert!(!check.passed, "{check:?}");
    assert_eq!(kept.stored(), [0, 2]);
}

/// Criterion 9 does not exist, so the runner refuses the selection before
/// criterion 1 produces an outcome.
#[test]
#[serial]
fn a_criterion_check_that_errs_first_leaves_no_pass_for_its_selection() {
    let kept = Kept::new(&["true", "true"]);
    kept.check(None);
    assert_eq!(kept.stored(), [0, 1]);

    let check = kept.check(Some(vec![1, 9]));

    assert!(check.error.is_some(), "{check:?}");
    assert!(acceptance(&check).is_empty(), "{check:?}");
    assert_eq!(kept.stored(), [0]);
}

/// Criterion 1's command holds a NUL byte, which no exec argument can carry,
/// so the spawn is refused before any process starts (on every Unix, unlike
/// an over-long argument: macOS has no per-argument limit): the run errs
/// after criterion 0 ran and failed.
#[test]
#[serial]
fn a_check_that_errs_after_a_failure_removes_the_failed_pass() {
    let kept = Kept::new(&["test ! -f flag", "true \0"]);
    kept.check(Some(vec![0]));
    assert_eq!(kept.stored(), [0]);
    kept.fix("flag");

    let check = kept.check(None);

    assert!(check.error.is_some(), "{check:?}");
    assert_eq!(kept.runs(2), [2, 0]);
    assert_eq!(summary(&check), [(0, false, Ran)]);
    assert_eq!(kept.stored(), Vec::<usize>::new());
}

#[test]
#[serial]
fn a_completion_whose_tree_moves_leaves_no_kept_passes() {
    let kept = Kept::new(&["true", "touch moved.txt"]);
    kept.check(Some(vec![0]));
    assert!(kept.kept_file().exists());

    let completion = kept.job();

    assert!(!completion.passed, "{completion:?}");
    assert!(!kept.kept_file().exists());
}

#[test]
#[serial]
fn a_check_whose_tree_moves_leaves_no_kept_passes() {
    let kept = Kept::new(&["true", "touch moved.txt"]);
    kept.check(Some(vec![0]));
    assert!(kept.kept_file().exists());

    let check = kept.check(None);

    assert!(check.error.is_some(), "{check:?}");
    assert!(!kept.kept_file().exists());
}

#[test]
#[serial]
fn an_uncached_check_leaves_no_kept_passes() {
    let kept = Kept::new(&["true"]);
    kept.check(None);
    assert!(kept.kept_file().exists());

    let check = kept.job_with(|record| {
        record.kind = JobKind::Check;
        record.cache = CachePolicy::Refresh;
    });

    assert_eq!(kept.runs(1), [2], "{check:?}");
    assert!(!kept.kept_file().exists());
}

/// An inherited command has no execution digest, so no pass of it is ever
/// accepted without a run once the others pass.
#[test]
#[serial]
fn an_inherited_confinement_keeps_nothing_past_a_passing_job() {
    let kept = Kept::new(&["true", "true"]);
    assert!(kept.check(None).passed);
    // The criteria are not test-runner criteria: the check's job computed no
    // execution digest for them, whatever the confinement.
    let ledger = store::load_kept(&kept.fx.work_dir, STAGE)
        .expect("load the kept passes")
        .expect("the check stored its passes");
    assert_eq!(ledger.passes.keys().copied().collect::<Vec<_>>(), [0, 1]);
    for (index, pass) in &ledger.passes {
        assert_eq!(pass.digest.execution, None, "criterion {index}");
        assert!(!pass.digest.contract.is_empty(), "criterion {index}");
    }

    let completion = kept.job();

    assert!(completion.passed, "{completion:?}");
    let origins: Vec<_> = acceptance(&completion).iter().map(|o| o.origin).collect();
    assert!(!origins.contains(&Some(KeptOrigin)), "{completion:?}");
}

#[test]
#[serial]
fn integration_verify_and_version_one_stages_store_nothing() {
    for (stage_type, plan_version) in [(StageType::IntegrationVerify, 2), (StageType::Standard, 1)]
    {
        let kept = Kept::of(stage_type, plan_version, &["true", "test -f never"]);
        assert!(!kept.job().passed);
        assert!(!kept.job().passed);
        assert_eq!(kept.runs(2), [2, 2], "{stage_type:?} {plan_version}");
        assert!(!kept.kept_file().exists(), "{stage_type:?} {plan_version}");
    }
}

/// Give the plan an after-stage check, which runs once acceptance passed.
fn add_after_stage(kept: &Kept, command: &str) {
    let plan = kept.fx.work_dir.join("PLAN-host.md");
    let text = fs::read_to_string(&plan).expect("read the plan");
    let check = format!("      after_stage:\n        - command: \"{command}\"\n```\n\n<!-- END");
    let amended = text.replacen("```\n\n<!-- END", &check, 1);
    assert_ne!(amended, text, "the plan has no metadata end");
    fs::write(&plan, amended).expect("write the plan");
}

#[test]
#[serial]
fn a_retry_with_every_criterion_kept_runs_them_all_and_the_checks() {
    let kept = Kept::new(&["true", "true"]);
    add_after_stage(&kept, "test -f done");
    let first = kept.job();
    assert!(!first.passed, "{first:?}");

    let second = kept.job();

    assert_eq!(kept.runs(2), [2, 2], "{second:?}");
    assert_eq!(summary(&second), [(0, true, Ran), (1, true, Ran)]);
    let after = second.criteria.iter().find(|o| o.label == "after-stage");
    assert!(after.is_some_and(|o| !o.passed), "{second:?}");
}

#[test]
#[serial]
fn an_unreadable_kept_file_is_ignored_and_overwritten() {
    let kept = Kept::new(&["true", "test -f never"]);
    fs::create_dir_all(kept.kept_file().parent().unwrap()).expect("stage dir");
    fs::write(kept.kept_file(), "not json").expect("write garbage");

    let result = kept.job();

    assert_eq!(summary(&result), [(0, true, Ran), (1, false, Ran)]);
    let stored = store::load_kept(&kept.fx.work_dir, STAGE)
        .expect("load")
        .expect("the file was rewritten");
    assert_eq!(stored.passes.keys().copied().collect::<Vec<_>>(), [0]);
}

/// The static gates read the same merge base and would end such a run first, so
/// the acceptance phase is entered directly, as after a target that moved
/// between the two.
#[test]
#[serial]
fn a_run_without_a_stage_base_runs_everything_and_stores_nothing() {
    let kept = Kept::new(&["true", "test -f never"]);
    assert!(!kept.job().passed);
    unrelate_the_target_branch(&kept);
    let record = kept.fx.record(JobKind::Complete, JobState::Running);
    let work_dir = &kept.fx.work_dir;
    let stage = kept.fx.load_stage();
    let tree = JobTree::resolve(&stage, work_dir).expect("the job's tree");
    let progress = Arc::new(Progress::new(work_dir, STAGE, &record.id));
    let policy = kept.fx.policy();

    let kept_run = run_completion_acceptance(&stage, &tree, work_dir, &record, &policy, &progress)
        .expect("a missing base never fails the run");

    assert!(kept_run.is_none(), "a run without a base keeps nothing");

    assert_eq!(kept.runs(2), [2, 2]);
    assert!(!kept.kept_file().exists());
}

/// Point the plan's target at a branch that shares no commit with the stage.
fn unrelate_the_target_branch(kept: &Kept) {
    let tree = git(&kept.fx.repo, &["rev-parse", "HEAD^{tree}"]);
    let orphan = git(&kept.fx.repo, &["commit-tree", &tree, "-m", "unrelated"]);
    git(&kept.fx.repo, &["branch", "unrelated", &orphan]);
    let config = kept.fx.work_dir.join("config.toml");
    let text = fs::read_to_string(&config).expect("read config");
    let amended = text.replace("base_branch = \"main\"", "base_branch = \"unrelated\"");
    assert_ne!(amended, text);
    fs::write(config, amended).expect("write config");
}

/// The kept passes are forgotten before any criterion runs: a run killed in the
/// middle of its confirmation never reaches the store, and the passes it left
/// would still hold a criterion that just failed. Criterion 1 fails while
/// `kept.json` exists. Amending the acceptance moves the policy, so both
/// criteria run in the first phase.
#[test]
#[serial]
fn the_kept_passes_are_gone_while_the_next_run_executes() {
    let kept = Kept::new(&["true", "test -f never"]);
    assert!(!kept.job().passed);
    assert!(kept.kept_file().exists());
    kept.commit(
        "gone.sh",
        &format!("test ! -e '{}'\n", kept.kept_file().display()),
    );
    kept.set_acceptance(&["true", "sh gone.sh"]);

    let second = kept.job();

    assert!(second.passed, "{second:?}");
}

/// Criterion 1 passes only while `kept.json` does not exist: a check removes
/// the passes of the criteria it selects before it runs them, also when it
/// cannot store its own.
fn kept_with_a_pass_and_a_criterion_that_needs_none() -> Kept {
    let kept = Kept::new(&["true", "sh gone.sh"]);
    kept.commit(
        "gone.sh",
        &format!("test ! -e '{}'\n", kept.kept_file().display()),
    );
    assert!(kept.check(None).passed);
    assert!(kept.kept_file().exists());
    kept
}

#[test]
#[serial]
fn a_check_without_a_ledger_forgets_before_it_runs() {
    let kept = kept_with_a_pass_and_a_criterion_that_needs_none();

    let check = kept.job_with(|record| {
        record.kind = JobKind::Check;
        record.cache = CachePolicy::Refresh;
    });

    let ran = [(0, true, Ran), (1, true, Ran)];
    assert_eq!(summary(&check), ran, "an uncached check ran with kept.json");
    assert!(!kept.kept_file().exists());
}

#[test]
#[serial]
fn a_check_that_cannot_open_a_ledger_forgets_before_it_runs() {
    let kept = kept_with_a_pass_and_a_criterion_that_needs_none();
    unrelate_the_target_branch(&kept);

    let check = kept.check(None);

    // The test-integrity gate fails without a base too; the acceptance outcomes decide.
    let ran = [(0, true, Ran), (1, true, Ran)];
    assert_eq!(summary(&check), ran, "a check ran with kept.json");
    assert!(!kept.kept_file().exists());
}

#[test]
#[serial]
fn an_amended_plan_policy_keeps_nothing() {
    let runs = runs_of_the_passing_criterion_after(|kept| {
        kept.fx.amend_policy();
        kept.job()
    });
    assert_eq!(runs, 2);
}

/// The target branch gains a commit and the stage merges it, so the stage's
/// merge base is a different commit.
#[test]
#[serial]
fn a_moved_merge_base_keeps_nothing() {
    let runs = runs_of_the_passing_criterion_after(|kept| {
        git(
            &kept.fx.repo,
            &["commit", "-q", "--allow-empty", "-m", "target moved"],
        );
        git(&kept.fx.worktree, &["merge", "-q", "--no-edit", "main"]);
        kept.job()
    });
    assert_eq!(runs, 2);
}

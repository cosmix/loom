//! The daemon side of a regenerated merge, over a text and a JSON project whose
//! stage branch and `main` conflict in the generated output alone.

use std::cell::Cell;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::super::resolver_attempts::attempts_file;
use super::super::resolver_spawn::test_fixtures::{
    orchestrator_with_conflict, repo_with_stage_branches, use_real_worktree,
};
use super::{command_outcome, target_moved, ConfinedRunner, Precompute, SCRATCH_DIR};
use crate::fs::stage_store::{load_stage, update_stage};
use crate::git::merge::lock::MergeLock;
use crate::git::merge::{rev_parse, RegenerationRunner, REFUSED_UNCONFINED};
use crate::models::stage::{CommandConfinement, StageStatus};
use crate::orchestrator::core::Orchestrator;
use crate::orchestrator::provision::write_provision_snapshot;
use crate::orchestrator::tick;
use crate::plan::regenerated::write_snapshot;
use crate::plan::schema::{ProvisionEntry, RegeneratedPath};
use crate::process::sandbox_probe::{confined_commands_runnable, skip_unless};
use crate::test_git::{commit_file, git};
use crate::verify::criteria::CriterionResult;

const STAGE: &str = "regen";
const BRANCH: &str = "loom/regen";

type Files = &'static [(&'static str, &'static str)];

/// A project with one generated output: the base files, what the stage branch
/// and `main` each commit over them, and the output the command makes of both.
struct Project {
    base: Files,
    branch: Files,
    main: Files,
    glob: &'static str,
    command: &'static str,
    output: &'static str,
    regenerated: &'static str,
}

const TEXT: Project = Project {
    base: &[
        ("a.txt", "a1\n"),
        ("b.txt", "b1\n"),
        ("gen/out.txt", "a1\nb1\n"),
    ],
    branch: &[("a.txt", "a2\n"), ("gen/out.txt", "a2\nb1\n")],
    main: &[("b.txt", "b2\n"), ("gen/out.txt", "a1\nb2\n")],
    glob: "gen/**",
    command: "cat a.txt b.txt > gen/out.txt",
    output: "gen/out.txt",
    regenerated: "a2\nb2",
};

const JSON: Project = Project {
    base: &[
        ("api/one.json", "{\"one\":1}\n"),
        ("api/two.json", "{\"two\":1}\n"),
        ("client/gen.json", "{\"one\":1}\n{\"two\":1}\n"),
    ],
    branch: &[
        ("api/one.json", "{\"one\":2}\n"),
        ("client/gen.json", "{\"one\":2}\n{\"two\":1}\n"),
    ],
    main: &[
        ("api/two.json", "{\"two\":2}\n"),
        ("client/gen.json", "{\"one\":1}\n{\"two\":2}\n"),
    ],
    glob: "client/gen.json",
    command: "cat api/*.json > client/gen.json",
    output: "client/gen.json",
    regenerated: "{\"one\":2}\n{\"two\":2}",
};

/// Runs each command with a plain `sh -c`, after `before`, and counts them.
struct ShellRunner<F: Fn()> {
    before: F,
    calls: Cell<usize>,
}

impl<F: Fn()> ShellRunner<F> {
    fn new(before: F) -> Self {
        Self {
            before,
            calls: Cell::new(0),
        }
    }
}

impl<F: Fn()> RegenerationRunner for ShellRunner<F> {
    fn provision(&self, _entry: &ProvisionEntry, _root: &Path) -> Result<(), String> {
        self.calls.set(self.calls.get() + 1);
        Ok(())
    }

    fn run(&self, command: &str, _tree: &Path, working_dir: &Path) -> Result<(), String> {
        self.calls.set(self.calls.get() + 1);
        (self.before)();
        let status = Command::new("sh")
            .args(["-c", command])
            .current_dir(working_dir)
            .status()
            .map_err(|error| error.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(status.to_string())
        }
    }
}

fn commit_all(root: &Path, files: Files) {
    for (path, text) in files {
        commit_file(root, path, text, path);
    }
}

/// `project` with its conflicting branches, and an orchestrator holding the
/// stage in `MergeConflict`; `declared` writes the regenerated-paths snapshot.
fn conflicted(project: &Project, declared: bool) -> (TempDir, Orchestrator) {
    let repo = repo_with_stage_branches(&[]);
    let root = repo.path();
    commit_all(root, project.base);
    git(root, &["checkout", "-q", "-b", BRANCH]);
    commit_all(root, project.branch);
    git(root, &["checkout", "-q", "main"]);
    commit_all(root, project.main);
    let orchestrator = orchestrator_with_conflict(root, STAGE);
    if declared {
        let entry = RegeneratedPath {
            paths: vec![project.glob.to_string()],
            command: project.command.to_string(),
            working_dir: ".".to_string(),
        };
        write_snapshot(&orchestrator.config.work_dir, &[entry]).unwrap();
    }
    (repo, orchestrator)
}

fn precompute(orchestrator: &mut Orchestrator, runner: &dyn RegenerationRunner) -> Precompute {
    let confined = CommandConfinement::Confined;
    orchestrator.precompute_with(STAGE, BRANCH, "main", runner, confined)
}

#[test]
fn the_precompute_holds_no_merge_lock() {
    for project in [TEXT, JSON] {
        let (_repo, mut orchestrator) = conflicted(&project, true);
        let work_dir = orchestrator.config.work_dir.clone();
        let lock_was_free = Cell::new(None);
        let runner = ShellRunner::new(|| {
            let lock = MergeLock::try_acquire_in(&work_dir).unwrap();
            lock_was_free.set(Some(lock.is_some()));
        });

        let outcome = precompute(&mut orchestrator, &runner);

        assert!(matches!(outcome, Precompute::Stored { .. }), "{outcome:?}");
        assert_eq!(lock_was_free.get(), Some(true));
    }
}

#[test]
fn a_moved_target_defers_the_resolver_one_tick() {
    for project in [TEXT, JSON] {
        let (repo, mut orchestrator) = conflicted(&project, true);
        let root = repo.path();
        let old = rev_parse(root, "refs/heads/main").unwrap();
        let runner = ShellRunner::new(|| {
            commit_file(root, "later.txt", "later\n", "main moves");
        });

        let outcome = precompute(&mut orchestrator, &runner);

        let new = rev_parse(root, "refs/heads/main").unwrap();
        assert_ne!(old, new);
        let stored = Precompute::Stored {
            target_tip: old.clone(),
        };
        assert_eq!(outcome, stored);
        assert!(target_moved(&outcome, &new));
        assert!(!target_moved(&outcome, &old));
        assert!(!target_moved(&Precompute::Skipped, &new));
        assert!(!target_moved(&Precompute::Failed, &new));
    }
}

/// A work directory and a checkout below it, for a runner that needs no merge.
fn bare_checkout() -> (TempDir, std::path::PathBuf) {
    let work = TempDir::new().unwrap();
    let tree = work.path().join("scratch/checkout");
    std::fs::create_dir_all(&tree).unwrap();
    (work, tree)
}

fn runner_in(work: &TempDir, timeout: Duration) -> ConfinedRunner<'_> {
    ConfinedRunner {
        scratch: work.path(),
        confinement: CommandConfinement::Confined,
        timeout,
        work_dir: work.path(),
        stage_id: STAGE,
    }
}

#[test]
fn a_timed_out_command_leaves_the_conflict() {
    let test = "a_timed_out_command_leaves_the_conflict";
    if skip_unless(confined_commands_runnable(), test, "it runs bubblewrap") {
        return;
    }
    let (work, tree) = bare_checkout();
    let started = Instant::now();

    let outcome = runner_in(&work, Duration::from_secs(1)).run("sleep 5", &tree, &tree);

    let reason = outcome.unwrap_err();
    assert_eq!(reason, "command timed out after 1 s: sleep 5");
    assert!(started.elapsed() < Duration::from_secs(4));
}

/// The command writes its checkout, and a failure's reason carries the exit
/// code and stderr on one line with no terminal escapes.
#[test]
fn a_confined_command_writes_its_tree_and_a_failure_says_why() {
    let test = "a_confined_command_writes_its_tree_and_a_failure_says_why";
    if skip_unless(confined_commands_runnable(), test, "it runs bubblewrap") {
        return;
    }
    let (work, tree) = bare_checkout();
    let runner = runner_in(&work, Duration::from_secs(30));

    runner.run("echo made > out.txt", &tree, &tree).unwrap();
    assert_eq!(
        std::fs::read_to_string(tree.join("out.txt")).unwrap(),
        "made\n"
    );

    let script = "printf '\\033[31mone\\ntwo\\n' >&2; exit 3";
    let reason = runner.run(script, &tree, &tree).unwrap_err();
    assert!(reason.starts_with("command exited with 3: "), "{reason}");
    assert!(reason.ends_with(": [31mone | two"), "{reason}");
    assert!(!reason.contains(char::is_control), "{reason:?}");
}

/// The daemon's own runner over a real checkout: the plan's provision fills it,
/// the command regenerates the output, and the busy line is gone afterwards.
#[test]
fn a_confined_regeneration_is_stored() {
    let test = "a_confined_regeneration_is_stored";
    if skip_unless(confined_commands_runnable(), test, "it runs bubblewrap") {
        return;
    }
    for project in [TEXT, JSON] {
        let (repo, mut orchestrator) = conflicted(&project, true);
        let work_dir = orchestrator.config.work_dir.clone();
        let provision = ProvisionEntry {
            working_dir: ".".to_string(),
            command: "true".to_string(),
        };
        write_provision_snapshot(&work_dir, &[provision]).unwrap();
        let target_tip = rev_parse(repo.path(), "refs/heads/main").unwrap();

        let outcome = orchestrator.precompute_regeneration(STAGE, BRANCH, "main");

        assert_eq!(outcome, Precompute::Stored { target_tip });
        let tick = tick::read(&work_dir).unwrap().expect("a command ran");
        assert!(tick.busy.is_none(), "{tick:?}");
    }
}

#[test]
fn an_unconfined_stage_is_refused_without_running() {
    let inherit = CommandConfinement::Inherit;
    for project in [TEXT, JSON] {
        let (_repo, mut orchestrator) = conflicted(&project, true);
        let runner = ShellRunner::new(|| {});
        let outcome = orchestrator.precompute_with(STAGE, BRANCH, "main", &runner, inherit);
        assert_eq!(outcome, Precompute::Failed);
        assert_eq!(runner.calls.get(), 0);

        // A second repository: the first one's failure may be recorded, and
        // would answer for a level the stage's own setting never reached.
        let (_repo, mut orchestrator) = conflicted(&project, true);
        update_stage(STAGE, &orchestrator.config.work_dir, |stage| {
            stage.sandbox.command_confinement = Some(inherit);
            Ok(())
        })
        .unwrap();
        let outcome = orchestrator.precompute_regeneration(STAGE, BRANCH, "main");
        assert_eq!(outcome, Precompute::Failed);
        let tick = tick::read(&orchestrator.config.work_dir).unwrap();
        assert!(tick.is_none(), "a command ran: {tick:?}");
    }

    let (work, tree) = bare_checkout();
    let unconfined = ConfinedRunner {
        confinement: inherit,
        ..runner_in(&work, Duration::from_secs(1))
    };
    let refused = unconfined.run("touch ran", &tree, &tree);
    assert_eq!(refused, Err(REFUSED_UNCONFINED.to_string()));
    assert!(!tree.join("ran").exists());
}

#[test]
fn the_spawn_loop_lands_a_regenerated_conflict_without_a_resolver() {
    for project in [TEXT, JSON] {
        let (repo, mut orchestrator) = conflicted(&project, true);
        let root = repo.path();
        use_real_worktree(root, STAGE);
        let head = rev_parse(root, BRANCH).unwrap();
        let work_dir = orchestrator.config.work_dir.clone();
        let stage = update_stage(STAGE, &work_dir, |stage| {
            stage.completed_commit = Some(head);
            Ok(())
        })
        .unwrap();
        let outcome = precompute(&mut orchestrator, &ShellRunner::new(|| {}));
        assert!(matches!(outcome, Precompute::Stored { .. }), "{outcome:?}");

        assert!(!orchestrator.spawn_resolver_if_due(&stage));

        let stage = load_stage(STAGE, &work_dir).unwrap();
        assert_eq!(stage.status, StageStatus::Completed);
        assert!(stage.merged);
        assert!(!attempts_file(&work_dir, STAGE).exists());
        assert!(orchestrator.active_sessions.is_empty());
        let landed = git(root, &["show", &format!("main:{}", project.output)]);
        assert_eq!(landed.trim_end(), project.regenerated);
    }
}

#[test]
fn a_plan_without_regenerated_paths_is_skipped_untouched() {
    for project in [TEXT, JSON] {
        let (_repo, mut orchestrator) = conflicted(&project, false);
        let work_dir = orchestrator.config.work_dir.clone();

        let outcome = orchestrator.precompute_regeneration(STAGE, BRANCH, "main");

        assert_eq!(outcome, Precompute::Skipped);
        assert!(!work_dir.join(SCRATCH_DIR).exists());
        assert!(!work_dir.join("merge-resolver-locks").exists());
        let tick = tick::read(&work_dir).unwrap();
        assert!(tick.is_none(), "{tick:?}");
    }
}

/// Moves `main` while the commands run, then fails them.
struct MovingRunner<'a>(&'a Path);

impl RegenerationRunner for MovingRunner<'_> {
    fn provision(&self, _entry: &ProvisionEntry, _root: &Path) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, _command: &str, _tree: &Path, _working_dir: &Path) -> Result<(), String> {
        commit_file(self.0, "later.txt", "later\n", "main moves");
        Err("interrupted".to_string())
    }
}

/// `main` moved outside loom during the commands: the guard has not seen the
/// new tip, so no resolver may merge it, whatever the attempt came to.
#[test]
fn a_target_moved_during_the_commands_spawns_no_resolver() {
    for project in [TEXT, JSON] {
        let (repo, mut orchestrator) = conflicted(&project, true);
        let root = repo.path();
        use_real_worktree(root, STAGE);
        let work_dir = orchestrator.config.work_dir.clone();
        let stage = load_stage(STAGE, &work_dir).unwrap();
        let runner = MovingRunner(root);

        assert_eq!(stage.id, STAGE);
        let tip_before = orchestrator.live_target_tip("main");
        let attempted = precompute(&mut orchestrator, &runner);
        let spawned = orchestrator.settle_or_spawn(&stage, tip_before, &attempted);

        assert_eq!(attempted, Precompute::Failed);
        assert!(!spawned);
        assert!(!attempts_file(&work_dir, STAGE).exists());
        assert!(orchestrator.active_sessions.is_empty());
        // A spawn that got as far as the backend leaves its records even when
        // the backend refuses it.
        for records in ["sessions", "signals", "merge-resolver-attempts"] {
            let count = std::fs::read_dir(work_dir.join(records)).map_or(0, |dir| dir.count());
            assert_eq!(count, 0, "{records} must stay empty");
        }
    }
}

/// Each command is named once and the end of its stderr, where the error is,
/// survives the cut.
#[test]
fn a_failure_reason_keeps_the_end_of_stderr() {
    let stderr = format!("{}\n{} THE-ERROR", "a".repeat(400), "b".repeat(900));
    let result = CriterionResult::new(
        "make".to_string(),
        false,
        String::new(),
        stderr,
        Some(2),
        Duration::from_secs(1),
        false,
    );

    let reason = command_outcome("make", &result, Duration::from_secs(9)).unwrap_err();

    assert!(
        reason.starts_with("command exited with 2: make: "),
        "{reason}"
    );
    assert!(reason.ends_with("bbb THE-ERROR"), "{reason}");
    assert!(reason.chars().count() <= 340, "{reason}");
}

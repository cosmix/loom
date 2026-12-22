//! Frozen contracts of a merge whose conflict is confined to regenerated
//! paths: the declared commands run over the merged inputs outside the merge
//! lock, their tree is stored for that exact merge, and every failure leaves
//! the conflict as `git merge-tree` reports it.

use std::cell::Cell;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::lock::MergeLock;
use super::regenerated_store::{lookup, record, StoreKey, StoredOutcome};
use super::test_support::{commit_file, git_ok, init_repo, isolated_git, rev, snapshot};
use super::{
    merge_stage, merge_tree_resolving_index, regenerate_conflict, resolve_conflicts, MergeGate,
    MergeResult, Regeneration, RegenerationInputs, RegenerationRunner, TreeMerge,
    EARLIER_ATTEMPT_FAILED, REFUSED_UNCONFINED,
};
use crate::models::stage::CommandConfinement;
use crate::plan::regenerated::write_snapshot;
use crate::plan::schema::{ProvisionEntry, RegeneratedPath};

const CONCATENATE: &str = "cat a.txt b.txt > gen/out.txt";

type Files<'a> = &'a [(&'a str, &'a str)];

/// Runs every command with `sh -c`, unconfined, and counts the calls.
#[derive(Default)]
struct ShellRunner {
    calls: Cell<usize>,
}

impl ShellRunner {
    fn shell(&self, command: &str, dir: &Path) -> Result<(), String> {
        self.calls.set(self.calls.get() + 1);
        let output = Command::new("sh")
            .args(["-c", command])
            .current_dir(dir)
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

impl RegenerationRunner for ShellRunner {
    fn provision(&self, entry: &ProvisionEntry, root: &Path) -> Result<(), String> {
        self.shell(&entry.command, &root.join(&entry.working_dir))
    }

    fn run(&self, command: &str, _tree: &Path, working_dir: &Path) -> Result<(), String> {
        self.shell(command, working_dir)
    }
}

/// Returns fixed outcomes without running anything.
struct FixedRunner {
    provision: Result<(), String>,
    run: Result<(), String>,
}

impl RegenerationRunner for FixedRunner {
    fn provision(&self, _entry: &ProvisionEntry, _root: &Path) -> Result<(), String> {
        self.provision.clone()
    }

    fn run(&self, _command: &str, _tree: &Path, _working_dir: &Path) -> Result<(), String> {
        self.run.clone()
    }
}

/// Records whether the merge lock was free while a command ran.
struct LockProbe<'a> {
    work_dir: &'a Path,
    lock_was_free: Cell<Option<bool>>,
    shell: ShellRunner,
}

impl RegenerationRunner for LockProbe<'_> {
    fn provision(&self, entry: &ProvisionEntry, root: &Path) -> Result<(), String> {
        self.shell.provision(entry, root)
    }

    fn run(&self, command: &str, tree: &Path, working_dir: &Path) -> Result<(), String> {
        let lock = MergeLock::try_acquire_in(self.work_dir).expect("open the merge lock");
        self.lock_was_free.set(Some(lock.is_some()));
        drop(lock);
        self.shell.run(command, tree, working_dir)
    }
}

/// Fails the test on any call.
struct PanicRunner;

impl RegenerationRunner for PanicRunner {
    fn provision(&self, entry: &ProvisionEntry, _root: &Path) -> Result<(), String> {
        panic!("provision ran: {}", entry.command);
    }

    fn run(&self, command: &str, _tree: &Path, _working_dir: &Path) -> Result<(), String> {
        panic!("command ran: {command}");
    }
}

/// A repository whose `main` and `loom/s1` conflict, with a work directory
/// and a scratch directory outside it.
struct Fixture {
    repo: TempDir,
    work: TempDir,
    scratch: TempDir,
    entries: Vec<RegeneratedPath>,
    provision: Vec<ProvisionEntry>,
    confinement: CommandConfinement,
}

fn entry(glob: &str, command: &str) -> RegeneratedPath {
    RegeneratedPath {
        paths: vec![glob.to_string()],
        command: command.to_string(),
        working_dir: ".".to_string(),
    }
}

fn commit_all(root: &Path, files: Files<'_>) {
    for (path, text) in files {
        commit_file(root, path, text, &format!("edit {path}"));
    }
}

impl Fixture {
    fn new(base: Files<'_>, branch: Files<'_>, main: Files<'_>, entry: RegeneratedPath) -> Self {
        let repo = init_repo();
        let root = repo.path();
        commit_all(root, base);
        git_ok(root, &["checkout", "-q", "-b", "loom/s1", "main"]);
        commit_all(root, branch);
        git_ok(root, &["checkout", "-q", "main"]);
        commit_all(root, main);
        Self {
            repo,
            work: TempDir::new().unwrap(),
            scratch: TempDir::new().unwrap(),
            entries: vec![entry],
            provision: Vec::new(),
            confinement: CommandConfinement::Confined,
        }
    }

    /// `gen/out.txt` is `a.txt` then `b.txt`; the branch edits `a.txt`, main
    /// edits `b.txt`, and each regenerates the output.
    fn text(command: &str) -> Self {
        Self::new(
            &[
                ("a.txt", "a1\n"),
                ("b.txt", "b1\n"),
                ("gen/out.txt", "a1\nb1\n"),
            ],
            &[("a.txt", "a2\n"), ("gen/out.txt", "a2\nb1\n")],
            &[("b.txt", "b2\n"), ("gen/out.txt", "a1\nb2\n")],
            entry("gen/**", command),
        )
    }

    /// `client/gen.json` is every `api/*.json` in order.
    fn json() -> Self {
        Self::new(
            &[
                ("api/one.json", "{\"one\":1}\n"),
                ("api/two.json", "{\"two\":1}\n"),
                ("client/gen.json", "{\"one\":1}\n{\"two\":1}\n"),
            ],
            &[
                ("api/one.json", "{\"one\":2}\n"),
                ("client/gen.json", "{\"one\":2}\n{\"two\":1}\n"),
            ],
            &[
                ("api/two.json", "{\"two\":2}\n"),
                ("client/gen.json", "{\"one\":1}\n{\"two\":2}\n"),
            ],
            entry("client/gen.json", "cat api/*.json > client/gen.json"),
        )
    }

    fn root(&self) -> &Path {
        self.repo.path()
    }

    fn work(&self) -> &Path {
        self.work.path()
    }

    /// The full commit ids of `main` and `loom/s1`.
    fn tips(&self) -> (String, String) {
        (
            rev(self.root(), "refs/heads/main"),
            rev(self.root(), "refs/heads/loom/s1"),
        )
    }

    fn regenerate(&self, runner: &dyn RegenerationRunner) -> Regeneration {
        let (target, branch) = self.tips();
        let inputs = RegenerationInputs {
            repo: self.root(),
            work_dir: self.work(),
            scratch_parent: self.scratch.path(),
            target: &target,
            branch: &branch,
            entries: &self.entries,
            provision: &self.provision,
            confinement: self.confinement,
        };
        regenerate_conflict(&inputs, runner)
    }

    /// Regenerate with a plain runner and return the stored tree.
    fn stored_tree(&self) -> String {
        match self.regenerate(&ShellRunner::default()) {
            Regeneration::Stored { tree } => tree,
            other => panic!("expected Stored, got {other:?}"),
        }
    }

    /// The conflict tree and sorted paths of the merge of the two commit ids,
    /// before any stored tree is consulted.
    fn conflict(&self) -> (String, Vec<String>) {
        let (target, branch) = self.tips();
        match merge_tree_resolving_index(self.root(), &target, &branch).unwrap() {
            TreeMerge::Conflict { tree, mut paths } => {
                paths.sort();
                (tree, paths)
            }
            other => panic!("the fixture must conflict, got {other:?}"),
        }
    }

    /// [`resolve_conflicts`] with full ref names, as the daemon calls it.
    fn resolve(&self) -> TreeMerge {
        resolve_conflicts(
            self.root(),
            self.work(),
            "refs/heads/main",
            "refs/heads/loom/s1",
        )
        .unwrap()
    }

    fn assert_still_conflicts(&self, expected: &[&str]) {
        match self.resolve() {
            TreeMerge::Conflict { mut paths, .. } => {
                paths.sort();
                assert_eq!(paths, expected);
            }
            other => panic!("expected Conflict, got {other:?}"),
        }
    }

    fn merge(&self) -> MergeResult {
        merge_stage("s1", "main", self.root(), self.work(), MergeGate::Enforce).unwrap()
    }

    fn assert_merge_conflicts_in(&self, expected: &str) {
        match self.merge() {
            MergeResult::Conflict { conflicting_files } => {
                assert_eq!(conflicting_files, vec![expected.to_string()]);
            }
            other => panic!("expected Conflict, got {other:?}"),
        }
    }

    fn stored_outcome(&self) -> Option<StoredOutcome> {
        let (target, branch) = self.tips();
        let (conflict, _) = self.conflict();
        let key = StoreKey {
            target: &target,
            branch: &branch,
            conflict: &conflict,
        };
        lookup(self.work(), key)
    }

    /// The bytes of `path` on `main`, untrimmed.
    fn on_main(&self, path: &str) -> String {
        let output = isolated_git(self.root(), &["show", &format!("refs/heads/main:{path}")]);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }
}

fn failure(outcome: Regeneration) -> String {
    match outcome {
        Regeneration::Failed { reason } => reason,
        other => panic!("expected Failed, got {other:?}"),
    }
}

fn assert_lands_regenerated(fixture: &Fixture, output: &str, expected: &[(&str, &str)]) {
    assert_eq!(fixture.conflict().1, vec![output.to_string()]);
    let before = (fixture.tips(), snapshot(fixture.root()));

    let tree = fixture.stored_tree();

    assert_eq!(
        (fixture.tips(), snapshot(fixture.root())),
        before,
        "a regeneration moves no branch and leaves the operator's checkout alone"
    );
    match fixture.resolve() {
        TreeMerge::Clean { tree: resolved } => assert_eq!(resolved, tree),
        other => panic!("expected Clean, got {other:?}"),
    }
    let merged = fixture.merge();
    assert!(
        matches!(merged, MergeResult::Success { .. }),
        "expected Success, got {merged:?}"
    );
    for (path, text) in expected {
        assert_eq!(fixture.on_main(path), *text, "{path}");
    }
}

#[test]
fn regenerated_conflict_lands_without_resolver() {
    assert_lands_regenerated(
        &Fixture::text(CONCATENATE),
        "gen/out.txt",
        &[
            ("a.txt", "a2\n"),
            ("b.txt", "b2\n"),
            ("gen/out.txt", "a2\nb2\n"),
        ],
    );
    assert_lands_regenerated(
        &Fixture::json(),
        "client/gen.json",
        &[
            ("api/one.json", "{\"one\":2}\n"),
            ("api/two.json", "{\"two\":2}\n"),
            ("client/gen.json", "{\"one\":2}\n{\"two\":2}\n"),
        ],
    );
}

#[test]
fn conflict_outside_globs_goes_to_resolver() {
    let fixture = Fixture::new(
        &[
            ("a.txt", "a1\n"),
            ("b.txt", "b1\n"),
            ("c.txt", "c1\n"),
            ("gen/out.txt", "a1\nb1\n"),
        ],
        &[
            ("a.txt", "a2\n"),
            ("c.txt", "c from the branch\n"),
            ("gen/out.txt", "a2\nb1\n"),
        ],
        &[
            ("b.txt", "b2\n"),
            ("c.txt", "c from main\n"),
            ("gen/out.txt", "a1\nb2\n"),
        ],
        entry("gen/**", CONCATENATE),
    );
    let runner = ShellRunner::default();

    let outcome = fixture.regenerate(&runner);

    assert_eq!(outcome, Regeneration::NotApplicable);
    assert_eq!(runner.calls.get(), 0);
    let store = fixture.work().join("regenerated-merges");
    let stored = std::fs::read_dir(&store).map_or(0, |entries| entries.count());
    assert_eq!(stored, 0, "{} must hold nothing", store.display());
    fixture.assert_still_conflicts(&["c.txt", "gen/out.txt"]);
}

fn assert_refused_write(fixture: &Fixture, path: &str, calls: usize) {
    let runner = ShellRunner::default();

    let reason = failure(fixture.regenerate(&runner));

    assert_eq!(runner.calls.get(), calls, "every command must have run");
    let expected = format!("outside the declared paths: {path}");
    assert!(reason.contains(&expected), "{reason}");
    assert_eq!(fixture.stored_outcome(), Some(StoredOutcome::Failed));
    fixture.assert_still_conflicts(&["gen/out.txt"]);
}

#[test]
fn write_outside_declared_paths_fails() {
    let append = format!("{CONCATENATE} && echo command >> a.txt");
    assert_refused_write(&Fixture::text(&append), "a.txt", 1);

    let remove = format!("{CONCATENATE} && rm b.txt");
    assert_refused_write(&Fixture::text(&remove), "b.txt", 1);

    let mut provisioned = Fixture::text(&append);
    provisioned.provision.push(ProvisionEntry {
        working_dir: ".".to_string(),
        command: "echo provision >> a.txt".to_string(),
    });
    assert_refused_write(&provisioned, "a.txt", 2);
}

fn assert_failure_is_kept(fixture: &Fixture, failing: &FixedRunner) {
    let first = failure(fixture.regenerate(failing));
    assert_ne!(first, EARLIER_ATTEMPT_FAILED);
    assert_eq!(fixture.stored_outcome(), Some(StoredOutcome::Failed));

    let counting = ShellRunner::default();
    let second = failure(fixture.regenerate(&counting));

    assert_eq!(second, EARLIER_ATTEMPT_FAILED);
    assert_eq!(counting.calls.get(), 0);
    fixture.assert_still_conflicts(&["gen/out.txt"]);
}

#[test]
fn failing_or_timed_out_command_leaves_conflict() {
    for reason in ["command exited with 3", "command timed out after 300 s"] {
        let failing = FixedRunner {
            provision: Ok(()),
            run: Err(reason.to_string()),
        };
        assert_failure_is_kept(&Fixture::text(CONCATENATE), &failing);
    }

    let mut provisioned = Fixture::text(CONCATENATE);
    provisioned.provision.push(ProvisionEntry {
        working_dir: ".".to_string(),
        command: "true".to_string(),
    });
    let failing = FixedRunner {
        provision: Err("provision exited with 1".to_string()),
        run: Ok(()),
    };
    assert_failure_is_kept(&provisioned, &failing);

    let mut unconfined = Fixture::text(CONCATENATE);
    unconfined.confinement = CommandConfinement::Inherit;
    let counting = ShellRunner::default();
    let reason = failure(unconfined.regenerate(&counting));
    assert_eq!(reason, REFUSED_UNCONFINED);
    assert_eq!(counting.calls.get(), 0);
    unconfined.assert_still_conflicts(&["gen/out.txt"]);
}

#[test]
fn moved_target_invalidates_stored_tree() {
    let moved = Fixture::text(CONCATENATE);
    let tree = moved.stored_tree();
    assert!(
        matches!(moved.resolve(), TreeMerge::Clean { tree: resolved } if resolved == tree),
        "the stored tree must resolve the merge before main moves"
    );

    commit_file(moved.root(), "d.txt", "later\n", "main moves");

    moved.assert_still_conflicts(&["gen/out.txt"]);
    moved.assert_merge_conflicts_in("gen/out.txt");

    let missing = Fixture::text(CONCATENATE);
    let (target, branch) = missing.tips();
    let (conflict, _) = missing.conflict();
    let key = StoreKey {
        target: &target,
        branch: &branch,
        conflict: &conflict,
    };
    let absent = StoredOutcome::Resolved {
        tree: "1".repeat(target.len()),
    };
    record(missing.work(), key, &absent).unwrap();
    assert_eq!(missing.stored_outcome(), Some(absent));

    missing.assert_still_conflicts(&["gen/out.txt"]);
    missing.assert_merge_conflicts_in("gen/out.txt");
}

#[test]
fn no_command_runs_under_merge_lock() {
    let fixture = Fixture::text(CONCATENATE);
    let marker = fixture.scratch.path().join("ran-in-merge-stage");
    let marking = format!("touch '{}' && {CONCATENATE}", marker.display());
    write_snapshot(fixture.work(), &[entry("gen/**", &marking)]).unwrap();

    fixture.assert_merge_conflicts_in("gen/out.txt");
    assert!(!marker.exists(), "merge_stage ran the plan's command");

    let probe = LockProbe {
        work_dir: fixture.work(),
        lock_was_free: Cell::new(None),
        shell: ShellRunner::default(),
    };
    let outcome = fixture.regenerate(&probe);
    let Regeneration::Stored { tree } = outcome else {
        panic!("expected Stored, got {outcome:?}");
    };
    assert_eq!(probe.lock_was_free.get(), Some(true));

    let again = fixture.regenerate(&PanicRunner);
    assert_eq!(again, Regeneration::Stored { tree });
    let merged = fixture.merge();
    assert!(
        matches!(merged, MergeResult::Success { .. }),
        "expected Success, got {merged:?}"
    );
    assert!(!marker.exists(), "merge_stage ran the plan's command");
    assert_eq!(fixture.on_main("gen/out.txt"), "a2\nb2\n");
}

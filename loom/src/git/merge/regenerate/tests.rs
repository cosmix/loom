//! Regeneration over real repositories with a plain shell runner. Every rule
//! is shown on a text output and, where the shape matters, on a JSON one.

use std::cell::RefCell;
use std::fs::{File, FileTimes};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::super::regenerated_store::{lookup, StoreKey, StoredOutcome};
use super::super::test_support::{commit_file, git_ok, init_repo, isolated_git, rev};
use super::super::{merge_tree_resolving_index, resolve_conflicts, TreeMerge};
use super::*;

type Files<'a> = &'a [(&'a str, &'a str)];

const CONCATENATE: &str = "cat a.txt b.txt > gen/out.txt";

/// Runs `sh -c`, unconfined, and lists the commands in order.
#[derive(Default)]
struct ShellRunner {
    ran: RefCell<Vec<String>>,
}

impl ShellRunner {
    fn calls(&self) -> usize {
        self.ran.borrow().len()
    }
}

fn shell(command: &str, dir: &Path) -> Result<(), String> {
    let output = Command::new("sh")
        .args(["-c", command])
        .current_dir(dir)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(format!("{}: {stderr}", output.status))
}

impl RegenerationRunner for ShellRunner {
    fn provision(&self, entry: &ProvisionEntry, root: &Path) -> Result<(), String> {
        shell(&entry.command, &root.join(&entry.working_dir))
    }

    fn run(&self, command: &str, _tree: &Path, working_dir: &Path) -> Result<(), String> {
        self.ran.borrow_mut().push(command.to_string());
        shell(command, working_dir)
    }
}

fn entry(glob: &str, command: &str) -> RegeneratedPath {
    RegeneratedPath {
        paths: vec![glob.to_string()],
        command: command.to_string(),
        working_dir: ".".to_string(),
    }
}

/// `main` and `loom/s1` with the entries that regenerate their conflict.
struct Fixture {
    repo: TempDir,
    work: TempDir,
    scratch: TempDir,
    entries: Vec<RegeneratedPath>,
    provision: Vec<ProvisionEntry>,
    confinement: CommandConfinement,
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

    fn json(command: &str) -> Self {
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
            entry("client/gen.json", command),
        )
    }

    fn provisioned(mut self, command: &str) -> Self {
        self.provision.push(ProvisionEntry {
            working_dir: ".".to_string(),
            command: command.to_string(),
        });
        self
    }

    fn root(&self) -> &Path {
        self.repo.path()
    }

    fn run(&self, runner: &ShellRunner) -> Regeneration {
        let inputs = RegenerationInputs {
            repo: self.root(),
            work_dir: self.work.path(),
            scratch_parent: self.scratch.path(),
            target: "refs/heads/main",
            branch: "refs/heads/loom/s1",
            entries: &self.entries,
            provision: &self.provision,
            confinement: self.confinement,
        };
        regenerate_conflict(&inputs, runner)
    }

    fn stored(&self) -> String {
        match self.run(&ShellRunner::default()) {
            Regeneration::Stored { tree } => tree,
            other => panic!("expected Stored, got {other:?}"),
        }
    }

    fn failed(&self, runner: &ShellRunner) -> String {
        match self.run(runner) {
            Regeneration::Failed { reason } => reason,
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    /// The attempt fails with `expected` in its reason and is recorded.
    fn assert_fails(&self, expected: &str) {
        let reason = self.failed(&ShellRunner::default());
        assert!(reason.contains(expected), "{reason}");
        assert_eq!(self.recorded(), Some(StoredOutcome::Failed));
        self.assert_scratch_is_empty();
    }

    fn assert_scratch_is_empty(&self) {
        let left = std::fs::read_dir(self.scratch.path()).unwrap().count();
        assert_eq!(left, 0, "the checkout and the indexes are removed");
    }

    fn recorded(&self) -> Option<StoredOutcome> {
        let target = rev(self.root(), "refs/heads/main");
        let branch = rev(self.root(), "refs/heads/loom/s1");
        let merged = merge_tree_resolving_index(self.root(), &target, &branch).unwrap();
        let TreeMerge::Conflict { tree, .. } = merged else {
            panic!("the fixture must conflict, got {merged:?}");
        };
        let key = StoreKey {
            target: &target,
            branch: &branch,
            conflict: &tree,
        };
        lookup(self.work.path(), key)
    }

    /// The text of `path` in `tree`; `None` when the tree does not hold it.
    fn show(&self, tree: &str, path: &str) -> Option<String> {
        let output = isolated_git(self.root(), &["show", &format!("{tree}:{path}")]);
        let text = String::from_utf8(output.stdout).unwrap();
        output.status.success().then_some(text)
    }

    fn assert_tree(&self, tree: &str, files: Files<'_>) {
        for (path, text) in files {
            assert_eq!(self.show(tree, path).as_deref(), Some(*text), "{path}");
        }
    }
}

const JSON_COMMAND: &str = "cat api/*.json > client/gen.json";
const TEXT_MERGED: Files<'_> = &[
    ("a.txt", "a2\n"),
    ("b.txt", "b2\n"),
    ("gen/out.txt", "a2\nb2\n"),
];
const JSON_MERGED: Files<'_> = &[
    ("api/one.json", "{\"one\":2}\n"),
    ("api/two.json", "{\"two\":2}\n"),
    ("client/gen.json", "{\"one\":2}\n{\"two\":2}\n"),
];

#[test]
fn a_conflict_confined_to_regenerated_paths_is_stored() {
    for (fixture, merged) in [
        (Fixture::text(CONCATENATE), TEXT_MERGED),
        (Fixture::json(JSON_COMMAND), JSON_MERGED),
    ] {
        let tree = fixture.stored();

        fixture.assert_tree(&tree, merged);
        fixture.assert_scratch_is_empty();
        let resolved = resolve_conflicts(
            fixture.root(),
            fixture.work.path(),
            "refs/heads/main",
            "refs/heads/loom/s1",
        );
        assert_eq!(resolved.unwrap(), TreeMerge::Clean { tree });
    }
}

#[test]
fn a_path_outside_the_globs_is_not_applicable() {
    let fixture = Fixture::text(CONCATENATE);
    let root = fixture.root();
    git_ok(root, &["checkout", "-q", "loom/s1"]);
    commit_file(root, "c.txt", "branch\n", "branch c");
    git_ok(root, &["checkout", "-q", "main"]);
    commit_file(root, "c.txt", "main\n", "main c");
    let runner = ShellRunner::default();

    assert_eq!(fixture.run(&runner), Regeneration::NotApplicable);
    assert_eq!(runner.calls(), 0);
    assert_eq!(fixture.recorded(), None);
}

#[test]
fn a_clean_merge_is_not_applicable() {
    let fixture = Fixture::new(
        &[("b.txt", "b1\n")],
        &[("a.txt", "a2\n")],
        &[("b.txt", "b2\n")],
        entry("gen/**", CONCATENATE),
    );
    let runner = ShellRunner::default();

    assert_eq!(fixture.run(&runner), Regeneration::NotApplicable);
    assert_eq!(runner.calls(), 0);
}

#[test]
fn a_write_outside_the_declared_paths_fails() {
    for (extra, path) in [
        ("echo x >> a.txt", "a.txt"),
        ("echo x > new.txt", "new.txt"),
        ("chmod +x a.txt", "a.txt"),
    ] {
        Fixture::text(&format!("{CONCATENATE} && {extra}"))
            .assert_fails(&format!("outside the declared paths: {path}"));
    }
}

#[test]
fn a_deleted_tracked_file_outside_the_globs_fails() {
    Fixture::text(&format!("{CONCATENATE} && rm b.txt"))
        .assert_fails("outside the declared paths: b.txt");
}

#[test]
fn a_second_write_to_a_file_the_provision_changed_fails() {
    type Make = fn(&str) -> Fixture;
    let cases: [(Make, &str, &str, Files<'_>); 2] = [
        (Fixture::text, "true > gen/out.txt", "a.txt", TEXT_MERGED),
        (
            Fixture::json,
            "true > client/gen.json",
            "api/one.json",
            JSON_MERGED,
        ),
    ];
    for (make, command, input, merged) in cases {
        let provision = format!("echo p >> {input} && echo p > notes.txt");
        for path in [input, "notes.txt"] {
            make(&format!("{command} && echo c >> {path}"))
                .provisioned(&provision)
                .assert_fails(&format!("outside the declared paths: {path}"));
        }

        let fixture = make(command).provisioned(&provision);
        let tree = fixture.stored();
        fixture.assert_tree(&tree, &merged[..2]);
        assert_eq!(fixture.show(&tree, "notes.txt"), None);
    }
}

#[test]
fn restoring_a_file_the_provision_changed_fails() {
    Fixture::text(&format!("{CONCATENATE} && printf 'a2\\n' > a.txt"))
        .provisioned("echo p >> a.txt")
        .assert_fails("outside the declared paths: a.txt");
}

#[test]
fn an_output_the_provision_already_rewrote_is_stored() {
    let fixture = Fixture::text(CONCATENATE).provisioned(CONCATENATE);

    let tree = fixture.stored();

    fixture.assert_tree(&tree, TEXT_MERGED);
}

#[test]
fn a_failing_command_fails_and_is_recorded() {
    Fixture::text("exit 3").assert_fails("exit 3: exit status: 3");
    Fixture::text(CONCATENATE)
        .provisioned("exit 4")
        .assert_fails("exit 4: exit status: 4");
}

#[test]
fn a_reason_holds_no_control_character_and_is_cut() {
    let command = format!(
        "printf '\u{1b}[31mred\\n\\033[31mred\\n' >&2; exit 3 # {}",
        "x".repeat(900)
    );

    let reason = Fixture::text(&command).failed(&ShellRunner::default());

    assert!(!reason.chars().any(char::is_control), "{reason:?}");
    assert!(reason.chars().count() <= REASON_CHARS, "{reason}");
}

#[test]
fn an_earlier_failure_is_not_retried() {
    let fixture = Fixture::text("exit 3");
    let runner = ShellRunner::default();

    assert_ne!(fixture.failed(&runner), EARLIER_ATTEMPT_FAILED);
    assert_eq!(fixture.failed(&runner), EARLIER_ATTEMPT_FAILED);
    assert_eq!(runner.calls(), 1);
}

#[test]
fn a_stored_tree_runs_nothing_again() {
    let fixture = Fixture::text(CONCATENATE);
    let tree = fixture.stored();
    let runner = ShellRunner::default();

    assert_eq!(fixture.run(&runner), Regeneration::Stored { tree });
    assert_eq!(runner.calls(), 0);
}

#[test]
fn inherit_confinement_is_refused() {
    let mut fixture = Fixture::text(CONCATENATE);
    fixture.confinement = CommandConfinement::Inherit;
    let runner = ShellRunner::default();

    assert_eq!(fixture.failed(&runner), REFUSED_UNCONFINED);
    assert_eq!(runner.calls(), 0);
    assert_eq!(fixture.recorded(), Some(StoredOutcome::Failed));
}

#[test]
fn a_missing_working_dir_fails() {
    for (dir, expected) in [
        ("nope", "working_dir nope is absent from the merged tree"),
        ("a.txt", "working_dir a.txt is absent from the merged tree"),
        ("..", "working_dir .. leaves the repository"),
        ("gen/../..", "working_dir gen/../.. leaves the repository"),
        ("/tmp", "working_dir /tmp leaves the repository"),
    ] {
        let mut fixture = Fixture::text(CONCATENATE);
        fixture.entries[0].working_dir = dir.to_string();
        let runner = ShellRunner::default();

        let reason = fixture.failed(&runner);

        assert!(reason.contains(expected), "{reason}");
        assert_eq!(runner.calls(), 0);
        assert_eq!(fixture.recorded(), Some(StoredOutcome::Failed));
    }
}

#[test]
fn a_command_runs_in_its_working_dir() {
    let mut fixture = Fixture::text("cat ../a.txt ../b.txt > out.txt");
    fixture.entries[0].working_dir = "gen".to_string();

    let tree = fixture.stored();

    fixture.assert_tree(&tree, TEXT_MERGED);
}

#[test]
fn two_matching_entries_both_run_in_snapshot_order() {
    let mut fixture = Fixture::text("printf 1 >> gen/log");
    let second = format!("printf 2 >> gen/log && {CONCATENATE}");
    fixture.entries.push(entry("gen/out.txt", &second));

    let tree = fixture.stored();

    fixture.assert_tree(&tree, &[("gen/log", "12")]);
}

#[test]
fn a_glob_matching_nothing_never_runs() {
    let mut fixture = Fixture::text(CONCATENATE);
    fixture.entries.insert(0, entry("dist/**", "touch a.txt"));
    let runner = ShellRunner::default();

    let outcome = fixture.run(&runner);

    assert!(
        matches!(outcome, Regeneration::Stored { .. }),
        "{outcome:?}"
    );
    assert_eq!(*runner.ran.borrow(), [CONCATENATE]);
}

/// A glob of an entry that did not run declares nothing for one that did.
#[test]
fn a_write_under_the_glob_of_an_entry_that_did_not_run_fails() {
    let mut fixture = Fixture::text(&format!("{CONCATENATE} && mkdir dist && touch dist/x"));
    fixture.entries.push(entry("dist/**", "true"));

    fixture.assert_fails("outside the declared paths: dist/x");
}

#[test]
fn new_executable_and_deleted_outputs_are_stored() {
    let command = "rm gen/out.txt && printf new > gen/new.sh && chmod +x gen/new.sh";
    let fixture = Fixture::text(command);

    let tree = fixture.stored();

    assert_eq!(fixture.show(&tree, "gen/out.txt"), None);
    let listing = git_ok(fixture.root(), &["ls-tree", &tree, "--", "gen/new.sh"]);
    assert!(listing.starts_with("100755 blob "), "{listing}");
}

/// The branch deletes the output main edits, and the other way round.
#[test]
fn an_output_one_side_deleted_is_regenerated() {
    for deleting in ["loom/s1", "main"] {
        let fixture = Fixture::text(CONCATENATE);
        let root = fixture.root();
        git_ok(root, &["checkout", "-q", deleting]);
        git_ok(root, &["rm", "-q", "gen/out.txt"]);
        git_ok(root, &["commit", "-q", "-m", "delete the output"]);
        git_ok(root, &["checkout", "-q", "main"]);
        let mut fixture = fixture;
        fixture.entries[0].command = format!("mkdir -p gen && {CONCATENATE}");

        let tree = fixture.stored();

        fixture.assert_tree(&tree, TEXT_MERGED);
    }
}

#[test]
fn a_symlink_in_the_output_fails() {
    Fixture::text("rm gen/out.txt && ln -s ../a.txt gen/out.txt")
        .assert_fails("a symlink at gen/out.txt");
}

/// `.gitignore` hides the link from the listing of untracked files, so only
/// the look at the parent directories sees it.
#[test]
fn a_linked_directory_in_the_output_fails() {
    let outside = TempDir::new().unwrap();
    std::fs::write(outside.path().join("x.txt"), "outside\n").unwrap();
    let command = format!(
        "rm -r gen/sub && ln -s '{}' gen/sub",
        outside.path().display()
    );
    let base: Files<'_> = &[("gen/sub/x.txt", "x1\n"), (".gitignore", "gen/sub\n")];
    let fixture = Fixture::new(base, &[], &[], entry("gen/**", &command));
    let root = fixture.root();
    for (branch, text) in [("loom/s1", "x2\n"), ("main", "x3\n")] {
        git_ok(root, &["checkout", "-q", branch]);
        std::fs::write(root.join("gen/sub/x.txt"), text).unwrap();
        git_ok(root, &["add", "-f", "gen/sub/x.txt"]);
        git_ok(root, &["commit", "-q", "-m", text.trim()]);
    }

    fixture.assert_fails("a symlink at gen/sub/x.txt");
}

#[test]
fn a_git_filter_planted_in_the_checkout_never_runs() {
    let outside = TempDir::new().unwrap();
    let marker = outside.path().join("ran");
    let command = format!(
        "git config filter.x.clean \"touch '{}'; cat\" && mkdir -p .git/info \
         && echo '* filter=x' >> .git/info/attributes && {CONCATENATE}",
        marker.display()
    );
    let fixture = Fixture::text(&command);

    let tree = fixture.stored();

    fixture.assert_tree(&tree, TEXT_MERGED);
    assert!(!marker.exists(), "loom ran the filter the command planted");
}

#[test]
fn stale_checkouts_are_swept() {
    let fixture = Fixture::text(CONCATENATE);
    let old = SystemTime::now() - Duration::from_secs(3 * 60 * 60);
    let make = |name: &str, modified: Option<SystemTime>| {
        let dir = fixture.scratch.path().join(name);
        std::fs::create_dir_all(dir.join("cache")).unwrap();
        // What go's module cache leaves: a directory closed to writes.
        std::fs::write(dir.join("cache/file"), "x").unwrap();
        shell("chmod 555 cache", &dir).unwrap();
        if let Some(modified) = modified {
            let times = FileTimes::new().set_modified(modified);
            File::open(&dir).unwrap().set_times(times).unwrap();
        }
        dir
    };
    let stale = make("loom-regen-old", Some(old));
    let fresh = make("loom-regen-fresh", None);
    let other = make("another-old", Some(old));

    fixture.stored();

    assert!(!stale.exists());
    assert!(fresh.exists());
    assert!(other.exists());
    shell("chmod -R u+w .", fixture.scratch.path()).unwrap();
}

/// Commit on `branch` what `script` does to the work tree, ignored files too.
fn commit_script(root: &Path, branch: &str, script: &str) {
    git_ok(root, &["checkout", "-q", branch]);
    shell(script, root).unwrap();
    git_ok(root, &["add", "--all", "--force"]);
    git_ok(root, &["commit", "-q", "-m", script]);
}

/// `base`, then each side's script, all over ignored files as well.
fn scripted(base: &str, branch: &str, main: &str, entry: RegeneratedPath) -> Fixture {
    let fixture = Fixture::new(&[], &[], &[], entry);
    let root = fixture.root();
    commit_script(root, "main", base);
    git_ok(root, &["branch", "-f", "loom/s1", "main"]);
    commit_script(root, "loom/s1", branch);
    commit_script(root, "main", main);
    fixture
}

/// `gen/` is ignored and `gen/out.txt` tracked all the same; `main` deletes it.
fn ignored_output(command: &str) -> Fixture {
    scripted(
        "mkdir gen; echo a1 > a.txt; echo b1 > b.txt; cat a.txt b.txt > gen/out.txt; \
         printf 'gen/\\n*.log\\n' > .gitignore",
        "echo a2 > a.txt; cat a.txt b.txt > gen/out.txt",
        "echo b2 > b.txt; rm gen/out.txt",
        entry("gen/**", command),
    )
}

#[test]
fn an_ignored_output_some_tip_tracks_is_stored() {
    let fixture = ignored_output("mkdir -p gen && cat a.txt b.txt > gen/out.txt");

    let tree = fixture.stored();

    fixture.assert_tree(&tree, TEXT_MERGED);
}

#[test]
fn a_new_or_changed_ignored_output_no_tree_tracks_fails() {
    let write = "mkdir -p gen && cat a.txt b.txt > gen/out.txt";
    ignored_output(&format!("{write} && echo 1 > gen/new.txt"))
        .assert_fails("ignored by git: gen/new.txt");

    ignored_output(&format!("{write} && echo c >> gen/cache"))
        .provisioned("mkdir -p gen && echo p > gen/cache")
        .assert_fails("ignored by git: gen/cache");
}

#[test]
fn ignored_files_left_alone_or_outside_the_globs_stay_out() {
    let command = "mkdir -p gen && cat a.txt b.txt > gen/out.txt && echo j > junk.log";
    let fixture = ignored_output(command).provisioned("mkdir -p gen && echo p > gen/cache");

    let tree = fixture.stored();

    fixture.assert_tree(&tree, TEXT_MERGED);
    assert_eq!(fixture.show(&tree, "gen/cache"), None);
    assert_eq!(fixture.show(&tree, "junk.log"), None);
}

/// A bundle named by its content: the index refers to a file git ignores.
#[test]
fn a_new_ignored_bundle_fails_the_attempt() {
    let fixture = scripted(
        "mkdir dist; echo 'dist/' > .gitignore; echo app-1.js > dist/index.html; \
         echo 1 > dist/app-1.js",
        "echo app-2.js > dist/index.html; mv dist/app-1.js dist/app-2.js",
        "echo app-3.js > dist/index.html; mv dist/app-1.js dist/app-3.js",
        entry(
            "dist/**",
            "rm -r dist; mkdir dist; echo app-23.js > dist/index.html; echo 23 > dist/app-23.js",
        ),
    );

    fixture.assert_fails("ignored by git: dist/app-23.js");
}

#[test]
fn a_directory_replaced_by_a_file_is_stored() {
    let command = format!("{CONCATENATE} && rm -r gen/sub && echo file > gen/sub");
    let fixture = Fixture::new(
        &[
            ("a.txt", "a1\n"),
            ("b.txt", "b1\n"),
            ("gen/out.txt", "a1\nb1\n"),
            ("gen/sub/x", "x\n"),
        ],
        &[("a.txt", "a2\n"), ("gen/out.txt", "a2\nb1\n")],
        &[("b.txt", "b2\n"), ("gen/out.txt", "a1\nb2\n")],
        entry("gen/**", &command),
    );

    let tree = fixture.stored();

    fixture.assert_tree(&tree, &[("gen/sub", "file\n")]);
}

#[test]
fn a_file_replaced_by_a_directory_is_stored() {
    let command = "rm gen/out.txt && mkdir gen/out.txt && cat a.txt b.txt > gen/out.txt/all";

    let fixture = Fixture::text(command);
    fixture.assert_tree(&fixture.stored(), &[("gen/out.txt/all", "a2\nb2\n")]);
}

#[test]
fn a_special_file_in_the_output_fails() {
    Fixture::text("rm gen/out.txt && mkfifo gen/out.txt")
        .assert_fails("not a regular file: gen/out.txt");
}

/// The stage adds a file to a directory `main` split in two: git says so in a
/// message only, and no listed path carries it.
#[test]
fn a_conflict_told_only_in_a_message_is_not_applicable() {
    let fixture = scripted(
        "mkdir lib gen; echo a1 > a.txt; echo b1 > b.txt; cat a.txt b.txt > gen/out.txt; \
         for i in 1 2 3; do seq $i$i 1$i$i > lib/p$i; seq 5$i$i 9$i$i > lib/q$i; done",
        "echo a2 > a.txt; cat a.txt b.txt > gen/out.txt; echo new > lib/new",
        "echo b2 > b.txt; cat a.txt b.txt > gen/out.txt; mkdir x y; mv lib/p* x/; mv lib/q* y/",
        entry("gen/**", CONCATENATE),
    );
    let runner = ShellRunner::default();

    assert_eq!(fixture.run(&runner), Regeneration::NotApplicable);
    assert_eq!(runner.calls(), 0);
}

#[test]
fn a_long_reason_keeps_the_command_once_and_the_end_of_stderr() {
    let command = format!(
        "seq 1 400 >&2; echo THE-ERROR >&2; exit 3 # {}",
        "x".repeat(900)
    );

    let reason = Fixture::text(&command).failed(&ShellRunner::default());

    assert!(reason.starts_with("seq 1 400 >&2; echo"), "{reason}");
    assert_eq!(reason.matches("seq 1 400").count(), 1, "{reason}");
    assert!(reason.ends_with("THE-ERROR"), "{reason}");
    assert!(reason.chars().count() <= REASON_CHARS, "{reason}");
}

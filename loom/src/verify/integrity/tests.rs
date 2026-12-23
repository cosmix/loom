//! Test-integrity events and the gate (DESIGN D13), each against a temporary
//! repository with a base commit on `main` and the stage's work on a branch.

use super::*;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::test_git::{git, TestRepo};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tempfile::TempDir;

const TESTS_FILE: &str = "src/calc_tests.rs";
const STAGE: &str = "s1";

pub(super) struct Repo {
    pub(super) tmp: TempDir,
    pub(super) root: PathBuf,
}

impl Repo {
    /// `files` committed on `main`, then branch `feature` checked out.
    pub(super) fn new(files: &[(&str, &str)]) -> Self {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("repo");
        std::fs::create_dir_all(&root).unwrap();
        TestRepo::builder().no_seed().init_in(&root);
        let repo = Self { tmp, root };
        for &(path, content) in files {
            repo.write(path, content);
            git(&repo.root, &["add", "--", path]);
        }
        repo.commit("base");
        git(&repo.root, &["switch", "-q", "-c", "feature"]);
        repo
    }

    /// `main` checked out here, and the worktree of a stage whose merge a
    /// resolver works on, with no daemon running.
    fn resolving_worktree(&self) -> Self {
        git(&self.root, &["switch", "-q", "main"]);
        let relative = format!(".worktrees/{STAGE}");
        git(&self.root, &["worktree", "add", "-q", &relative, "feature"]);
        let work_dir = self.root.join(".loom/work");
        std::fs::create_dir_all(work_dir.join("stages")).unwrap();
        crate::git::worktree::capture_main_identity(&self.root, &work_dir).unwrap();
        std::fs::write(work_dir.join("orchestrator.lock"), "").unwrap();
        let stage = Stage {
            id: STAGE.to_string(),
            status: StageStatus::MergeConflict,
            ..Stage::default()
        };
        crate::fs::stage_store::save_stage(&stage, &work_dir).unwrap();
        Self {
            tmp: TempDir::new().unwrap(),
            root: self.root.join(relative),
        }
    }

    pub(super) fn commit(&self, message: &str) {
        git(&self.root, &["commit", "-q", "-am", message]);
    }

    pub(super) fn write(&self, path: &str, content: &str) {
        let file = self.root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }

    pub(super) fn events(&self, ratchet_files: &[String]) -> Vec<IntegrityEvent> {
        current_events(&self.root, "main", ratchet_files).unwrap()
    }
}

pub(super) fn ids(events: &[IntegrityEvent]) -> Vec<&str> {
    events.iter().map(|event| event.id.as_str()).collect()
}

pub(super) fn sha256_hex(content: &str) -> String {
    hex::encode(Sha256::digest(content.as_bytes()))
}

/// A Rust test file with one test holding `count` distinct assertions.
fn asserting(count: usize) -> String {
    let lines: String = (1..=count)
        .map(|check| format!("    assert!(n > 0, \"check {check}\");\n"))
        .collect();
    format!("#[test]\nfn counts() {{\n    let n = 1;\n{lines}}}\n")
}

#[test]
fn deleted_test_declaration_is_an_integrity_event() {
    let base = "#[test]\nfn adds() {}\n\n#[test]\nfn subtracts() {}\n";
    let repo = Repo::new(&[(TESTS_FILE, base)]);
    repo.write(TESTS_FILE, "#[test]\nfn adds() {}\n");
    repo.commit("drop a test");

    let expected = IntegrityEvent {
        id: "TI-decl-rust".to_string(),
        kind: EventKind::DeclTotal,
        language: Some("rust".to_string()),
        path: None,
        base: Some(2),
        current: Some(1),
        current_sha256: None,
        detail: Vec::new(),
    };
    assert_eq!(repo.events(&[]), vec![expected]);
}

/// While a resolver's merge of `main` is uncommitted, `HEAD` has not moved, and
/// the assertions `main` itself removed are not the stage's change.
#[test]
fn an_open_merge_blames_the_stage_only_for_its_own_test_edits() {
    let other = "src/other_tests.rs";
    let own = asserting(3);
    let main = Repo::new(&[(TESTS_FILE, &asserting(3)), (other, &own)]);
    let repo = main.resolving_worktree();
    repo.write("src/lib.rs", "pub fn work() {}\n");
    git(&repo.root, &["add", "src/lib.rs"]);
    repo.commit("stage work");
    main.write(TESTS_FILE, &asserting(1));
    main.commit("main drops assertions");
    git(
        &repo.root,
        &["merge", "-q", "--no-commit", "--no-ff", "main"],
    );
    let fingerprint = || fingerprint::compute(&repo.root, "main").unwrap();

    assert_eq!(repo.events(&[]), Vec::new());
    let open = fingerprint();
    repo.write(other, &asserting(2));
    let edit = format!("TI-edit-{other}");
    assert!(ids(&repo.events(&[])).contains(&edit.as_str()));

    repo.write(other, &own);
    git(&repo.root, &["commit", "-q", "-m", "merge main"]);
    assert_eq!(
        fingerprint(),
        open,
        "a review of the open merge stays current"
    );
}

#[test]
fn removed_assertion_is_an_integrity_event() {
    let base = "#[test]\nfn adds() {\n    assert_eq!(2 + 2, 4);\n    assert!(1 < 2);\n}\n";
    let repo = Repo::new(&[(TESTS_FILE, base)]);
    repo.write(
        TESTS_FILE,
        "#[test]\nfn adds() {\n    assert_eq!(2 + 2, 4);\n}\n",
    );

    let events = repo.events(&[]);
    let edit = format!("TI-edit-{TESTS_FILE}");
    assert_eq!(ids(&events), ["TI-assert-rust", edit.as_str()]);
    let total = &events[0];
    assert_eq!(total.kind, EventKind::AssertTotal);
    assert_eq!(total.language.as_deref(), Some("rust"));
    assert_eq!((total.base, total.current), (Some(2), Some(1)));
    assert_eq!(events[1].detail, ["assert!(1 < 2);"]);
}

#[test]
fn edited_assertion_in_base_test_is_an_integrity_event() {
    let base = "#[test]\nfn five() {\n    let x = 5;\n    assert_eq!(x, 5);\n}\n";
    let edited = base.replace("assert_eq!(x, 5)", "assert_eq!(x, 6)");
    let repo = Repo::new(&[(TESTS_FILE, base)]);
    repo.write(TESTS_FILE, &edited);

    let expected = IntegrityEvent {
        id: format!("TI-edit-{TESTS_FILE}"),
        kind: EventKind::AssertionEdit,
        language: Some("rust".to_string()),
        path: Some(TESTS_FILE.to_string()),
        base: None,
        current: None,
        current_sha256: Some(sha256_hex(&edited)),
        detail: vec!["assert_eq!(x, 5);".to_string()],
    };
    assert_eq!(repo.events(&[]), vec![expected]);
}

#[test]
fn moved_assertion_is_not_an_integrity_event() {
    let base = "#[test]\nfn five() {\n    let x = 5;\n    assert_eq!(x, 5);\n    \
                let a = 1;\n    let b = 2;\n    let c = 3;\n}\n";
    let moved = "#[test]\nfn five() {\n    let x = 5;\n    let a = 1;\n    let b = 2;\n    \
                 let c = 3;\n    assert_eq!(x, 5);\n}\n";
    let repo = Repo::new(&[(TESTS_FILE, base)]);
    repo.write(TESTS_FILE, moved);
    repo.commit("move an assertion");

    // The textual diff shows the assertion line removed and added again; the
    // scan matches statements by key rather than by diff line, so the moved
    // statement is found on both sides and nothing is raised.
    let diff = git(&repo.root, &["diff", "main", "--", TESTS_FILE]);
    assert!(diff.contains("\n-    assert_eq!(x, 5);"), "{diff}");
    assert!(diff.contains("\n+    assert_eq!(x, 5);"), "{diff}");
    assert_eq!(repo.events(&[]), Vec::new());
}

#[test]
fn ratchet_file_change_is_an_integrity_event() {
    let ledger = "loom/maintainability-baseline.txt";
    let repo = Repo::new(&[(ledger, "file src/a.rs 420\n"), ("notes.txt", "same\n")]);
    repo.write(ledger, "file src/a.rs 430\n");

    let ratchet = [ledger.to_string(), "notes.txt".to_string()];
    let expected = IntegrityEvent {
        id: format!("TI-ratchet-{ledger}"),
        kind: EventKind::Ratchet,
        language: None,
        path: Some(ledger.to_string()),
        base: None,
        current: None,
        current_sha256: Some(sha256_hex("file src/a.rs 430\n")),
        detail: Vec::new(),
    };
    assert_eq!(repo.events(&ratchet), vec![expected]);
}

/// `integrity.json` in the D13 shape: `TI-assert-rust` down to `floor`, and
/// the test file's edit at the content hashing to `edit_sha256`.
fn accept(work_dir: &Path, floor: u64, edit_sha256: &str) {
    let record = serde_json::json!({ "version": 1, "accepted": [
        { "event": "TI-assert-rust", "kind": "assert_total", "language": "rust",
          "base": 5, "accepted_current": floor, "dispute": 1 },
        { "event": format!("TI-edit-{TESTS_FILE}"), "kind": "assertion_edit",
          "path": TESTS_FILE, "accepted_sha256": edit_sha256, "dispute": 2 },
    ] });
    let dir = work_dir.join("reviews").join(STAGE);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("integrity.json"), record.to_string()).unwrap();
}

#[test]
fn accepted_event_passes_until_it_worsens() {
    let repo = Repo::new(&[(TESTS_FILE, asserting(5).as_str())]);
    let work_dir = repo.tmp.path().join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let stage = Stage {
        id: STAGE.to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    let gate = || check(&stage, &work_dir, &repo.root, "main");

    repo.write(TESTS_FILE, &asserting(4));
    let unaccepted = gate().unwrap_err().to_string();
    assert!(unaccepted.contains("TI-assert-rust (assertions 5 at base, 4 now): not accepted"));

    accept(&work_dir, 4, &sha256_hex(&asserting(4)));
    gate().unwrap();

    // The edit is accepted again at the new content, so only the count blocks.
    repo.write(TESTS_FILE, &asserting(3));
    accept(&work_dir, 4, &sha256_hex(&asserting(3)));
    let worse = gate().unwrap_err().to_string();
    assert!(
        worse.contains("TI-assert-rust (assertions 5 at base, 3 now): worse than accepted"),
        "{worse}"
    );
    assert!(!worse.contains("TI-edit-"), "{worse}");
}

/// Commits `base` at `path` on `main`, writes `edited` on the branch, and
/// returns the integrity events.
fn events_after_edit(path: &str, base: &str, edited: &str) -> Vec<IntegrityEvent> {
    let repo = Repo::new(&[(path, base)]);
    repo.write(path, edited);
    repo.events(&[])
}

#[test]
fn reflowed_rust_assertion_is_not_an_integrity_event() {
    let base = "#[test]\nfn adds() {\n    assert_eq!(compute(1, 2), 3);\n}\n";
    let reflowed =
        "#[test]\nfn adds() {\n    assert_eq!(\n        compute(1, 2),\n        3,\n    );\n}\n";
    assert_eq!(events_after_edit(TESTS_FILE, base, reflowed), Vec::new());
}

#[test]
fn reflowed_typescript_assertion_is_not_an_integrity_event() {
    let base = "it(\"x\", () => {\n  expect(spineGroups(atlas()).find((g) => g.id === \"plans\")!\
                .children.at(-1)!.note).toBeNull();\n});\n";
    let reflowed = "it(\"x\", () => {\n  expect(\n    spineGroups(atlas())\n      \
                    .find((g) => g.id === \"plans\")!\n      .children.at(-1)!.note,\n  \
                    ).toBeNull();\n});\n";
    let events = events_after_edit("web/src/a.test.ts", base, reflowed);
    assert_eq!(events, Vec::new());
}

#[test]
fn reflow_that_changes_a_value_is_an_integrity_event() {
    let base = "#[test]\nfn adds() {\n    assert_eq!(compute(1, 2), 3);\n}\n";
    let edited =
        "#[test]\nfn adds() {\n    assert_eq!(\n        compute(1, 2),\n        4,\n    );\n}\n";
    let events = events_after_edit(TESTS_FILE, base, edited);
    assert_eq!(ids(&events), [format!("TI-edit-{TESTS_FILE}")]);
}

#[test]
fn whitespace_change_inside_a_string_is_an_integrity_event() {
    let base = "#[test]\nfn joins() {\n    assert_eq!(join(), \"a b\");\n}\n";
    let edited = "#[test]\nfn joins() {\n    assert_eq!(join(), \"ab\");\n}\n";
    let events = events_after_edit(TESTS_FILE, base, edited);
    assert_eq!(ids(&events), [format!("TI-edit-{TESTS_FILE}")]);
}

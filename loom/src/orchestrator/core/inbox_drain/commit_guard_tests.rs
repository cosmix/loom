//! Tests of the relayed commit guard, driven through the drain against a real
//! repository where the outcome of the commit matters, and through
//! [`guard_stage_commit`] where the ids of the request do.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde_json::json;

use crate::fs::inbox::LedgerOutcome;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::StageStatus;
use crate::plan::schema::ContractSpec;
use crate::relay::RequestKind;
use crate::test_git::git;
use crate::utils::sha256_hex;
use crate::verify::contracts::store::{
    frozen_file_path, write_freeze, FreezeRecord, FrozenFile, FREEZE_RECORD_VERSION,
};
use crate::verify::contracts::test_support::{contract, contract_worktree, pinned, write_files};

use super::commit_guard::guard_stage_commit;
use super::run_pass;
use super::test_support::{fixture, Fixture, STAGE};

const PYTEST: &str = "tests/test_orders.py";
const CARGO: &str = "tests/orders_contract.rs";
const FROZEN: &str = "def test_rejects():\n    assert False\n";
const WRITER_ONLY: &str = "written only by its contract writer until the freeze";
const DISPUTE: &str = "a contract change goes through a contract dispute";
const STAGE_AGAIN: &str = "stage them again";

/// An executing stage with contracts, its worktree and its live session.
struct Rig {
    fx: Fixture,
    worktree: PathBuf,
    record: Session,
}

impl Rig {
    fn new(contract_file: &str, harness: &[&str]) -> Self {
        let spec = ContractSpec {
            file: contract_file.to_string(),
            ..contract()
        };
        Self::with(vec![spec], harness)
    }

    fn with(contracts: Vec<ContractSpec>, harness: &[&str]) -> Self {
        let fx = fixture();
        let worktree = contract_worktree(&fx.repo_root, STAGE);
        let record = fx.record(SessionType::Stage, SessionStatus::Running);
        fx.stage(StageStatus::Executing, Some(&record.id));
        update_stage(STAGE, &fx.work_dir, |stage| {
            stage.worktree = Some(STAGE.to_string());
            stage.contracts = contracts;
            stage.harness = harness.iter().map(|glob| glob.to_string()).collect();
            Ok(())
        })
        .unwrap();
        Self {
            fx,
            worktree,
            record,
        }
    }

    fn working_dir(self, dir: &str) -> Self {
        update_stage(STAGE, &self.fx.work_dir, |stage| {
            stage.working_dir = Some(dir.to_string());
            Ok(())
        })
        .unwrap();
        self
    }

    /// Write `content` to `path` in the worktree and freeze the stage there.
    fn freeze(&self, path: &str, content: &str) {
        write_files(&self.worktree, &[(path, content)]);
        let record = FreezeRecord {
            version: FREEZE_RECORD_VERSION,
            stage_id: STAGE.to_string(),
            session_id: "writer".to_string(),
            frozen_at: Utc::now(),
            base: "main".to_string(),
            files: vec![FrozenFile {
                path: path.to_string(),
                sha256: sha256_hex(content.as_bytes()),
            }],
            contracts: Vec::new(),
        };
        let copies = [(path.to_string(), content.as_bytes().to_vec())];
        write_freeze(&self.fx.work_dir, &record, &copies).unwrap();
    }

    fn stage_file(&self, path: &str, content: &str) {
        write_files(&self.worktree, &[(path, content)]);
        self.add(path);
    }

    fn add(&self, path: &str) {
        git(&self.worktree, &["add", "--", path]);
    }

    fn content(&self, path: &str) -> String {
        std::fs::read_to_string(self.worktree.join(path)).unwrap()
    }

    fn tip(&self) -> String {
        git(&self.worktree, &["rev-parse", "refs/heads/loom/s1"])
    }

    /// Relay a commit of the index and return how the daemon settled it.
    fn commit(&self) -> (Option<LedgerOutcome>, String) {
        let payload = json!({
            "message": "test(relay): commit staged changes",
            "expected_head": git(&self.worktree, &["rev-parse", "HEAD"]),
            "expected_tree": git(&self.worktree, &["write-tree"]),
        });
        let entry = self.fx.relay(&self.record, RequestKind::Commit, payload);
        run_pass(&mut self.fx.host(true), &self.fx.tick(Utc::now()));
        let rows = self.fx.ledger(&self.record.id);
        let row = rows.into_iter().rev().find(|row| row.id == entry.id);
        let row = row.expect("every relayed request gets a ledger row");
        (row.outcome, row.reason.unwrap_or_default())
    }

    /// The commit is refused with every one of `words`, the branch unmoved.
    fn refused(&self, words: &[&str]) -> String {
        let before = self.tip();
        let (outcome, reason) = self.commit();
        assert_eq!(outcome, Some(LedgerOutcome::Refused), "{reason}");
        for word in words {
            assert!(reason.contains(word), "no {word:?} in: {reason}");
        }
        assert_eq!(self.tip(), before);
        reason
    }

    fn applied(&self) {
        let before = self.tip();
        let (outcome, reason) = self.commit();
        assert_eq!(outcome, Some(LedgerOutcome::Applied), "{reason}");
        assert_ne!(self.tip(), before);
    }

    /// The guard's own answer for the ids `head` and `tree`.
    fn judge(&self, head: &str, tree: &str) -> Result<(), String> {
        let stage = load_stage(STAGE, &self.fx.work_dir).unwrap();
        let git = pinned(&self.worktree);
        guard_stage_commit(&self.fx.work_dir, &stage, &git, head, tree)
    }
}

/// Leave a freeze record no reader accepts.
fn plant_malformed_record(work_dir: &Path) {
    write_files(work_dir, &[("contracts/s1/freeze.json", "{")]);
}

#[test]
fn a_stage_commit_touching_a_contract_before_the_freeze_is_refused() {
    let rig = Rig::new(PYTEST, &[]);
    rig.stage_file(PYTEST, FROZEN);
    rig.refused(&[PYTEST, WRITER_ONLY]);
}

#[test]
fn a_stage_commit_touching_a_rust_contract_before_the_freeze_is_refused() {
    let rig = Rig::new(CARGO, &[]);
    rig.stage_file(CARGO, "#[test]\nfn rejects() {}\n");
    rig.refused(&[CARGO, WRITER_ONLY]);
}

#[test]
fn a_commit_touching_a_harness_glob_path_before_the_freeze_is_refused() {
    let rig = Rig::new(PYTEST, &["tests/fixtures/**"]);
    rig.stage_file("tests/fixtures/data.json", "{}\n");
    rig.refused(&["tests/fixtures/data.json", WRITER_ONLY]);
}

#[test]
fn a_commit_touching_a_bracketed_harness_directory_is_refused() {
    let rig = Rig::new(PYTEST, &["app/[id]/**"]);
    rig.stage_file("app/[id]/fixtures/a.json", "{}\n");
    rig.refused(&["app/[id]/fixtures/a.json", WRITER_ONLY]);
}

#[test]
fn a_contract_renamed_away_before_the_freeze_is_refused() {
    let rig = Rig::new("README.md", &[]);
    git(&rig.worktree, &["mv", "README.md", "GUIDE.md"]);
    let reason = rig.refused(&["README.md", WRITER_ONLY]);
    assert!(!reason.contains("GUIDE.md"), "{reason}");
}

#[test]
fn a_commit_elsewhere_passes() {
    let rig = Rig::new(PYTEST, &["tests/fixtures/**"]);
    rig.stage_file("src/orders.py", "\n");
    rig.applied();
}

#[test]
fn a_contract_path_under_a_working_dir_is_matched_relative_to_it() {
    let rig = Rig::new("tests/test_a.py", &[]).working_dir("pkg");
    rig.stage_file("pkg/tests/test_a.py", FROZEN);
    rig.refused(&["pkg/tests/test_a.py", WRITER_ONLY]);
    git(&rig.worktree, &["reset", "-q"]);
    rig.stage_file("tests/test_a.py", FROZEN);
    rig.applied();
}

#[test]
fn a_frozen_file_under_a_working_dir_is_put_back_there() {
    let rig = Rig::new("tests/test_a.py", &[]).working_dir("./pkg/");
    rig.freeze("tests/test_a.py", FROZEN);
    rig.stage_file("pkg/tests/test_a.py", "changed\n");
    rig.refused(&["pkg/tests/test_a.py", DISPUTE, STAGE_AGAIN]);
    assert_eq!(rig.content("pkg/tests/test_a.py"), FROZEN);
}

#[test]
fn after_the_freeze_a_changed_frozen_file_is_refused() {
    for file in [PYTEST, CARGO] {
        let rig = Rig::new(file, &[]);
        rig.freeze(file, FROZEN);
        rig.stage_file(file, "changed\n");
        rig.refused(&[file, DISPUTE]);
    }
}

#[test]
fn after_the_freeze_an_unchanged_frozen_file_passes() {
    let rig = Rig::new(PYTEST, &["tests/fixtures/**"]);
    rig.freeze(PYTEST, FROZEN);
    rig.add(PYTEST);
    // The record binds its own files only.
    rig.stage_file("tests/fixtures/new.json", "{}\n");
    rig.applied();

    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(rig.worktree.join(PYTEST), mode).unwrap();
    rig.add(PYTEST);
    rig.applied();
}

#[test]
fn after_the_freeze_an_unchanged_file_under_an_eol_attribute_passes() {
    const CSV: &str = "tests/fixtures/orders.csv";
    let rig = Rig::new(PYTEST, &["tests/fixtures/**"]);
    rig.stage_file(".gitattributes", "*.csv text eol=crlf\n");
    rig.freeze(CSV, "id,qty\r\n1,2\r\n");
    rig.add(CSV);
    let raw = git(&rig.worktree, &["hash-object", "--no-filters", CSV]);
    let staged = git(&rig.worktree, &["rev-parse", &format!(":{CSV}")]);
    assert_ne!(raw, staged, "the attribute must change the stored bytes");
    rig.applied();

    rig.stage_file(CSV, "id,qty\r\n1,2\r\n3,4\r\n");
    rig.refused(&[CSV, DISPUTE]);
}

/// `git add` keeps the CRLFs of a file whose indexed blob already has them.
#[test]
fn after_the_freeze_a_file_git_stores_unconverted_passes() {
    const CSV: &str = "tests/fixtures/orders.csv";
    let rig = Rig::new(PYTEST, &["tests/fixtures/**"]);
    rig.stage_file(CSV, "id,qty\r\n");
    git(&rig.worktree, &["commit", "-q", "-m", "test: crlf base"]);
    rig.stage_file(".gitattributes", "* text=auto\n");
    rig.freeze(CSV, "id,qty\r\n1,2\r\n");
    rig.add(CSV);
    rig.applied();
}

#[test]
fn after_the_freeze_a_staged_delete_of_a_frozen_file_is_refused() {
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, FROZEN);
    rig.add(PYTEST);
    rig.applied();
    git(&rig.worktree, &["rm", "-q", "--cached", "--", PYTEST]);
    rig.refused(&[PYTEST, DISPUTE]);
}

#[test]
fn a_changed_frozen_file_is_put_back_when_its_commit_is_refused() {
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, FROZEN);
    rig.stage_file(PYTEST, "changed\n");
    let file = rig.worktree.join(PYTEST);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o750)).unwrap();
    rig.refused(&[PYTEST, STAGE_AGAIN]);
    assert_eq!(rig.content(PYTEST), FROZEN);
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o7777, 0o750);

    rig.add(PYTEST);
    rig.stage_file("src/orders.py", "\n");
    rig.applied();

    git(&rig.worktree, &["rm", "-q", "--", PYTEST]);
    std::fs::remove_dir_all(rig.worktree.join("tests")).unwrap();
    rig.refused(&[PYTEST, STAGE_AGAIN]);
    assert_eq!(rig.content(PYTEST), FROZEN);
}

#[test]
fn a_copy_that_cannot_be_put_back_is_named_and_the_commit_still_refused() {
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, FROZEN);
    let outside = rig.fx.repo_root.join("outside");
    std::fs::write(&outside, "untouched\n").unwrap();
    std::fs::remove_file(rig.worktree.join(PYTEST)).unwrap();
    std::os::unix::fs::symlink(&outside, rig.worktree.join(PYTEST)).unwrap();
    rig.add(PYTEST);
    let failed = format!("loom could not put back {PYTEST}: ");
    let reason = rig.refused(&[DISPUTE, &failed]);
    assert!(!reason.contains(STAGE_AGAIN), "{reason}");
    assert_eq!(std::fs::read_to_string(outside).unwrap(), "untouched\n");
}

#[test]
fn a_tree_that_is_no_object_id_is_refused() {
    let rig = Rig::new(PYTEST, &[]);
    let head = git(&rig.worktree, &["rev-parse", "HEAD"]);
    let tree = git(&rig.worktree, &["write-tree"]);
    for (head, tree) in [(head.as_str(), "--output=x"), ("--output=x", tree.as_str())] {
        let reason = rig.judge(head, tree).unwrap_err();
        assert!(reason.contains("must be a full lowercase"), "{reason}");
    }
    assert!(!rig.worktree.join("x").exists(), "git took the option");
}

#[test]
fn ids_git_does_not_hold_are_refused() {
    let rig = Rig::new(PYTEST, &[]);
    let head = git(&rig.worktree, &["rev-parse", "HEAD"]);
    let reason = rig.judge(&head, &"1".repeat(40)).unwrap_err();
    assert!(reason.contains("cannot be read"), "{reason}");
}

#[test]
fn the_guard_judges_the_ids_of_the_request() {
    let rig = Rig::new(PYTEST, &[]);
    let head = git(&rig.worktree, &["rev-parse", "HEAD"]);
    rig.stage_file(PYTEST, FROZEN);
    let forbidden = git(&rig.worktree, &["write-tree"]);
    git(&rig.worktree, &["reset", "-q"]);
    rig.stage_file("src/orders.py", "\n");
    let innocuous = git(&rig.worktree, &["write-tree"]);
    rig.judge(&head, &innocuous).unwrap();
    rig.judge(&head, &forbidden)
        .expect_err("the index was read in place of the tree");

    let args = ["commit-tree", &forbidden, "-p", &head, "-m", "forbidden"];
    let moved = git(&rig.worktree, &args);
    git(&rig.worktree, &["reset", "-q", &moved]);
    rig.judge(&head, &forbidden)
        .expect_err("HEAD was read in place of the parent");
}

#[test]
fn a_stage_without_contracts_is_unaffected() {
    let rig = Rig::with(Vec::new(), &[]);
    plant_malformed_record(&rig.fx.work_dir);
    rig.stage_file(PYTEST, FROZEN);
    rig.applied();
}

/// Without contracts no freeze record can ever exist, so a harness glob
/// guards nothing.
#[test]
fn a_stage_with_harness_globs_and_no_contracts_is_unaffected() {
    let rig = Rig::with(Vec::new(), &["tests/**"]);
    rig.stage_file("tests/fixture.txt", "data\n");
    rig.applied();
}

#[test]
fn a_freeze_record_that_cannot_be_read_refuses_the_commit() {
    let rig = Rig::new(PYTEST, &[]);
    plant_malformed_record(&rig.fx.work_dir);
    rig.stage_file("src/orders.py", "\n");
    rig.refused(&["the freeze record of stage s1 cannot be read"]);
}

#[test]
fn the_refusal_strips_control_characters_from_a_path() {
    let rig = Rig::new(PYTEST, &["tests/fixtures/**"]);
    rig.stage_file("tests/fixtures/a\u{1b}[31m.json", "{}\n");
    let reason = rig.refused(&["tests/fixtures/a[31m.json", WRITER_ONLY]);
    assert!(!reason.contains('\u{1b}'), "{reason:?}");
}

#[test]
fn a_refusal_names_twenty_paths_and_counts_the_rest() {
    let rig = Rig::new(PYTEST, &["tests/fixtures/**"]);
    for n in 0..23 {
        rig.stage_file(&format!("tests/fixtures/{n:02}.json"), "{}\n");
    }
    let reason = rig.refused(&["00.json", "19.json and 3 more are contract"]);
    assert!(!reason.contains("20.json"), "{reason}");
}

/// Stage `blob` at `path` as the entry mode `mode`, the worktree untouched.
fn stage_entry(rig: &Rig, mode: &str, blob: &str, path: &str) {
    let entry = format!("{mode},{blob},{path}");
    git(
        &rig.worktree,
        &["update-index", "--add", "--cacheinfo", &entry],
    );
}

fn lfs_pointer(bytes: &[u8]) -> String {
    format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize {}\n",
        sha256_hex(bytes),
        bytes.len()
    )
}

/// `info/attributes` is the session's to write, and `git status` stays clean
/// over what it makes `git add` store.
#[test]
fn a_blob_an_attribute_re_encoded_is_refused() {
    const SOURCE: &str = "assert rejects(order)\n";
    assert_eq!(SOURCE.len() % 2, 0, "UTF-16 takes whole code units");
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, SOURCE);
    let attributes = format!("{PYTEST} working-tree-encoding=UTF-16LE\n");
    write_files(&rig.fx.repo_root, &[(".git/info/attributes", &attributes)]);
    rig.add(PYTEST);
    let raw = git(&rig.worktree, &["hash-object", "--no-filters", PYTEST]);
    let staged = git(&rig.worktree, &["rev-parse", &format!(":{PYTEST}")]);
    assert_ne!(raw, staged, "the attribute must change the stored bytes");
    rig.refused(&[PYTEST, DISPUTE]);
}

#[test]
fn a_git_lfs_pointer_to_the_frozen_bytes_passes_and_any_other_is_refused() {
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, FROZEN);
    rig.stage_file(PYTEST, &lfs_pointer(b"changed\n"));
    rig.refused(&[PYTEST, DISPUTE]);
    rig.stage_file(PYTEST, &lfs_pointer(FROZEN.as_bytes()));
    rig.applied();
}

#[test]
fn a_blob_with_the_ident_collapsed_passes() {
    const SOURCE: &str = "# $Id: 0123abc $\r\n# $Id: open\r\n$\r\n";
    let rig = Rig::new(PYTEST, &[]);
    rig.stage_file(".gitattributes", "*.py text eol=crlf ident\n");
    rig.freeze(PYTEST, SOURCE);
    rig.add(PYTEST);
    let stored = git(&rig.worktree, &["cat-file", "blob", &format!(":{PYTEST}")]);
    assert!(stored.starts_with("# $Id$\n"), "{stored:?}");
    rig.applied();
}

#[test]
fn line_endings_of_a_binary_frozen_file_are_not_converted() {
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, "a\0\r\nb\r\n");
    rig.stage_file(PYTEST, "a\0\nb\n");
    rig.refused(&[PYTEST, DISPUTE]);
}

#[test]
fn a_frozen_file_committed_as_a_symlink_is_refused() {
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, FROZEN);
    let blob = git(&rig.worktree, &["hash-object", "-w", PYTEST]);
    stage_entry(&rig, "120000", &blob, PYTEST);
    rig.refused(&[PYTEST, DISPUTE]);
}

#[test]
fn a_refusal_for_a_check_that_failed_carries_its_cause() {
    let rig = Rig::new(PYTEST, &[]);
    rig.freeze(PYTEST, FROZEN);
    let copy = frozen_file_path(&rig.fx.work_dir, STAGE, PYTEST);
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::write(&copy, "other\n").unwrap();
    rig.add(PYTEST);
    let cause = format!("; loom could not check {PYTEST}: ");
    let reason = rig.refused(&[DISPUTE, &cause, "no longer matches"]);
    assert!(!reason.contains(char::is_control), "{reason:?}");
}

#[test]
fn a_harness_glob_written_with_a_leading_dot_is_matched_before_the_freeze() {
    let rig = Rig::new(PYTEST, &["././tests/fixtures/**"]);
    rig.stage_file("tests/fixtures/data.json", "{}\n");
    rig.refused(&["tests/fixtures/data.json", WRITER_ONLY]);
}

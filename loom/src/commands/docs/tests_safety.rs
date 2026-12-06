//! Unit tests for the move's safety nets: symlinked summaries, an ignored
//! target, and the sandbox settings rollback.

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;

use super::move_docs_root;
use super::transaction::inject_fault;
use crate::test_git::TestRepo;

const INDEX: &str = "doc/loom/knowledge/INDEX.md";
const SETTINGS: &str = ".claude/settings.local.json";

fn repo_with_tree() -> TestRepo {
    let repo = TestRepo::builder().no_seed().create();
    repo.commit_file(INDEX, "# Knowledge Index\n", "add knowledge tree");
    repo
}

/// Clears an injected fault even when the test panics.
struct FaultGuard;

impl FaultGuard {
    fn at(point: &str) -> Self {
        inject_fault(Some(point));
        FaultGuard
    }
}

impl Drop for FaultGuard {
    fn drop(&mut self) {
        inject_fault(None);
    }
}

#[test]
fn symlinked_summaries_refuse_before_anything_moves() {
    let repo = repo_with_tree();
    let outside = tempfile::tempdir().expect("outside dir");
    let victim = outside.path().join("a.md");
    let text = "---\nof: doc/plans/PLAN-a.md\n---\n";
    std::fs::write(&victim, text).expect("outside file");
    symlink(outside.path(), repo.path().join("doc/loom/summaries")).expect("symlink");
    repo.git(&["add", "doc/loom/summaries"]);
    repo.git(&["commit", "-q", "-m", "link the summaries"]);

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    let message = format!("{error:#}");
    assert!(message.contains("not a real directory"), "{message}");
    assert!(repo.path().join(INDEX).is_file(), "nothing moved");
    assert!(!repo.path().join("docs").exists());
    assert_eq!(std::fs::read_to_string(&victim).expect("victim"), text);
}

#[test]
fn an_ignored_target_leaves_nothing_staged() {
    let repo = repo_with_tree();
    repo.commit_file(".gitignore", "docs/\n", "ignore the target");

    let report = move_docs_root(repo.path(), "docs").expect("the move itself succeeds");

    let warning = report.staging_warning.expect("a staging warning");
    assert!(
        warning.contains("nothing was left staged") && warning.contains("git add -A"),
        "{warning}"
    );
    assert_eq!(
        repo.git(&["diff", "--cached", "--name-only"]).trim(),
        "",
        "the index must not hold only the deletions"
    );
    assert!(repo.path().join("docs/loom/knowledge/INDEX.md").is_file());
    assert!(!repo.path().join("doc").exists());
}

fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn failing_after_the_settings_step_restores_the_settings_file() {
    let repo = repo_with_tree();
    let settings = repo.path().join(SETTINGS);
    std::fs::create_dir_all(settings.parent().expect("parent")).expect("dir");
    let text = "{\"sandbox\":{\"enabled\":true},\"permissions\":{\"deny\":[\"Edit(doc/loom/knowledge/**)\"]}}";
    std::fs::write(&settings, text).expect("settings");
    std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o640)).expect("mode");

    let error = {
        let _fault = FaultGuard::at("settings");
        move_docs_root(repo.path(), "docs").expect_err("the settings step fails")
    };

    let message = format!("{error:#}");
    assert!(
        message.contains("rolled back") && !message.contains("restoring rewritten files failed"),
        "{message}"
    );
    assert_eq!(std::fs::read_to_string(&settings).expect("settings"), text);
    assert_eq!(mode_of(&settings), 0o640);
    assert!(repo.path().join(INDEX).is_file());
    assert!(!repo.path().join("docs").exists());
}

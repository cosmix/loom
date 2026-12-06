//! Unit tests for `loom docs move` edge cases: a root with no tree, ignored
//! tracked files, file modes, refusals the CLI contracts skip, and the stale
//! mention listing.

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;

use super::move_docs_root;
use super::rewrite;
use super::test_support::{mode_of, repo_with_tree, root, write, FaultGuard, INDEX};
use crate::test_git::TestRepo;

#[test]
fn summary_front_rewrites_bundle_cites_and_of() {
    let text = "---\nkind: document\nof: doc/plans/PLAN-a.md\nbundle:\n  \"doc/plans/PLAN-a/briefs/one.md\": \"h1\"\n  \"src/x.rs\": \"h2\"\ncites:\n  \"doc/plans/b.md\": \"h3\"\nmembers: {}\n---\nbundle:\n  \"doc/body.md\": \"h\"\n";
    let rewritten = rewrite::summary_front(text, &root("doc"), &root("docs")).expect("changed");
    assert_eq!(
        rewritten,
        "---\nkind: document\nof: docs/plans/PLAN-a.md\nbundle:\n  \"docs/plans/PLAN-a/briefs/one.md\": \"h1\"\n  \"src/x.rs\": \"h2\"\ncites:\n  \"docs/plans/b.md\": \"h3\"\nmembers: {}\n---\nbundle:\n  \"doc/body.md\": \"h\"\n"
    );
}

#[test]
fn move_refuses_a_root_without_a_loom_tree() {
    let repo = TestRepo::builder().no_seed().create();
    repo.commit_file("docs/index.rst", "Welcome\n", "add sphinx docs");

    let error = move_docs_root(repo.path(), "documentation").expect_err("refused");

    let message = format!("{error:#}");
    assert!(
        message.contains("holds no loom tree") && message.contains("docs.root"),
        "{message}"
    );
    assert!(repo.path().join("docs/index.rst").is_file());
    assert!(!repo.path().join("documentation").exists());
}

#[test]
fn move_keeps_force_added_files_that_a_gitignore_rule_matches() {
    let repo = repo_with_tree();
    repo.commit_file(".gitignore", "doc/generated/\n*.pdf\n", "ignore output");
    for path in ["doc/generated/out.md", "doc/manual.pdf"] {
        write(&repo, path, "kept\n");
        repo.git(&["add", "-f", path]);
    }
    repo.git(&["commit", "-q", "-m", "force-add ignored files"]);

    let report = move_docs_root(repo.path(), "docs").expect("move");

    assert!(
        report.staging_warning.is_none(),
        "{:?}",
        report.staging_warning
    );
    let status = repo.git(&["diff", "--cached", "--name-status"]);
    for path in ["docs/generated/out.md", "docs/manual.pdf"] {
        assert!(
            status
                .lines()
                .any(|line| line.starts_with('R') && line.ends_with(path)),
            "{path} must be staged as a rename:\n{status}"
        );
    }
    assert!(
        !status.lines().any(|line| line.starts_with("D\t")),
        "no bare deletion may remain:\n{status}"
    );
}

#[test]
fn move_keeps_the_mode_of_a_rewritten_config() {
    let repo = repo_with_tree();
    write(
        &repo,
        ".loom/config.toml",
        "[retrieval]\nprose_roots = [\"doc\"]\n",
    );
    let config = repo.path().join(".loom/config.toml");
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o600)).expect("mode");

    move_docs_root(repo.path(), "docs").expect("move");

    let text = std::fs::read_to_string(&config).expect("config");
    assert!(text.contains("\"docs\""), "{text}");
    assert_eq!(mode_of(&config), 0o600);
}

#[test]
fn rollback_keeps_the_mode_of_a_rewritten_config() {
    let repo = repo_with_tree();
    repo.commit_file(
        "doc/loom/summaries/plans/a.md",
        "---\nof: doc/plans/PLAN-a.md\n---\n",
        "add summary",
    );
    let original = "[retrieval]\nprose_roots = [\"doc\"]\n";
    write(&repo, ".loom/config.toml", original);
    let config = repo.path().join(".loom/config.toml");
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o600)).expect("mode");

    {
        let _fault = FaultGuard::at("write:summary");
        move_docs_root(repo.path(), "docs").expect_err("summary write fails");
    }

    assert_eq!(std::fs::read_to_string(&config).expect("config"), original);
    assert_eq!(mode_of(&config), 0o600);
}

#[test]
fn rollback_leaves_an_unchanged_read_only_settings_file_alone() {
    let repo = repo_with_tree();
    let settings = repo.path().join(".claude/settings.local.json");
    std::fs::create_dir_all(settings.parent().expect("parent")).expect("dir");
    let text = "{\"permissions\":{\"allow\":[]}}";
    std::fs::write(&settings, text).expect("settings");
    std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o444)).expect("mode");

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
    assert_eq!(mode_of(&settings), 0o444);
}

#[test]
fn move_refuses_a_symlinked_or_file_target() {
    let repo = repo_with_tree();
    let outside = tempfile::tempdir().expect("outside dir");
    symlink(outside.path(), repo.path().join("docs")).expect("symlink");
    repo.git(&["add", "docs"]);
    repo.git(&["commit", "-q", "-m", "link docs"]);

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    assert!(
        format!("{error:#}").contains("not a real directory"),
        "{error:#}"
    );
    assert!(repo.path().join(INDEX).is_file());
    assert_eq!(
        std::fs::read_dir(outside.path()).expect("outside").count(),
        0
    );

    std::fs::remove_file(repo.path().join("docs")).expect("unlink");
    repo.commit_file("docs", "a regular file\n", "docs is a file");

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    assert!(
        format!("{error:#}").contains("not a real directory"),
        "{error:#}"
    );
    assert!(repo.path().join(INDEX).is_file());
}

#[test]
fn move_refuses_unparseable_config_before_renaming() {
    let repo = repo_with_tree();
    write(&repo, ".loom/config.toml", "[retrieval\n");

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    let message = format!("{error:#}");
    assert!(message.contains("config.toml"), "{message}");
    assert!(repo.path().join(INDEX).is_file());
    assert!(!repo.path().join("docs").exists());
}

#[test]
fn move_rewrites_prose_roots_and_strips_stale_settings_rules() {
    let repo = repo_with_tree();
    write(
        &repo,
        ".loom/config.toml",
        "[retrieval]\nprose_roots = [\"doc\", \"src\"]\n",
    );
    write(
        &repo,
        ".claude/settings.local.json",
        "{\"permissions\":{\"deny\":[\"Edit(doc/loom/knowledge/**)\"]}}",
    );

    move_docs_root(repo.path(), "docs").expect("move");

    let config = std::fs::read_to_string(repo.path().join(".loom/config.toml")).expect("config");
    assert!(
        config.contains("prose_roots = [\"docs\", \"src\"]"),
        "{config}"
    );
    let settings =
        std::fs::read_to_string(repo.path().join(".claude/settings.local.json")).expect("settings");
    assert!(!settings.contains("doc/loom/knowledge"), "{settings}");
}

#[test]
fn move_refuses_a_linked_worktree() {
    let repo = repo_with_tree();
    std::fs::remove_dir_all(repo.path().join(".git")).expect("drop .git");
    std::fs::write(repo.path().join(".git"), "gitdir: x\n").expect("gitdir file");

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    assert!(
        format!("{error:#}").contains("linked worktree"),
        "{error:#}"
    );
    assert!(repo.path().join(INDEX).is_file());
    assert!(!repo.path().join("docs").exists());
}

#[test]
fn move_refuses_while_the_daemon_holds_its_lock() {
    let repo = repo_with_tree();
    let work_dir = repo.path().join(".loom/work");
    std::fs::create_dir_all(&work_dir).expect("work dir");
    let _lock = crate::fs::daemon_state::acquire_lock(&work_dir).expect("daemon lock");

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    assert!(format!("{error:#}").contains("daemon"), "{error:#}");
    assert!(repo.path().join(INDEX).is_file());
    assert!(!repo.path().join("docs").exists());
}

#[test]
fn move_lists_stale_mentions_of_the_old_root() {
    let repo = repo_with_tree();
    repo.commit_file("README.md", "see doc/plans\n", "add readme");
    repo.commit_file("CLAUDE.md", "see mydoc/x\n", "add claude");

    let report = move_docs_root(repo.path(), "docs").expect("move");

    assert_eq!(report.stale_mentions, vec![PathBuf::from("README.md")]);
    assert_eq!(report.stale_mention_count, 1);
}

#[test]
fn move_caps_the_stale_mention_list_at_twenty_names() {
    let repo = repo_with_tree();
    for number in 0..21 {
        write(&repo, &format!("doc/notes/n{number:02}.md"), "see doc/x\n");
    }
    repo.git(&["add", "doc"]);
    repo.git(&["commit", "-q", "-m", "add notes"]);

    let report = move_docs_root(repo.path(), "docs").expect("move");

    assert_eq!(report.stale_mentions.len(), 20);
    assert_eq!(report.stale_mention_count, 21);
}

#[test]
fn failed_summary_rewrite_into_an_existing_target_rolls_back_entry_by_entry() {
    let repo = repo_with_tree();
    repo.commit_file("doc/plans/PLAN-a.md", "# Plan A\n", "add plan");
    repo.commit_file(
        "doc/loom/summaries/plans/a.md",
        "---\nof: doc/plans/PLAN-a.md\n---\n",
        "add summary",
    );
    repo.commit_file("docs/guide.md", "# Guide\n", "add guide");

    let error = {
        let _fault = FaultGuard::at("write:summary");
        move_docs_root(repo.path(), "docs").expect_err("summary write fails")
    };

    let message = format!("{error:#}");
    assert!(
        message.contains("summary step") && message.contains("rolled back"),
        "{message}"
    );
    assert!(repo.path().join(INDEX).is_file());
    assert!(repo.path().join("doc/plans/PLAN-a.md").is_file());
    assert!(repo.path().join("doc/loom/summaries/plans/a.md").is_file());
    assert!(repo.path().join("docs/guide.md").is_file());
    assert!(!repo.path().join("docs/loom").exists());
    assert!(!repo.path().join("docs/plans").exists());
}

//! Which files the walk finds. File contents are made up.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{find, Found, Limits, LinkReach, LIMITS};
use crate::fs::sensitive::SensitiveFiles;

const WITHIN: LinkReach = LinkReach::WithinRoot;

/// A canonical temp root whose `w` holds `files`.
pub(crate) fn tree(files: &[&str]) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let w = dir.path().canonicalize().unwrap().join("w");
    std::fs::create_dir(&w).unwrap();
    for file in files {
        put(&w.join(file));
    }
    (dir, w)
}

fn put(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "FAKE=1\n").unwrap();
}

fn found(w: &Path, allow: &[&str]) -> Found {
    find(w, &SensitiveFiles::with_allow(allow), WITHIN, LIMITS)
}

/// The files found below `w`, relative to it and sorted.
fn names(w: &Path, allow: &[&str]) -> Vec<String> {
    let found = found(w, allow);
    assert_eq!(found.gap, None);
    let mut names: Vec<String> = found
        .files
        .iter()
        .map(|file| file.strip_prefix(w).unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn finds_ignored_and_nested_files_and_leaves_templates() {
    let (_dir, w) = tree(&[
        ".env",
        ".env.example",
        "app/.env.local",
        "app/.env.sample",
        "app/src/main.rs",
    ]);
    std::fs::write(w.join(".gitignore"), ".env*\n").unwrap();
    assert_eq!(names(&w, &[]), [".env", "app/.env.local"]);
}

#[test]
fn an_allowed_file_is_left_out_also_behind_a_link() {
    let (_dir, w) = tree(&["certs/test.pem", "certs/live.pem", "ci/dev.env"]);
    symlink("ci/dev.env", w.join(".env")).unwrap();
    let allow = ["certs/test.pem", "ci/dev.env"];
    assert_eq!(names(&w, &allow), ["certs/live.pem"]);
}

#[test]
fn skipped_directories_are_not_entered_at_any_depth() {
    let (_dir, w) = tree(&[
        "node_modules/x/.env",
        "web/node_modules/x/.env",
        "target/debug/x.key",
        ".venv/lib/cacert.pem",
        "dist/.env",
    ]);
    assert_eq!(names(&w, &[]), ["dist/.env"]);
}

#[test]
fn each_stage_worktree_is_walked_like_the_top_one() {
    let (_dir, w) = tree(&[
        ".env",
        ".worktrees/.env",
        ".worktrees/a/.env",
        ".worktrees/a/node_modules/x/.env",
        ".worktrees/a/.worktrees/deeper/.env",
        ".worktrees/target/app/.env",
        "sub/.worktrees/s/.env",
    ]);
    let expected = [
        ".env",
        ".worktrees/.env",
        ".worktrees/a/.env",
        ".worktrees/target/app/.env",
    ];
    assert_eq!(names(&w, &[]), expected);
}

#[test]
fn a_launch_inside_a_stage_worktree_walks_no_further_worktrees() {
    let (_dir, w) = tree(&[".worktrees/s/.env", ".worktrees/s/.worktrees/t/.env"]);
    assert_eq!(names(&w.join(".worktrees/s"), &[]), [".env"]);
}

#[test]
fn the_main_tree_comes_first_and_no_stage_takes_the_whole_budget() {
    let (_dir, w) = tree(&["deep/er/.env", ".worktrees/b/.env"]);
    for n in 0..40 {
        put(&w.join(format!(".worktrees/a/sub/file{n}")));
    }
    let limits = Limits {
        entries: 20,
        ..LIMITS
    };
    let found = find(&w, &SensitiveFiles::with_allow(&[]), WITHIN, limits);
    let expected = ["deep/er/.env", ".worktrees/b/.env"].map(|name| w.join(name));
    assert_eq!(found.files, expected);
    assert!(found.gap.expect("a share was used up").contains("entries"));
}

#[test]
fn a_link_is_judged_by_both_names_and_masks_its_target_inside() {
    let (dir, w) = tree(&["conf/dev-settings", "conf/tls.key", "node_modules/p/.env"]);
    symlink("conf/dev-settings", w.join(".env")).unwrap();
    symlink("conf/tls.key", w.join("plain")).unwrap();
    symlink("node_modules/p/.env", w.join("package-settings")).unwrap();
    symlink("nowhere", w.join(".env.local")).unwrap();
    let outside = dir.path().join("outside/.env");
    put(&outside);
    symlink(&outside, w.join(".envrc")).unwrap();
    let expected = ["conf/dev-settings", "conf/tls.key", "node_modules/p/.env"];
    assert_eq!(names(&w, &[]), expected);
}

#[test]
fn a_reach_anywhere_adds_a_regular_target_outside_the_root() {
    let (dir, w) = tree(&[]);
    let outside = dir.path().canonicalize().unwrap().join("outside/plain");
    put(&outside);
    symlink(&outside, w.join(".env")).unwrap();
    symlink("/dev/null", w.join(".envrc")).unwrap();
    symlink(outside.parent().unwrap(), w.join("secrets.yml")).unwrap();
    let policy = SensitiveFiles::with_allow(&[]);
    let found = find(&w, &policy, LinkReach::Anywhere, LIMITS);
    assert_eq!(found.files, [outside]);
}

#[test]
fn a_link_to_a_certificate_bundle_outside_the_root_is_left_out() {
    let (dir, w) = tree(&[]);
    let outside = dir.path().canonicalize().unwrap().join("outside");
    for (link, target) in [("ca.pem", "ca-bundle.crt"), ("root.pem", "cert.pem")] {
        put(&outside.join(target));
        symlink(outside.join(target), w.join(link)).unwrap();
    }
    put(&outside.join("project-env"));
    symlink(outside.join("project-env"), w.join(".env")).unwrap();
    let policy = SensitiveFiles::with_allow(&[]);
    let found = find(&w, &policy, LinkReach::Anywhere, LIMITS);
    assert_eq!(found.files, [outside.join("project-env")]);
}

#[test]
fn a_linked_directory_is_not_followed_out_of_the_worktree() {
    let (dir, w) = tree(&["src/.env"]);
    put(&dir.path().join("outside/.env"));
    symlink(dir.path().join("outside"), w.join("shared")).unwrap();
    symlink(".", w.join("loop")).unwrap();
    assert_eq!(names(&w, &[]), ["src/.env"]);
}

#[test]
fn a_target_in_the_hidden_state_root_is_left_out() {
    let (_dir, w) = tree(&[".loom/work/x"]);
    symlink(".loom/work/x", w.join(".env")).unwrap();
    assert!(names(&w, &[]).is_empty());
}

#[test]
fn a_bound_keeps_the_files_near_the_root_and_reports_the_gap() {
    let (_dir, w) = tree(&[".env", "a/.env", "a/b/.env"]);
    let limited = |limits| find(&w, &SensitiveFiles::with_allow(&[]), WITHIN, limits);
    let cases = [
        (
            Limits {
                entries: 2,
                ..LIMITS
            },
            1,
            "after 2 entries",
        ),
        (Limits { depth: 1, ..LIMITS }, 2, "too deep"),
        (Limits { files: 2, ..LIMITS }, 2, "only the first 2 files"),
    ];
    for (limits, count, reason) in cases {
        let found = limited(limits);
        let all = [".env", "a/.env", "a/b/.env"].map(|name| w.join(name));
        assert_eq!(found.files, all[..count], "{reason}");
        let gap = found.gap.expect("a reached bound is reported");
        assert!(gap.contains(reason), "{gap}");
    }
    assert_eq!(found(&w, &[]).gap, None);
}

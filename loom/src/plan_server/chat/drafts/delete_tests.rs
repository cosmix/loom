//! The grant files of a stored kickoff target: which exist, and deleting exactly those.

use crate::fs::docs_root::DocsRoot;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::delete::*;
use crate::test_git::{git, TestRepo};

const PLAN: &str = "doc/plans/PLAN-demo-work.md";
const BUNDLE: &str = "doc/plans/briefs/demo-work";
const FEATURE: &str = "doc/product/demo-work/index.md";

fn project() -> TempDir {
    tempfile::tempdir().expect("a scratch project")
}

fn touch(root: &Path, relative: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "# file\n").unwrap();
    path
}

/// Every file of the tree under `root`, relative, sorted.
fn tree(root: &Path) -> Vec<String> {
    let mut all = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let kind = fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_dir() {
                pending.push(path.clone());
            }
            all.push(path.strip_prefix(root).unwrap().display().to_string());
        }
    }
    all.sort();
    all
}

#[test]
fn written_lists_plan_document_then_bundle() {
    let dir = project();
    touch(dir.path(), PLAN);
    touch(dir.path(), "doc/plans/briefs/demo-work/a.md");
    let found = written(dir.path(), PLAN).unwrap();
    assert_eq!(found.paths, [PLAN, BUNDLE]);
    assert!(!found.committed, "no repository holds them");
}

#[test]
fn written_lists_only_what_exists() {
    let dir = project();
    assert!(written(dir.path(), PLAN).unwrap().paths.is_empty());
    touch(dir.path(), "doc/plans/briefs/demo-work/a.md");
    assert_eq!(written(dir.path(), PLAN).unwrap().paths, [BUNDLE]);
    touch(dir.path(), FEATURE);
    assert_eq!(written(dir.path(), FEATURE).unwrap().paths, [FEATURE]);
}

#[test]
fn committed_reads_head() {
    let dir = project();
    TestRepo::builder().no_seed().init_in(dir.path());
    touch(dir.path(), PLAN);
    assert!(!written(dir.path(), PLAN).unwrap().committed, "no HEAD");
    git(dir.path(), &["add", "--", PLAN]);
    git(dir.path(), &["commit", "-q", "-m", "plan"]);
    assert!(written(dir.path(), PLAN).unwrap().committed);
    touch(dir.path(), "doc/plans/briefs/demo-work/a.md");
    assert!(
        written(dir.path(), PLAN).unwrap().committed,
        "any path held"
    );
}

#[test]
fn committed_is_false_when_head_lacks_the_files() {
    let dir = project();
    TestRepo::builder().no_seed().init_in(dir.path());
    touch(dir.path(), "README.md");
    git(dir.path(), &["add", "--", "README.md"]);
    git(dir.path(), &["commit", "-q", "-m", "readme"]);
    touch(dir.path(), PLAN);
    assert!(!written(dir.path(), PLAN).unwrap().committed);
}

#[test]
fn remove_deletes_plan_and_bundle_only() {
    let dir = project();
    let plan = touch(dir.path(), PLAN);
    touch(dir.path(), "doc/plans/briefs/demo-work/a.md");
    touch(dir.path(), "doc/plans/briefs/demo-work/deep/b.md");
    let other_plan = touch(dir.path(), "doc/plans/PLAN-other.md");
    let other_bundle = touch(dir.path(), "doc/plans/briefs/other/b.md");
    let longer = touch(dir.path(), "doc/plans/PLAN-demo-work-2.md");

    assert_eq!(remove_written(dir.path(), PLAN).unwrap(), [PLAN, BUNDLE]);

    assert!(!plan.exists());
    assert!(!dir.path().join(BUNDLE).exists());
    assert!(other_plan.exists() && other_bundle.exists() && longer.exists());
    assert!(
        dir.path().join("doc/plans/briefs").is_dir(),
        "briefs/ stays"
    );
}

#[test]
fn remove_refuses_a_committed_bundle_under_an_uncommitted_document() {
    let dir = project();
    TestRepo::builder().no_seed().init_in(dir.path());
    let kept = touch(dir.path(), "doc/plans/briefs/demo-work/w1.md");
    git(
        dir.path(),
        &["add", "--", "doc/plans/briefs/demo-work/w1.md"],
    );
    git(dir.path(), &["commit", "-q", "-m", "bundle"]);
    let plan = touch(dir.path(), PLAN);

    let refused = remove_written(dir.path(), PLAN).unwrap_err();

    assert!(refused.contains("is committed"), "{refused}");
    assert!(
        refused.contains(BUNDLE),
        "names the committed path: {refused}"
    );
    assert!(plan.exists() && kept.exists(), "nothing was removed");
}

/// A git that cannot read the repository never reads as "not committed": the delete is refused
/// and the file stays.
#[test]
fn remove_refuses_when_git_cannot_tell_what_is_committed() {
    let dir = project();
    let plan = touch(dir.path(), PLAN);
    // A `.git` naming a directory that does not exist: git finds a repository it cannot open.
    fs::write(
        dir.path().join(".git"),
        "gitdir: /nonexistent/loom-test-repo\n",
    )
    .unwrap();

    let refused = remove_written(dir.path(), PLAN).unwrap_err();

    assert!(refused.contains("Cannot tell whether"), "{refused}");
    assert!(refused.contains(PLAN), "names the path: {refused}");
    assert!(plan.exists(), "nothing was removed");
    assert!(written(dir.path(), PLAN).is_err());
}

/// An empty `.git` directory above the root (another program's `/tmp/.git`) is no repository to
/// git, which walks past it, so the files read as uncommitted and the delete goes ahead.
#[test]
fn an_empty_git_directory_above_the_root_is_no_repository() {
    let parent = project();
    fs::create_dir(parent.path().join(".git")).unwrap();
    let root = parent.path().join("project");
    touch(&root, PLAN);

    let found = written(&root, PLAN).unwrap();
    assert!(!found.committed, "no repository holds it");
    assert_eq!(remove_written(&root, PLAN).unwrap(), [PLAN]);
    assert!(!root.join(PLAN).exists());
}

/// A repository above the root that git discovers but refuses to open (a repository format version
/// it does not know, fatal during discovery whatever sits above it) refuses the delete.
#[test]
fn a_repository_git_cannot_open_refuses_the_delete() {
    let parent = project();
    TestRepo::builder().no_seed().init_in(parent.path());
    git(
        parent.path(),
        &["config", "core.repositoryformatversion", "99"],
    );
    let root = parent.path().join("project");
    let plan = touch(&root, PLAN);

    let refused = remove_written(&root, PLAN).unwrap_err();

    assert!(refused.contains("Cannot tell whether"), "{refused}");
    assert!(plan.exists(), "nothing was removed");
}

/// Only an absent entry or a `.git` directory without `HEAD` is ruled out without asking git.
#[test]
fn names_a_repository_rules_out_only_an_absent_entry_or_a_directory_without_head() {
    let dir = project();
    let empty = dir.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert!(!names_a_repository(&empty), "empty directory");
    assert!(!names_a_repository(&dir.path().join("missing")), "missing");

    let with_head = dir.path().join("with-head");
    touch(&with_head, "HEAD");
    assert!(names_a_repository(&with_head), "directory holding HEAD");

    let gitfile = touch(dir.path(), "gitfile");
    assert!(names_a_repository(&gitfile), "regular file");

    let link = dir.path().join("link");
    symlink(&with_head, &link).unwrap();
    assert!(names_a_repository(&link), "symlink");
    let dangling = dir.path().join("dangling");
    symlink(dir.path().join("nowhere"), &dangling).unwrap();
    assert!(names_a_repository(&dangling), "dangling symlink");
}

/// A `.git` directory whose `HEAD` cannot be statted is handed to git, never ruled out.
#[test]
fn names_a_repository_counts_an_unreadable_directory_as_a_repository() {
    use std::os::unix::fs::PermissionsExt;
    // Root ignores the mode below, so the stat succeeds and there is no error to read.
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let dir = project();
    let sealed = dir.path().join(".git");
    fs::create_dir(&sealed).unwrap();
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o000)).unwrap();
    let named = names_a_repository(&sealed);
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        named,
        "a stat refused for permission is no proof of absence"
    );
}

/// HEAD's tree names the document even when its blob is gone, so it still reads as committed.
#[test]
fn a_committed_document_whose_blob_is_pruned_still_refuses_the_delete() {
    let dir = project();
    TestRepo::builder().no_seed().init_in(dir.path());
    let plan = touch(dir.path(), PLAN);
    git(dir.path(), &["add", "--", PLAN]);
    git(dir.path(), &["commit", "-q", "-m", "plan"]);
    let blob = git(dir.path(), &["rev-parse", &format!("HEAD:./{PLAN}")]);
    let object = dir
        .path()
        .join(format!(".git/objects/{}/{}", &blob[..2], &blob[2..]));
    fs::remove_file(object).unwrap();

    let refused = remove_written(dir.path(), PLAN).unwrap_err();

    assert!(refused.contains("is committed"), "{refused}");
    assert!(plan.exists(), "nothing was removed");
}

#[test]
fn remove_with_nothing_written_removes_nothing() {
    let dir = project();
    let other = touch(dir.path(), "doc/plans/PLAN-other.md");
    assert!(remove_written(dir.path(), PLAN).unwrap().is_empty());
    assert!(remove_written(dir.path(), FEATURE).unwrap().is_empty());
    assert!(other.exists());
}

#[test]
fn remove_feature_drops_its_directory_when_empty() {
    let dir = project();
    touch(dir.path(), FEATURE);
    let sibling = touch(dir.path(), "doc/product/other/index.md");
    let removed = remove_written(dir.path(), FEATURE).unwrap();
    assert_eq!(removed, [FEATURE, "doc/product/demo-work"]);
    assert!(!dir.path().join("doc/product/demo-work").exists());
    assert!(sibling.exists());
}

#[test]
fn remove_feature_keeps_a_directory_that_holds_more() {
    let dir = project();
    touch(dir.path(), FEATURE);
    let notes = touch(dir.path(), "doc/product/demo-work/notes.md");
    assert_eq!(remove_written(dir.path(), FEATURE).unwrap(), [FEATURE]);
    assert!(
        notes.exists(),
        "only the document of a feature is the grant's"
    );
}

#[test]
fn remove_refuses_a_locked_spelling() {
    for locked in [
        "doc/plans/IN_PROGRESS-PLAN-demo-work.md",
        "doc/plans/DONE-PLAN-demo-work.md",
        "doc/plans/RETIRED-PLAN-demo-work.md",
        "doc/plans/archive/PLAN-demo-work.md",
        "doc/plans/archive/DONE-PLAN-demo-work.md",
    ] {
        let dir = project();
        let plan = touch(dir.path(), PLAN);
        let bundle = touch(dir.path(), "doc/plans/briefs/demo-work/a.md");
        touch(dir.path(), locked);
        let error = remove_written(dir.path(), PLAN).unwrap_err();
        let expected = format!("{locked} has gone into execution; it cannot be deleted here.");
        assert_eq!(error, expected);
        assert!(
            plan.exists() && bundle.exists(),
            "{locked}: nothing touched"
        );
    }
}

/// Targets a hand-edited draft file could hold. Each is refused by both calls and the file it
/// names, created where a path can be, survives.
#[test]
fn edited_targets_outside_the_grant_are_refused() {
    let edited = [
        "doc/loom/knowledge/INDEX.md",
        "doc/plans/PLAN-a/../PLAN-demo-work.md",
        "doc/product/../plans/PLAN-demo-work.md",
        "doc/plans/PLAN-demo-work.md/",
        "doc/product/demo-work/index.md/",
        "doc/plans/PLAN-Demo-work.md",
        "doc/plans/PLAN-d\u{0435}mo-work.md",
        "doc/product/a/b/index.md",
        "doc/product/archive/index.md",
        "doc/plans/PLAN-.md",
        "./doc/plans/PLAN-demo-work.md",
        "doc/plans//PLAN-demo-work.md",
        "/doc/plans/PLAN-demo-work.md",
        "doc/plans/briefs/demo-work",
        "doc/plans/IN_PROGRESS-PLAN-demo-work.md",
        "",
    ];
    for target in edited {
        let dir = project();
        touch(dir.path(), PLAN);
        touch(dir.path(), "doc/loom/knowledge/INDEX.md");
        touch(dir.path(), "doc/plans/PLAN-Demo-work.md");
        touch(dir.path(), "doc/plans/briefs/demo-work/a.md");
        let before = tree(dir.path());
        assert!(written(dir.path(), target).is_err(), "{target:?} listed");
        assert!(
            remove_written(dir.path(), target).is_err(),
            "{target:?} removed"
        );
        assert_eq!(tree(dir.path()), before, "{target:?} touched the tree");
    }
}

#[test]
fn symlinked_bundle_is_unlinked_never_followed() {
    let dir = project();
    let outside = project();
    let keep = touch(outside.path(), "keep.md");
    touch(dir.path(), PLAN);
    fs::create_dir_all(dir.path().join("doc/plans/briefs")).unwrap();
    symlink(outside.path(), dir.path().join(BUNDLE)).unwrap();

    assert_eq!(remove_written(dir.path(), PLAN).unwrap(), [PLAN, BUNDLE]);

    assert!(
        keep.exists(),
        "the delete followed the link out of the project"
    );
    assert!(fs::symlink_metadata(dir.path().join(BUNDLE)).is_err());
}

/// A symlinked `doc/`, `doc/plans/` or `doc/plans/briefs/` is refused before anything goes.
#[test]
fn symlinked_directory_on_the_way_is_refused() {
    for linked in ["doc", "doc/plans", "doc/plans/briefs"] {
        let dir = project();
        let outside = project();
        let real = outside.path().join("real");
        fs::create_dir_all(&real).unwrap();
        let target_rel = Path::new(PLAN);
        let bundle_rel = Path::new(BUNDLE).join("a.md");
        let link = dir.path().join(linked);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        // The real tree behind the link holds the same files the grant names.
        for rel in [target_rel, bundle_rel.as_path()] {
            if let Ok(below) = rel.strip_prefix(linked) {
                let path = real.join(below);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(&path, "# outside\n").unwrap();
            }
        }
        symlink(&real, &link).unwrap();
        if linked == "doc/plans/briefs" {
            touch(dir.path(), PLAN);
        }
        let before = tree(outside.path());

        assert!(written(dir.path(), PLAN).is_err(), "{linked}: listed");
        assert!(
            remove_written(dir.path(), PLAN).is_err(),
            "{linked}: removed"
        );
        assert_eq!(tree(outside.path()), before, "{linked}: followed");
        assert!(dir.path().join(PLAN).exists(), "{linked}: nothing goes");
    }
}

#[test]
fn symlinked_feature_directory_is_refused() {
    let dir = project();
    let outside = project();
    let index = touch(outside.path(), "index.md");
    fs::create_dir_all(dir.path().join("doc/product")).unwrap();
    symlink(outside.path(), dir.path().join("doc/product/demo-work")).unwrap();

    assert!(written(dir.path(), FEATURE).is_err());
    assert!(remove_written(dir.path(), FEATURE).is_err());
    assert!(index.exists());
}

#[test]
fn symlinked_document_is_unlinked_as_a_link() {
    let dir = project();
    let outside = project();
    let keep = touch(outside.path(), "keep.md");
    fs::create_dir_all(dir.path().join("doc/plans")).unwrap();
    symlink(&keep, dir.path().join(PLAN)).unwrap();

    assert_eq!(remove_written(dir.path(), PLAN).unwrap(), [PLAN]);
    assert!(keep.exists());
    assert!(fs::symlink_metadata(dir.path().join(PLAN)).is_err());
}

/// A bundle that cannot be removed after the document went says the document is already gone,
/// so the user does not read the refusal as "nothing was deleted".
#[test]
fn a_bundle_refused_after_the_document_says_it_is_already_deleted() {
    use std::os::unix::fs::PermissionsExt;
    // Root ignores the mode below, so the removal succeeds and there is no refusal to read.
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let dir = project();
    let plan = touch(dir.path(), PLAN);
    touch(dir.path(), "doc/plans/briefs/demo-work/sealed/a.md");
    let sealed = dir.path().join(BUNDLE).join("sealed");
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o500)).unwrap();
    let result = remove_written(dir.path(), PLAN);
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o700)).unwrap();
    let error = result.unwrap_err();
    assert!(!plan.exists(), "the document went first");
    assert!(
        error.ends_with(&format!("; {PLAN} is already deleted.")),
        "{error}"
    );
}

#[test]
fn target_size_reads_the_size_of_a_kickoff_target_only() {
    use crate::plan_session::scope::KickoffSize;
    assert_eq!(
        target_size(PLAN, &DocsRoot::default()),
        Ok(KickoffSize::Plan)
    );
    assert_eq!(
        target_size(FEATURE, &DocsRoot::default()),
        Ok(KickoffSize::Feature)
    );
    assert!(target_size(BUNDLE, &DocsRoot::default()).is_err());
}

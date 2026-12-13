//! `IndexBefore` against real repositories with the user's hooks and unusual index contents.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::test_git::TestRepo;
use crate::test_support::write_executable;

/// A repository whose hooks live in `hooks/` beside the work tree files.
fn repo() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    TestRepo::builder().no_seed().init_in(dir.path());
    let hooks = dir.path().join("hooks");
    fs::create_dir(&hooks).unwrap();
    crate::test_git::git(
        dir.path(),
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    dir
}

// bespoke-git-fixture: `git` below runs through `user_git`, the production runner under test (user
// hooks and environment, exact stdout bytes), so the shared isolated runner cannot stand in for it.
fn git(root: &Path, args: &[&str]) -> Vec<u8> {
    let out = user_git(root).unwrap().args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn hook(root: &Path, name: &str, script: &str) {
    let path = root.join("hooks").join(name);
    write_executable(&path, script);
}

/// Read and reset the index around a pathspec commit of `a.md`.
fn commit_a(root: &Path) -> IndexReset {
    let index = IndexBefore::read(root).unwrap();
    git(root, &["add", "--", "a.md"]);
    git(
        root,
        &["commit", "-q", "-m", "edit", "--", ":(literal)a.md"],
    );
    index.reset(root, &["a.md"], "HEAD")
}

#[test]
fn reset_with_no_paths_keeps_the_staged_index() {
    let dir = repo();
    let root = dir.path();
    fs::write(root.join("a.md"), "base\n").unwrap();
    git(root, &["add", "--", "a.md"]);
    git(root, &["commit", "-q", "-m", "base"]);
    fs::write(root.join("a.md"), "staged\n").unwrap();
    git(root, &["add", "--", "a.md"]);
    let index = IndexBefore::read(root).unwrap();

    let reset = index.reset(root, &[] as &[&str], "HEAD");

    assert!(reset.failed.is_none(), "{:?}", reset.failed);
    assert_eq!(git(root, &["show", ":a.md"]), b"staged\n");
}

#[test]
fn untracked_lists_only_unknown_paths() {
    let dir = repo();
    let root = dir.path();
    fs::create_dir(root.join("docs")).unwrap();
    for path in ["tracked.md", "new[1].md", "new1.md", "ignored.tmp"] {
        fs::write(root.join("docs").join(path), "contents\n").unwrap();
    }
    fs::write(root.join(".gitignore"), "*.tmp\n").unwrap();
    git(root, &["add", "--", "docs/tracked.md"]);

    let paths = ["tracked.md", "new[1].md", "ignored.tmp", "absent.md"];
    assert_eq!(
        untracked(&root.join("docs"), &paths).unwrap(),
        ["new[1].md"]
    );
}

// APFS rejects file names that are not valid UTF-8 (EILSEQ), so the fixture
// cannot exist on macOS.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_staged_path_that_is_not_utf8_neither_fails_the_commit_nor_loses_its_staging() {
    use std::os::unix::ffi::OsStrExt;
    for born in [true, false] {
        let dir = repo();
        let root = dir.path();
        fs::write(root.join("a.md"), "one\n").unwrap();
        if born {
            git(root, &["add", "--", "a.md"]);
            git(root, &["commit", "-q", "-m", "initial"]);
            fs::write(root.join("a.md"), "two\n").unwrap();
        }
        let odd = OsStr::from_bytes(b"caf\xe9.txt");
        fs::write(root.join(odd), "odd\n").unwrap();
        let mut add = user_git(root).unwrap();
        add.args(["add", "--"]).arg(odd);
        assert!(add.status().unwrap().success());

        let reset = commit_a(root);

        assert!(reset.failed.is_none(), "{:?}", reset.failed);
        assert!(reset.kept.is_empty());
        let cached = git(root, &["diff", "--cached", "--name-only", "-z"]);
        assert_eq!(
            cached.split(|byte| *byte == 0).next().unwrap(),
            b"caf\xe9.txt"
        );
    }
}

#[test]
fn a_commit_a_hook_makes_on_top_of_the_first_commit_does_not_hide_its_files_from_the_reset() {
    let dir = repo();
    let root = dir.path();
    fs::write(root.join("a.md"), "one\n").unwrap();
    hook(
        root,
        "pre-commit",
        "#!/bin/sh\nprintf 'generated\\n' > G\ngit add G\n",
    );
    hook(
        root,
        "post-commit",
        "#!/bin/sh\n[ -e done ] && exit 0\ntouch done\nprintf 'x\\n' > X\ngit add X\n\
         git commit -q -m second -- X\n",
    );

    let reset = commit_a(root);

    assert!(reset.failed.is_none(), "{:?}", reset.failed);
    assert_eq!(git(root, &["rev-list", "--count", "HEAD"]), b"2\n");
    assert_eq!(git(root, &["show", "HEAD:G"]), b"generated\n");
    assert_eq!(git(root, &["diff", "--cached", "--name-only"]), b"");
}

#[test]
fn only_the_operator_checkout_is_pinned_in_place() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().canonicalize().unwrap().join("repo");
    crate::verify::contracts::test_support::contract_worktree(&repo, "s1");
    let unmanaged = repo.join("vendor");
    fs::create_dir_all(&unmanaged).unwrap();
    TestRepo::builder().no_seed().init_in(&unmanaged);
    let set = |dir: &Path| {
        let git = user_git(dir).unwrap();
        git.get_envs()
            .filter_map(|(key, value)| Some((key.to_str()?.to_owned(), value?.into())))
            .collect::<std::collections::BTreeMap<String, std::path::PathBuf>>()
    };

    let main = set(&repo);
    assert_eq!(main["GIT_DIR"], repo.join(".git"));
    assert_eq!(main["GIT_COMMON_DIR"], repo.join(".git"));
    assert_eq!(main["GIT_WORK_TREE"], repo);
    assert!(set(&unmanaged).is_empty(), "{:?}", set(&unmanaged));
}

/// The in-place route refuses the links the runner's in-place commands refuse.
#[test]
fn the_operator_checkout_refuses_planted_links() {
    for name in ["refs/heads", "COMMIT_EDITMSG"] {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().canonicalize().unwrap().join("repo");
        crate::verify::contracts::test_support::contract_worktree(&repo, "s1");
        let planted = repo.join(".git").join(name);
        let outside = repo.parent().unwrap().join("outside");
        if planted.exists() {
            fs::rename(&planted, &outside).unwrap();
        }
        std::os::unix::fs::symlink(&outside, &planted).unwrap();

        let error = user_git(&repo).unwrap_err();

        assert!(format!("{error:#}").contains(name), "{name}: {error:#}");
    }
}

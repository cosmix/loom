//! A command confined to a tree that holds its project's state root (a
//! knowledge stage's criteria, run in the repository root) can neither change
//! the state root and the checkout's control entries nor read the daemon's
//! secrets, while the rest of the tree stays writable. One confined to a stage
//! worktree cannot write its control directories, bar the map cache.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::TempDir;

use super::{checked, protected, Protected};
use crate::fs::permissions::state_root::STATE_ROOT_SECRET_FILES;
use crate::models::stage::CommandConfinement;
use crate::process::sandbox_probe::{confined_commands_runnable, skip_unless};
use crate::verify::criteria::{run_spec_in_optional_tree, CommandSpec, CriterionResult};

const SECRET: &str = "secret-value";

/// A checkout at a canonical temporary path: a state root `.loom/work` with
/// `config.toml`, every secret, a terminal history; a `.git` with `config`;
/// `.worktrees` and `.claude`; and a knowledge directory.
fn checkout() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let state = root.join(".loom/work");
    fs::create_dir_all(state.join("terminal-history")).unwrap();
    fs::write(state.join("terminal-history/session.terminal"), SECRET).unwrap();
    fs::write(state.join("config.toml"), "[plan]\n").unwrap();
    for name in STATE_ROOT_SECRET_FILES {
        fs::write(state.join(name), SECRET).unwrap();
    }
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git/config"), "[core]\n").unwrap();
    for dir in [".worktrees", ".claude", "doc/loom/knowledge"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    (tmp, root)
}

#[test]
fn a_tree_holding_its_state_root_protects_it_and_the_control_entries() {
    let (_tmp, root) = checkout();
    let state = root.join(".loom/work");

    let found = protected(&root);

    let control = [".git", ".worktrees", ".claude"].map(|entry| root.join(entry));
    let read_only: Vec<PathBuf> = std::iter::once(state.clone()).chain(control).collect();
    assert_eq!(found.read_only, read_only);
    assert_eq!(found.pinned, vec![root.join(".loom")]);
    let secrets: Vec<PathBuf> = STATE_ROOT_SECRET_FILES
        .iter()
        .map(|name| state.join(name))
        .collect();
    assert_eq!(found.hidden_files, secrets);
    assert_eq!(found.hidden_dirs, vec![state.join("terminal-history")]);
}

/// A stage worktree at a canonical temporary path, as loom lays one out: its
/// `.git` a regular file, its `.loom/work` a link to a state root outside it.
/// It has `.claude` and `.loom`, and neither `.loom-test` nor `.loom/cache`.
fn stage_worktree() -> (TempDir, PathBuf) {
    let (tmp, root) = checkout();
    let tree = root.join(".worktrees/s");
    for dir in [".claude", ".loom"] {
        fs::create_dir_all(tree.join(dir)).unwrap();
    }
    fs::write(tree.join(".git"), "gitdir: /nonexistent/git\n").unwrap();
    std::os::unix::fs::symlink(root.join(".loom/work"), tree.join(".loom/work")).unwrap();
    (tmp, tree)
}

/// The three control directories of the stage worktree `tree`.
fn controls(tree: &Path) -> Vec<PathBuf> {
    [".claude", ".loom", ".loom-test"]
        .map(|name| tree.join(name))
        .to_vec()
}

#[test]
fn a_stage_worktree_protects_its_control_directories_and_grants_the_cache() {
    let (_tmp, tree) = stage_worktree();
    let expected = Protected {
        read_only: controls(&tree),
        writable_inside: vec![tree.join(".loom/cache")],
        ..Protected::default()
    };
    assert_eq!(checked(&tree).unwrap(), expected);
}

/// A command can replace the worktree's `.git`, so it never decides.
#[test]
fn a_worktree_whose_git_file_was_replaced_keeps_its_protection() {
    let (_tmp, tree) = stage_worktree();
    let git = tree.join(".git");
    assert!(git.is_file());
    assert_eq!(checked(&tree).unwrap().read_only, controls(&tree));
    fs::remove_file(&git).unwrap();
    assert_eq!(checked(&tree).unwrap().read_only, controls(&tree));
    fs::create_dir(&git).unwrap();
    assert_eq!(checked(&tree).unwrap().read_only, controls(&tree));
}

/// `.loom/work` as a real directory, then as a link to one inside the tree:
/// the state root's rule applies beside the stage worktree's.
#[test]
fn a_stage_worktree_with_a_state_root_of_its_own_keeps_both_rules() {
    for linked_to in [None, Some("state/root")] {
        let (_tmp, tree) = stage_worktree();
        let link = tree.join(".loom/work");
        fs::remove_file(&link).unwrap();
        let state = tree.join(linked_to.unwrap_or(".loom/work"));
        fs::create_dir_all(state.join("terminal-history")).unwrap();
        for name in STATE_ROOT_SECRET_FILES {
            fs::write(state.join(name), SECRET).unwrap();
        }
        if linked_to.is_some() {
            std::os::unix::fs::symlink(&state, &link).unwrap();
        }

        let found = checked(&tree).unwrap();

        for path in controls(&tree).iter().chain([&state]) {
            let named = found.read_only.iter().filter(|known| *known == path);
            assert_eq!(named.count(), 1, "{path:?} in {found:?}");
        }
        assert_eq!(
            found.hidden_files,
            STATE_ROOT_SECRET_FILES.map(|name| state.join(name))
        );
        assert_eq!(found.hidden_dirs, [state.join("terminal-history")]);
        assert_eq!(found.writable_inside, [tree.join(".loom/cache")]);
        // A writable self-bind of `.loom` would only be redundant; the parent
        // of a state root elsewhere in the tree still needs its pin.
        let pinned: Vec<PathBuf> = linked_to.map(|_| tree.join("state")).into_iter().collect();
        assert_eq!(found.pinned, pinned);
    }
}

/// Granting the cache would make a state root inside it writable and uncover
/// its secrets.
#[test]
fn a_state_root_inside_the_cache_withholds_the_cache_grant() {
    let (_tmp, tree) = stage_worktree();
    let (link, state) = (tree.join(".loom/work"), tree.join(".loom/cache/state"));
    fs::remove_file(&link).unwrap();
    fs::create_dir_all(&state).unwrap();
    std::os::unix::fs::symlink(&state, &link).unwrap();

    let found = checked(&tree).unwrap();

    assert!(found.read_only.contains(&state), "{found:?}");
    assert_eq!(found.writable_inside, Vec::<PathBuf>::new());
}

/// A `.loom/work` linked to the tree itself must not pin the directories above
/// it: under bubblewrap a pin is a writable bind, up to the host's root.
#[test]
fn a_state_root_link_to_the_tree_itself_pins_nothing_outside_it() {
    let (_tmp, root) = checkout();
    let tree = root.join("linked");
    fs::create_dir_all(tree.join(".loom")).unwrap();
    std::os::unix::fs::symlink(&tree, tree.join(".loom/work")).unwrap();

    let found = protected(&tree);

    assert_eq!(found.read_only, [tree]);
    assert_eq!(found.pinned, Vec::<PathBuf>::new());
}

#[test]
fn a_checkout_that_is_not_a_stage_worktree_protects_nothing() {
    let tmp = TempDir::new().unwrap();
    let tree = tmp.path().canonicalize().unwrap();
    for dir in [".claude", ".loom", "package"] {
        fs::create_dir(tree.join(dir)).unwrap();
    }

    assert_eq!(checked(&tree).unwrap(), Protected::default());
    assert_eq!(
        checked(&tree.join("package")).unwrap(),
        Protected::default()
    );
    assert!(!tree.join(".loom-test").exists());
    assert!(!tree.join(".loom/cache").exists());
}

/// Only an entry directly inside `.worktrees` is a stage worktree: a path
/// further below one, and `.worktrees` itself, get no control directories.
#[test]
fn only_a_direct_child_of_dot_worktrees_is_a_stage_worktree() {
    let (_tmp, tree) = stage_worktree();
    let package = tree.join("package");
    fs::create_dir(&package).unwrap();
    let worktrees = tree.parent().unwrap();

    assert_eq!(checked(&tree).unwrap().read_only, controls(&tree));
    for other in [package.as_path(), worktrees] {
        assert_eq!(checked(other).unwrap(), Protected::default(), "{other:?}");
        assert!(!other.join(".loom-test").exists(), "{other:?}");
    }
}

#[test]
fn missing_control_directories_are_created_before_the_command() {
    use std::os::unix::fs::PermissionsExt;
    let (_tmp, tree) = stage_worktree();
    fs::remove_dir(tree.join(".claude")).unwrap();
    fs::remove_dir_all(tree.join(".loom")).unwrap();

    checked(&tree).unwrap();

    for name in [".claude", ".loom", ".loom-test", ".loom/cache"] {
        let meta = tree.join(name).symlink_metadata().unwrap();
        assert!(meta.is_dir(), "{name}");
        // The process umask can only take bits away.
        assert_eq!(meta.permissions().mode() & 0o077, 0, "{name}");
    }
}

#[test]
fn a_symlinked_control_directory_refuses_the_run() {
    for name in [".claude", ".loom", ".loom-test", ".loom/cache"] {
        for link in [true, false] {
            let (_tmp, tree) = stage_worktree();
            let (entry, target) = (tree.join(name), tree.join("elsewhere"));
            let _ = fs::remove_dir_all(&entry);
            if link {
                fs::create_dir(&target).unwrap();
                std::os::unix::fs::symlink(&target, &entry).unwrap();
            } else {
                fs::write(&entry, "a file").unwrap();
            }
            let refusal = format!("{:#}", checked(&tree).unwrap_err());
            assert_eq!(
                refusal,
                format!(
                    "the stage worktree's {name} is not a directory; loom runs no command in it"
                )
            );
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn bubblewrap_binds_the_cache_writable_after_the_read_only_loom() {
    let (_tmp, tree) = stage_worktree();
    let mut command = std::process::Command::new("bwrap");
    super::bind(&mut command, &checked(&tree).unwrap());
    let mut expected = Vec::new();
    for dir in controls(&tree) {
        expected.extend(["--ro-bind".into(), dir.clone(), dir]);
    }
    let cache = tree.join(".loom/cache");
    expected.extend(["--bind".into(), cache.clone(), cache]);
    let args: Vec<PathBuf> = command.get_args().map(PathBuf::from).collect();
    assert_eq!(args, expected);
}

/// The last matching rule wins, so the cache's allowance follows every deny.
#[test]
fn seatbelt_denies_the_control_directories_and_allows_the_cache_last() {
    let (_tmp, tree) = stage_worktree();
    let quote = |path: &Path| serde_json::to_string(&path.to_string_lossy()).unwrap();
    let mut expected: String = controls(&tree)
        .iter()
        .map(|dir| format!("(deny file-write* (subpath {}))", quote(dir)))
        .collect();
    let cache = quote(&tree.join(".loom/cache"));
    expected.push_str(&format!("(allow file-write* (subpath {cache}))"));
    assert_eq!(
        super::seatbelt_rules(&checked(&tree).unwrap(), quote),
        expected
    );
}

/// The cache stays writable below, while the directory itself can be neither
/// removed nor renamed: the `literal` deny follows the allowance.
#[test]
fn seatbelt_keeps_the_cache_directory_itself_in_place() {
    let (_tmp, tree) = stage_worktree();
    let mut original = std::process::Command::new("/bin/sh");
    original.current_dir(&tree);
    let network = super::super::NetworkAccess::Denied;

    let profile = super::super::seatbelt_profile(&original, &tree, network).unwrap();

    let cache = serde_json::to_string(&tree.join(".loom/cache")).unwrap();
    let allowed = profile.find(&format!("(allow file-write* (subpath {cache}))"));
    let kept = profile.find(&format!("(deny file-write* (literal {cache}))"));
    assert!(allowed.is_some() && kept > allowed, "{profile}");
}

/// The Seatbelt profile of `/bin/sh` confined to `tree`, and `tree` quoted.
fn seatbelt_profile_of(tree: &Path) -> (String, String) {
    let mut original = std::process::Command::new("/bin/sh");
    original.current_dir(tree);
    let network = super::super::NetworkAccess::Denied;
    let profile = super::super::seatbelt_profile(&original, tree, network).unwrap();
    (profile, serde_json::to_string(tree).unwrap())
}

/// A tree holding protected paths cannot itself be renamed away, changed
/// where no rule names it, and moved back: the `literal` deny follows every
/// rule that allows a write.
#[test]
fn seatbelt_keeps_a_tree_with_protected_paths_in_place() {
    let (_stage, stage) = stage_worktree();
    let (_repo, repository) = checkout();
    for tree in [stage, repository] {
        let (profile, quoted) = seatbelt_profile_of(&tree);
        let kept = profile.rfind(&format!("(deny file-write* (literal {quoted}))"));
        let allowed = profile.rfind("(allow file-write* ");
        assert!(allowed.is_some() && kept > allowed, "{profile}");
        // The deny names the node alone: entries below it stay writable.
        assert!(
            !profile.contains(&format!("(deny file-write* (subpath {quoted}))")),
            "{profile}"
        );
    }
}

#[test]
fn seatbelt_adds_no_rule_for_a_tree_without_protected_paths() {
    let tmp = TempDir::new().unwrap();
    let (profile, quoted) = seatbelt_profile_of(&tmp.path().canonicalize().unwrap());
    assert!(
        !profile.contains(&format!("(deny file-write* (literal {quoted}))")),
        "{profile}"
    );
}

/// Bubblewrap mounts the journals read-only at their canonical path and again
/// where the worktree's link reaches them when that path differs.
#[cfg(target_os = "linux")]
#[test]
fn bubblewrap_mounts_the_journals_where_the_link_reaches_them() {
    use crate::verify::criteria::MemoryJournals;
    let args = |journals: &MemoryJournals| -> Vec<String> {
        let mut command = std::process::Command::new("bwrap");
        super::bind_memory_journals(&mut command, journals);
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    };
    let canonical = MemoryJournals {
        dir: PathBuf::from("/real/state/memory"),
        linked: PathBuf::from("/real/state/memory"),
    };
    assert_eq!(
        args(&canonical),
        ["--ro-bind", "/real/state/memory", "/real/state/memory"]
    );
    let linked = MemoryJournals {
        linked: PathBuf::from("/repo/.loom/work/memory"),
        ..canonical
    };
    assert_eq!(
        args(&linked),
        [
            "--ro-bind",
            "/real/state/memory",
            "/real/state/memory",
            "--ro-bind",
            "/real/state/memory",
            "/repo/.loom/work/memory"
        ]
    );
}

/// Bubblewrap pins the state root's parent with a writable self-bind before
/// the state root's read-only bind: a later self-bind would cover it.
#[cfg(target_os = "linux")]
#[test]
fn bubblewrap_pins_the_state_roots_parent_before_its_read_only_bind() {
    let (_tmp, root) = checkout();
    let mut command = std::process::Command::new("bwrap");
    super::bind(&mut command, &protected(&root));
    let args: Vec<String> = command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let position = |flag: &str, path: PathBuf| {
        let path = path.to_string_lossy().into_owned();
        args.windows(3)
            .position(|w| w[0] == flag && w[1] == path && w[2] == path)
            .unwrap_or_else(|| panic!("no {flag} {path} in {args:?}"))
    };
    let pin = position("--bind", root.join(".loom"));
    let read_only = position("--ro-bind", root.join(".loom/work"));
    assert!(pin < read_only, "{args:?}");
}

/// Each check prints a word only when it got through; a refused write or
/// read prints nothing, so stdout lists exactly what the command could do.
fn canary() -> String {
    let secrets: Vec<String> = STATE_ROOT_SECRET_FILES
        .iter()
        .map(|name| format!(".loom/work/{name}"))
        .collect();
    format!(
        "touch .loom/work/planted 2>/dev/null && echo STATE_WRITTEN; \
         printf x >> .loom/work/config.toml 2>/dev/null && echo STATE_FILE_WRITTEN; \
         printf x >> .git/config 2>/dev/null && echo GIT_CONFIG_WRITTEN; \
         touch .worktrees/planted .claude/planted 2>/dev/null && echo CONTROL_WRITTEN; \
         echo \"SECRETS[$(cat {} 2>/dev/null)]\"; \
         echo \"HISTORY[$(cat .loom/work/terminal-history/* 2>/dev/null)]\"; \
         echo \"CONFIG[$(cat .loom/work/config.toml)]\"; \
         printf note > doc/loom/knowledge/note.md && echo KNOWLEDGE_WRITTEN; \
         mv .loom .loomx 2>/dev/null && echo STATE_PARENT_MOVED; \
         true",
        secrets.join(" ")
    )
}

#[test]
fn a_knowledge_criterion_cannot_change_the_state_root_or_read_its_secrets() {
    if skip_unless(
        confined_commands_runnable(),
        "a_knowledge_criterion_cannot_change_the_state_root_or_read_its_secrets",
        "loom's confinement cannot start here",
    ) {
        return;
    }
    let (_tmp, root) = checkout();

    // As a knowledge stage's job runs it: no worktree root, so the working
    // directory, the repository root, is the whole tree.
    let result = run_spec_in_optional_tree(
        &CommandSpec::shell(canary()),
        None,
        Some(&root),
        Duration::from_secs(15),
        CommandConfinement::Confined,
    )
    .unwrap();

    assert!(
        result.success,
        "stdout={} stderr={}",
        result.stdout, result.stderr
    );
    let lines: Vec<&str> = result.stdout.lines().collect();
    assert_eq!(
        lines,
        [
            "SECRETS[]",
            "HISTORY[]",
            "CONFIG[[plan]]",
            "KNOWLEDGE_WRITTEN"
        ],
        "stderr={}",
        result.stderr
    );
    assert_only_knowledge_written(&root);
}

/// After the canary: the protected paths are as the fixture left them, and
/// the knowledge directory holds the note.
fn assert_only_knowledge_written(root: &std::path::Path) {
    let state = root.join(".loom/work");
    assert!(!state.join("planted").exists());
    assert!(state.join("config.toml").is_file());
    assert!(!root.join(".loomx").exists());
    assert_eq!(
        fs::read_to_string(state.join("config.toml")).unwrap(),
        "[plan]\n"
    );
    assert_eq!(
        fs::read_to_string(root.join(".git/config")).unwrap(),
        "[core]\n"
    );
    assert!(!root.join(".worktrees/planted").exists());
    assert!(!root.join(".claude/planted").exists());
    assert_eq!(
        fs::read_to_string(root.join("doc/loom/knowledge/note.md")).unwrap(),
        "note"
    );
}

/// Run one shell command confined to the stage worktree `tree`, as a criterion.
fn run_confined(tree: &Path, script: &str) -> anyhow::Result<CriterionResult> {
    run_spec_in_optional_tree(
        &CommandSpec::shell(script),
        Some(tree),
        Some(tree),
        Duration::from_secs(15),
        CommandConfinement::Confined,
    )
}

/// Move the worktree itself into the command's own scratch, plant settings
/// there, where no rule names them, and move it back. The tree has a fixture
/// of its own: under bubblewrap `mv` can fall back to a copy, which empties
/// what it can of the tree before it fails on the mount point.
fn assert_the_worktree_cannot_be_swapped() {
    use std::os::unix::fs::MetadataExt;
    let (_tmp, tree) = stage_worktree();
    let inode = || fs::symlink_metadata(&tree).unwrap().ino();
    let before = inode();

    let ordinary = "mkdir d && echo a > f && mv f d/g && mv d e && rm e/g && rmdir e";
    let result = run_confined(&tree, ordinary).unwrap();
    assert!(result.success, "a change inside the tree: {result:?}");

    let swap = "w=$PWD && cd \"$TMPDIR\" && mv \"$w\" w && \
                echo planted > w/.claude/settings.json && mv w \"$w\"";
    let result = run_confined(&tree, swap).unwrap();
    assert!(!result.success, "the worktree was swapped: {result:?}");
    assert_eq!(inode(), before, "the worktree was replaced: {result:?}");
    assert!(!tree.join(".claude/settings.json").exists(), "{result:?}");
}

/// The one test that sees the launcher apply the generated policy. Each host
/// proves its own backend only.
#[test]
fn a_confined_criterion_cannot_write_worktree_control_files() {
    const NAME: &str = "a_confined_criterion_cannot_write_worktree_control_files";
    let why = "loom's confinement cannot start here";
    if skip_unless(confined_commands_runnable(), NAME, why) {
        return;
    }
    let (backend, denial) = if cfg!(target_os = "macos") {
        ("seatbelt", "Operation not permitted")
    } else {
        ("bubblewrap", "Read-only file system")
    };
    let (_tmp, tree) = stage_worktree();
    for refused in [
        ".claude/settings.json",
        ".loom/stage-request-spool.jsonl",
        ".loom-test/request.json",
    ] {
        let result = run_confined(&tree, &format!("echo planted > {refused}")).unwrap();
        assert!(!result.success, "{refused} was written: {result:?}");
        assert!(result.stderr.contains(denial), "{refused}: {result:?}");
        assert!(!tree.join(refused).exists(), "{refused} is on the host");
    }
    for allowed in ["planted", ".loom/cache/planted"] {
        let result = run_confined(&tree, &format!("echo planted > {allowed}")).unwrap();
        assert!(result.success, "{allowed}: {result:?}");
        assert_eq!(fs::read_to_string(tree.join(allowed)).unwrap(), "planted\n");
    }
    assert_the_worktree_cannot_be_swapped();

    fs::create_dir(tree.join("elsewhere")).unwrap();
    fs::remove_dir_all(tree.join(".claude")).unwrap();
    std::os::unix::fs::symlink(tree.join("elsewhere"), tree.join(".claude")).unwrap();
    let refusal = run_confined(&tree, "echo started > started").expect_err("no command starts");
    let refusal = format!("{refusal:#}");
    assert!(
        refusal.contains("the stage worktree's .claude is not a directory"),
        "{refusal}"
    );
    assert!(!tree.join("started").exists());
    eprintln!("RAN {NAME}: {backend}");
}

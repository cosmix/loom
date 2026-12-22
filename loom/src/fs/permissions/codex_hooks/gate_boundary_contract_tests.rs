//! Contracts: a confined command cannot write a stage worktree's control
//! directories, and the guard `subagent-verify-guard` is gone. They read the
//! generated policy and start no process.

use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::BASH_HOOKS;
use crate::fs::permissions::hooks::loom_hooks_config;
use crate::hooks::guard::{entry, registry};
use crate::stage_cache::StageCache;
use crate::verify::criteria::{confined_policy, CommandSpec, ConfinedPolicy};

const REMOVED_GUARD: &str = "subagent-verify-guard";
const CONTROL_DIRS: [&str; 3] = [".claude", ".loom", ".loom-test"];

/// A checkout in a temporary directory, and the stage cache its policy grants.
struct Layout {
    tree: PathBuf,
    cache: StageCache,
    _root: TempDir,
}

/// A checkout at `relative` with a regular file `.git` and the directories
/// `.claude` and `.loom`; it has no `.loom-test`.
fn layout(relative: &str) -> Layout {
    let root = tempfile::tempdir().expect("create a temporary directory");
    let base = root.path().canonicalize().expect("canonicalize it");
    let tree = base.join(relative);
    for dir in [".claude", ".loom"] {
        std::fs::create_dir_all(tree.join(dir)).expect("create a control directory");
    }
    std::fs::write(tree.join(".git"), "gitdir: /nonexistent/git\n").expect("write .git");
    let (repo, home) = (base.join("repo"), base.join("home"));
    for dir in [&repo, &home] {
        std::fs::create_dir_all(dir).expect("create the cache's parents");
    }
    let cache = StageCache::resolve(&repo, "s", &home, None).expect("resolve the stage cache");
    Layout {
        tree,
        cache,
        _root: root,
    }
}

fn stage_worktree() -> Layout {
    layout(".worktrees/s")
}

impl Layout {
    fn policy(&self) -> anyhow::Result<ConfinedPolicy> {
        confined_policy(&CommandSpec::shell("true"), &self.tree, &self.cache)
    }

    /// The write rules of the policy, which must generate.
    fn rules(&self) -> Vec<WriteRule> {
        let policy = self
            .policy()
            .expect("generate the policy (needs bwrap or sandbox-exec installed)");
        write_rules(&policy)
    }
}

/// One rule of a policy on writing below `path`. In both backends the last
/// rule covering a path decides.
#[derive(Debug)]
struct WriteRule {
    path: PathBuf,
    writable: bool,
}

fn write_rules(policy: &ConfinedPolicy) -> Vec<WriteRule> {
    let at = |flag: &str| policy.args.iter().position(|arg| arg == flag);
    if cfg!(target_os = "macos") {
        seatbelt_rules(&policy.args[at("-p").expect("sandbox-exec takes -p") + 1])
    } else {
        bubblewrap_rules(&policy.args)
    }
}

/// The binds, by the path each one is mounted at.
fn bubblewrap_rules(args: &[String]) -> Vec<WriteRule> {
    args.windows(3)
        .filter(|bind| bind[0] == "--bind" || bind[0] == "--ro-bind")
        .map(|bind| WriteRule {
            path: PathBuf::from(&bind[2]),
            writable: bind[0] == "--bind",
        })
        .collect()
}

/// The `file-write*` rules on whole subtrees, in profile order.
fn seatbelt_rules(profile: &str) -> Vec<WriteRule> {
    let mut rules = Vec::new();
    for (at, _) in profile.match_indices("file-write* (subpath ") {
        let allowed = profile[..at].rfind("(allow ");
        let denied = profile[..at].rfind("(deny ");
        let mut rest = &profile[at + "file-write* ".len()..];
        while let Some(quoted) = rest.strip_prefix("(subpath ") {
            let mut values = serde_json::Deserializer::from_str(quoted).into_iter::<String>();
            let Some(Ok(path)) = values.next() else { break };
            rules.push(WriteRule {
                path: PathBuf::from(path),
                writable: allowed > denied,
            });
            rest = quoted[values.byte_offset()..].trim_start_matches(')');
        }
    }
    rules
}

/// The position of the last rule named for exactly `path` with that access.
fn rule_at(rules: &[WriteRule], path: &Path, writable: bool) -> Option<usize> {
    rules
        .iter()
        .rposition(|rule| rule.path == path && rule.writable == writable)
}

/// Whether the policy lets a command write `path`.
fn can_write(rules: &[WriteRule], path: &Path) -> bool {
    rules
        .iter()
        .rfind(|rule| path.starts_with(&rule.path))
        .is_some_and(|rule| rule.writable)
}

/// Every control directory has a read-only rule of its own after the tree's
/// writable one, and no later rule reopens it.
fn assert_control_dirs_read_only(tree: &Path, rules: &[WriteRule]) {
    let writable_tree = rule_at(rules, tree, true).expect("the tree has a writable rule");
    for name in CONTROL_DIRS {
        let dir = tree.join(name);
        let read_only = rule_at(rules, &dir, false);
        assert!(
            read_only.is_some_and(|at| at > writable_tree),
            "no read-only rule for {name} after the tree's writable one: {rules:#?}"
        );
        assert!(
            !can_write(rules, &dir.join("planted")),
            "a later rule makes {name} writable again: {rules:#?}"
        );
    }
}

#[test]
fn the_guard_is_gone() {
    assert!(
        registry::find(REMOVED_GUARD).is_none(),
        "the registry still holds {REMOVED_GUARD}"
    );

    let payload = r#"{"tool_name":"Bash","tool_input":{"command":"cargo test"},"agent_id":"a1"}"#;
    let env = |key: &str| match key {
        "LOOM_STAGE_ID" => Some("s".to_string()),
        "LOOM_SESSION_ID" => Some("session-1".to_string()),
        "LOOM_WORK_DIR" => Some("/nonexistent/work".to_string()),
        _ => None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = entry::run(
        REMOVED_GUARD,
        std::io::Cursor::new(payload),
        &env,
        &mut out,
        &mut err,
    );
    let err = String::from_utf8(err).expect("stderr is UTF-8");
    assert_eq!(code, 0, "the removed name must allow the call: {err}");
    assert!(err.contains("unknown hook"), "stderr: {err}");

    let claude = loom_hooks_config()
        .expect("build the registrations")
        .to_string();
    let codex = format!("{BASH_HOOKS:?}");
    for (table, text) in [("Claude", claude), ("Codex", codex)] {
        assert!(
            text.contains("hook run commit-filter"),
            "the {table} table lost its other guards: {text}"
        );
        assert!(
            !text.contains(REMOVED_GUARD),
            "the {table} table still registers {REMOVED_GUARD}: {text}"
        );
    }
}

#[test]
fn a_stage_worktree_is_confined_with_read_only_control_directories() {
    let stage = stage_worktree();
    assert_control_dirs_read_only(&stage.tree, &stage.rules());
    let requests = stage.tree.join(".loom-test").symlink_metadata();
    assert!(
        requests.is_ok_and(|meta| meta.is_dir()),
        "an absent control directory must be created before the command starts"
    );

    // A link into the tree would leave a writable way to the settings.
    let linked = stage_worktree();
    let (claude, target) = (linked.tree.join(".claude"), linked.tree.join("elsewhere"));
    std::fs::remove_dir(&claude).expect("remove .claude");
    std::fs::create_dir(&target).expect("create the link's target");
    std::os::unix::fs::symlink(&target, &claude).expect("link .claude");
    let refusal = match linked.policy() {
        Ok(policy) => panic!("a symlinked .claude must be refused: {:?}", policy.args),
        Err(error) => format!("{error:#}"),
    };
    assert!(refusal.contains(".claude"), "{refusal}");

    // A state root inside the tree adds its rule and removes none.
    let with_state = stage_worktree();
    let state_root = with_state.tree.join(".loom/work");
    std::fs::create_dir(&state_root).expect("create a state root");
    let rules = with_state.rules();
    assert_control_dirs_read_only(&with_state.tree, &rules);
    assert!(
        !can_write(&rules, &state_root.join("planted")),
        "the state root is writable: {rules:#?}"
    );
}

#[test]
fn a_confined_command_keeps_the_worktree_and_the_map_cache_writable() {
    let stage = stage_worktree();
    let rules = stage.rules();
    for path in ["planted", "src/planted"] {
        assert!(
            can_write(&rules, &stage.tree.join(path)),
            "the worktree is not writable at {path}: {rules:#?}"
        );
    }
    let read_only = rule_at(&rules, &stage.tree.join(".loom"), false);
    let map_cache = stage.tree.join(".loom/cache");
    let granted = rule_at(&rules, &map_cache, true);
    assert!(
        read_only.is_some() && granted > read_only,
        ".loom/cache needs a writable rule after .loom's read-only one: {rules:#?}"
    );
    assert!(can_write(&rules, &map_cache.join("planted")), "{rules:#?}");
    assert!(
        map_cache.is_dir(),
        "a bind of an absent directory fails, so loom must create .loom/cache"
    );

    let plain = layout("checkout");
    let rules = plain.rules();
    assert!(can_write(&rules, &plain.tree.join("planted")));
    for name in CONTROL_DIRS {
        let dir = plain.tree.join(name);
        assert_eq!(
            rule_at(&rules, &dir, false),
            None,
            "{name} of a checkout outside .worktrees is protected: {rules:#?}"
        );
        assert!(can_write(&rules, &dir.join("planted")), "{rules:#?}");
    }
}

//! Contracts `retired-registrations-leave-on-install` and
//! `retired-hook-files-are-pruned-and-only-those`: an install drops the
//! registrations and the installed files of the retired hook scripts
//! (`commit-guard.sh`, `learning-validator.sh`, the Codex `PostToolUse`
//! `codex-apply-patch.sh post` entry) and nothing the user owns.
//!
//! Every root is a temporary directory and `HOME` is never changed. The Claude
//! settings registrations name the hooks directory loom resolves from the
//! running environment (`claude_hooks_dir_text`), since that is the directory
//! whose scripts `configure_loom_hooks` treats as loom's; the scripts
//! themselves are installed into a temporary directory.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use loom::assets::install::claude_hooks_dir_text;
use loom::fs::permissions::constants::LOOM_HOOKS;
use loom::fs::permissions::{
    ensure_loom_permissions_to, install_codex_hooks_to, install_loom_hooks_to,
};
use serde_json::{json, Value};
use tempfile::TempDir;

const RETIRED_NAMES: [&str; 3] = [
    "commit-guard",
    "learning-validator",
    "codex-apply-patch.sh post",
];

fn canonical_temp() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("create temp dir");
    let root = fs::canonicalize(dir.path()).expect("canonicalize temp dir");
    (dir, root)
}

fn handler(command: &str) -> Value {
    json!({"type": "command", "command": command})
}

fn rule(matcher: Option<&str>, commands: &[&str]) -> Value {
    let hooks: Vec<Value> = commands.iter().map(|command| handler(command)).collect();
    match matcher {
        Some(matcher) => json!({"matcher": matcher, "hooks": hooks}),
        None => json!({"hooks": hooks}),
    }
}

/// Every handler command of `event`'s rules whose matcher passes `keep`.
fn commands_where(hooks: &Value, event: &str, keep: impl Fn(Option<&str>) -> bool) -> Vec<String> {
    let rules = hooks[event].as_array().cloned().unwrap_or_default();
    rules
        .iter()
        .filter(|rule| keep(rule["matcher"].as_str()))
        .flat_map(|rule| rule["hooks"].as_array().cloned().unwrap_or_default())
        .filter_map(|handler| handler["command"].as_str().map(str::to_string))
        .collect()
}

fn commands(hooks: &Value, event: &str) -> Vec<String> {
    commands_where(hooks, event, |_| true)
}

fn every_command(hooks: &Value) -> Vec<String> {
    let events: Vec<String> = hooks
        .as_object()
        .expect("hooks object")
        .keys()
        .cloned()
        .collect();
    events
        .iter()
        .flat_map(|event| commands(hooks, event))
        .collect()
}

fn count_ending(commands: &[String], suffix: &str) -> usize {
    commands
        .iter()
        .filter(|command| command.ends_with(suffix))
        .count()
}

fn assert_no_retired(hooks: &Value) {
    for command in every_command(hooks) {
        for retired in RETIRED_NAMES {
            assert!(
                !command.contains(retired),
                "retired registration left: {command}"
            );
        }
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read json file")).expect("parse json file")
}

/// A Codex root whose `hooks.json` holds user handlers beside the stale loom
/// registrations an earlier install wrote; `extra_post` adds a user
/// `PostToolUse` rule.
fn codex_root(root: &Path, extra_post: bool) -> PathBuf {
    let codex = root.join("codex");
    let loom_dir = codex.join("hooks/loom");
    let trigger = format!("{}/skill-trigger.sh --codex", loom_dir.display());
    let post = format!("{}/codex-apply-patch.sh post", loom_dir.display());
    let mut post_rules = vec![rule(Some("^apply_patch$"), &[&post])];
    if extra_post {
        post_rules.push(rule(Some("^Write$"), &["/opt/team/after.sh"]));
    }
    let config = json!({"hooks": {
        "PreToolUse": [rule(Some("^Bash$"), &["/custom/check.sh"])],
        "UserPromptSubmit": [rule(None, &[&trigger, "/custom/prompt.sh"])],
        "PostToolUse": post_rules,
    }});
    fs::create_dir_all(&codex).expect("create codex root");
    fs::write(codex.join("hooks.json"), config.to_string()).expect("write hooks.json");
    codex
}

fn assert_codex_registrations(hooks: &Value) {
    assert_no_retired(hooks);
    let all = every_command(hooks);
    assert_eq!(
        all.iter().filter(|c| *c == "/custom/check.sh").count(),
        1,
        "{all:?}"
    );
    assert_eq!(
        all.iter().filter(|c| *c == "/custom/prompt.sh").count(),
        1,
        "{all:?}"
    );
    let prompt = commands(hooks, "UserPromptSubmit");
    assert_eq!(
        count_ending(&prompt, "/skill-trigger.sh --codex"),
        1,
        "{prompt:?}"
    );
    assert_eq!(
        count_ending(&prompt, "/user-prompt-context.sh"),
        1,
        "{prompt:?}"
    );
    let bash = commands_where(hooks, "PreToolUse", |m| m == Some("^Bash$"));
    let loom_bash = bash.iter().filter(|c| *c != "/custom/check.sh").count();
    assert_eq!(loom_bash, 7, "the seven Bash handlers: {bash:?}");
    let patch = commands_where(hooks, "PreToolUse", |m| m == Some("^apply_patch$"));
    assert_eq!(patch.len(), 2, "{patch:?}");
    assert_eq!(
        count_ending(&patch, "/codex-apply-patch.sh pre"),
        1,
        "{patch:?}"
    );
    assert_eq!(
        count_ending(&patch, "/no-preexisting-failures.sh"),
        1,
        "{patch:?}"
    );
}

/// Contract `retired-registrations-leave-on-install`, the test loom runs.
#[test]
fn retired_registrations_leave_on_install() {
    codex_install_drops_retired_registrations_and_keeps_user_handlers();
    codex_post_tool_use_key_stays_for_a_user_rule();
    claude_install_drops_retired_stop_registrations_only();
}

fn codex_install_drops_retired_registrations_and_keeps_user_handlers() {
    let (_dir, root) = canonical_temp();
    let codex = codex_root(&root, false);
    install_codex_hooks_to(&codex).expect("install codex hooks");
    let first = fs::read(codex.join("hooks.json")).expect("read hooks.json");
    let config: Value = serde_json::from_slice(&first).expect("parse hooks.json");
    assert_codex_registrations(&config["hooks"]);
    assert!(
        config["hooks"].get("PostToolUse").is_none(),
        "an emptied PostToolUse key stays: {}",
        config["hooks"]
    );

    install_codex_hooks_to(&codex).expect("reinstall codex hooks");
    let second = fs::read(codex.join("hooks.json")).expect("reread hooks.json");
    assert_eq!(
        first, second,
        "a second install must leave hooks.json byte-identical"
    );
}

fn codex_post_tool_use_key_stays_for_a_user_rule() {
    let (_dir, root) = canonical_temp();
    let codex = codex_root(&root, true);
    install_codex_hooks_to(&codex).expect("install codex hooks");
    let config = read_json(&codex.join("hooks.json"));
    assert_codex_registrations(&config["hooks"]);
    let post = config["hooks"]["PostToolUse"]
        .as_array()
        .expect("PostToolUse kept");
    assert_eq!(post.len(), 1, "only the user's rule stays: {post:?}");
    assert_eq!(post[0]["matcher"], "^Write$");
    assert_eq!(
        commands(&config["hooks"], "PostToolUse"),
        vec!["/opt/team/after.sh"]
    );
}

fn claude_install_drops_retired_stop_registrations_only() {
    let (_dir, root) = canonical_temp();
    let repo = root.join("repo");
    let owned = claude_hooks_dir_text();
    let stale = json!({"hooks": {
        "Stop": [
            rule(None, &[&format!("{owned}/commit-guard.sh")]),
            rule(None, &[&format!("{owned}/learning-validator.sh")]),
            rule(None, &["/usr/local/bin/mine.sh"]),
        ],
        "UserPromptSubmit": [rule(None, &[&format!("{owned}/skill-trigger.sh")])],
    }});
    fs::create_dir_all(repo.join(".claude")).expect("create .claude");
    fs::write(repo.join(".claude/settings.local.json"), stale.to_string()).expect("write settings");

    ensure_loom_permissions_to(&repo, Some(&root.join("hooks"))).expect("ensure permissions");
    let hooks = read_json(&repo.join(".claude/settings.local.json"))["hooks"].clone();
    assert_no_retired(&hooks);
    let stop = commands(&hooks, "Stop");
    assert_eq!(
        stop.len(),
        2,
        "loom-relay-stop.sh and the user's handler: {stop:?}"
    );
    assert_eq!(count_ending(&stop, "/loom-relay-stop.sh"), 1, "{stop:?}");
    assert_eq!(
        stop.iter()
            .filter(|c| *c == "/usr/local/bin/mine.sh")
            .count(),
        1
    );
    let prompt = commands(&hooks, "UserPromptSubmit");
    assert_eq!(count_ending(&prompt, "/skill-trigger.sh"), 1, "{prompt:?}");
    assert_eq!(
        count_ending(&prompt, "/user-prompt-context.sh"),
        1,
        "{prompt:?}"
    );
}

/// Name to (kind, content or link target) for every entry of `dir`.
fn snapshot(dir: &Path) -> BTreeMap<String, (String, Vec<u8>)> {
    let mut entries = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("list hooks dir") {
        let path = entry.expect("dir entry").path();
        let meta = fs::symlink_metadata(&path).expect("entry metadata");
        let value = if meta.file_type().is_symlink() {
            let target = fs::read_link(&path).expect("read link");
            (
                "link".to_string(),
                target.into_os_string().into_encoded_bytes(),
            )
        } else if meta.is_dir() {
            ("dir".to_string(), Vec::new())
        } else {
            ("file".to_string(), fs::read(&path).expect("read file"))
        };
        let name = path
            .file_name()
            .expect("entry name")
            .to_string_lossy()
            .into_owned();
        entries.insert(name, value);
    }
    entries
}

fn assert_shipped_scripts_installed(hooks: &Path) {
    assert!(
        hooks.join("skill-trigger.sh").is_file(),
        "skill-trigger.sh is shipped"
    );
    for (name, content) in LOOM_HOOKS {
        let path = hooks.join(name);
        assert_eq!(
            fs::read_to_string(&path).expect("shipped script"),
            *content,
            "{name}"
        );
        let mode = fs::metadata(&path)
            .expect("script metadata")
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "{name} is not executable");
    }
}

/// Second-install count of a directory that never held a retired file.
fn control_reinstall_count(root: &Path) -> usize {
    let control = root.join("control/hooks/loom");
    install_loom_hooks_to(&control).expect("install control");
    install_loom_hooks_to(&control).expect("reinstall control")
}

/// Files in the hooks directory that are not loom's to remove: the live
/// keyword index and the user's own files.
const USER_FILES: [(&str, &str); 3] = [
    ("skill-keywords.json", "{\"docker\": [\"loom-docker\"]}\n"),
    ("my-hook.sh", "#!/bin/sh\necho mine\n"),
    ("notes.txt", "my notes\n"),
];

/// `commit-guard.sh` as a regular file, `learning-validator.sh` as a symlink
/// to `target` outside the directory, and [`USER_FILES`].
fn seed_hooks_dir(hooks: &Path, target: &Path) {
    fs::create_dir_all(hooks).expect("create hooks dir");
    fs::create_dir_all(target.parent().expect("target parent")).expect("create outside dir");
    fs::write(target, "link target content\n").expect("write link target");
    fs::write(hooks.join("commit-guard.sh"), "#!/bin/sh\nexit 0\n").expect("write stale script");
    symlink(target, hooks.join("learning-validator.sh")).expect("symlink stale script");
    for (name, content) in USER_FILES {
        fs::write(hooks.join(name), content).expect("write user file");
    }
}

/// Contract `retired-hook-files-are-pruned-and-only-those`, the test loom runs.
#[test]
fn retired_hook_files_are_pruned_and_only_those() {
    install_prunes_the_retired_files_and_nothing_else();
    install_leaves_a_directory_with_a_retired_name();
}

fn install_prunes_the_retired_files_and_nothing_else() {
    let (_dir, root) = canonical_temp();
    let hooks = root.join("a/hooks/loom");
    let target = root.join("outside/target.txt");
    seed_hooks_dir(&hooks, &target);

    assert_eq!(
        install_loom_hooks_to(&hooks).expect("install"),
        LOOM_HOOKS.len()
    );
    for retired in ["commit-guard.sh", "learning-validator.sh"] {
        assert!(
            fs::symlink_metadata(hooks.join(retired)).is_err(),
            "{retired} left"
        );
    }
    assert_eq!(
        fs::read_to_string(&target).expect("target kept"),
        "link target content\n"
    );
    for (name, content) in USER_FILES {
        assert_eq!(
            fs::read_to_string(hooks.join(name)).expect("user file"),
            content,
            "{name}"
        );
    }
    assert_shipped_scripts_installed(&hooks);

    let before = snapshot(&hooks);
    let again = install_loom_hooks_to(&hooks).expect("reinstall");
    assert_eq!(
        again,
        control_reinstall_count(&root),
        "the prune changed the count"
    );
    assert_eq!(
        snapshot(&hooks),
        before,
        "a second install changed the directory"
    );
}

fn install_leaves_a_directory_with_a_retired_name() {
    let (_dir, root) = canonical_temp();
    let hooks = root.join("b/hooks/loom");
    let kept = hooks.join("commit-guard.sh");
    fs::create_dir_all(&kept).expect("create directory with a retired name");
    fs::write(kept.join("keep.txt"), "keep\n").expect("write keep.txt");

    install_loom_hooks_to(&hooks).expect("install beside a directory with a retired name");
    assert!(fs::symlink_metadata(&kept)
        .expect("directory kept")
        .is_dir());
    assert_eq!(
        fs::read_to_string(kept.join("keep.txt")).expect("keep.txt"),
        "keep\n"
    );
    assert_shipped_scripts_installed(&hooks);
}

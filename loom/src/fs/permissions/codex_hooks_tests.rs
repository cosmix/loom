use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::{codex_hooks_need_install_in, install_codex_hooks_to, install_with, BASH_HOOKS};
use crate::fs::permissions::constants::LOOM_HOOKS;

const LOOM_BIN: &str = "/opt/loom/bin/loom";

/// The seven Bash handlers, in order, under the Codex root `codex_dir`.
fn expected_bash_handlers(codex_dir: &Path) -> Value {
    let guard =
        |name: &str| json!({"type": "command", "command": format!("{LOOM_BIN} hook run {name}")});
    let advisory = codex_dir.join("hooks/loom/no-preexisting-failures.sh");
    json!([
        guard("prefer-modern-tools"),
        guard("commit-filter"),
        guard("git-add-guard"),
        guard("worktree-isolation"),
        {"type": "command", "command": advisory.to_str().unwrap()},
        guard("poll-guard"),
        guard("sensitive-files"),
    ])
}

fn read_config(codex_dir: &Path) -> Value {
    serde_json::from_slice(&fs::read(codex_dir.join("hooks.json")).unwrap()).unwrap()
}

#[test]
fn install_writes_assets_and_codex_native_config() {
    let temp = TempDir::new().unwrap();
    assert!(codex_hooks_need_install_in(temp.path()));
    let count = install_codex_hooks_to(temp.path()).unwrap();

    assert_eq!(count, LOOM_HOOKS.len());
    let bridge = temp.path().join("hooks/loom/codex-apply-patch.sh");
    assert_eq!(
        fs::metadata(bridge).unwrap().permissions().mode() & 0o777,
        0o755
    );

    let config: Value =
        serde_json::from_slice(&fs::read(temp.path().join("hooks.json")).unwrap()).unwrap();
    assert_eq!(config["hooks"]["SessionStart"].as_array().unwrap().len(), 1);
    assert_eq!(
        config["hooks"]["UserPromptSubmit"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(config["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
    let bash = &config["hooks"]["PreToolUse"][0];
    assert_eq!(bash["matcher"], "^Bash$");
    assert_eq!(bash["hooks"].as_array().unwrap().len(), BASH_HOOKS.len());
    assert!(config["hooks"].get("PostToolUse").is_none());
    assert!(!codex_hooks_need_install_in(temp.path()));
}

/// The rule an earlier install wrote for `codex-apply-patch.sh post`.
fn stale_post_rule(codex_dir: &Path) -> Value {
    let script = codex_dir.join("hooks/loom/codex-apply-patch.sh");
    let command = format!("{} post", script.display());
    json!({"matcher": "^apply_patch$", "hooks": [{"type": "command", "command": command}]})
}

fn install_over(codex_dir: &Path, config: Value) -> Value {
    fs::write(codex_dir.join("hooks.json"), config.to_string()).unwrap();
    install_codex_hooks_to(codex_dir).unwrap();
    read_config(codex_dir)
}

#[test]
fn reinstall_drops_the_stale_post_tool_use_key() {
    let temp = TempDir::new().unwrap();
    let config = json!({"hooks": {"PostToolUse": [stale_post_rule(temp.path())]}});

    let installed = install_over(temp.path(), config);

    assert!(installed["hooks"].get("PostToolUse").is_none());
    assert!(!codex_hooks_need_install_in(temp.path()));
}

/// Only a key that install itself emptied is dropped.
#[test]
fn reinstall_leaves_an_already_empty_post_tool_use_key() {
    let temp = TempDir::new().unwrap();

    let installed = install_over(temp.path(), json!({"hooks": {"PostToolUse": []}}));

    assert_eq!(installed["hooks"]["PostToolUse"], json!([]));
}

#[test]
fn reinstall_keeps_a_users_post_tool_use_rule_beside_the_stale_one() {
    let temp = TempDir::new().unwrap();
    let user = json!({"hooks": [{"type": "command", "command": "/opt/team/after.sh"}]});
    let config = json!({"hooks": {"PostToolUse": [stale_post_rule(temp.path()), user.clone()]}});

    let installed = install_over(temp.path(), config);

    assert_eq!(installed["hooks"]["PostToolUse"], json!([user]));
}

#[test]
fn codex_prompt_registers_skill_detection_with_native_rendering() {
    let temp = TempDir::new().unwrap();
    install_codex_hooks_to(temp.path()).unwrap();
    let config: Value =
        serde_json::from_slice(&fs::read(temp.path().join("hooks.json")).unwrap()).unwrap();
    let commands = config["hooks"]["UserPromptSubmit"][0]["hooks"]
        .as_array()
        .unwrap();
    assert!(commands.iter().any(|hook| hook["command"]
        .as_str()
        .unwrap()
        .ends_with("skill-trigger.sh --codex")));
    assert!(commands.iter().any(|hook| hook["command"]
        .as_str()
        .unwrap()
        .ends_with("user-prompt-context.sh")));
}

#[test]
fn reinstall_replaces_loom_rules_and_preserves_user_hooks() {
    let temp = TempDir::new().unwrap();
    let config = json!({
        "description": "operator owned",
        "hooks": {
            "PreToolUse": [
                {"matcher": "Bash", "hooks": [{"type": "command", "command": "/custom/check.sh"}]},
                {"matcher": "Bash", "hooks": [{"type": "command", "command": format!("{}/hooks/loom/old.sh", temp.path().display())}]}
            ],
            "Stop": [{"hooks": [{"type": "command", "command": "/custom/stop.sh"}]}]
        }
    });
    fs::write(
        temp.path().join("hooks.json"),
        serde_json::to_vec_pretty(&config).unwrap(),
    )
    .unwrap();

    install_codex_hooks_to(temp.path()).unwrap();
    install_codex_hooks_to(temp.path()).unwrap();

    let installed: Value =
        serde_json::from_slice(&fs::read(temp.path().join("hooks.json")).unwrap()).unwrap();
    assert_eq!(installed["description"], "operator owned");
    let pre = installed["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(
        pre.iter()
            .filter(|rule| rule.to_string().contains("/custom/check.sh"))
            .count(),
        1
    );
    assert_eq!(pre.len(), 3);
    assert_eq!(installed["hooks"]["Stop"], config["hooks"]["Stop"]);
}

#[test]
fn malformed_user_config_is_never_replaced() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("hooks.json");
    fs::write(&path, "{ definitely not json").unwrap();

    let error = install_codex_hooks_to(temp.path()).unwrap_err();

    assert!(error.to_string().contains("Refusing to replace malformed"));
    assert_eq!(fs::read_to_string(path).unwrap(), "{ definitely not json");
}

#[test]
fn mixed_handlers_and_commands_mentioning_install_path_survive() {
    let temp = TempDir::new().unwrap();
    let dir = temp.path().join("hooks/loom");
    let mixed = json!({"matcher":"^Bash$", "timeout":17, "hooks":[
        {"command": format!("{}/old.sh", dir.display())},
        {"command": format!("/custom/check.sh {}/argument", dir.display())}
    ]});
    let mut root = json!({"hooks":{"PreToolUse":[mixed]}})
        .as_object()
        .unwrap()
        .clone();
    let loom_bin = Path::new(LOOM_BIN);
    super::merge_hooks(&mut root, &dir, loom_bin).unwrap();
    let once = root.clone();
    super::merge_hooks(&mut root, &dir, loom_bin).unwrap();
    assert_eq!(root, once);
    assert_eq!(root["hooks"]["PreToolUse"][0]["timeout"], 17);
    assert_eq!(
        root["hooks"]["PreToolUse"][0]["hooks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(root["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .starts_with("/custom/"));
}

#[test]
fn a_repeat_install_keeps_the_user_hook_once_and_writes_the_same_bytes() {
    let temp = TempDir::new().unwrap();
    let user =
        json!({"matcher": "Bash", "hooks": [{"type": "command", "command": "/custom/check.sh"}]});
    let config = json!({"hooks": {"PreToolUse": [user.clone()]}});
    fs::write(temp.path().join("hooks.json"), config.to_string()).unwrap();

    install_with(temp.path(), Path::new(LOOM_BIN)).unwrap();
    let first = fs::read(temp.path().join("hooks.json")).unwrap();
    install_with(temp.path(), Path::new(LOOM_BIN)).unwrap();

    assert_eq!(fs::read(temp.path().join("hooks.json")).unwrap(), first);
    let pre = read_config(temp.path())["hooks"]["PreToolUse"].clone();
    assert_eq!(pre.as_array().unwrap().len(), 3, "{pre}");
    assert_eq!(pre[0], user);
    assert_eq!(pre[1]["hooks"], expected_bash_handlers(temp.path()));
}

#[test]
fn a_patch_is_judged_by_the_sensitive_files_guard() {
    let temp = TempDir::new().unwrap();

    install_with(temp.path(), Path::new(LOOM_BIN)).unwrap();

    let rule = read_config(temp.path())["hooks"]["PreToolUse"][1].clone();
    assert_eq!(rule["matcher"], "^apply_patch$");
    let command = format!("{LOOM_BIN} hook run sensitive-files");
    assert_eq!(rule["hooks"].as_array().unwrap().len(), 3);
    assert_eq!(
        rule["hooks"][2],
        json!({"type": "command", "command": command})
    );
}

#[test]
fn the_script_registrations_of_the_ported_guards_are_replaced() {
    let temp = TempDir::new().unwrap();
    let hooks_dir = temp.path().join("hooks/loom");
    let handlers: Vec<Value> = [
        "prefer-modern-tools",
        "commit-filter",
        "subagent-verify-guard",
        "git-add-guard",
        "worktree-isolation",
        "no-preexisting-failures",
        "poll-guard",
    ]
    .iter()
    .map(|name| {
        let script = hooks_dir.join(format!("{name}.sh"));
        json!({"type": "command", "command": script.to_str().unwrap()})
    })
    .collect();
    let config = json!({"hooks": {"PreToolUse": [{"matcher": "^Bash$", "hooks": handlers}]}});
    fs::write(temp.path().join("hooks.json"), config.to_string()).unwrap();

    install_with(temp.path(), Path::new(LOOM_BIN)).unwrap();

    let pre = read_config(temp.path())["hooks"]["PreToolUse"].clone();
    assert_eq!(pre.as_array().unwrap().len(), 2, "{pre}");
    assert_eq!(pre[0]["hooks"], expected_bash_handlers(temp.path()));
}

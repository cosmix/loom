use std::fs;
use std::os::unix::fs::{symlink, MetadataExt};
use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::{
    agy_hooks_dir, agy_hooks_need_install_in, agy_present, hooks_file, install_agy_hooks_to,
    install_with, AGY_HOOK_SUMMARY, COMMAND_GUARDS, CONTEXT, GUARD_TIMEOUT, SENSITIVE_FILES,
    SHELL_GUARDS,
};

const LOOM_BIN: &str = "/opt/loom/bin/loom";

fn read(gemini_dir: &Path) -> Value {
    serde_json::from_slice(&fs::read(hooks_file(gemini_dir)).unwrap()).unwrap()
}

fn seed(gemini_dir: &Path, body: &str) {
    fs::create_dir_all(gemini_dir.join("config")).unwrap();
    fs::write(hooks_file(gemini_dir), body).unwrap();
}

fn command(config: &Value) -> &str {
    config[SENSITIVE_FILES]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
}

fn guard_handler(name: &str) -> Value {
    json!({
        "type": "command",
        "command": format!("{LOOM_BIN} hook run {name} --agy"),
        "timeout": 10
    })
}

fn context_handler(event: &str) -> Value {
    json!({"type": "command", "command": format!("{LOOM_BIN} hook agy {event}"), "timeout": 30})
}

#[test]
fn fresh_install_writes_the_registrations() {
    let temp = TempDir::new().unwrap();
    assert!(agy_hooks_need_install_in(temp.path()));

    install_with(temp.path(), Path::new(LOOM_BIN)).unwrap();

    let shell: Vec<Value> = COMMAND_GUARDS
        .iter()
        .map(|name| guard_handler(name))
        .collect();
    let expected = json!({
        "loom-sensitive-files": {"PreToolUse": [
            {"matcher": "*", "hooks": [guard_handler("sensitive-files")]}
        ]},
        "loom-shell-guards": {"PreToolUse": [{"matcher": "run_command", "hooks": shell}]},
        "loom-context": {
            "SessionStart": [context_handler("session-start")],
            "PreInvocation": [context_handler("pre-invocation")]
        }
    });
    assert_eq!(read(temp.path()), expected);
}

/// agy lets the call run when a hook outlives its timeout, so the guard has to
/// refuse first, with time to spare for starting up and writing the answer.
#[test]
fn the_guard_refuses_before_agy_gives_up_on_it() {
    let deadline = crate::hooks::guard::entry::AGY_DEADLINE;
    assert!(deadline + Duration::from_secs(2) <= Duration::from_secs(GUARD_TIMEOUT));
}

#[test]
fn every_registered_guard_answers_agy_and_is_reported() {
    for name in COMMAND_GUARDS.iter().chain(&["sensitive-files"]) {
        assert!(crate::hooks::guard::entry::speaks_agy(name), "{name}");
        assert!(AGY_HOOK_SUMMARY.contains(name), "{name}");
    }
    assert_eq!(
        COMMAND_GUARDS.len() + 1,
        crate::hooks::guard::entry::AGY_GUARDS.len()
    );
}

#[test]
fn a_retired_loom_entry_is_removed_and_a_users_loom_entry_kept() {
    let temp = TempDir::new().unwrap();
    let run = |line: &str| json!({"type": "command", "command": line});
    let guard = run("/old/loom hook run retired --agy");
    let context = run("'/opt/my tools/loom' hook agy session-start");
    let retired = json!({
        "enabled": false,
        "PreToolUse": [{"matcher": "*", "hooks": [guard]}],
        "SessionStart": [context]
    });
    let kept = [
        ("loom-notify", json!({"Stop": [run("notify-send done")]})),
        (
            "loom-mixed",
            json!({"Stop": [guard, run("notify-send done")]}),
        ),
        ("loom-empty", json!({"Stop": []})),
        ("loom-other", json!({"Stop": [run("/bin/loom status")]})),
        (
            "loom-chained",
            json!({"Stop": [run("/bin/loom hook agy x; rm y")]}),
        ),
        ("looming", json!({"Stop": [guard]})),
    ];
    let mut seeded = json!({ "loom-retired": retired });
    for (name, entry) in &kept {
        seeded[name] = entry.clone();
    }
    seed(temp.path(), &seeded.to_string());

    install_with(temp.path(), Path::new(LOOM_BIN)).unwrap();

    let config = read(temp.path());
    assert!(config.get("loom-retired").is_none());
    for (name, entry) in &kept {
        assert_eq!(&config[name], entry, "{name}");
    }
}

#[test]
fn each_entry_keeps_its_own_off_switch() {
    let temp = TempDir::new().unwrap();
    install_agy_hooks_to(temp.path()).unwrap();
    let mut config = read(temp.path());
    config[CONTEXT]["enabled"] = json!(false);
    seed(temp.path(), &config.to_string());

    install_agy_hooks_to(temp.path()).unwrap();

    let config = read(temp.path());
    assert_eq!(config[CONTEXT]["enabled"], json!(false));
    for name in [SENSITIVE_FILES, SHELL_GUARDS] {
        assert!(config[name].get("enabled").is_none(), "{name}");
    }
}

#[test]
fn scripts_are_installed_and_a_missing_one_is_drift() {
    let temp = TempDir::new().unwrap();
    let install = install_agy_hooks_to(temp.path()).unwrap();
    let dir = agy_hooks_dir(temp.path());
    for script in [
        "knowledge-orient.sh",
        "user-prompt-context.sh",
        "skill-trigger.sh",
    ] {
        assert!(dir.join(script).is_file(), "{script}");
    }
    assert!(install.scripts > 0);
    assert!(!agy_hooks_need_install_in(temp.path()));

    fs::remove_file(dir.join("knowledge-orient.sh")).unwrap();

    assert!(agy_hooks_need_install_in(temp.path()));
}

#[test]
fn merge_preserves_foreign_hooks() {
    let temp = TempDir::new().unwrap();
    let foreign = json!({"enabled": false, "Stop": [{"type": "command", "command": "mine"}]});
    seed(temp.path(), &json!({"mine": foreign}).to_string());

    install_agy_hooks_to(temp.path()).unwrap();

    let config = read(temp.path());
    assert_eq!(config["mine"], foreign);
    assert!(config[SENSITIVE_FILES]["PreToolUse"].is_array());
    assert!(!agy_hooks_need_install_in(temp.path()));
}

#[test]
fn reinstall_does_not_rewrite_the_file() {
    let temp = TempDir::new().unwrap();
    let path = install_agy_hooks_to(temp.path()).unwrap().hooks_file;
    let (bytes, inode) = (fs::read(&path).unwrap(), fs::metadata(&path).unwrap().ino());

    install_agy_hooks_to(temp.path()).unwrap();

    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
}

#[test]
fn a_stale_binary_path_is_drift_and_gets_repaired() {
    let temp = TempDir::new().unwrap();
    install_with(temp.path(), Path::new("/old/loom")).unwrap();
    assert!(agy_hooks_need_install_in(temp.path()));

    install_agy_hooks_to(temp.path()).unwrap();

    assert!(!command(&read(temp.path())).starts_with("/old/loom"));
    assert!(!agy_hooks_need_install_in(temp.path()));
}

#[test]
fn a_disabled_entry_stays_disabled_and_is_not_drift() {
    let temp = TempDir::new().unwrap();
    install_agy_hooks_to(temp.path()).unwrap();
    let mut config = read(temp.path());
    config[SENSITIVE_FILES]["enabled"] = json!(false);
    seed(temp.path(), &config.to_string());
    assert!(!agy_hooks_need_install_in(temp.path()));

    install_with(temp.path(), Path::new(LOOM_BIN)).unwrap();

    let config = read(temp.path());
    assert_eq!(config[SENSITIVE_FILES]["enabled"], json!(false));
    assert!(command(&config).starts_with(LOOM_BIN));
}

#[test]
fn a_malformed_file_is_refused_and_left_unchanged() {
    for body in ["{not json", "[]"] {
        let temp = TempDir::new().unwrap();
        seed(temp.path(), body);

        assert!(agy_hooks_need_install_in(temp.path()));
        install_agy_hooks_to(temp.path()).unwrap_err();

        assert_eq!(fs::read_to_string(hooks_file(temp.path())).unwrap(), body);
    }
}

#[test]
fn a_dangling_symlink_is_refused() {
    let temp = TempDir::new().unwrap();
    let target = temp.path().join("missing.json");
    fs::create_dir_all(temp.path().join("config")).unwrap();
    symlink(&target, hooks_file(temp.path())).unwrap();

    let error = install_agy_hooks_to(temp.path()).unwrap_err();

    assert!(error.to_string().contains("symlink"), "{error}");
    assert!(!target.exists());
}

#[test]
fn a_live_symlink_is_written_through() {
    let temp = TempDir::new().unwrap();
    let target = temp.path().join("dotfiles.json");
    fs::write(&target, "{}").unwrap();
    fs::create_dir_all(temp.path().join("config")).unwrap();
    symlink(&target, hooks_file(temp.path())).unwrap();

    install_agy_hooks_to(temp.path()).unwrap();

    assert!(fs::symlink_metadata(hooks_file(temp.path()))
        .unwrap()
        .is_symlink());
    assert!(fs::read_to_string(&target)
        .unwrap()
        .contains(SENSITIVE_FILES));
}

#[test]
fn a_binary_path_with_a_space_is_escaped() {
    let temp = TempDir::new().unwrap();
    install_with(temp.path(), Path::new("/opt/my tools/loom")).unwrap();

    assert_eq!(
        command(&read(temp.path())),
        "'/opt/my tools/loom' hook run sensitive-files --agy"
    );
}

#[test]
fn agy_is_present_with_the_cli_or_its_own_directory() {
    let temp = TempDir::new().unwrap();
    assert!(!agy_present(temp.path(), false));
    assert!(agy_present(temp.path(), true));
    // `install-assets` creates `config` on a host without agy.
    fs::create_dir_all(temp.path().join("config")).unwrap();
    assert!(!agy_present(temp.path(), false));
    fs::create_dir_all(temp.path().join("antigravity-cli")).unwrap();
    assert!(agy_present(temp.path(), false));
}

//! Tests for the global hook registrations and loom-hook recognition.

use super::*;

#[test]
fn test_worktree_file_guard_registered_for_every_file_tool() {
    let config = loom_hooks_config().unwrap();
    let pre_tool_use = config
        .get("PreToolUse")
        .expect("PreToolUse must exist")
        .as_array()
        .expect("PreToolUse must be an array");

    // Collect all (matcher, command) pairs from PreToolUse
    let entries: Vec<(String, String)> = pre_tool_use
        .iter()
        .filter_map(|entry| {
            let matcher = entry.get("matcher")?.as_str()?.to_string();
            let command = entry
                .get("hooks")?
                .as_array()?
                .first()?
                .get("command")?
                .as_str()?
                .to_string();
            Some((matcher, command))
        })
        .collect();

    // One canonical guard owns every file-tool path decision. MultiEdit is
    // a distinct matcher from Edit, so it needs its own registration.
    for tool in ["Read", "Write", "Edit", "MultiEdit", "Glob", "Grep"] {
        let found = entries.iter().any(|(matcher, command)| {
            matcher == tool && command.contains("worktree-file-guard.sh")
        });
        assert!(
            found,
            "worktree-file-guard.sh not registered as PreToolUse hook for matcher '{tool}'"
        );
    }
}

#[test]
fn test_plans_path_guard_registered_for_every_write_tool() {
    let config = loom_hooks_config().unwrap();
    let pre_tool_use = config
        .get("PreToolUse")
        .expect("PreToolUse must exist")
        .as_array()
        .expect("PreToolUse must be an array");

    for tool in ["Write", "Edit", "MultiEdit"] {
        let found = pre_tool_use.iter().any(|entry| {
            let matcher = entry.get("matcher").and_then(|m| m.as_str());
            let command = entry
                .get("hooks")
                .and_then(|h| h.as_array())
                .and_then(|arr| arr.first())
                .and_then(|h| h.get("command"))
                .and_then(|c| c.as_str());
            matcher == Some(tool) && command.is_some_and(|c| c.contains("plans-path-guard.sh"))
        });
        assert!(
            found,
            "plans-path-guard.sh not registered as PreToolUse hook for matcher '{tool}'"
        );
    }
}

#[test]
fn test_completion_control_hook_registered_before_bash_only() {
    let config = loom_hooks_config().unwrap();
    for (phase, expected) in [("PreToolUse", 1), ("PostToolUse", 0)] {
        let entries = config[phase].as_array().unwrap();
        let matches: Vec<_> = entries
            .iter()
            .filter(|entry| {
                entry["hooks"][0]["command"]
                    .as_str()
                    .is_some_and(|command| command.ends_with(" hook run loom-control-complete"))
            })
            .collect();
        assert_eq!(
            matches.len(),
            expected,
            "unexpected {phase} registration count"
        );
        if let Some(entry) = matches.first() {
            assert_eq!(entry["matcher"], "Bash");
        }
    }
}

fn home() -> Option<&'static std::path::Path> {
    Some(std::path::Path::new("/home/op"))
}

/// A `~/.claude` symlinked into a dotfiles tree resolves the hooks directory
/// to its target; a command spelled through that target is still loom's.
#[test]
fn a_command_under_the_resolved_hooks_dir_is_a_loom_hook() {
    let dir = std::path::Path::new("/srv/dotfiles/claude/hooks/loom");
    assert!(is_loom_hook_in(
        "/srv/dotfiles/claude/hooks/loom/commit-guard.sh",
        Some(dir),
        home()
    ));
    assert!(!is_loom_hook_in(
        "/srv/dotfiles/claude/hooks/loom-extra/commit-guard.sh",
        Some(dir),
        home()
    ));
}

#[test]
fn default_spellings_match_and_a_foreign_hooks_loom_suffix_does_not() {
    let dir = Some(std::path::Path::new("/srv/dotfiles/claude/hooks/loom"));
    for default in [
        "~/.claude/hooks/loom/commit-guard.sh",
        "$HOME/.claude/hooks/loom/commit-guard.sh",
        "/home/op/.claude/hooks/loom/commit-guard.sh",
    ] {
        assert!(is_loom_hook_in(default, dir, home()), "{default}");
        assert!(is_loom_hook_in(default, None, home()), "{default}");
    }
    // A user's own tree that merely ends in `hooks/loom` is not loom's.
    assert!(!is_loom_hook_in(
        "/srv/tools/hooks/loom/mine.sh",
        dir,
        home()
    ));
    assert!(!is_loom_hook_in(
        "/srv/tools/hooks/loom/mine.sh",
        None,
        home()
    ));
}

/// A project-level `.claude/hooks/loom/` hook is the user's: matching it
/// anywhere in the command would have `remove_loom_hooks` delete it.
#[test]
fn a_project_level_claude_hooks_loom_script_is_the_users() {
    let dir = Some(std::path::Path::new("/home/op/.claude/hooks/loom"));
    for user_hook in [
        "/home/op/src/app/.claude/hooks/loom/format.sh",
        "./.claude/hooks/loom/format.sh",
        ".claude/hooks/loom/format.sh",
        "bash /srv/repo/.claude/hooks/loom/format.sh",
        "\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/loom/format.sh",
    ] {
        assert!(!is_loom_hook_in(user_hook, dir, home()), "{user_hook}");
        assert!(!is_loom_hook_in(user_hook, None, None), "{user_hook}");
    }
}

/// A script directly under `~/.claude/hooks/` belongs to the user even when
/// it shares a shipped hook's name.
#[test]
fn a_script_directly_under_claude_hooks_is_the_users() {
    for user_hook in [
        "commit-guard.sh",
        "ask-user-pre.sh",
        "ask-user-post.sh",
        "session-start.sh",
        "post-tool-use.sh",
        "pre-compact.sh",
        "_common.sh",
    ] {
        for prefix in [
            "~/.claude/hooks",
            "$HOME/.claude/hooks",
            "/home/op/.claude/hooks",
        ] {
            let command = format!("{prefix}/{user_hook}");
            assert!(!is_loom_hook_in(&command, None, home()), "{command}");
        }
    }
}

#[test]
fn reconciliation_keeps_a_users_script_named_like_a_shipped_hook() {
    let users = serde_json::json!([
        {"command": "~/.claude/hooks/session-start.sh"},
        {"command": "~/.claude/hooks/commit-guard.sh"}
    ]);
    let mut settings = serde_json::json!({"hooks": {"SessionStart": [
        {"matcher": "*", "hooks": users.clone()}
    ]}});
    let object = settings.as_object_mut().unwrap();

    configure_loom_hooks_with_dir(object, "/installed/loom").unwrap();

    assert_eq!(settings["hooks"]["SessionStart"][0]["hooks"], users);
}

/// A home directory with a space must register a command the shell runs as one
/// word, and that registration must be recognised on the next init.
#[test]
fn a_hooks_dir_with_shell_metacharacters_registers_one_runnable_word_once() {
    for name in ["my user", "o'brien", "a$b", "wow!", "a!b'c!"] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join(name).join(".claude/hooks/loom");
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("loom-relay-stop.sh");
        std::fs::write(&script, "#!/bin/sh\necho ran\n").unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let dir_text = dir.display().to_string();

        let mut settings = serde_json::json!({});
        let object = settings.as_object_mut().unwrap();
        configure_loom_hooks_with_dir(object, &dir_text).unwrap();
        let once = object.clone();
        configure_loom_hooks_with_dir(object, &dir_text).unwrap();
        assert_eq!(&once, object, "{name}: a second init appended handlers");

        let stop = settings["hooks"]["Stop"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert_eq!(
            extract_command_basename(stop),
            "loom-relay-stop.sh",
            "{name}"
        );
        assert!(is_loom_hook_in(stop, Some(&dir), None), "{name}");
        let ran = std::process::Command::new("sh")
            .args(["-c", stop])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&ran.stdout),
            "ran\n",
            "{name}: {stop}"
        );

        let drift = super::super::drift::hook_drift_for_dir(&settings, &dir_text);
        assert!(
            drift.missing.is_empty() && drift.obsolete.is_empty(),
            "{name}"
        );
    }
}

#[test]
fn the_unexpanded_default_dir_stays_unquoted_for_the_shell_to_expand() {
    let config = loom_hooks_config_for_dir("~/.claude/hooks/loom").unwrap();
    assert_eq!(
        config["Stop"][0]["hooks"][0]["command"],
        "~/.claude/hooks/loom/loom-relay-stop.sh"
    );
}

#[test]
fn a_retired_stop_registration_is_removed_and_other_handlers_stay() {
    let entry = |command: &str| serde_json::json!({"matcher": "*", "hooks": [{"type": "command", "command": command}]});
    let foreign = entry("/custom/stop.sh");
    let trigger = entry("/installed/loom/skill-trigger.sh");
    let mut settings = serde_json::json!({"hooks": {
        "Stop": [
            entry("/installed/loom/commit-guard.sh"),
            entry("/installed/loom/learning-validator.sh"),
            foreign.clone(),
        ],
        "UserPromptSubmit": [trigger.clone()],
    }});

    configure_loom_hooks_with_dir(settings.as_object_mut().unwrap(), "/installed/loom").unwrap();

    let stop = settings["hooks"]["Stop"].to_string();
    assert!(!stop.contains("commit-guard.sh"), "{stop}");
    assert!(!stop.contains("learning-validator.sh"), "{stop}");
    assert!(settings["hooks"]["Stop"]
        .as_array()
        .unwrap()
        .contains(&foreign));
    let prompt = settings["hooks"]["UserPromptSubmit"].as_array().unwrap();
    let triggers = prompt
        .iter()
        .filter(|rule| rule.to_string().contains("skill-trigger.sh"));
    assert_eq!(triggers.count(), 1, "{prompt:?}");
}

#[test]
#[serial_test::serial]
fn remove_loom_hooks_keeps_a_project_level_hook() {
    let home = tempfile::tempdir().unwrap();
    let _env = crate::assets::install::test_env::InstallRootsEnv::isolate(home.path());
    let entry = |command: &str| serde_json::json!({"matcher": "*", "hooks": [{"type": "command", "command": command}]});
    let user = entry("/srv/repo/.claude/hooks/loom/format.sh");
    let mut hooks = vec![entry("~/.claude/hooks/loom/commit-guard.sh"), user.clone()];

    remove_loom_hooks(&mut hooks);
    assert_eq!(hooks, vec![user]);
}

#[test]
fn reconciliation_preserves_user_handlers_and_distinct_registrations() {
    let mut settings = serde_json::json!({"hooks": {"PreToolUse": [
        {"matcher":"Bash", "extra": 42, "hooks":[
            {"command":"/custom/check.sh"}, {"command":"~/.claude/hooks/commit-guard.sh"},
            {"command":"~/.claude/hooks/custom.sh"}]},
        {"matcher":"Write", "hooks":[{"command":"/custom/check.sh"}]},
        {"matcher":"Bash", "hooks":[{"command":"/other/check.sh"}]}
    ]}});
    let object = settings.as_object_mut().unwrap();
    configure_loom_hooks_with_dir(object, "/installed/loom").unwrap();
    let first = serde_json::Value::Object(object.clone());
    configure_loom_hooks_with_dir(object, "/installed/loom").unwrap();
    assert_eq!(first, serde_json::Value::Object(object.clone()));
    let rules = settings["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(rules[0]["extra"], 42);
    assert_eq!(
        rules[0]["hooks"],
        serde_json::json!([
            {"command":"/custom/check.sh"},
            {"command":"~/.claude/hooks/commit-guard.sh"},
            {"command":"~/.claude/hooks/custom.sh"}
        ])
    );
    assert_eq!(rules[1]["matcher"], "Write");
    assert_eq!(rules[2]["hooks"][0]["command"], "/other/check.sh");
}

#[test]
fn a_guard_command_from_any_absolute_binary_is_a_loom_hook() {
    for command in [
        "/old/path/loom-x86_64 hook run commit-filter",
        "'/home/my user/bin/loom' hook run poll-guard",
        "'/home/o'\\''brien/bin/loom' hook run git-add-guard",
    ] {
        assert!(is_loom_hook_in(command, None, None), "{command}");
    }
    for command in [
        "/usr/bin/loom hook run something-else",
        "/usr/bin/loom hook run commit-filter extra",
        "/usr/bin/loom hook run commit-filter > /tmp/log",
        "/usr/bin/loom hook run commit-filter; /custom/check.sh",
        "loom hook run commit-filter",
    ] {
        assert!(!is_loom_hook_in(command, None, home()), "{command}");
    }
}

/// The real build names the running binary, and a second init must recognise
/// what the first wrote.
#[test]
fn configuring_twice_leaves_the_guard_registrations_unchanged() {
    let mut settings = serde_json::Map::new();
    configure_loom_hooks_with_dir(&mut settings, "/installed/loom").unwrap();
    let once = settings.clone();
    configure_loom_hooks_with_dir(&mut settings, "/installed/loom").unwrap();
    assert_eq!(once, settings);

    let binary = loom_bin::loom_binary().unwrap();
    let expected = config::loom_command(&binary, "hook run commit-filter");
    let registered = once["hooks"]["PreToolUse"].as_array().unwrap();
    let count = registered
        .iter()
        .filter(|rule| rule["hooks"][0]["command"] == expected.as_str())
        .count();
    assert_eq!(count, 1, "{expected}");
}

#[test]
fn an_unresolvable_loom_binary_registers_nothing() {
    for exe in [
        Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
        Ok(std::path::PathBuf::from("loom")),
    ] {
        let error = config::build_from("/installed/loom", exe).unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("cannot register the loom guards:"),
            "{error}"
        );
    }
}

#[test]
fn a_binary_missing_from_disk_registers_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("loom");
    let replaced = dir.path().join("loom (deleted)");
    for exe in [gone.clone(), replaced.clone()] {
        let error = config::build_from("/installed/loom", Ok(exe)).unwrap_err();
        let message = error.to_string();
        assert!(
            message.starts_with("cannot register the loom guards:"),
            "{error}"
        );
        assert!(message.contains("does not exist"), "{error}");
    }

    std::fs::write(&gone, "").unwrap();
    assert_eq!(loom_bin::resolve(Ok(replaced)).unwrap(), gone);
}

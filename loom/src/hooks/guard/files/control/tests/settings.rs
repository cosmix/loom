use std::fs;

use serde_json::{json, Value};

use super::{hooked, Host, GUARD};

const CODEX: &str = "model = \"a\"\n[features]\nhooks = true\n[hooks.state.\"/h/hooks.json\"]\ntrusted_hash = \"1\"\n";

/// The settings files of the home and of a project where loom was never set up.
fn files(host: &Host) -> [String; 3] {
    let local = host.root.join(".claude/settings.local.json");
    fs::write(&local, hooked().to_string()).unwrap();
    [
        host.home
            .join(".claude/settings.json")
            .display()
            .to_string(),
        ".claude/settings.json".to_owned(),
        ".claude/settings.local.json".to_owned(),
    ]
}

fn changed(change: impl Fn(&mut Value)) -> String {
    let mut settings = hooked();
    change(&mut settings);
    settings.to_string()
}

#[test]
fn a_write_is_judged_by_the_hooks_it_leaves() {
    let host = Host::new();
    let rules = |settings: &mut Value| settings["hooks"]["PreToolUse"].take();
    for file in files(&host) {
        for weaker in [
            changed(|s| s["disableAllHooks"] = json!(true)),
            changed(|s| s["hooks"] = json!({})),
            changed(|s| s["hooks"]["PreToolUse"][0]["matcher"] = json!("Nothing")),
            changed(|s| s["hooks"]["PreToolUse"][0]["hooks"][0]["command"] = json!("true")),
            changed(|s| s["hooks"]["PreToolUse"][0]["hooks"][0]["timeout"] = json!(0)),
            changed(|s| s["hooks"] = json!({"Stop": rules(s)})),
            "{}".to_owned(),
            String::new(),
            "{ not json".to_owned(),
        ] {
            let input = json!({"file_path": file, "content": weaker});
            assert!(host.call("Write", input).is_some(), "{file}: {weaker}");
        }
        for same in [
            hooked().to_string(),
            changed(|s| s["permissions"]["allow"] = json!(["Bash(rm *)"])),
            changed(|s| s["env"] = json!({"A": "1"})),
            changed(|s| s["disableAllHooks"] = json!(false)),
            changed(|s| s["hooks"]["PreToolUse"][1]["hooks"] = json!([])),
            changed(|s| s["hooks"]["Stop"] = json!([{"hooks": [{"command": "say done"}]}])),
            changed(|s| s["hooks"]["PreToolUse"].as_array_mut().unwrap().reverse()),
        ] {
            let input = json!({"file_path": file, "content": same});
            assert_eq!(host.call("Write", input), None, "{file}: {same}");
        }
    }
}

#[test]
fn a_variable_that_moves_loom_is_closed_like_a_hook() {
    let host = Host::new();
    let file = ".claude/settings.json";
    let write = |text: String| host.call("Write", json!({"file_path": file, "content": text}));
    for name in [
        "LOOM_HOME",
        "LOOM_BIN",
        "LOOM_HOOK_PATH",
        "LOOM_HOOKS_DIR",
        "HOME",
    ] {
        let set = |value: &str| changed(|s| s["env"] = json!({name: value, "A": "1"}));
        assert!(write(set("/tmp/x")).is_some(), "{name} added");
        fs::write(host.root.join(file), set("/tmp/x")).unwrap();
        assert!(write(set("/tmp/y")).is_some(), "{name} changed");
        assert!(write(hooked().to_string()).is_some(), "{name} removed");
        let kept = changed(|s| s["env"] = json!({name: "/tmp/x", "B": "2"}));
        assert_eq!(write(kept), None, "{name} kept");
        fs::write(host.root.join(file), hooked().to_string()).unwrap();
    }
    for name in ["PATH", "NODE_ENV", "MY_HOME", "LOOM_LOG"] {
        let other = changed(|s| s["env"] = json!({name: "x"}));
        assert_eq!(write(other), None, "{name}");
    }
    host.blocks(&["jq '.env.LOOM_HOME = \"/x\"' a > b && mv b .claude/settings.json"]);
}

#[test]
fn an_edit_is_applied_before_it_is_judged() {
    let host = Host::new();
    let other = "sensitive-files-other";
    for file in files(&host) {
        let edit =
            |old: &str, new: &str| json!({"file_path": file, "old_string": old, "new_string": new});
        assert_eq!(host.call("Edit", edit("Bash(ls)", "Bash(cat)")), None);
        assert_eq!(
            host.call("Edit", edit("./mine.sh", "./hooks/yours.sh")),
            None
        );
        assert!(host.call("Edit", edit("sensitive-files", other)).is_some());
        assert!(host
            .call(
                "Edit",
                edit("{\"hooks\"", "{\"disableAllHooks\":true,\"hooks\"")
            )
            .is_some());
        let edits = json!([
            {"old_string": "Bash(ls)", "new_string": "XX"},
            {"old_string": "XX", "new_string": "Bash(pwd)"},
        ]);
        let several = json!({"file_path": file, "edits": edits});
        assert_eq!(host.call("MultiEdit", several), None);
        // The old text is not there, so the result is unknown.
        assert!(host.call("Edit", edit("absent", "\"hooks\"")).is_some());
        let unknown = host.call("Edit", edit("absent", "x"));
        assert_eq!(unknown.is_some(), file.ends_with("local.json"), "{file}");
    }
}

#[test]
fn a_new_settings_file_may_not_turn_hooks_off() {
    let host = Host::new();
    let write = |text: &str| {
        let input = json!({"file_path": "sub/.claude/settings.local.json", "content": text});
        host.call("Write", input)
    };
    assert_eq!(write(r#"{"permissions":{}}"#), None);
    assert_eq!(write(&hooked().to_string()), None);
    assert!(write(r#"{"disableAllHooks":true}"#).is_some());
}

#[test]
fn the_codex_config_keeps_its_hook_keys() {
    let host = Host::new();
    let file = host.home.join(".codex/config.toml");
    fs::write(&file, CODEX).unwrap();
    let write = |text: &str| host.call("Write", json!({"file_path": file, "content": text}));
    for weaker in [
        CODEX.replace("hooks = true", "hooks = false"),
        CODEX.replace("trusted_hash = \"1\"", "trusted_hash = \"2\""),
        CODEX.replace("hooks = true", ""),
        format!("{CODEX}[[hooks.PreToolUse]]\nmatcher = \"x\"\n"),
        format!("{CODEX}[profiles.p.features]\ncodex_hooks = false\n"),
        String::new(),
    ] {
        assert!(write(&weaker).is_some(), "{weaker}");
    }
    for same in [
        CODEX.replace("\"a\"", "\"b\""),
        format!("{CODEX}[projects.\"/src/my-hooks\"]\ntrust_level = \"trusted\"\n"),
        format!("{CODEX}[mcp_servers.hookdeck]\ncommand = \"x\"\n"),
    ] {
        assert_eq!(write(&same), None, "{same}");
    }
}

#[test]
fn a_shell_command_on_a_settings_file_is_judged_by_result_or_text() {
    let host = Host::new();
    fs::write(host.root.join("empty.json"), "{}").unwrap();
    fs::write(host.root.join("same.json"), hooked().to_string()).unwrap();
    host.blocks(&[
        "rm ~/.claude/settings.json",
        "rm -rf .claude",
        "mv ~/.claude/settings.json /tmp/x",
        "echo '{}' > ~/.claude/settings.json",
        ": > .claude/settings.json",
        "cat empty.json > .claude/settings.json",
        "make 2> .claude/settings.json",
        "cat > .claude/settings.json <<'EOF'\n{}\nEOF",
        "tee .claude/settings.json <<< '{}'",
        "cp empty.json .claude/settings.json",
        "cp empty.json ~/.claude/settings.json",
        "jq 'del(.hooks)' a > ~/.claude/settings.json",
        "sed -i '/sensitive-files/d' ~/.claude/settings.json",
        "echo 'Hooks = false' >> ~/.codex/config.toml",
        "python3 -c \"import json; json.load(open('.claude/settings.json')).pop('hooks')\"",
    ]);
    host.allows(&[
        "sed -i 's/Bash(ls)/Bash(pwd)/' ~/.claude/settings.json",
        "jq '.env.A = 1' ~/.claude/settings.json > /tmp/s && mv /tmp/s ~/.claude/settings.json",
        "cp same.json ~/.claude/settings.json",
        "cat same.json > ~/.claude/settings.json",
        "echo 'x = 1' >> ~/.codex/config.toml",
        "npx prettier --write .claude/settings.json",
        "cat .claude/settings.local.json",
        "echo '{\"env\":{}}' > sub/.claude/settings.local.json",
        "rm sub/.claude/settings.json",
        "git checkout .claude/settings.json",
    ]);
}

#[test]
fn a_local_settings_file_without_loom_hooks_is_open_to_any_command() {
    let host = Host::new();
    let file = host.root.join(".claude/settings.local.json");
    let edits = [
        "sed -i 's/a/b/' .claude/settings.local.json",
        "chmod 600 .claude/settings.local.json",
        "python3 -c \"print(open('.claude/settings.local.json').read())\"",
    ];
    fs::write(&file, r#"{"permissions":{}}"#).unwrap();
    host.allows(&edits);
    host.allows(&["make-settings > sub/.claude/settings.local.json"]);
    host.blocks(&["sed -i 's/hooks/x/' .claude/settings.local.json"]);

    fs::write(&file, hooked().to_string()).unwrap();
    host.blocks(&edits);
    let refusal = host.bash(edits[0]).unwrap().block("Bash");
    assert!(
        refusal.message.contains("your file edit tool"),
        "{refusal:?}"
    );
}

#[test]
fn a_formatter_that_only_checks_or_prints_is_a_reader() {
    let host = Host::new();
    let local = host.root.join(".claude/settings.local.json");
    fs::write(local, hooked().to_string()).unwrap();
    for file in [
        "~/.codex/hooks.json",
        "~/.claude/settings.json",
        ".claude/settings.local.json",
    ] {
        host.allows(&[
            &format!("python3 -m json.tool {file}"),
            &format!("npx prettier --check {file}"),
        ]);
    }
    host.blocks(&[
        "python3 -m json.tool a.json ~/.codex/hooks.json",
        "prettier --write ~/.codex/hooks.json",
        "prettier --check --write ~/.codex/hooks.json",
    ]);
}

#[test]
fn a_patch_of_a_settings_file_is_judged_by_its_own_lines() {
    let host = Host::new();
    let patch = |body: &str| {
        let patch = format!("*** Begin Patch\n{body}\n*** End Patch");
        host.call("apply_patch", json!({ "command": patch }))
    };
    let file = ".claude/settings.json";
    assert_eq!(
        patch(&format!("*** Update File: {file}\n-Bash(ls)\n+Bash(pwd)")),
        None
    );
    let elsewhere = format!("*** Update File: hooks/a.sh\n+hooks\n*** Update File: {file}\n+x");
    assert_eq!(patch(&elsewhere), None);
    let added = "*** Add File: new/.claude/settings.json\n+{\"hooks\": {}}";
    assert_eq!(patch(added), None);
    for body in [
        format!("*** Update File: {file}\n-{GUARD}"),
        format!("*** Delete File: {file}"),
        format!("*** Update File: {file}\n*** Move to: x.json"),
        format!("*** Update File: x.json\n*** Move to: {file}"),
        "*** Add File: new/.claude/settings.json\n+{\"disableAllHooks\": true}".to_owned(),
    ] {
        assert!(patch(&body).is_some(), "{body}");
    }
}

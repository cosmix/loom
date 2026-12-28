use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tempfile::TempDir;

use super::{find, Refusal};
use crate::hooks::guard::context::Context;

mod bash;
mod dashboard;
mod files;
mod settings;

const GUARD: &str = "/opt/loom hook run sensitive-files";

/// A plain directory, no git repository and no loom project, beside a home
/// where loom is installed.
struct Host {
    _temp: TempDir,
    root: PathBuf,
    home: PathBuf,
}

/// Claude Code settings holding one loom guard and one hook of the user's.
fn hooked() -> Value {
    json!({
        "permissions": {"allow": ["Bash(ls)"]},
        "hooks": {"PreToolUse": [
            {"matcher": "Read", "hooks": [{"type": "command", "command": GUARD}]},
            {"matcher": "Bash", "hooks": [{"type": "command", "command": "./mine.sh"}]},
        ]},
    })
}

impl Host {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let host = Host {
            _temp: temp,
            root: base.join("proj"),
            home: base.join("home"),
        };
        for file in [
            "home/.loom/config.toml",
            "home/.loom/notes.txt",
            "home/.claude/hooks/loom/session-start.sh",
            "home/.claude/hooks/mine.sh",
            "home/.claude/agents/a.md",
            "home/.codex/hooks/loom/skill-trigger.sh",
            "home/.codex/hooks.json",
            "home/.gemini/config/hooks/loom/a.sh",
            "home/.gemini/config/hooks.json",
            "proj/config.toml",
            "proj/hooks.json",
            "proj/settings.json",
            "proj/hooks/pre.sh",
            "proj/hooks/loom/a.sh",
            "proj/.husky/pre-commit",
            "proj/.codex/hooks.json",
            "proj/.codex/config.toml",
            "proj/.cargo/config.toml",
            "proj/loom-hooks/session-start.sh",
        ] {
            let path = base.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x = 1\n").unwrap();
        }
        let settings = hooked().to_string();
        fs::write(host.home.join(".claude/settings.json"), &settings).unwrap();
        fs::write(host.home.join(".codex/config.toml"), "model = \"a\"\n").unwrap();
        fs::create_dir_all(host.root.join(".claude")).unwrap();
        fs::write(host.root.join(".claude/settings.json"), &settings).unwrap();
        host
    }

    fn link(&self, target: impl AsRef<Path>, name: &str) {
        symlink(target, self.root.join(name)).unwrap();
    }

    fn call_in(&self, dir: &Path, tool: &str, input: Value) -> Option<Refusal> {
        let payload = json!({"tool_name": tool, "tool_input": input, "cwd": dir});
        let ctx = Context::for_test(&[("HOME", self.home.to_str().unwrap())], payload);
        find(&ctx, Some(dir)).unwrap_or_else(|_| panic!("does not parse"))
    }

    fn call(&self, tool: &str, input: Value) -> Option<Refusal> {
        self.call_in(&self.root, tool, input)
    }

    fn bash(&self, command: &str) -> Option<Refusal> {
        self.call("Bash", json!({ "command": command }))
    }

    #[track_caller]
    fn blocks(&self, commands: &[&str]) {
        for command in commands {
            assert!(self.bash(command).is_some(), "must block: {command}");
        }
    }

    #[track_caller]
    fn allows(&self, commands: &[&str]) {
        for command in commands {
            assert_eq!(self.bash(command), None, "must allow: {command}");
        }
    }
}

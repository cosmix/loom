//! agy's hooks end to end: `loom install-assets` into a throwaway home, then
//! every command `hooks.json` registers run as agy runs it (through `sh -c`,
//! from the directory of the hooks file) on an agy payload.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;

use super::helpers::loom_cmd;

struct Host {
    temp: TempDir,
    home: PathBuf,
    project: PathBuf,
    hooks: Value,
}

impl Host {
    fn install() -> Self {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let (home, project) = (root.join("home"), root.join("project"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(project.join(".git")).unwrap();
        fs::create_dir_all(project.join("doc/loom/knowledge")).unwrap();
        fs::write(project.join("doc/loom/knowledge/INDEX.md"), "# Index\n").unwrap();
        fs::write(project.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        let output = loom_cmd()
            .env("HOME", &home)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_DATA_HOME")
            .args(["install-assets", "--skills", "core"])
            .output()
            .expect("run loom install-assets");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(output.status.success(), "{stdout}");
        assert!(stdout.contains("agy gets the sensitive-files"), "{stdout}");
        let config = fs::read(home.join(".gemini/config/hooks.json")).unwrap();
        let hooks = serde_json::from_slice(&config).unwrap();
        Host {
            temp,
            home,
            project,
            hooks,
        }
    }

    fn config_dir(&self) -> PathBuf {
        self.home.join(".gemini/config")
    }

    /// The commands registered for `event` under the entry `name`.
    fn commands(&self, name: &str, event: &str) -> Vec<String> {
        let entries = self.hooks[name][event].as_array().unwrap();
        let handlers = entries
            .iter()
            .flat_map(|entry| match entry["hooks"].as_array() {
                Some(grouped) => grouped.clone(),
                None => vec![entry.clone()],
            });
        handlers
            .map(|handler| handler["command"].as_str().unwrap().to_owned())
            .collect()
    }

    /// The stdout of `command` on `payload`, which must exit 0.
    fn run(&self, command: &str, payload: &Value) -> String {
        let mut child = Command::new("sh")
            .args(["-c", command])
            .current_dir(self.config_dir())
            .env_clear()
            .env("HOME", &self.home)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("TMPDIR", self.temp.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run a registered command");
        let body = payload.to_string();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(body.as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{command}: {stderr}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn payload(&self, event: &str) -> Value {
        json!({
            "cwd": self.project,
            "workspacePaths": [self.project],
            "conversationId": "b16ef513-8e4d-4d80-8a61-93756b54145a",
            "hookEventName": event,
            "lastUserInput": "fix the cargo clippy errors in my tokio rust code",
        })
    }

    fn command_call(&self, line: &str) -> Value {
        let mut payload = self.payload("PreToolUse");
        payload["toolCall"] = json!({"name": "run_command", "args": {"CommandLine": line}});
        payload
    }

    /// Every shell guard and the sensitive-files guard on `line`; the refusals.
    fn refusals(&self, line: &str) -> Vec<String> {
        let mut commands = self.commands("loom-sensitive-files", "PreToolUse");
        commands.extend(self.commands("loom-shell-guards", "PreToolUse"));
        assert_eq!(commands.len(), 5);
        let payload = self.command_call(line);
        commands
            .iter()
            .map(|command| self.run(command, &payload))
            .filter(|out| !out.is_empty())
            .map(|out| {
                let answer: Value = serde_json::from_str(&out).unwrap();
                assert_eq!(answer["decision"], "deny", "{out}");
                answer["reason"].as_str().unwrap().to_owned()
            })
            .collect()
    }
}

fn injected(out: &str) -> String {
    let answer: Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("no JSON: {out:?}"));
    answer["injectSteps"][0]["systemMessage"]["systemMessage"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn assert_installed_tree(gemini: &Path) {
    for path in [
        "config/hooks/loom/knowledge-orient.sh",
        "config/hooks/loom/user-prompt-context.sh",
        "config/hooks/loom/skill-trigger.sh",
        "config/hooks/loom/skill-keywords.json",
        "config/skills/loom-skills/SKILL.md",
        "loom-skill-catalog/loom-rust/SKILL.md",
    ] {
        assert!(gemini.join(path).is_file(), "{path}");
    }
}

#[test]
fn every_registered_command_resolves_and_answers_agy() {
    let host = Host::install();
    assert_installed_tree(&host.home.join(".gemini"));
    for (name, event) in [
        ("loom-sensitive-files", "PreToolUse"),
        ("loom-shell-guards", "PreToolUse"),
        ("loom-context", "SessionStart"),
        ("loom-context", "PreInvocation"),
    ] {
        for command in host.commands(name, event) {
            let program = command
                .split_whitespace()
                .next()
                .unwrap()
                .trim_matches('\'');
            assert!(Path::new(program).is_file(), "{command}");
        }
    }
    assert_guards(&host);
    assert_context(&host);
}

fn assert_guards(host: &Host) {
    let attributed = "git commit -m 'x\n\nCo-Authored-By: Claude <noreply@anthropic.com>'";
    for (line, tag) in [
        (attributed, "[commit-filter/"),
        ("git add -A", "[git-add-guard/"),
    ] {
        let refusals = host.refusals(line);
        assert!(
            refusals.iter().any(|r| r.starts_with(tag)),
            "{line}: {refusals:?}"
        );
    }
    assert_eq!(host.refusals("cargo build"), Vec::<String>::new());
}

fn assert_context(host: &Host) {
    let start = &host.commands("loom-context", "SessionStart")[0];
    let text = injected(&host.run(start, &host.payload("SessionStart")));
    assert!(text.contains("KNOWLEDGE-FIRST"), "{text}");

    let prompt = &host.commands("loom-context", "PreInvocation")[0];
    let mut payload = host.payload("PreInvocation");
    payload["invocationNum"] = json!(1);
    assert_eq!(host.run(prompt, &payload), "");

    payload["invocationNum"] = json!(0);
    let text = injected(&host.run(prompt, &payload));
    let skill = host
        .home
        .join(".gemini/loom-skill-catalog/loom-rust/SKILL.md");
    assert!(text.contains(skill.to_str().unwrap()), "{text}");
}

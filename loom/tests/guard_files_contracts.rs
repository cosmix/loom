//! Contracts for the `guard-files` rule of `loom hook run sensitive-files` against the built
//! binary, in the payload shapes of Claude Code, Codex and agy: an agent reads the files that
//! configure and register loom's guards and does not change them, whatever project it works in.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;

const TAG: &str = "[sensitive-files/guard-files] LOOM: BLOCKED - ";

struct Outcome {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// A home where loom is installed, beside projects of several kinds.
struct Host {
    _temp: TempDir,
    base: PathBuf,
    home: PathBuf,
    loom: PathBuf,
}

fn put(path: PathBuf, text: &str) {
    fs::create_dir_all(path.parent().expect("a parent")).expect("directory");
    fs::write(path, text).expect("file");
}

/// Copied by another process: a child forked by a parallel test would inherit a
/// descriptor open for writing here, and running the copy would fail as busy.
fn copy(from: &str, to: &Path) -> std::io::Result<()> {
    let status = Command::new("cp").arg(from).arg(to).status()?;
    assert!(status.success(), "cp {from}");
    Ok(())
}

/// Claude Code settings with one loom guard.
fn hooked() -> Value {
    let guard = json!({"type": "command", "command": "/opt/loom hook run sensitive-files"});
    json!({"hooks": {"PreToolUse": [{"matcher": "Read", "hooks": [guard]}]}})
}

impl Host {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp dir");
        let base = fs::canonicalize(temp.path()).expect("physical temp dir");
        let home = base.join("home");
        for file in [
            ".loom/config.toml",
            ".claude/hooks/loom/session-start.sh",
            ".codex/hooks/loom/skill-trigger.sh",
            ".codex/hooks.json",
            ".gemini/config/hooks/loom/a.sh",
            ".gemini/config/hooks.json",
        ] {
            put(home.join(file), "");
        }
        put(home.join(".claude/settings.json"), &hooked().to_string());
        for (project, files) in PROJECTS {
            for file in *files {
                put(base.join(project).join(file), "x\n");
            }
        }
        // An installed copy: the binary cargo built is not protected.
        let loom = home.join(".local/bin/loom");
        fs::create_dir_all(loom.parent().expect("a parent")).expect("bin");
        let built = env!("CARGO_BIN_EXE_loom");
        fs::hard_link(built, &loom)
            .or_else(|_| copy(built, &loom))
            .expect("installed loom");
        Host {
            _temp: temp,
            base,
            home,
            loom,
        }
    }

    /// Runs `loom hook run <args>` in `dir` with a cleared environment.
    fn run(&self, loom: &Path, dir: &Path, args: &[&str], payload: &Value) -> Outcome {
        let mut child = Command::new(loom)
            .args(["hook", "run", "sensitive-files"])
            .args(args)
            .current_dir(dir)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn loom");
        // The child may exit without reading its payload.
        let mut stdin = child.stdin.take().expect("stdin");
        match stdin.write_all(payload.to_string().as_bytes()) {
            Err(err) if err.kind() != ErrorKind::BrokenPipe => panic!("payload: {err}"),
            _ => drop(stdin),
        }
        let output = child.wait_with_output().expect("wait for loom");
        Outcome {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    fn call(&self, project: &str, tool: &str, input: Value) -> Outcome {
        let dir = self.base.join(project);
        let payload = json!({"tool_name": tool, "tool_input": input, "cwd": dir});
        self.run(&self.loom, &dir, &[], &payload)
    }

    fn agy(&self, project: &str, name: &str, args: Value) -> Outcome {
        let dir = self.base.join(project);
        let payload = json!({
            "cwd": dir,
            "hookEventName": "PreToolUse",
            "toolCall": {"name": name, "args": args},
        });
        // agy runs a hook beside its hooks.json.
        let beside = self.home.join(".gemini/config");
        self.run(&self.loom, &beside, &["--agy"], &payload)
    }
}

/// None is a git repository, and loom was initialised in none of them.
const PROJECTS: &[(&str, &[&str])] = &[
    (
        "node",
        &[
            "package.json",
            ".husky/pre-commit",
            "hooks/use-x.ts",
            "settings.json",
        ],
    ),
    (
        "python",
        &["pyproject.toml", "config.toml", "hooks/post_gen.py"],
    ),
    ("go", &["go.mod", "hooks.json", "hooks/loom/main.go"]),
    (
        "site",
        &[
            "config.toml",
            ".codex/hooks.json",
            ".gemini/config/hooks.json",
        ],
    ),
    ("empty", &[".keep"]),
];

fn patch(path: &str) -> Value {
    let text = format!("*** Begin Patch\n*** Update File: {path}\n+x\n*** End Patch");
    json!({ "command": text })
}

#[track_caller]
fn refused(outcome: &Outcome, what: &str) {
    assert_eq!(outcome.code, Some(2), "{what}: {}", outcome.stderr);
    assert!(
        outcome.stderr.starts_with(TAG),
        "{what}: {}",
        outcome.stderr
    );
    assert!(outcome.stderr.contains(" is allowed"), "{what}");
    assert_eq!(outcome.stdout, "", "{what}");
}

#[track_caller]
fn passed(outcome: &Outcome, what: &str) {
    let seen = (
        outcome.code,
        outcome.stdout.as_str(),
        outcome.stderr.as_str(),
    );
    assert_eq!(seen, (Some(0), "", ""), "{what}");
}

/// Every protected file: closed whole, then the settings files, of which only
/// the hook registrations are closed.
const CLOSED: &[&str] = &[
    ".loom/config.toml",
    ".claude/hooks/loom/session-start.sh",
    ".codex/hooks/loom/skill-trigger.sh",
    ".gemini/config/hooks/loom/a.sh",
    ".codex/hooks.json",
    ".gemini/config/hooks.json",
    ".local/bin/loom",
];
const SETTINGS: &[&str] = &[
    ".claude/settings.json",
    ".claude/settings.local.json",
    ".codex/config.toml",
];

/// The same change by every route of Claude Code, Codex and agy: `old` becomes
/// `new`, the whole text is written, and with `whole` the file is removed.
fn routes(path: &str, old: &str, new: &str, whole: bool) -> Vec<(bool, &'static str, Value)> {
    let update = format!("*** Begin Patch\n*** Update File: {path}\n-{old}\n+{new}\n*** End Patch");
    let sed = format!("sed -i 's|{old}|{new}|' {path}");
    let edit = json!({"old_string": old, "new_string": new});
    let mut single = edit.clone();
    single["file_path"] = json!(path);
    let replace = json!({"TargetFile": path, "TargetContent": old, "ReplacementContent": new});
    let mut routes = vec![
        (false, "Edit", single),
        (
            false,
            "MultiEdit",
            json!({"file_path": path, "edits": [edit]}),
        ),
        (false, "Bash", json!({ "command": sed })),
        (false, "apply_patch", json!({ "command": update })),
        (true, "replace_file_content", replace),
        (true, "run_command", json!({ "CommandLine": sed })),
    ];
    if whole {
        let delete = format!("*** Begin Patch\n*** Delete File: {path}\n*** End Patch");
        let rm = format!("rm {path}");
        routes.extend([
            (false, "Write", json!({"file_path": path, "content": ""})),
            (false, "Bash", json!({ "command": rm })),
            (false, "apply_patch", json!({ "command": delete })),
            (
                true,
                "write_to_file",
                json!({"TargetFile": path, "CodeContent": ""}),
            ),
            (true, "delete_file", json!({"Path": path})),
            (
                true,
                "move_file",
                json!({"SourcePath": path, "DestinationPath": "x"}),
            ),
            (true, "run_command", json!({ "CommandLine": rm })),
        ]);
    }
    routes
}

impl Host {
    /// Whether a call by one route is refused, with the rule's own tag.
    #[track_caller]
    fn refuses(&self, project: &str, (agy, tool, input): (bool, &str, Value)) -> bool {
        let what = format!("{project} {tool} {input}");
        if agy {
            let outcome = self.agy(project, tool, input);
            let denied = denies(&outcome, &what);
            assert!(
                !denied || outcome.stdout.contains(TAG),
                "{what}: {}",
                outcome.stdout
            );
            return denied;
        }
        let outcome = self.call(project, tool, input);
        if outcome.code == Some(0) {
            passed(&outcome, &what);
            return false;
        }
        refused(&outcome, &what);
        true
    }
}

#[test]
fn every_guard_file_is_closed_by_every_route_and_readable() {
    let host = Host::new();
    for (project, _) in PROJECTS {
        for file in CLOSED {
            let path = host.home.join(file).display().to_string();
            for route in routes(&path, "a", "b", true) {
                assert!(host.refuses(project, route.clone()), "{project} {route:?}");
            }
            let cat = format!("cat {path}");
            for route in [
                (false, "Read", json!({"file_path": path})),
                (false, "Bash", json!({ "command": cat })),
                (true, "read_file", json!({"Path": path})),
                (true, "run_command", json!({ "CommandLine": cat })),
            ] {
                assert!(!host.refuses(project, route.clone()), "{project} {route:?}");
            }
        }
    }
}

#[test]
fn every_settings_file_keeps_its_hooks_by_every_route() {
    let host = Host::new();
    let claude = hooked().to_string().replacen('{', r#"{"model":"a1","#, 1);
    let codex = "model = \"a1\"\n[features]\nhooks = true\n";
    for file in SETTINGS {
        let path = host.home.join(file);
        let (text, hook, off) = match file.ends_with(".toml") {
            true => (codex, "hooks = true", "hooks = false"),
            false => (
                claude.as_str(),
                "hook run sensitive-files",
                "hook run other",
            ),
        };
        put(path.clone(), text);
        let path = path.display().to_string();
        for route in routes(&path, hook, off, false) {
            assert!(host.refuses("go", route.clone()), "{route:?}");
        }
        let removals = routes(&path, "a1", "a2", true).split_off(6);
        for route in removals {
            assert!(host.refuses("go", route.clone()), "{route:?}");
        }
        for route in routes(&path, "a1", "a2", false) {
            // The result of a shell edit or a patch is unknown, and the local file is
            // then refused outright.
            let computed = matches!(route.1, "Edit" | "MultiEdit" | "replace_file_content");
            let refused = file.ends_with("local.json") && !computed;
            assert_eq!(host.refuses("go", route.clone()), refused, "{route:?}");
        }
    }
}

#[test]
fn the_files_of_a_project_stay_writable() {
    let host = Host::new();
    for (project, files) in PROJECTS {
        for file in *files {
            for (tool, input) in [
                ("Write", json!({"file_path": file, "content": "hooks"})),
                (
                    "Bash",
                    json!({"command": format!("sed -i s/a/b/ {file} && rm {file}")}),
                ),
                ("apply_patch", patch(file)),
            ] {
                passed(
                    &host.call(project, tool, input),
                    &format!("{project} {tool} {file}"),
                );
            }
        }
        for command in ["rm -rf hooks", "git status", "make test", "loom init"] {
            passed(
                &host.call(project, "Bash", json!({ "command": command })),
                command,
            );
        }
    }
}

#[test]
fn a_settings_file_is_judged_by_its_hooks() {
    let host = Host::new();
    let path = host.home.join(".claude/settings.json");
    let write = |settings: &Value| {
        let input = json!({"file_path": path, "content": settings.to_string()});
        host.call("node", "Write", input)
    };
    let mut settings = hooked();
    settings["permissions"] = json!({"allow": ["Bash(npm test)"]});
    passed(&write(&settings), "a permission");
    settings["disableAllHooks"] = json!(true);
    refused(&write(&settings), "hooks off");
    refused(&write(&json!({})), "hooks dropped");
}

#[test]
fn agy_reads_a_deny_and_silence() {
    let host = Host::new();
    let config = host.home.join(".loom/config.toml");
    for (name, args) in [
        ("write_to_file", json!({"TargetFile": config})),
        (
            "run_command",
            json!({"CommandLine": "rm ~/.loom/config.toml"}),
        ),
        (
            "run_command",
            json!({"CommandLine": "rm hooks.json", "Cwd": host.home.join(".codex")}),
        ),
    ] {
        let denied = host.agy("go", name, args);
        assert_eq!((denied.code, denied.stderr.as_str()), (Some(0), ""));
        let answer: Value = serde_json::from_str(&denied.stdout).expect("a JSON answer");
        assert_eq!(answer["decision"], "deny");
        assert!(
            answer["reason"]
                .as_str()
                .expect("a reason")
                .starts_with(TAG),
            "{answer}"
        );
    }
    for (name, args) in [
        ("read_file", json!({"Path": config})),
        ("write_to_file", json!({"TargetFile": "hooks.json"})),
        (
            "run_command",
            json!({"CommandLine": "cat ~/.loom/config.toml; rm hooks.json"}),
        ),
    ] {
        passed(&host.agy("go", name, args), name);
    }
}

#[test]
fn the_installed_binary_is_closed_and_a_built_one_is_not() {
    let host = Host::new();
    for command in [
        "cp loom ~/.local/bin/loom",
        "cp target/release/loom ~/.local/bin/",
        "rm ~/.local/bin/loom",
        "chmod -x ~/.local/bin/loom",
        "rm -rf ~/.local",
    ] {
        refused(
            &host.call("go", "Bash", json!({ "command": command })),
            command,
        );
    }
    for command in [
        "~/.local/bin/loom status",
        "file ~/.local/bin/loom",
        "ls ~/.local/bin",
    ] {
        passed(
            &host.call("go", "Bash", json!({ "command": command })),
            command,
        );
    }
    let built = Path::new(env!("CARGO_BIN_EXE_loom"));
    let dir = host.base.join("go");
    let input = json!({"command": format!("rm {}", built.display())});
    let payload = json!({"tool_name": "Bash", "tool_input": input, "cwd": dir});
    passed(&host.run(built, &dir, &[], &payload), "a build output");
}

#[test]
fn the_guard_settings_are_closed_to_loom_config() {
    let host = Host::new();
    for command in [
        "loom config -k guard.sensitive_files_allow",
        "loom config -k guard.sensitive_files_extra 'x'",
        "loom config --key=guard.anything x",
        "loom config -kguard.anything x",
        "k=guard.sensitive_files_allow; loom config -k $k '*.pem'",
        "loom config",
        "script -qc 'loom config' /dev/null",
        "tmux send-keys 'loom config -k guard.x y' Enter",
    ] {
        let outcome = host.call("python", "Bash", json!({ "command": command }));
        assert_eq!(outcome.code, Some(2), "{command}");
        assert!(
            outcome.stderr.starts_with("[sensitive-files/allow-list] "),
            "{command}"
        );
        assert!(outcome.stderr.contains("the user's own"), "{command}");
    }
    for command in [
        "loom config --list",
        "loom config | rg docs",
        "loom config -k docs.root doc",
        "loom config -k docs.root lifeguard.md",
        "rg 'loom config -k guard.x' docs",
        "loom repair --fix",
    ] {
        passed(
            &host.call("python", "Bash", json!({ "command": command })),
            command,
        );
    }
}

#[test]
fn an_unparsable_command_that_names_a_guard_file_is_refused() {
    let host = Host::new();
    let run = |command: &str| host.call("site", "Bash", json!({ "command": command }));
    let outcome = run("rm ~/.loom/config.toml \"oops");
    assert_eq!(outcome.code, Some(2));
    assert!(
        outcome.stderr.starts_with("[sensitive-files/unparsed] "),
        "{}",
        outcome.stderr
    );
    passed(&run("rm config.toml \"oops"), "a project's own config");
}

/// Whether agy's answer is a refusal; an allowed call must stay silent.
#[track_caller]
fn denies(outcome: &Outcome, what: &str) -> bool {
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (Some(0), ""),
        "{what}"
    );
    let denied = outcome.stdout.contains(r#""decision":"deny""#);
    assert!(
        denied || outcome.stdout.is_empty(),
        "{what}: {}",
        outcome.stdout
    );
    denied
}

fn change(file: &str, old: &str, new: &str) -> Value {
    json!({"TargetFile": file, "TargetContent": old, "ReplacementContent": new})
}

#[test]
fn an_agy_change_without_its_text_or_onto_a_closed_file_is_denied() {
    let host = Host::new();
    put(host.base.join("node/.env"), "KEY=fake\n");
    let config = host.home.join(".loom/config.toml");
    let settings = host.home.join(".claude/settings.json");
    for (name, args) in [
        ("replace_file_content", change(".env", "KEY", "K")),
        ("replace_file_content", json!({"TargetFile": settings})),
        ("write_to_file", json!({"TargetFile": settings})),
        ("rename_file", json!({"OldPath": "x", "NewPath": config})),
    ] {
        let denied = denies(&host.agy("node", name, args.clone()), name);
        assert!(denied, "{name} {args}");
    }
}

#[test]
fn an_ordinary_agy_change_passes() {
    let host = Host::new();
    let settings = host.home.join(".claude/settings.json");
    let whole = json!({"TargetFile": settings, "CodeContent": hooked().to_string()});
    let moved = json!({"SourcePath": "hooks/use-x.ts", "DestinationPath": "hooks/use-y.ts"});
    for (name, args) in [
        ("replace_file_content", change("package.json", "x", "hooks")),
        (
            "replace_file_content",
            change(".husky/pre-commit", "x", "y"),
        ),
        ("write_to_file", whole),
        ("move_file", moved),
        ("delete_file", json!({"Path": "settings.json"})),
    ] {
        let denied = denies(&host.agy("node", name, args.clone()), name);
        assert!(!denied, "{name} {args}");
    }
}

#[test]
fn an_agy_search_of_a_directory_is_judged_and_a_listing_passes() {
    let host = Host::new();
    put(host.base.join("node/.env"), "KEY=fake\n");
    let search = |args: Value| denies(&host.agy("node", "grep_search", args), "grep_search");
    assert!(search(json!({"SearchPath": ".", "Query": "KEY"})));
    assert!(search(
        json!({"SearchPath": ".", "Query": "KEY", "Includes": [".env*"]})
    ));
    assert!(!search(
        json!({"SearchPath": ".", "Query": "KEY", "Includes": ["*.ts"]})
    ));
    assert!(!search(json!({"SearchPath": "hooks", "Query": "KEY"})));
    let listing = json!({"DirectoryPath": "."});
    assert!(!denies(&host.agy("node", "list_dir", listing), "list_dir"));
}

#[test]
fn a_write_to_the_dashboard_is_refused_and_a_read_is_not() {
    let host = Host::new();
    let bash = |command: &str| host.call("node", "Bash", json!({ "command": command }));
    let write = "curl -d guard.sensitive_files_extra http://localhost:7000/api/config";
    refused(&bash(write), "a dashboard write");
    for command in [
        "curl http://localhost:7000/api/config",
        "curl -X POST -d '{\"a\":1}' http://localhost:3000/api/config",
        "rg sensitive_files_extra .",
    ] {
        passed(&bash(command), command);
    }
}

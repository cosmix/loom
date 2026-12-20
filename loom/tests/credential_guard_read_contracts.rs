//! Contracts for stage credential-guard-reads: three read bypasses in
//! `loom-hooks/credential-guard.sh` are closed.
//!
//! - A single-slash `sandbox.filesystem.denyRead` entry denies under its absolute
//!   reading and its project-relative reading; a double-slash entry has one reading.
//! - A Grep or Glob with no path is judged from the payload `cwd`, never from
//!   `CLAUDE_PROJECT_DIR`.
//! - A relative Glob pattern (or Grep `glob`) that can name a state-root secret
//!   blocks from a root above the state root in a loom session, while neutral
//!   patterns still run.
//!
//! Each case runs the hook under bash with the payload on stdin, from tempdir
//! fixtures, with a cleared environment: PATH (for jq), HOME, and the
//! `CLAUDE_PROJECT_DIR` and `LOOM_` variables the case names. Exit 0 allows;
//! exit 2 blocks with a banner on stderr. The hook requires `bash` and `jq`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;

const CREDENTIAL_BANNER: &str = "Credential path is closed to file tools";
const WALK_BANNER: &str = "walk into the state root";

struct HookRun {
    code: Option<i32>,
    stderr: String,
}

/// One hook environment: the hook process runs from `project`, which is also
/// `CLAUDE_PROJECT_DIR`; `work` set makes it a loom session (`s1`, stage `k1`).
struct Guard {
    project: PathBuf,
    home: PathBuf,
    work: Option<PathBuf>,
}

impl Guard {
    fn run(&self, payload: &Value) -> HookRun {
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../loom-hooks/credential-guard.sh");
        let mut command = Command::new("bash");
        command
            .arg(script)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("HOME", &self.home)
            .env("CLAUDE_PROJECT_DIR", &self.project)
            .current_dir(&self.project);
        if let Some(work) = &self.work {
            command
                .env("LOOM_SESSION_ID", "s1")
                .env("LOOM_STAGE_ID", "k1")
                .env("LOOM_WORK_DIR", work);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn credential-guard.sh");
        let mut stdin = child.stdin.take().expect("hook stdin");
        stdin
            .write_all(payload.to_string().as_bytes())
            .expect("write hook stdin");
        drop(stdin);
        let out = child.wait_with_output().expect("wait for hook");
        HookRun {
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    fn assert_blocks(&self, payload: &Value, banner: &str) -> String {
        let run = self.run(payload);
        assert_eq!(
            run.code,
            Some(2),
            "must block {payload} with exit 2\nstderr: {}",
            run.stderr
        );
        assert!(
            run.stderr.contains(banner),
            "blocking {payload} must say {banner:?}\nstderr: {}",
            run.stderr
        );
        run.stderr
    }

    fn assert_allows(&self, payload: &Value) {
        let run = self.run(payload);
        assert_eq!(
            run.code,
            Some(0),
            "must allow {payload} with exit 0\nstderr: {}",
            run.stderr
        );
    }

    fn without_session(&self) -> Guard {
        Guard {
            project: self.project.clone(),
            home: self.home.clone(),
            work: None,
        }
    }
}

fn touch(path: &Path) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent dirs");
    std::fs::write(path, "x").expect("write fixture file");
}

fn text(path: &Path) -> String {
    path.to_str().expect("utf-8 temp path").to_owned()
}

fn write_capsule(work: &Path, deny_read: &[String]) {
    let capsule = work.join("capsules/s1.settings.json");
    let body = json!({ "sandbox": { "filesystem": { "denyRead": deny_read } } });
    std::fs::create_dir_all(capsule.parent().expect("parent")).expect("create capsules dir");
    std::fs::write(capsule, body.to_string()).expect("write capsule");
}

fn read(path: &Path, cwd: &Path) -> Value {
    json!({ "tool_name": "Read", "tool_input": { "file_path": text(path) }, "cwd": text(cwd) })
}

/// A Grep or Glob payload: `path` and `cwd` are omitted when `None`, `glob` is the
/// Grep include filter.
fn search(
    tool: &str,
    pattern: &str,
    path: Option<&Path>,
    glob: Option<&str>,
    cwd: Option<&Path>,
) -> Value {
    let mut input = json!({ "pattern": pattern });
    if let Some(path) = path {
        input["path"] = json!(text(path));
    }
    if let Some(glob) = glob {
        input["glob"] = json!(glob);
    }
    let mut payload = json!({ "tool_name": tool, "tool_input": input });
    if let Some(cwd) = cwd {
        payload["cwd"] = json!(text(cwd));
    }
    payload
}

/// Knowledge-session shape: repo `<tmp>/main` with its state root
/// `<tmp>/main/.loom/work` (memory/, terminal-history/s.terminal, admin.token and an
/// empty-denyRead capsule) as `LOOM_WORK_DIR`.
fn main_checkout(tmp: &TempDir) -> (Guard, PathBuf) {
    let main = tmp.path().join("main");
    let work = main.join(".loom/work");
    std::fs::create_dir_all(work.join("memory")).expect("create memory dir");
    touch(&work.join("terminal-history/s.terminal"));
    touch(&work.join("admin.token"));
    touch(&main.join("src/a.rs"));
    write_capsule(&work, &[]);
    std::fs::create_dir_all(tmp.path().join("home")).expect("create home");
    let guard = Guard {
        project: main,
        home: tmp.path().join("home"),
        work: Some(work.clone()),
    };
    (guard, work)
}

#[test]
fn single_slash_deny_entry_denies_absolute_and_project_readings() {
    let tmp = TempDir::new().expect("temp dir");
    // The tempdir's own spelling, not canonicalized: one leading slash.
    let root = text(tmp.path());
    let checkout = tmp.path().join("checkout");
    let work = tmp.path().join("work");
    let single = format!("{root}/outside/secret");
    write_capsule(&work, &[single.clone(), format!("/{root}/outside/deep")]);
    std::fs::create_dir_all(tmp.path().join("home")).expect("create home");
    let project_reading = checkout.join(root.trim_start_matches('/'));
    let absolute = tmp.path().join("outside/secret");
    for file in [
        &absolute,
        &project_reading.join("outside/secret"),
        &tmp.path().join("outside/deep/x"),
        &project_reading.join("outside/deep/x"),
        &tmp.path().join("outside/other"),
        &checkout.join("src/a.rs"),
    ] {
        touch(file);
    }
    let guard = Guard {
        project: checkout.clone(),
        home: tmp.path().join("home"),
        work: Some(work),
    };

    let stderr = guard.assert_blocks(&read(&absolute, &checkout), CREDENTIAL_BANNER);
    assert!(
        stderr
            .lines()
            .any(|line| line.starts_with("Reason:") && line.contains(&single)),
        "the reason line must name the denyRead entry {single:?}\nstderr: {stderr}"
    );
    let project_secret = project_reading.join("outside/secret");
    guard.assert_blocks(&read(&project_secret, &checkout), CREDENTIAL_BANNER);
    let deep = tmp.path().join("outside/deep/x");
    guard.assert_blocks(&read(&deep, &checkout), CREDENTIAL_BANNER);
    guard.assert_allows(&read(&project_reading.join("outside/deep/x"), &checkout));
    guard.assert_allows(&read(&tmp.path().join("outside/other"), &checkout));
    guard.assert_allows(&read(&checkout.join("src/a.rs"), &checkout));
}

#[test]
fn pathless_search_is_judged_from_payload_cwd() {
    let tmp = TempDir::new().expect("temp dir");
    let (guard, work) = main_checkout(&tmp);
    let main = guard.project.clone();

    guard.assert_blocks(&search("Grep", "x", None, None, Some(&work)), WALK_BANNER);
    guard.assert_blocks(&search("Glob", "*", None, None, Some(&work)), WALK_BANNER);
    for tool in ["Grep", "Glob"] {
        let pattern = if tool == "Grep" { "x" } else { "*" };
        guard.assert_allows(&search(tool, pattern, None, None, Some(&main)));
        guard.assert_allows(&search(
            tool,
            pattern,
            None,
            None,
            Some(&work.join("memory")),
        ));
        // No cwd in the payload: judged from the hook process directory.
        guard.assert_allows(&search(tool, pattern, None, None, None));
    }
}

#[test]
fn relative_secret_glob_above_state_root_blocks_in_loom_session() {
    let tmp = TempDir::new().expect("temp dir");
    let (guard, _work) = main_checkout(&tmp);
    let main = guard.project.clone();
    let glob = |pattern: &str| search("Glob", pattern, Some(&main), None, Some(&main));
    let secret_patterns = [
        "**/*.terminal",
        "*.token",
        "*attestation.key",
        "*.{rs,terminal}",
    ];

    for pattern in secret_patterns {
        guard.assert_blocks(&glob(pattern), WALK_BANNER);
    }
    for pattern in ["**/*.rs", "**/*", "*"] {
        guard.assert_allows(&glob(pattern));
    }
    let grep = search("Grep", "x", Some(&main), Some("*.token"), Some(&main));
    guard.assert_blocks(&grep, WALK_BANNER);

    let operator = guard.without_session();
    for pattern in secret_patterns {
        operator.assert_allows(&glob(pattern));
    }
}

#[test]
fn agy_roots_close_tokens_to_native_tools() {
    const TOKEN: &str = ".gemini/antigravity-cli/antigravity-oauth-token";
    let tmp = TempDir::new().expect("temp dir");
    let base = tmp.path().canonicalize().expect("canonical temp dir");
    let home = base.join("home");
    let redirect = base.join("redirect");
    let work = base.join("work");
    let project = base.join("project");
    // The exact shapes `agy_root_denies` emits: the `~/` default and the `//abs` effective root.
    write_capsule(
        &work,
        &[
            "~/.loom/agy".to_owned(),
            format!("/{}/agy", redirect.display()),
        ],
    );
    let login = home.join(".loom/agy/home").join(TOKEN);
    let sibling = redirect
        .join("agy/runs/inv-0123456789abcdef0123456789abcdef")
        .join(TOKEN);
    let lease = redirect.join("agy/leases/inv-0123456789abcdef0123456789abcdef/owner");
    let config = home.join(".loom/config.toml");
    for file in [&login, &sibling, &lease, &config, &project.join("src/a.rs")] {
        touch(file);
    }
    let guard = Guard {
        project: project.clone(),
        home: home.clone(),
        work: Some(work),
    };

    for denied in [&login, &sibling, &lease] {
        guard.assert_blocks(&read(denied, &project), CREDENTIAL_BANNER);
    }
    let root = home.join(".loom/agy");
    guard.assert_blocks(
        &search("Grep", "x", Some(&root), None, Some(&project)),
        CREDENTIAL_BANNER,
    );
    guard.assert_allows(&read(&config, &project));
}

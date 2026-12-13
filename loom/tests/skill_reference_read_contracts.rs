//! Contract `skill-reference-exemption-admits-only-plain-files`: from a stage
//! worktree, `worktree-file-guard.sh` lets Read and Grep open any plain file
//! under an installed skill's directory (its `references/` and `scripts/`, not
//! only `SKILL.md`), and nothing else: a write, a directory, a symlink leaf, a
//! file below a symlinked directory and a `..` escape stay blocked.

use std::fs;
use std::io::{Seek, Write};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{json, Value};
use tempfile::TempDir;

/// A session id no payload here carries: a fixture under the harness's
/// per-uid temp root lives in this closed session's directory, which the
/// guard's temp-output exemption keeps shut (as `_fixture_base.sh` does).
const CLOSED_SESSION: &str = "00000000-0000-4000-8000-000000000000";

fn uid() -> String {
    let out = Command::new("id").arg("-u").output().expect("run id -u");
    String::from_utf8(out.stdout)
        .expect("uid")
        .trim()
        .to_string()
}

/// The directory a fixture root is created in: TMPDIR, unless TMPDIR lies
/// under `/tmp/claude-<uid>` (where the guard admits reads of our own files)
/// or inside a `.worktrees/<id>/` checkout; then the closed-session directory
/// under the per-uid root, when it can be created.
fn fixture_base() -> PathBuf {
    let uid_root = format!("/tmp/claude-{}", uid());
    let closed = PathBuf::from(format!("{uid_root}/loom-fixtures/{CLOSED_SESSION}"));
    let base = fs::canonicalize(std::env::temp_dir()).expect("canonical TMPDIR");
    let text = format!("{}/", base.display());
    let under_uid_root = text.starts_with(&format!("{uid_root}/"))
        || text.starts_with(&format!("/private{uid_root}/"));
    if under_uid_root {
        fs::create_dir_all(&closed).expect("create closed-session fixture base");
        return fs::canonicalize(&closed).expect("canonical fixture base");
    }
    if text.contains("/.worktrees/") && fs::create_dir_all(&closed).is_ok() {
        return fs::canonicalize(&closed).expect("canonical fixture base");
    }
    base
}

struct Fixture {
    _root: TempDir,
    root: PathBuf,
    wt: PathBuf,
    home: PathBuf,
    skills: PathBuf,
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
    fs::write(path, text).expect("write fixture file");
}

impl Fixture {
    /// A worktree at `<root>/.worktrees/wt`, a home whose `.claude/skills`
    /// holds skill `demo` (plain files) and skill `linked` (its `references`
    /// a symlink out), and files outside both.
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("skill-reference-")
            .tempdir_in(fixture_base())
            .expect("fixture root");
        let root = fs::canonicalize(dir.path()).expect("canonical root");
        let wt = root.join(".worktrees/wt");
        let home = root.join("home");
        let skills = home.join(".claude/skills");
        fs::create_dir_all(&wt).expect("create worktree");
        fs::create_dir_all(root.join("tmp")).expect("create tmp");
        write(&skills.join("demo/SKILL.md"), "# demo\n");
        write(&skills.join("demo/references/x.md"), "reference\n");
        write(&skills.join("demo/scripts/run.sh"), "echo run\n");
        write(&skills.join("linked/SKILL.md"), "# linked\n");
        write(&root.join("outside/secret.md"), "secret\n");
        write(&home.join(".claude/outside.md"), "outside\n");
        let secret = root.join("outside/secret.md");
        symlink(&secret, skills.join("demo/references/leak.md")).expect("symlink leaf");
        symlink(root.join("outside"), skills.join("linked/references")).expect("symlink dir");
        Self {
            _root: dir,
            root,
            wt,
            home,
            skills,
        }
    }

    /// The guard's exit code for `tool` on `path`, run from the worktree.
    fn guard(&self, tool: &str, path: &Path) -> (i32, String) {
        let hook =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../loom-hooks/worktree-file-guard.sh");
        let mut command = Command::new("bash");
        command
            .arg(hook)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &self.home)
            .env("TMPDIR", self.root.join("tmp"))
            .env("PWD", &self.wt)
            .current_dir(&self.wt)
            .stdin(Stdio::from(payload_file(&payload(tool, path, &self.wt))))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let out = loom::process::run_bounded_output(&mut command, Duration::from_secs(60), "guard")
            .expect("run worktree-file-guard.sh");
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.code().unwrap_or(-1), stderr)
    }
}

fn payload(tool: &str, path: &Path, cwd: &Path) -> Value {
    let path = path.to_string_lossy();
    let input = match tool {
        "Grep" => json!({"pattern": "x", "path": path}),
        "Write" => json!({"file_path": path, "content": "changed\n"}),
        "Edit" => json!({"file_path": path, "old_string": "e", "new_string": "E"}),
        _ => json!({"file_path": path}),
    };
    json!({"tool_name": tool, "tool_input": input, "cwd": cwd})
}

fn payload_file(payload: &Value) -> fs::File {
    let mut file = tempfile::tempfile().expect("payload file");
    file.write_all(payload.to_string().as_bytes())
        .expect("write payload");
    file.rewind().expect("rewind payload");
    file
}

/// Each case the guard decides otherwise than `expected` (0 allow, 2 block).
fn mismatches(fx: &Fixture, cases: &[(&str, PathBuf, i32)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (tool, path, expected) in cases {
        let (code, stderr) = fx.guard(tool, path);
        let blocked_ok = *expected != 2 || stderr.contains("LOOM: BLOCKED");
        if code != *expected || !blocked_ok {
            let shown = path.display();
            wrong.push(format!(
                "{tool} {shown}: exit {code}, want {expected}; {stderr}"
            ));
        }
    }
    wrong
}

#[test]
fn skill_reference_exemption_admits_only_plain_files() {
    let fx = Fixture::new();
    let demo = fx.skills.join("demo");
    let reference = demo.join("references/x.md");
    let script = demo.join("scripts/run.sh");
    let escape = PathBuf::from(format!("{}/references/../../../outside.md", demo.display()));
    let cases = [
        ("Read", reference.clone(), 0),
        ("Read", script.clone(), 0),
        ("Read", demo.join("SKILL.md"), 0),
        ("Grep", reference.clone(), 0),
        ("Grep", script.clone(), 0),
        ("Write", reference.clone(), 2),
        ("Edit", reference.clone(), 2),
        ("Write", script.clone(), 2),
        ("Edit", script.clone(), 2),
        ("Read", demo.join("references"), 2),
        ("Read", demo.join("references/leak.md"), 2),
        ("Read", fx.skills.join("linked/references/secret.md"), 2),
        ("Read", escape, 2),
    ];
    let wrong = mismatches(&fx, &cases);
    assert!(
        wrong.is_empty(),
        "guard decisions differ:\n{}",
        wrong.join("\n")
    );
}

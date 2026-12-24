//! Contract: the wrapper hands the API key to claude, hands over no other
//! credential, and leaves the value in no argument list and no file.

use super::*;
use crate::process::sandbox_probe::skip_without_process_substitution;
use std::process::{Command, Output};
use tempfile::TempDir;

const INVENTED_KEY: &str = "invented-key-for-the-wrapper-contract";
const INVENTED_GITHUB_TOKEN: &str = "invented-github-token-for-the-wrapper-contract";

/// Stands in for claude: records its environment, then its own arguments and
/// those of every ancestor process.
const FAKE_CLAUDE: &str = r#"/usr/bin/env > "$1/environment"
pid=$$
while [ "${pid:-0}" -gt 1 ]; do
    ps -ww -o args= -p "$pid" >> "$1/arguments"
    pid=$(ps -o ppid= -p "$pid" | tr -d ' ')
done
"#;

/// Install an `env` that records its arguments before running the real one.
/// `env` execs its command, so by the time claude runs, no process table shows
/// what `env` was given. Another process writes the executable: a descriptor
/// open for writing in this one could leak into a concurrent fork (ETXTBSY).
fn install_recording_env(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    fs::create_dir(&bin).unwrap();
    let source = dir.join("env.sh");
    let log = escape(dir.join("arguments").display().to_string().into());
    fs::write(
        &source,
        format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> {log}\nexec /usr/bin/env \"$@\"\n"),
    )
    .unwrap();
    let status = Command::new("install")
        .args(["-m", "755"])
        .arg(&source)
        .arg(bin.join("env"))
        .status()
        .unwrap();
    assert!(status.success(), "could not install the recording env");
    bin
}

/// Run a generated wrapper around [`FAKE_CLAUDE`], which records into `dir`.
fn run_wrapper(work_dir: &Path, dir: &Path) -> Output {
    let bin = install_recording_env(dir);
    let claude = dir.join("claude.sh");
    fs::write(&claude, FAKE_CLAUDE).unwrap();
    let quoted = |path: &Path| escape(path.display().to_string().into()).into_owned();
    let wrapper = create_wrapper_script(&WrapperSpec {
        work_dir,
        pid_key: "loom-sign-in-contract",
        stage_id: "sign-in-stage",
        session_id: "session-sign-in-1",
        claude_cmd: &format!("sh {} {}", quoted(&claude), quoted(dir)),
        working_dir: None,
        kind: SessionType::Stage,
        context_ceiling_tokens: 100_000,
    })
    .unwrap();
    // The tee holds stdout open, so `output` returns after it has finished.
    Command::new("bash")
        .arg(&wrapper)
        .env_clear()
        .env("HOME", dir)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("LOOM_CLAUDE_API_KEY", INVENTED_KEY)
        .env("GITHUB_TOKEN", INVENTED_GITHUB_TOKEN)
        .output()
        .unwrap()
}

/// Files under `dir` whose bytes contain `needle`.
fn files_containing(dir: &Path, needle: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_containing(&path, needle));
        } else if String::from_utf8_lossy(&fs::read(&path).unwrap()).contains(needle) {
            found.push(path);
        }
    }
    found
}

#[test]
fn wrapper_passes_the_key_without_a_copy() {
    if skip_without_process_substitution("wrapper_passes_the_key_without_a_copy") {
        return;
    }
    let work_dir = TempDir::new().unwrap();
    let records = TempDir::new().unwrap();
    let output = run_wrapper(work_dir.path(), records.path());
    assert!(output.status.success(), "wrapper failed: {output:?}");

    let environment = fs::read_to_string(records.path().join("environment")).unwrap();
    let key_line = format!("LOOM_CLAUDE_API_KEY={INVENTED_KEY}");
    assert!(
        environment.lines().any(|line| line == key_line),
        "claude did not get the key: {environment}"
    );
    assert!(
        !environment.contains("GITHUB_TOKEN") && !environment.contains(INVENTED_GITHUB_TOKEN),
        "claude got an unrelated credential: {environment}"
    );
    assert!(
        !environment.contains("ANTHROPIC_API_KEY"),
        "a key under this name stops an unattended claude at a question: {environment}"
    );

    let arguments = fs::read_to_string(records.path().join("arguments")).unwrap();
    assert!(
        arguments.contains("LOOM_SESSION_ID=session-sign-in-1"),
        "the session's env call was not recorded: {arguments}"
    );
    assert!(
        !arguments.contains(INVENTED_KEY),
        "the key was passed as an argument: {arguments}"
    );
    let copies = files_containing(work_dir.path(), INVENTED_KEY);
    assert!(copies.is_empty(), "the key was written to {copies:?}");
}

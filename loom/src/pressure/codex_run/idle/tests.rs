use super::*;
use crate::pressure::codex_run::spawn_codex_with_fallback;
use crate::test_stand_in::{require_signals, Orphan};
use nix::sys::signal::kill;
use nix::unistd::Pid;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// How long a killed process may linger before it counts as still running.
const GONE_WITHIN: Duration = Duration::from_secs(5);

/// Run `script` under `sh` in its own process group, output appended to `log`,
/// as `spawn_codex_background` starts an attempt.
fn spawn_script(dir: &Path, log: &Path, script: &str) -> Child {
    let out = fs::File::create(log).unwrap();
    Command::new("sh")
        .arg("-c")
        .arg(script)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .process_group(0)
        .spawn()
        .unwrap()
}

fn read_pid(path: &Path) -> Option<i32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Wait up to `within` for `path` to hold a pid.
fn recorded_pid(path: &Path, within: Duration) -> i32 {
    let start = Instant::now();
    loop {
        if let Some(pid) = read_pid(path) {
            return pid;
        }
        assert!(start.elapsed() < within, "no pid in {}", path.display());
        thread::sleep(Duration::from_millis(20));
    }
}

fn gone_within(pid: i32, within: Duration) -> bool {
    let start = Instant::now();
    while kill(Pid::from_raw(pid), None).is_ok() {
        if start.elapsed() >= within {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Kills a recorded sleeper if a failing test left it running.
struct Reaper(PathBuf);

impl Drop for Reaper {
    fn drop(&mut self) {
        if let Some(pid) = read_pid(&self.0).filter(|&pid| pid > 1) {
            // Adopted and dropped at once: the orphan's drop kills the process
            // only while its start time still matches, so a pid that was
            // reused is left alone.
            drop(Orphan::adopt(pid.unsigned_abs()));
        }
    }
}

#[test]
fn an_attempt_whose_log_keeps_growing_outlives_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("codex.log");
    let script = "i=0\nwhile [ $i -lt 10 ]; do echo tick; sleep 0.2; i=$((i + 1)); done\n";
    let mut child = spawn_script(dir.path(), &log, script);
    let start = Instant::now();
    let attempt = wait_attempt(&mut child, &log, Duration::from_secs(1)).unwrap();
    assert!(
        matches!(attempt, Attempt::Exited(status) if status.success()),
        "a growing log was stopped after {:?}",
        start.elapsed()
    );
}

#[test]
fn a_silent_attempt_is_stalled_and_its_whole_group_killed() {
    require_signals!();
    let dir = tempfile::tempdir().unwrap();
    let (log, sleeper) = (dir.path().join("codex.log"), dir.path().join("sleeper.pid"));
    let _reaper = Reaper(sleeper.clone());
    let script = "sleep 60 &\necho $! > sleeper.pid\nwait\n";
    let mut child = spawn_script(dir.path(), &log, script);
    let grandchild = recorded_pid(&sleeper, Duration::from_secs(3));
    let limit = Duration::from_secs(1);
    let start = Instant::now();
    let attempt = wait_attempt(&mut child, &log, limit).unwrap();
    assert!(matches!(attempt, Attempt::Stalled));
    assert!(
        start.elapsed() <= limit + Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert!(
        gone_within(grandchild, GONE_WITHIN),
        "the attempt's grandchild {grandchild} survived"
    );
}

#[test]
fn an_attempt_that_exits_as_the_bound_expires_is_exited() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("codex.log");
    let mut child = spawn_script(dir.path(), &log, "exit 7\n");
    // Let the child exit first, so the bound has already expired on the first
    // tick. WNOWAIT leaves the exit status for `wait_attempt` to reap.
    // nix 0.32 offers no `waitid` on macOS, so this calls libc directly.
    // SAFETY: `siginfo_t` is plain C data, valid when zeroed.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid `siginfo_t` that outlives the call.
    let waited = unsafe {
        libc::waitid(
            libc::P_PID,
            child.id(),
            &mut info,
            libc::WEXITED | libc::WNOWAIT,
        )
    };
    assert_eq!(waited, 0, "{}", std::io::Error::last_os_error());
    let attempt = wait_attempt(&mut child, &log, Duration::from_millis(1)).unwrap();
    assert!(matches!(attempt, Attempt::Exited(status) if status.code() == Some(7)));
}

/// A stand-in for `codex` that records one attempt, prints the unavailable-model line
/// for its `-m` model, then waits silently on a sleeping child whose pid it records.
const SILENT_UNAVAILABLE_CODEX: &str = "model=\n\
     while [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-m\" ]; then model=$2; fi\n  shift\ndone\n\
     echo attempt >> attempts.txt\n\
     echo \"ERROR: unexpected status 404 Not Found: Model not found $model\"\n\
     sleep 60 &\necho $! > sleeper.pid\nwait\n";

#[test]
fn a_stalled_run_reports_the_stall_and_starts_no_fallback() {
    require_signals!();
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    fs::create_dir_all(root.join(".loom/work")).unwrap();
    fs::write(
        root.join(".loom/work/config.toml"),
        "[pressure]\nstep_timeout_secs = 1\n",
    )
    .unwrap();
    // `sh exec ...`: the script is the first positional argument codex would take.
    fs::write(root.join("exec"), SILENT_UNAVAILABLE_CODEX).unwrap();
    let _reaper = Reaper(root.join("sleeper.pid"));
    let run = spawn_codex_with_fallback(
        Path::new("/bin/sh"),
        root,
        "$pressure plan.md",
        &root.join("codex.log"),
        vec!["first".to_string(), "second".to_string()],
        "high",
    )
    .unwrap();

    let error = format!("{:#}", run.join().err().expect("a stalled run joined Ok"));
    assert!(
        error.contains("made no progress for"),
        "join error: {error}"
    );
    let attempts = fs::read_to_string(root.join("attempts.txt")).unwrap();
    assert_eq!(attempts.lines().count(), 1, "attempts: {attempts:?}");
    let sleeper = read_pid(&root.join("sleeper.pid")).expect("the stand-in recorded its child");
    assert!(
        gone_within(sleeper, GONE_WITHIN),
        "codex's child {sleeper} survived"
    );
}

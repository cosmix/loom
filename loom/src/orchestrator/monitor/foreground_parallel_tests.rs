//! CPU credit across parallel tool calls: real process trees under a stand-in
//! agent, sampled through the path the stall decision uses.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration as StdDuration, Instant};

use chrono::TimeDelta;
use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;

use super::*;
use crate::orchestrator::monitor::running_command::process_cpu_ticks;
use crate::orchestrator::terminal::launch::tracking_and_pid_key;
use crate::process::process_start_time;
use crate::process::sandbox_probe::skip_without_process_control;
use crate::test_stand_in::StandIn;

/// A launcher running a worker that burns CPU, its pid written to `$1`, stopped
/// by the test until the test says otherwise.
const BUSY_LAUNCHER: &str =
    "sh -c 'sh -c \"while :; do :; done\" & echo $! > \"$1\"; wait' sh \"$1\" &";

/// Start an idle and a busy tool call after the stand-in agent has started.
fn spawn_agent(worker_file: &Path) -> (StandIn, u32) {
    let script = format!("read line; sh -c 'sleep 600 & wait' sh & {BUSY_LAUNCHER} wait");
    let mut agent = StandIn::group_leader(
        Command::new("sh")
            .args(["-c", &script, "sh"])
            .arg(worker_file)
            .stdin(Stdio::piped()),
    );
    std::thread::sleep(StdDuration::from_millis(25));
    agent
        .child()
        .stdin
        .take()
        .unwrap()
        .write_all(b"go\n")
        .unwrap();
    let worker = wait_for_pid(worker_file);
    kill(Pid::from_raw(worker as i32), Signal::SIGSTOP).unwrap();
    // The launchers settle into `wait`, so only the worker can move the sum.
    std::thread::sleep(StdDuration::from_millis(50));
    (agent, worker)
}

fn wait_for_pid(path: &Path) -> u32 {
    let deadline = Instant::now() + StdDuration::from_secs(5);
    loop {
        if let Some(pid) = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| text.trim().parse().ok())
        {
            return pid;
        }
        assert!(Instant::now() < deadline, "the worker never started");
        std::thread::sleep(StdDuration::from_millis(10));
    }
}

/// Let `worker` burn CPU for a moment, then stop it again.
fn burn(worker: u32) {
    let pid = Pid::from_raw(worker as i32);
    let before = process_cpu_ticks(worker).unwrap();
    kill(pid, Signal::SIGCONT).unwrap();
    let deadline = Instant::now() + StdDuration::from_secs(5);
    while process_cpu_ticks(worker).is_some_and(|ticks| ticks <= before) {
        assert!(Instant::now() < deadline, "the worker never ran");
        std::thread::sleep(StdDuration::from_millis(5));
    }
    kill(pid, Signal::SIGSTOP).unwrap();
}

fn write_agent_pid(work: &Path, session: &Session, agent: u32) {
    let (_, key) = tracking_and_pid_key(session).unwrap();
    let pids = work.join("pids");
    std::fs::create_dir_all(&pids).unwrap();
    let start = process_start_time(agent).unwrap();
    std::fs::write(
        pids.join(format!("{key}.pid")),
        format!("{agent}\n{start}\n"),
    )
    .unwrap();
}

/// An idle older command must not hide a busy one started after it.
#[test]
fn an_idle_older_command_does_not_hide_a_busy_parallel_one() {
    let false =
        skip_without_process_control("an_idle_older_command_does_not_hide_a_busy_parallel_one")
    else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let mut session = Session::new();
    session.id = "parallel-session".to_string();
    session.stage_id = Some("stage-1".to_string());
    let (mut agent, worker) = spawn_agent(&temp.path().join("worker.pid"));
    write_agent_pid(temp.path(), &session, agent.child().id());
    let mut detection = Detection::new();
    let mut holds = |seconds: i64| {
        let now = session.created_at + TimeDelta::seconds(seconds);
        detection.foreground_command_holds(temp.path(), &session, None, 300, now)
    };

    assert!(holds(301), "a command's first sighting has its grace");
    assert!(!holds(601), "no command did any work");
    burn(worker);
    assert!(holds(602), "the younger command's work earns credit");
    assert!(!holds(902), "and its idle grace runs out");
}

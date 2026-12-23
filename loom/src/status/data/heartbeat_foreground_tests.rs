//! Both public consumers read the same live process and persisted CPU history.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use nix::sys::signal::Signal;

use super::*;
use crate::orchestrator::monitor::detection::Detection;
use crate::orchestrator::monitor::heartbeat::write_heartbeat;
use crate::process::process_start_time;
use crate::process::sandbox_probe::skip_without_process_control;
use crate::test_stand_in::StandIn;

struct LiveFixture {
    _tmp: tempfile::TempDir,
    _agent: StandIn,
    work: WorkDir,
    session: Session,
    stage: Stage,
    heartbeat: Heartbeat,
    worker: u32,
    projects: std::path::PathBuf,
}

impl LiveFixture {
    fn new(after_progress: bool, session_type: SessionType) -> Self {
        let tmp = tempfile::TempDir::new().unwrap();
        let work = WorkDir::new(tmp.path().join("work")).unwrap();
        work.initialize().unwrap();
        let worker_path = tmp.path().join("worker.pid");
        let (mut agent, worker) = spawn_worker(&worker_path);
        let mut session = Session::new();
        session.session_type = session_type;
        session.stage_id = Some("stage-1".into());
        session.status = SessionStatus::Running;
        let stage = Stage {
            id: "stage-1".into(),
            status: StageStatus::Executing,
            subagent_timeout_secs: Some(300),
            ..Stage::default()
        };
        let mut heartbeat = Heartbeat::new(stage.id.clone(), session.id.clone());
        let projects = write_transcript(tmp.path(), &session.id, &mut heartbeat);
        heartbeat.timestamp = session.created_at;
        heartbeat.progress_at = Some(session.created_at);
        if after_progress {
            heartbeat.last_tool = Some("Read".into());
        }
        let written = write_heartbeat(work.root(), &heartbeat).unwrap();
        if session_type == SessionType::Merge {
            std::fs::rename(written, merge_heartbeat_path(work.root(), &stage.id)).unwrap();
        }
        let (_, key) =
            crate::orchestrator::terminal::launch::tracking_and_pid_key(&session).unwrap();
        std::fs::write(
            work.root().join("pids").join(format!("{key}.pid")),
            format!(
                "{}\n{}\n",
                agent.child().id(),
                process_start_time(agent.child().id()).unwrap()
            ),
        )
        .unwrap();
        Self {
            _tmp: tmp,
            _agent: agent,
            work,
            session,
            stage,
            heartbeat,
            worker,
            projects,
        }
    }

    fn assert_consumers(&self, monitor: &mut Detection, seconds: i64, busy: bool) {
        let now = self.session.created_at + chrono::TimeDelta::seconds(seconds);
        let held = monitor.foreground_command_holds(
            self.work.root(),
            &self.session,
            Some(&self.heartbeat),
            300,
            now,
        );
        let facts = heartbeat_facts_at(
            &self.stage,
            Some(&self.session),
            &self.work,
            Some(&self.projects),
            now,
        );
        assert_eq!(held, busy, "monitor at {seconds}");
        assert_eq!(
            facts.activity_status,
            if busy {
                ActivityStatus::Busy
            } else {
                ActivityStatus::Stale
            },
            "status at {seconds}"
        );
        if busy {
            assert_eq!(facts.last_tool.as_deref(), Some("Bash"));
        }
    }
}

fn write_transcript(root: &Path, session: &str, heartbeat: &mut Heartbeat) -> std::path::PathBuf {
    let projects = root.join("projects");
    std::fs::create_dir_all(projects.join("project")).unwrap();
    let transcript = projects.join("project").join(format!("{session}.jsonl"));
    std::fs::write(&transcript, r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}]}}"#).unwrap();
    heartbeat.transcript_path = Some(transcript.to_string_lossy().into_owned());
    projects
}

fn spawn_worker(path: &Path) -> (StandIn, u32) {
    let mut agent = StandIn::group_leader(Command::new("sh")
        .args(["-c", "read line; sh -c 'sh -c \"while :; do :; done\" & echo $! > \"$1\"; wait' sh \"$1\" & wait", "sh"])
        .arg(path).stdin(Stdio::piped()));
    std::thread::sleep(Duration::from_millis(25));
    agent
        .child()
        .stdin
        .take()
        .unwrap()
        .write_all(b"go\n")
        .unwrap();
    let worker = wait_worker(path);
    stop(worker);
    (agent, worker)
}

/// Stop `pid` and wait until the kernel shows it stopped.
fn stop(pid: u32) {
    nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid as i32), Signal::SIGSTOP).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .unwrap()
        .contains(") T ")
    {
        assert!(std::time::Instant::now() < deadline, "worker did not stop");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn resume(pid: u32) {
    nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid as i32), Signal::SIGCONT).unwrap();
}

/// User plus system ticks of `pid`, from the fields `/proc/<pid>/stat` holds.
fn cpu_ticks(pid: u32) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let (_, fields) = stat.rsplit_once(") ").unwrap();
    fields
        .split_whitespace()
        .skip(11)
        .take(2)
        .map(|field| field.parse::<u64>().unwrap())
        .sum()
}

/// Let `pid` run until its CPU ticks grow, then stop it again.
fn burn(pid: u32) {
    let before = cpu_ticks(pid);
    resume(pid);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while cpu_ticks(pid) <= before {
        assert!(std::time::Instant::now() < deadline, "worker never ran");
        std::thread::sleep(Duration::from_millis(5));
    }
    stop(pid);
}

fn wait_worker(path: &Path) -> u32 {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(pid) = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| s.trim().parse().ok())
        {
            return pid;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "worker failed to start"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn monitor_and_status_share_first_and_later_cpu_progress_at_identical_clocks() {
    let false = skip_without_process_control(
        "monitor_and_status_share_first_and_later_cpu_progress_at_identical_clocks",
    ) else {
        return;
    };
    for after_progress in [false, true] {
        let fixture = LiveFixture::new(after_progress, SessionType::Stage);
        let mut monitor = Detection::new();
        fixture.assert_consumers(&mut monitor, 301, true);
        fixture.assert_consumers(&mut monitor, 601, false);
        burn(fixture.worker);
        fixture.assert_consumers(&mut monitor, 602, true);
        fixture.assert_consumers(&mut monitor, 899, true);
        fixture.assert_consumers(&mut monitor, 900, true);
        burn(fixture.worker);
        fixture.assert_consumers(&mut monitor, 1000, true);
        fixture.assert_consumers(&mut monitor, 1300, false);
        burn(fixture.worker);
        fixture.assert_consumers(&mut monitor, 1560, false);
    }
}

/// A resolver's long check keeps it `Busy`, so status never offers its kill.
#[test]
fn a_merge_resolver_inside_one_long_command_is_busy() {
    let false = skip_without_process_control("a_merge_resolver_inside_one_long_command_is_busy")
    else {
        return;
    };
    let fixture = LiveFixture::new(true, SessionType::Merge);
    let mut monitor = Detection::new();
    fixture.assert_consumers(&mut monitor, 301, true);
    fixture.assert_consumers(&mut monitor, 601, false);
    burn(fixture.worker);
    fixture.assert_consumers(&mut monitor, 602, true);
}

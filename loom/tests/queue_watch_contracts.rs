//! Contracts of stage claude-units; `loom subagents watch --queue`, run from the
//! built binary: a queue whose chain cannot move ends the wait with a decide
//! answer that names the blocking unit, and an independent started unit keeps
//! the watch waiting until it has passed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use loom::models::stage::units::Lane;
use loom::units::queue::{self, QueueEntry, UnitKind, UnitState, Verdict, Worker};
use serde_json::Value;
use tempfile::TempDir;

const STAGE: &str = "queue-watch-stage";
const SESSION: &str = "loom-session-queue-watch";

struct Fixture {
    _temp: TempDir,
    home: PathBuf,
    tmp: PathBuf,
    repo: PathBuf,
    work: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().expect("create fixture directory");
        let root = fs::canonicalize(temp.path()).expect("canonical fixture root");
        let [home, tmp, repo, work] = ["home", "tmp", "repo", "work"].map(|name| root.join(name));
        for directory in [&home, &tmp, &repo, &work] {
            fs::create_dir_all(directory).expect("create fixture subdirectory");
        }
        init_git(&repo);
        write_stage_and_session(&work, &repo);
        Self {
            _temp: temp,
            home,
            tmp,
            repo,
            work,
        }
    }

    fn watch(&self, timeout: &str) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_loom"));
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("LOOM_") {
                command.env_remove(key);
            }
        }
        command
            .args(["subagents", "watch", "--queue", "--timeout", timeout])
            .arg("--json")
            .current_dir(&self.repo)
            .env("HOME", &self.home)
            .env("TMPDIR", &self.tmp)
            .env("LOOM_STAGE_ID", STAGE)
            .env("LOOM_SESSION_ID", SESSION)
            .env("LOOM_WORK_DIR", &self.work)
            .env("LOOM_WORKTREE_PATH", &self.repo);
        command.output().expect("run built loom CLI")
    }

    fn queue(&self, units: Vec<QueueEntry>) {
        queue::update(&self.work, STAGE, |queue| {
            queue.units = units;
            Ok(())
        })
        .expect("write the unit queue");
    }
}

fn init_git(repo: &Path) {
    let output = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(repo)
        .output()
        .expect("git init fixture repository");
    assert!(output.status.success(), "git init failed");
}

fn write_stage_and_session(work: &Path, repo: &Path) {
    fs::create_dir_all(work.join("stages")).expect("create stages");
    fs::create_dir_all(work.join("sessions")).expect("create sessions");
    let stage = format!(
        "---\nid: {STAGE}\nname: Queue watch\ndescription: Fixture\nstatus: executing\ndependencies: []\nparallel_group: null\nacceptance: []\nfiles: []\nplan_id: null\nworktree: {}\nsession: {SESSION}\nparent_stage: null\nchild_stages: []\ncreated_at: \"2026-09-14T10:00:00Z\"\nupdated_at: \"2026-09-14T10:00:00Z\"\ncompleted_at: null\nclose_reason: null\n---\n",
        repo.display()
    );
    fs::write(work.join(format!("stages/01-{STAGE}.md")), stage).expect("write stage");
    let session = format!(
        "---\nid: {SESSION}\nstage_id: {STAGE}\nworktree_path: {}\npid: null\nstatus: running\ncontext_tokens: 0\ncreated_at: \"2026-09-14T10:00:00Z\"\nlast_active: \"2026-09-14T10:00:00Z\"\n---\n",
        repo.display()
    );
    fs::write(work.join(format!("sessions/{SESSION}.md")), session).expect("write session");
}

/// A waiting writer unit behind the units named in `after`.
fn writer(id: &str, after: &[&str]) -> QueueEntry {
    QueueEntry {
        id: id.to_owned(),
        kind: UnitKind::Implement,
        lane: Lane::Haiku,
        agent_type: None,
        model: None,
        effort: None,
        brief: format!("docs/briefs/{id}.md"),
        plan_brief: format!("docs/briefs/{id}.md"),
        after: after.iter().map(|id| (*id).to_owned()).collect(),
        owns: vec![format!("src/{id}.py")],
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

/// `first` as w1, with w2 behind it and w3 behind w2.
fn chain(first: QueueEntry) -> Vec<QueueEntry> {
    vec![first, writer("w2", &["w1"]), writer("w3", &["w2"])]
}

fn ended(id: &str, verdict: Verdict) -> QueueEntry {
    QueueEntry {
        state: UnitState::Ended,
        verdict: Some(verdict),
        ..writer(id, &[])
    }
}

fn describe(case: &str, output: &Output) -> String {
    format!(
        "{case}: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

/// Checks the exit code and the outcome of the last JSON line, and returns it.
fn last_event(case: &str, output: &Output, exit: i32, outcome: &str) -> Value {
    let shown = describe(case, output);
    assert_eq!(output.status.code(), Some(exit), "wrong exit code; {shown}");
    let mut events: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| {
            serde_json::from_str(line)
                .unwrap_or_else(|error| panic!("stdout is not JSON lines: {error}; {shown}"))
        })
        .collect();
    let event = events
        .pop()
        .unwrap_or_else(|| panic!("no event on stdout; {shown}"));
    assert_eq!(event["outcome"], outcome, "wrong last outcome; {shown}");
    event
}

fn assert_decides_on_w1(case: &str, output: &Output) {
    let event = last_event(case, output, 8, "decide");
    let shown = describe(case, output);
    let units = event["units"]
        .as_array()
        .unwrap_or_else(|| panic!("the last event has no units array; {shown}"));
    assert_eq!(units.len(), 1, "expected one line of units; {shown}");
    let line = units[0]
        .as_str()
        .unwrap_or_else(|| panic!("the line of units is not a string; {shown}"));
    assert!(line.contains("w1:"), "the line does not name w1; {shown}");
    assert!(
        !line.contains("w2") && !line.contains("w3"),
        "the line names a unit behind w1; {shown}"
    );
}

fn assert_blocked_chains_are_reported() {
    let held = QueueEntry {
        held: true,
        ..writer("w1", &[])
    };
    let cases = [
        ("w1 exhausted", ended("w1", Verdict::Exhausted)),
        ("w1 undecided", ended("w1", Verdict::Undecided)),
        ("w1 held", held),
    ];
    for (case, first) in cases {
        let fixture = Fixture::new();
        fixture.queue(chain(first));
        assert_decides_on_w1(case, &fixture.watch("20"));
    }
}

fn assert_an_independent_unit_is_waited_for() {
    let fixture = Fixture::new();
    let mut units = chain(ended("w1", Verdict::Exhausted));
    units.push(QueueEntry {
        state: UnitState::Started,
        worker: Some(Worker::Claude {
            agent_id: "worker-w4".to_owned(),
        }),
        ..writer("w4", &[])
    });
    fixture.queue(units);
    let waiting = fixture.watch("1");
    last_event("w4 started", &waiting, 2, "timed_out");

    queue::update(&fixture.work, STAGE, |queue| {
        for entry in queue.units.iter_mut().filter(|entry| entry.id == "w4") {
            entry.state = UnitState::Ended;
            entry.verdict = Some(Verdict::Passed);
        }
        Ok(())
    })
    .expect("mark w4 passed");
    assert_decides_on_w1("w4 passed", &fixture.watch("20"));
}

#[test]
fn the_watch_command_reports_a_blocked_chain() {
    assert_blocked_chains_are_reported();
    assert_an_independent_unit_is_waited_for();
}

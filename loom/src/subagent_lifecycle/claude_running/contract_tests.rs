//! Contracts: a worker whose own transcript, at the path the start hook
//! derived for it, records its `SubagentHandback` counts as returned without a
//! stop record; a path naming another agent's file or holding `..` proves
//! nothing. A start older than the bound stays running while its proven
//! transcript grows, and expires once the transcript falls silent.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::json;
use tempfile::TempDir;

use super::{claude_start_running, unpaired_start_bound};
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::subagent_lifecycle::store::replay;

const STAGE: &str = "stage-a";
const SESSION: &str = "loom-session-a";
const PARENT: &str = "parent-uuid-a";
const AGENT: &str = "agent-a";

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl"
);

/// Rows `first..=last` (1-based) of the recorded worker transcript. Rows 11 to
/// 14 end in a `SubagentHandback` call and its result; rows 11 and 12 hold no
/// handback.
fn fixture_rows(first: usize, last: usize) -> String {
    let text = fs::read_to_string(FIXTURE).unwrap();
    text.lines()
        .skip(first - 1)
        .take(last + 1 - first)
        .map(|line| format!("{line}\n"))
        .collect()
}

struct Ledger {
    _temp: TempDir,
    work: PathBuf,
    claude: PathBuf,
}

fn ledger() -> Ledger {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let work = root.join("work");
    fs::create_dir_all(&work).unwrap();
    let stage = Stage {
        id: STAGE.to_owned(),
        status: StageStatus::Executing,
        session: Some(SESSION.to_owned()),
        ..Stage::new(STAGE.to_owned(), None)
    };
    create_stage(&stage, &work).unwrap();
    Ledger {
        _temp: temp,
        work,
        claude: root.join("claude-project"),
    }
}

impl Ledger {
    /// The transcript path the start hook derives for `agent` of `PARENT`.
    fn worker_path(&self, agent: &str) -> PathBuf {
        self.claude
            .join(PARENT)
            .join("subagents")
            .join(format!("agent-{agent}.jsonl"))
    }

    fn write_transcript(&self, path: &Path, body: &str, modified: DateTime<Utc>) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::from(modified)).unwrap();
    }

    /// One `SubagentStart` row for `AGENT`, carrying `transcript` as its
    /// `worker_transcript_path` when given.
    fn start(&self, started: DateTime<Utc>, transcript: Option<&Path>) {
        let mut row = json!({
            "agent_id": AGENT,
            "agent_type": "worker",
            "stage_id": STAGE,
            "parent_session_id": PARENT,
            "loom_session_id": SESSION,
            "ts": started.to_rfc3339_opts(SecondsFormat::Millis, true),
        });
        if let Some(path) = transcript {
            row["worker_transcript_path"] = json!(path.to_str().unwrap());
        }
        let dir = self.work.join("subagents").join(STAGE);
        fs::create_dir_all(&dir).unwrap();
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("starts.jsonl"))
            .unwrap();
        writeln!(file, "{row}").unwrap();
    }

    fn bound(&self) -> Duration {
        unpaired_start_bound(&self.work, STAGE)
    }

    fn running(&self, now: DateTime<Utc>) -> bool {
        let index = replay(&self.work).unwrap();
        claude_start_running(&index, &self.work, STAGE, SESSION, now, self.bound())
    }

    fn unreturned(&self) -> Vec<(String, String)> {
        crate::commands::verify::unreturned_workers(&self.work, STAGE, SESSION)
    }
}

/// A fresh start of `AGENT` whose row names the path `pick` returns, with a
/// handed-back transcript at `AGENT`'s own path and at another agent's path.
/// Returns the unreturned workers and whether the start reads as running.
fn handed_back_case(pick: fn(&Ledger) -> Option<PathBuf>) -> (Vec<(String, String)>, bool) {
    let now = Utc::now();
    let ledger = ledger();
    let handed_back = fixture_rows(11, 14);
    for agent in [AGENT, "agent-b"] {
        ledger.write_transcript(&ledger.worker_path(agent), &handed_back, now);
    }
    fs::create_dir_all(ledger.claude.join("elsewhere")).unwrap();
    let path = pick(&ledger);
    ledger.start(now - Duration::seconds(30), path.as_deref());
    (ledger.unreturned(), ledger.running(now))
}

#[test]
fn handed_back_start_without_stop_is_not_outstanding() {
    let (unreturned, running) = handed_back_case(|ledger| Some(ledger.worker_path(AGENT)));
    assert!(
        unreturned.is_empty(),
        "a worker whose own transcript records its handback is returned: {unreturned:?}"
    );
    assert!(!running, "a handed-back worker is not running");

    let outstanding = vec![("worker".to_owned(), AGENT.to_owned())];
    type Pick = fn(&Ledger) -> Option<PathBuf>;
    let variants: [(&str, Pick); 3] = [
        ("another agent's transcript", |ledger| {
            Some(ledger.worker_path("agent-b"))
        }),
        ("a path holding ..", |ledger| {
            let own = format!("agent-{AGENT}.jsonl");
            let path = ledger.claude.join("elsewhere").join("..").join(PARENT);
            Some(path.join("subagents").join(own))
        }),
        ("no worker_transcript_path", |_| None),
    ];
    for (label, pick) in variants {
        let (unreturned, running) = handed_back_case(pick);
        assert_eq!(unreturned, outstanding, "{label} proves no handback");
        assert!(running, "{label}: a fresh unpaired start is running");
    }
}

#[derive(Clone, Copy, Debug)]
enum Transcript {
    Growing,
    Idle,
    Absent,
}

/// A start older than the bound, whose proven transcript holds no handback
/// and was last written as `transcript` says; whether it reads as running.
fn stale_start_running(transcript: Transcript) -> bool {
    let now = Utc::now();
    let ledger = ledger();
    let bound = ledger.bound();
    let started = now - bound - Duration::seconds(60);
    let path = ledger.worker_path(AGENT);
    let working = fixture_rows(11, 12);
    match transcript {
        Transcript::Growing => {
            ledger.write_transcript(&path, &working, now - Duration::seconds(5));
            ledger.start(started, Some(&path));
        }
        Transcript::Idle => {
            let modified = now - bound - Duration::seconds(30);
            ledger.write_transcript(&path, &working, modified);
            ledger.start(started, Some(&path));
        }
        Transcript::Absent => ledger.start(started, None),
    }
    ledger.running(now)
}

#[test]
fn growing_transcript_keeps_a_start_running_past_the_bound() {
    assert!(
        stale_start_running(Transcript::Growing),
        "a subagent whose transcript grew a moment ago is alive past the bound"
    );
    assert!(
        !stale_start_running(Transcript::Idle),
        "a transcript silent for longer than the bound does not hold the start"
    );
    assert!(
        !stale_start_running(Transcript::Absent),
        "a start row without a path keeps the age-only bound"
    );
}

//! Contracts for stage `subagent-handback`: a Claude worker whose transcript
//! records a `SubagentHandback` call ends `loom subagents watch` with success
//! even without a `SubagentStop` record and past the stall budget, never hides
//! a stalled sibling, and stops counting as finished once it is resumed.
//!
//! Every scenario drives the built CLI against a throwaway `HOME`, `TMPDIR`,
//! repository and loom work directory; nothing outside the temp dir is read.

use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};
use tempfile::{Builder, TempDir};

const STAGE: &str = "handback-wait-stage";
const LOOM_SESSION: &str = "loom-session-handback-wait";
const PARENT_UUID: &str = "11111111-2222-4333-8444-555555555555";
const AGENT_TYPE: &str = "loom-software-engineer";
const WORKER_A: &str = "worker-a";
const WORKER_B: &str = "worker-b";
const EXIT_TIMEOUT: i32 = 2;
const EXIT_STALLED: i32 = 6;

/// A finished Claude subagent transcript: the main thread ran a general-purpose
/// agent that replied through `SubagentHandback`.
const HANDBACK_FIXTURE: &str =
    include_str!("fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl");

/// Rows 11 to 14 (zero-based) of the fixture: api-request, the assistant
/// `SubagentHandback` call, its user tool result, and a bookkeeping attachment.
fn handback_rows() -> Vec<String> {
    let rows: Vec<String> = HANDBACK_FIXTURE
        .lines()
        .skip(11)
        .take(4)
        .map(str::to_owned)
        .collect();
    let kinds: Vec<String> = rows
        .iter()
        .map(|row| {
            let value: Value = serde_json::from_str(row).expect("parse fixture row");
            value["type"].as_str().unwrap_or_default().to_owned()
        })
        .collect();
    assert_eq!(kinds, ["api-request", "assistant", "user", "attachment"]);
    assert!(
        rows[1].contains("\"name\":\"SubagentHandback\""),
        "{}",
        rows[1]
    );
    assert!(rows[2].contains("\"type\":\"tool_result\""), "{}", rows[2]);
    rows
}

struct Fixture {
    _temp: TempDir,
    home: PathBuf,
    tmp: PathBuf,
    repo: PathBuf,
    work: PathBuf,
}

impl Fixture {
    fn new(label: &str) -> Self {
        let temp = Builder::new()
            .prefix(&format!("handback-wait-{label}-"))
            .tempdir_in(std::env::temp_dir())
            .expect("create fixture beneath TMPDIR");
        let root = fs::canonicalize(temp.path()).expect("canonical fixture root");
        let fixture = Self {
            home: root.join("home"),
            tmp: root.join("tmp"),
            repo: root.join("repo"),
            work: root.join("work"),
            _temp: temp,
        };
        for dir in [&fixture.home, &fixture.tmp, &fixture.repo, &fixture.work] {
            fs::create_dir_all(dir).expect("create fixture directory");
        }
        init_git(&fixture.repo);
        write_stage_and_session(&fixture.work, &fixture.repo);
        fs::create_dir_all(fixture.project_dir()).expect("create project dir");
        fs::write(fixture.parent_transcript(), "{\"type\":\"parent\"}\n")
            .expect("write parent transcript");
        fixture
    }

    fn project_dir(&self) -> PathBuf {
        let slug: String = self
            .repo
            .to_string_lossy()
            .chars()
            .map(|c| if c == '/' || c == '.' { '-' } else { c })
            .collect();
        self.home.join(".claude/projects").join(slug)
    }

    fn parent_transcript(&self) -> PathBuf {
        self.project_dir().join(format!("{PARENT_UUID}.jsonl"))
    }

    fn worker_transcript(&self, agent: &str) -> PathBuf {
        self.project_dir()
            .join(PARENT_UUID)
            .join("subagents")
            .join(format!("agent-{agent}.jsonl"))
    }

    /// Record the worker's `SubagentStart` row (no `SubagentStop` is ever
    /// written) and its transcript, last modified `age` ago.
    fn add_worker(&self, agent: &str, rows: &[String], age: Duration) {
        let path = self.worker_transcript(agent);
        fs::create_dir_all(path.parent().expect("transcript parent")).expect("create subagents");
        let mut body = rows.join("\n");
        body.push('\n');
        fs::write(&path, body).expect("write worker transcript");
        set_age(&path, age);
        let start = json!({
            "agent_id": agent,
            "agent_type": AGENT_TYPE,
            "stage_id": STAGE,
            "parent_session_id": PARENT_UUID,
            "loom_session_id": LOOM_SESSION,
            "ts": "2026-11-10T07:10:34.000Z",
        });
        let starts = self.work.join("subagents").join(STAGE).join("starts.jsonl");
        append_line(&starts, &start.to_string());
    }

    /// Append a fresh user text row (a resume message) to the worker transcript.
    fn resume(&self, agent: &str) {
        let row = json!({
            "type": "user",
            "isSidechain": true,
            "agentId": agent,
            "timestamp": chrono::Utc::now()
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            "message": {"role": "user", "content": "Continue: also check the README."},
        });
        let path = self.worker_transcript(agent);
        append_line(&path, &row.to_string());
        set_age(&path, Duration::ZERO);
    }

    fn watch(&self, agents: &[&str], timeout: u64, stall_secs: u64) -> Output {
        let selectors: Vec<String> = agents.iter().map(|a| format!("claude:{a}")).collect();
        let mut command = Command::new(env!("CARGO_BIN_EXE_loom"));
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("LOOM_") {
                command.env_remove(key);
            }
        }
        command.args(["subagents", "watch"]);
        for selector in &selectors {
            command.args(["--worker", selector]);
        }
        command
            .args(["--timeout", &timeout.to_string()])
            .args(["--stall-secs", &stall_secs.to_string(), "--json"])
            .current_dir(&self.repo)
            .env("HOME", &self.home)
            .env("TMPDIR", &self.tmp)
            .env("LOOM_STAGE_ID", STAGE)
            .env("LOOM_SESSION_ID", LOOM_SESSION)
            .env("LOOM_WORK_DIR", &self.work)
            .env("LOOM_WORKTREE_PATH", &self.repo);
        command.output().expect("run built loom CLI")
    }
}

fn init_git(repo: &Path) {
    let output = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(repo)
        .output()
        .expect("git init fixture repository");
    assert!(output.status.success(), "git init failed: {output:?}");
}

fn write_stage_and_session(work: &Path, repo: &Path) {
    fs::create_dir_all(work.join("stages")).expect("create stages");
    fs::create_dir_all(work.join("sessions")).expect("create sessions");
    let stage = format!(
        "---\nid: {STAGE}\nname: Handback wait\ndescription: Fixture\nstatus: executing\ndependencies: []\nparallel_group: null\nacceptance: []\nfiles: []\nplan_id: null\nworktree: {}\nsession: {LOOM_SESSION}\nparent_stage: null\nchild_stages: []\ncreated_at: \"2026-11-10T07:00:00Z\"\nupdated_at: \"2026-11-10T07:00:00Z\"\ncompleted_at: null\nclose_reason: null\n---\n",
        repo.display()
    );
    fs::write(work.join(format!("stages/01-{STAGE}.md")), stage).expect("write stage");
    let session = format!(
        "---\nid: {LOOM_SESSION}\nstage_id: {STAGE}\nworktree_path: {}\npid: null\nstatus: running\ncontext_tokens: 0\ncreated_at: \"2026-11-10T07:00:00Z\"\nlast_active: \"2026-11-10T07:00:00Z\"\n---\n",
        repo.display()
    );
    fs::write(work.join(format!("sessions/{LOOM_SESSION}.md")), session).expect("write session");
}

fn append_line(path: &Path, line: &str) {
    fs::create_dir_all(path.parent().expect("JSONL parent")).expect("create JSONL parent");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("open JSONL file");
    writeln!(file, "{line}").expect("append JSONL row");
}

fn set_age(path: &Path, age: Duration) {
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open transcript for mtime");
    file.set_modified(SystemTime::now() - age)
        .expect("set transcript mtime");
}

/// An old assistant text row with no handback: a worker whose turn ended an
/// hour ago and that never stopped or handed back.
fn stale_text_rows(agent: &str) -> Vec<String> {
    let stamped = chrono::Utc::now() - chrono::Duration::hours(1);
    let row = json!({
        "type": "assistant",
        "isSidechain": true,
        "agentId": agent,
        "timestamp": stamped.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        "message": {"role": "assistant", "content": [{"type": "text", "text": "partial notes"}]},
    });
    vec![row.to_string()]
}

fn terminal_event(output: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap_or_else(|| {
        panic!(
            "no wait event on stdout; stderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    serde_json::from_str(last).expect("parse terminal wait event")
}

fn assert_exit(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

const HOUR: Duration = Duration::from_secs(3600);

/// Control run: the old handed-back worker watched alone under `stall_secs`
/// ends the wait with success. Without it a scenario whose expected outcome
/// matches a recogniser that ignores the handback would pass vacuously: the
/// trailing attachment row leaves such a worker `Active`, never stalled.
fn assert_handed_back_worker_succeeds_alone(label: &str, timeout: u64, stall_secs: u64) {
    let control = Fixture::new(label);
    control.add_worker(WORKER_A, &handback_rows(), HOUR);
    let output = control.watch(&[WORKER_A], timeout, stall_secs);
    assert_exit(&output, 0);
    let terminal = terminal_event(&output);
    assert_eq!(terminal["outcome"], "succeeded", "{terminal}");
}

#[test]
fn handback_without_stop_ends_in_success() {
    let fixture = Fixture::new("success");
    fixture.add_worker(WORKER_A, &handback_rows(), HOUR);

    let output = fixture.watch(&[WORKER_A], 20, 1);

    assert_exit(&output, 0);
    let terminal = terminal_event(&output);
    assert_eq!(terminal["outcome"], "succeeded", "{terminal}");
    assert_eq!(
        terminal["workers"],
        json!([{"kind": "claude", "id": WORKER_A}]),
        "{terminal}"
    );
}

#[test]
fn handback_with_stalled_sibling_exits_6() {
    assert_handed_back_worker_succeeds_alone("sibling-control", 20, 1);

    let fixture = Fixture::new("sibling");
    fixture.add_worker(WORKER_A, &handback_rows(), HOUR);
    fixture.add_worker(WORKER_B, &stale_text_rows(WORKER_B), HOUR);

    let output = fixture.watch(&[WORKER_A, WORKER_B], 20, 1);

    assert_exit(&output, EXIT_STALLED);
    let terminal = terminal_event(&output);
    assert_eq!(terminal["outcome"], "stalled", "{terminal}");
    let detail = terminal["detail"].as_str().expect("stalled detail");
    assert!(detail.contains("claude:worker-b"), "{detail}");
    assert!(!detail.contains("claude:worker-a"), "{detail}");
}

#[test]
fn handback_then_resume_is_not_terminal() {
    // The same transcript, not resumed, is finished under these exact flags,
    // so the resumed run below differs from it only by the resume row.
    assert_handed_back_worker_succeeds_alone("resume-control", 2, 7200);

    let fixture = Fixture::new("resume");
    fixture.add_worker(WORKER_A, &handback_rows(), HOUR);
    fixture.resume(WORKER_A);

    let output = fixture.watch(&[WORKER_A], 2, 7200);

    assert_exit(&output, EXIT_TIMEOUT);
    let terminal = terminal_event(&output);
    assert_eq!(terminal["outcome"], "timed_out", "{terminal}");
}

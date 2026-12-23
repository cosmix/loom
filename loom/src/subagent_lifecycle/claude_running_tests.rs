use super::*;
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::provider_data::ledger::StartedAgentTypeIndex;
use crate::subagent_lifecycle::store::{append_locked, replay};
use crate::subagent_lifecycle::{validate_subagent_stop, ActiveStageSession, ClaudeEnvironment};
use anyhow::{Context, Result};
use serde_json::json;
use std::fs;
use std::io::Write;
use tempfile::TempDir;

const STAGE: &str = "stage-a";
const SESSION: &str = "loom-session-a";
const PARENT: &str = "parent-uuid-a";

fn stamp(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%dT%H:%M:%S.000Z").to_string()
}

fn append_row(work: &Path, stage: &str, row: &Value) -> Result<()> {
    let dir = work.join("subagents").join(stage);
    fs::create_dir_all(&dir)?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("starts.jsonl"))?;
    writeln!(file, "{row}")?;
    Ok(())
}

/// Appends a `SubagentStart` row of the way the start hook writes it.
pub(crate) fn write_start(
    work: &Path,
    stage: &str,
    session: &str,
    parent: &str,
    agent: &str,
    started: DateTime<Utc>,
) -> Result<()> {
    append_row(
        work,
        stage,
        &json!({
            "agent_id": agent,
            "agent_type": "worker",
            "stage_id": stage,
            "parent_session_id": parent,
            "loom_session_id": session,
            "ts": stamp(started),
        }),
    )
}

/// Appends the journal record the stop hook writes for `agent`, validated
/// against its start row, so a replay reads the agent as finished.
pub(crate) fn append_stop(
    work: &Path,
    stage: &str,
    session: &str,
    parent: &str,
    agent: &str,
    observed_at: DateTime<Utc>,
) -> Result<()> {
    let project = work.canonicalize()?.join("claude-project");
    let worker = project
        .join(parent)
        .join("subagents")
        .join(format!("agent-{agent}.jsonl"));
    fs::create_dir_all(worker.parent().context("worker path has no parent")?)?;
    fs::write(&worker, "{\"type\":\"assistant\"}\n")?;
    let parent_transcript = project.join(format!("{parent}.jsonl"));
    fs::write(&parent_transcript, "{\"type\":\"parent\"}\n")?;
    let env = ClaudeEnvironment {
        work_dir: work,
        stage_id: stage,
        loom_session_id: session,
        observed_at,
    };
    let active = ActiveStageSession {
        stage_id: stage,
        loom_session_id: session,
    };
    let payload = json!({
        "session_id": parent,
        "agent_id": agent,
        "agent_type": "worker",
        "agent_transcript_path": worker,
        "transcript_path": parent_transcript,
    });
    let starts = StartedAgentTypeIndex::load(Some(work));
    let record = validate_subagent_stop(&payload, &env, &starts, &active)?;
    append_locked(work, &record)?;
    Ok(())
}

struct Setup {
    work: TempDir,
}

impl Setup {
    fn new() -> Self {
        let work = TempDir::new().unwrap();
        create_stage(
            &Stage {
                id: STAGE.to_owned(),
                status: StageStatus::Executing,
                session: Some(SESSION.to_owned()),
                ..Stage::new(STAGE.to_owned(), None)
            },
            work.path(),
        )
        .unwrap();
        Self { work }
    }

    fn path(&self) -> &Path {
        self.work.path()
    }

    fn running(&self, now: DateTime<Utc>) -> bool {
        self.running_for(STAGE, SESSION, now)
    }

    fn running_for(&self, stage: &str, session: &str, now: DateTime<Utc>) -> bool {
        let index = replay(self.path()).unwrap();
        claude_start_running(
            &index,
            self.path(),
            stage,
            session,
            now,
            Duration::minutes(15),
        )
    }
}

fn at(offset_secs: i64) -> DateTime<Utc> {
    let base: DateTime<Utc> = "2026-12-06T10:00:00Z".parse().unwrap();
    base + Duration::seconds(offset_secs)
}

#[test]
fn a_start_without_a_stop_is_running() {
    let setup = Setup::new();
    assert!(!setup.running(at(0)));
    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(0)).unwrap();
    assert!(setup.running(at(30)));
}

#[test]
fn a_stop_at_or_after_the_start_ends_it_and_an_earlier_one_does_not() {
    let setup = Setup::new();
    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(10)).unwrap();
    append_stop(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(10)).unwrap();
    assert!(!setup.running(at(30)), "an equal second counts as stopped");

    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-b", at(20)).unwrap();
    assert!(setup.running(at(30)));
}

#[test]
fn a_woken_agent_runs_again_after_its_earlier_stop() {
    let setup = Setup::new();
    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(0)).unwrap();
    append_stop(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(5)).unwrap();
    assert!(!setup.running(at(8)));

    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(10)).unwrap();
    assert!(setup.running(at(12)));
}

#[test]
fn every_concurrent_agent_needs_its_own_stop() {
    let setup = Setup::new();
    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(0)).unwrap();
    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-b", at(1)).unwrap();
    append_stop(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(5)).unwrap();
    assert!(setup.running(at(8)));

    append_stop(setup.path(), STAGE, SESSION, PARENT, "agent-b", at(9)).unwrap();
    assert!(!setup.running(at(10)));
}

#[test]
fn a_stop_of_the_same_agent_id_under_another_parent_does_not_pair() {
    let setup = Setup::new();
    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(0)).unwrap();
    write_start(
        setup.path(),
        STAGE,
        SESSION,
        "parent-uuid-b",
        "agent-a",
        at(1),
    )
    .unwrap();
    append_stop(
        setup.path(),
        STAGE,
        SESSION,
        "parent-uuid-b",
        "agent-a",
        at(5),
    )
    .unwrap();
    assert!(setup.running(at(8)));
}

#[test]
fn a_start_older_than_the_bound_is_ignored_and_a_future_one_is_fresh() {
    let setup = Setup::new();
    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(0)).unwrap();
    assert!(setup.running(at(15 * 60)), "exactly at the bound is fresh");
    assert!(!setup.running(at(15 * 60 + 1)));

    assert!(setup.running(at(-3_600)), "a start in the future is fresh");
}

#[test]
fn rows_of_other_sessions_stages_and_malformed_rows_are_ignored() {
    let setup = Setup::new();
    let row = |edit: fn(&mut Value)| {
        let mut row = json!({
            "agent_id": "agent-a",
            "agent_type": "worker",
            "stage_id": STAGE,
            "parent_session_id": PARENT,
            "loom_session_id": SESSION,
            "ts": stamp(at(0)),
        });
        edit(&mut row);
        append_row(setup.path(), STAGE, &row).unwrap();
    };
    row(|row| row["loom_session_id"] = json!("other-session"));
    row(|row| row["stage_id"] = json!("other-stage"));
    row(|row| row["agent_id"] = json!(""));
    row(|row| row["parent_session_id"] = json!(7));
    row(|row| row["ts"] = json!("yesterday"));
    row(|row| {
        row.as_object_mut().unwrap().remove("ts");
    });
    row(|row| {
        row.as_object_mut().unwrap().remove("parent_session_id");
    });
    assert!(!setup.running(at(1)));

    write_start(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(0)).unwrap();
    assert!(setup.running(at(1)));
}

#[test]
fn the_bound_is_three_subagent_timeouts_and_defaults_without_a_stage() {
    let setup = Setup::new();
    assert_eq!(
        unpaired_start_bound(setup.path(), STAGE),
        Duration::seconds(900)
    );
    assert_eq!(
        unpaired_start_bound(setup.path(), "missing-stage"),
        Duration::seconds(900)
    );
    let long = Stage {
        id: "long-stage".to_owned(),
        subagent_timeout_secs: Some(600),
        ..Stage::new("long-stage".to_owned(), None)
    };
    create_stage(&long, setup.path()).unwrap();
    assert_eq!(
        unpaired_start_bound(setup.path(), "long-stage"),
        Duration::seconds(1_800)
    );
}

const HANDBACK_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl"
);

/// Appends a `SubagentStart` row that names `transcript` as the worker's.
fn write_start_with_transcript(
    work: &Path,
    stage: &str,
    session: &str,
    parent: &str,
    agent: &str,
    started: DateTime<Utc>,
    transcript: Option<&Path>,
) -> Result<()> {
    let mut row = json!({
        "agent_id": agent,
        "agent_type": "worker",
        "stage_id": stage,
        "parent_session_id": parent,
        "loom_session_id": session,
        "ts": stamp(started),
    });
    if let Some(path) = transcript {
        row["worker_transcript_path"] = json!(path.to_str().context("path is not UTF-8")?);
    }
    append_row(work, stage, &row)
}

fn start_at(setup: &Setup, started: DateTime<Utc>, transcript: Option<&Path>) {
    write_start_with_transcript(
        setup.path(),
        STAGE,
        SESSION,
        PARENT,
        "agent-a",
        started,
        transcript,
    )
    .unwrap();
}

fn transcript_path(root: &Path, agent: &str) -> PathBuf {
    root.join(PARENT)
        .join("subagents")
        .join(format!("agent-{agent}.jsonl"))
}

/// Writes `body` to `path` with `modified` as the file's mtime.
fn write_transcript(path: &Path, body: &str, modified: DateTime<Utc>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(std::time::SystemTime::from(modified))
        .unwrap();
}

/// The recorded `SubagentHandback` call, its result and the rows around them,
/// followed by `extra`.
fn write_handback(path: &Path, extra: &str, modified: DateTime<Utc>) {
    let fixture = fs::read_to_string(HANDBACK_FIXTURE).unwrap();
    let mut body: String = fixture
        .lines()
        .skip(11)
        .take(4)
        .map(|line| format!("{line}\n"))
        .collect();
    body.push_str(extra);
    write_transcript(path, &body, modified);
}

fn only_worker(setup: &Setup) -> StartedWorker {
    let mut workers = started_workers(setup.path(), STAGE, SESSION);
    assert_eq!(workers.len(), 1);
    workers.remove(0)
}

/// A handed-back file behind `named` proves nothing: the start time alone
/// decides, however fresh the file is.
fn assert_untrusted(named: &Path) {
    let setup = Setup::new();
    start_at(&setup, at(0), Some(named));
    assert!(!worker_handed_back(&only_worker(&setup)), "{named:?}");
    assert!(setup.running(at(30)), "{named:?}");
    assert!(!setup.running(at(15 * 60 + 1)), "{named:?}");
}

#[test]
fn started_workers_keeps_one_entry_per_agent_with_the_latest_start_and_path() {
    let setup = Setup::new();
    let first = setup.path().join("first.jsonl");
    let latest = setup.path().join("latest.jsonl");
    start_at(&setup, at(0), Some(&first));
    start_at(&setup, at(20), Some(&latest));
    start_at(&setup, at(10), Some(&first));

    let worker = only_worker(&setup);
    assert_eq!(worker.agent_id, "agent-a");
    assert_eq!(worker.agent_type, "worker");
    assert_eq!(worker.parent_session_id, PARENT);
    assert_eq!(worker.started, at(20));
    assert_eq!(worker.transcript, Some(latest));
}

#[test]
fn a_row_without_a_path_keeps_the_age_only_rule() {
    let setup = Setup::new();
    start_at(&setup, at(0), None);
    assert!(only_worker(&setup).transcript.is_none());
    assert!(setup.running(at(15 * 60)));
    assert!(!setup.running(at(15 * 60 + 1)));
}

#[test]
fn a_handed_back_worker_is_not_running_without_a_stop() {
    let setup = Setup::new();
    let dir = TempDir::new().unwrap();
    let path = transcript_path(dir.path(), "agent-a");
    write_handback(&path, "", at(20));
    start_at(&setup, at(0), Some(&path));

    assert!(worker_handed_back(&only_worker(&setup)));
    assert!(!setup.running(at(30)));
}

#[test]
fn a_resumed_worker_after_a_handback_is_running_again() {
    let setup = Setup::new();
    let dir = TempDir::new().unwrap();
    let path = transcript_path(dir.path(), "agent-a");
    let resume = json!({
        "type": "user",
        "message": {"role": "user", "content": [{"type": "text", "text": "continue"}]},
    });
    write_handback(&path, &format!("{resume}\n"), at(3_590));
    start_at(&setup, at(0), Some(&path));

    assert!(!worker_handed_back(&only_worker(&setup)));
    assert!(setup.running(at(3_600)));
}

#[test]
fn a_growing_transcript_keeps_a_start_running_past_the_bound() {
    let setup = Setup::new();
    let dir = TempDir::new().unwrap();
    let path = transcript_path(dir.path(), "agent-a");
    write_transcript(&path, "{\"type\":\"assistant\"}\n", at(3_540));
    start_at(&setup, at(0), Some(&path));

    assert!(setup.running(at(3_600)));
}

#[test]
fn a_silent_transcript_past_the_bound_is_not_running() {
    let setup = Setup::new();
    let dir = TempDir::new().unwrap();
    let path = transcript_path(dir.path(), "agent-a");
    write_transcript(&path, "{\"type\":\"assistant\"}\n", at(60));
    start_at(&setup, at(0), Some(&path));

    assert!(!setup.running(at(3_600)));
}

#[cfg(unix)]
#[test]
fn a_symlinked_transcript_is_no_recent_activity() {
    let setup = Setup::new();
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("target.jsonl");
    write_transcript(&target, "{\"type\":\"assistant\"}\n", at(3_590));
    let link = transcript_path(dir.path(), "agent-a");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    start_at(&setup, at(0), Some(&link));

    assert!(!setup.running(at(3_600)));
}

#[test]
fn a_path_naming_another_agent_is_not_trusted() {
    let dir = TempDir::new().unwrap();
    let path = transcript_path(dir.path(), "agent-other");
    write_handback(&path, "", at(15 * 60));
    assert_untrusted(&path);
}

#[test]
fn a_path_with_parent_dir_or_relative_form_is_not_trusted() {
    // Inside the working directory, so the relative form names a real file.
    let dir = tempfile::tempdir_in(".").unwrap();
    let own = transcript_path(dir.path(), "agent-a");
    write_handback(&own, "", at(15 * 60));

    let detour = dir.path().join(PARENT).join("..");
    assert_untrusted(&transcript_path(&detour, "agent-a"));

    let name = dir.path().file_name().unwrap();
    assert_untrusted(&transcript_path(Path::new(name), "agent-a"));
}

#[test]
fn a_stop_record_wins_before_any_transcript_read() {
    let setup = Setup::new();
    let missing = transcript_path(&setup.path().join("nowhere"), "agent-a");
    start_at(&setup, at(10), Some(&missing));
    append_stop(setup.path(), STAGE, SESSION, PARENT, "agent-a", at(10)).unwrap();

    assert!(!setup.running(at(30)));
}

#[test]
fn a_wrong_extension_is_not_trusted() {
    let dir = TempDir::new().unwrap();
    let path = transcript_path(dir.path(), "agent-a").with_extension("json");
    write_handback(&path, "", at(15 * 60));
    assert_untrusted(&path);
}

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

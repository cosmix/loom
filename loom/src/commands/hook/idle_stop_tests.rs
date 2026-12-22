use super::*;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use tempfile::TempDir;

use crate::fs::session_files::save_session;
use crate::fs::stage_store::create_stage;
use crate::host_verify::submit::quiet::AUTORUN_REQUEST_PREFIX;
use crate::host_verify::submit::{submit, Submission, SubmitRequest};
use crate::host_verify::{new_job_id, test_jobs, JobKind, JobRecord, JobState};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::Stage;
use crate::orchestrator::monitor::{write_heartbeat, Heartbeat};
use crate::subagent_lifecycle::claude_running::tests::{append_stop, write_start};
use crate::subagent_lifecycle::claude_running::unpaired_start_bound;
use crate::verify::contracts::refusal::REFUSAL_FILE;
use crate::verify::contracts::store::{
    self as contract_store, FreezeRecord, FREEZE_RECORD_VERSION,
};

fn blocking() -> StopFacts {
    StopFacts {
        owns_executing_stage: true,
        stage_session: true,
        children_quiet: Some(true),
        host_job_live: false,
        worked_since_last_block: true,
        blocks_so_far: 0,
        background_tasks: 0,
        background_notice_sent: false,
    }
}

#[test]
fn a_session_that_does_not_own_the_executing_stage_can_stop() {
    let facts = StopFacts {
        owns_executing_stage: false,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &facts), None);
}

#[test]
fn a_session_that_does_not_run_stage_work_can_stop() {
    let facts = StopFacts {
        stage_session: false,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &facts), None);
}

#[test]
fn active_or_unknown_children_let_the_session_stop() {
    for children_quiet in [Some(false), None] {
        let facts = StopFacts {
            children_quiet,
            ..blocking()
        };
        assert_eq!(decide("test-stage", &facts), None);
    }
}

#[test]
fn a_live_host_job_lets_the_session_stop() {
    let facts = StopFacts {
        host_job_live: true,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &facts), None);
}

#[test]
fn a_session_that_has_not_used_a_tool_since_the_last_block_can_stop() {
    let facts = StopFacts {
        worked_since_last_block: false,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &facts), None);
}

#[test]
fn a_session_at_the_block_limit_can_stop() {
    let facts = StopFacts {
        blocks_so_far: MAX_IDLE_STOP_BLOCKS,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &facts), None);
}

#[test]
fn the_reason_names_the_stage_and_three_recorded_exits() {
    let reason = decide("test-stage", &blocking()).unwrap();
    assert!(reason.contains("Stage test-stage"));
    assert!(reason.contains("loom stage complete test-stage"));
    assert!(reason.contains("loom stage block test-stage"));
    assert!(reason.contains("file the dispute"));
}

fn timestamp() -> DateTime<Utc> {
    "2026-11-24T09:12:28.456789Z".parse().unwrap()
}

#[test]
fn the_marker_round_trips_and_a_new_heartbeat_allows_another_block() {
    let dir = TempDir::new().unwrap();
    let scratch = safe_open_dirfd(dir.path()).unwrap();
    let timestamp = timestamp();
    assert_eq!(marker_facts(&scratch, timestamp), (0, true, false));

    let marker = Marker {
        count: 2,
        timestamp,
        background_notice_sent: true,
    };
    write_marker(&scratch, &marker).unwrap();
    assert_eq!(read_marker(&scratch).unwrap(), Some(marker));
    let next = timestamp + chrono::Duration::milliseconds(1);
    assert_eq!(marker_facts(&scratch, next), (2, true, true));
}

#[test]
fn a_symlinked_marker_counts_as_spent_even_if_its_target_is_missing() {
    let dir = TempDir::new().unwrap();
    let scratch = safe_open_dirfd(dir.path()).unwrap();
    symlink("absent", dir.path().join(MARKER_NAME)).unwrap();
    assert_eq!(
        marker_facts(&scratch, timestamp()),
        (MAX_IDLE_STOP_BLOCKS, false, true)
    );
}

#[test]
fn a_marker_with_the_current_heartbeat_timestamp_prevents_another_block() {
    let dir = TempDir::new().unwrap();
    let scratch = safe_open_dirfd(dir.path()).unwrap();
    let timestamp = timestamp();
    let marker = Marker {
        count: 1,
        timestamp,
        background_notice_sent: false,
    };
    write_marker(&scratch, &marker).unwrap();
    assert_eq!(marker_facts(&scratch, timestamp), (1, false, false));
}

#[test]
fn oversized_and_malformed_markers_count_as_spent() {
    let dir = TempDir::new().unwrap();
    let scratch = safe_open_dirfd(dir.path()).unwrap();
    let marker = dir.path().join(MARKER_NAME);
    for bytes in [
        vec![b'0'; MAX_MARKER_BYTES + 1],
        b"1\nnot-a-timestamp\n0\n".to_vec(),
        b"1\n2026-11-24T09:12:28.456789+00:00\n".to_vec(),
        b"1\n2026-11-24T09:12:28.456789+00:00\n2\n".to_vec(),
        b"1\n2026-11-24T09:12:28.456789+00:00\n0\nextra\n".to_vec(),
    ] {
        fs::write(&marker, bytes).unwrap();
        assert_eq!(
            marker_facts(&scratch, timestamp()),
            (MAX_IDLE_STOP_BLOCKS, false, true)
        );
    }
}

const STAGE_ID: &str = "test-stage";
const SESSION_ID: &str = "test-session";
const PARENT: &str = "parent-uuid-a";

struct StopFixture {
    work: TempDir,
    scratch: PathBuf,
}

impl StopFixture {
    fn new(session_type: SessionType) -> Self {
        let work = TempDir::new().unwrap();
        let scratch = work.path().join(SESSION_ID);
        fs::create_dir(&scratch).unwrap();
        fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).unwrap();
        create_stage(
            &Stage {
                id: STAGE_ID.to_owned(),
                status: StageStatus::Executing,
                session: Some(SESSION_ID.to_owned()),
                ..Stage::new(STAGE_ID.to_owned(), None)
            },
            work.path(),
        )
        .unwrap();
        save_session(
            &Session {
                id: SESSION_ID.to_owned(),
                stage_id: Some(STAGE_ID.to_owned()),
                status: SessionStatus::Running,
                session_type,
                ..Session::new()
            },
            work.path(),
        )
        .unwrap();
        let mut heartbeat = Heartbeat::new(STAGE_ID.to_owned(), SESSION_ID.to_owned());
        heartbeat.timestamp = timestamp();
        heartbeat.progress_at = Some(heartbeat.timestamp);
        write_heartbeat(work.path(), &heartbeat).unwrap();
        Self { work, scratch }
    }

    fn block(&self) -> Option<String> {
        self.block_with_tasks(0)
    }

    /// The session records a tool call: its heartbeat timestamp moves on.
    fn new_heartbeat(&self) {
        let mut heartbeat = read_heartbeat(&heartbeat_path(self.work.path(), STAGE_ID)).unwrap();
        heartbeat.timestamp += chrono::Duration::milliseconds(1);
        write_heartbeat(self.work.path(), &heartbeat).unwrap();
    }

    fn block_with_tasks(&self, background_tasks: u32) -> Option<String> {
        block_line(
            self.work.path(),
            STAGE_ID,
            SESSION_ID,
            &self.scratch,
            background_tasks,
        )
    }
}

#[test]
fn an_unreadable_host_job_record_lets_the_session_stop() {
    for session_type in [SessionType::Stage, SessionType::Contract] {
        let fixture = StopFixture::new(session_type);
        let work = fixture.work.path();
        let jobs = crate::host_verify::store::stage_dir(work, STAGE_ID).unwrap();
        fs::create_dir_all(&jobs).unwrap();
        let current = jobs.join("current.json");
        fs::write(&current, b"invalid job record").unwrap();

        assert!(load_current(work, STAGE_ID).is_err());
        assert_eq!(fixture.block(), None, "{session_type}");

        fs::remove_file(current).unwrap();
        assert!(fixture.block().is_some(), "{session_type}");
    }
}

/// A check only the daemon asked for wakes nobody, so it holds no turn open.
#[test]
fn a_check_the_daemon_started_by_itself_does_not_let_the_session_stop() {
    let autorun = format!("{AUTORUN_REQUEST_PREFIX}1");
    for (request_id, blocked) in [(autorun.as_str(), true), ("r1", false)] {
        let fixture = StopFixture::new(SessionType::Stage);
        let request = SubmitRequest {
            stage_id: STAGE_ID,
            session_id: SESSION_ID,
            request_id,
            kind: JobKind::Check,
            head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            cache: crate::verify::criteria::CachePolicy::Use,
            criteria: None,
        };
        let submission = submit(fixture.work.path(), &request, timestamp()).unwrap();
        assert!(matches!(submission, Submission::Queued(_)));

        assert_eq!(fixture.block().is_some(), blocked, "{request_id}");
    }
}

/// The end of a test job wakes nobody: the worker or the background command
/// that waits for it does, and the hook counts those by themselves.
#[test]
fn a_live_test_job_does_not_let_the_session_stop() {
    let fixture = StopFixture::new(SessionType::Stage);
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: STAGE_ID.to_owned(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: crate::verify::criteria::CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Running,
        requests: Vec::new(),
        queued_at: timestamp(),
        started_at: Some(timestamp()),
        finished_at: None,
        pid: None,
        detail: None,
    };
    test_jobs::save_record(fixture.work.path(), &record).unwrap();
    assert!(test_jobs::live(fixture.work.path(), STAGE_ID).unwrap());

    assert!(fixture.block().is_some());
}

/// Only stage, knowledge and contract writer sessions can receive a block.
#[test]
fn the_session_type_selects_the_stop_reason() {
    let stage_reason = idle_reason(STAGE_ID);
    for (session_type, expected_reason) in [
        (SessionType::Stage, Some(stage_reason.as_str())),
        (SessionType::Knowledge, Some(stage_reason.as_str())),
        (SessionType::Contract, Some(WRITER_REASON)),
        (SessionType::Adjudication, None),
        (SessionType::Merge, None),
    ] {
        let fixture = StopFixture::new(session_type);
        assert_eq!(
            block_reason(fixture.block()).as_deref(),
            expected_reason,
            "{session_type}"
        );
    }
}

const WRITER_REASON: &str = "Stage test-stage is in its contract phase, no freeze is recorded, \
and this session runs unattended: nobody reads a final message. Finish with `loom stage contracts freeze test-stage`; \
it waits for its host job, and once it prints `froze the contracts` you stop. Do not commit and do not complete \
the stage. Something only a person can give: `loom stage block test-stage \"<what is needed and why>\"`.";

fn block_reason(line: Option<String>) -> Option<String> {
    line.map(|line| {
        let decision: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(decision["decision"], "block");
        decision["reason"].as_str().unwrap().to_owned()
    })
}

#[test]
fn a_refused_writer_is_told_to_retry_with_the_same_flags() {
    let fixture = StopFixture::new(SessionType::Contract);
    fs::write(
        fixture.scratch.join(REFUSAL_FILE),
        "a test already passes\n",
    )
    .unwrap();

    assert_eq!(
        block_reason(fixture.block()).as_deref(),
        Some(
            "Stage test-stage is in its contract phase and the latest `loom stage contracts freeze test-stage` \
             was refused. Fix what it named and run it again with the same flags. Do not commit and do not \
             complete the stage. Something only a person can give: `loom stage block test-stage \
             \"<what is needed and why>\"`."
        )
    );
}

#[test]
fn an_unreadable_refusal_uses_the_regular_writer_reason() {
    let fixture = StopFixture::new(SessionType::Contract);
    symlink("missing-file", fixture.scratch.join(REFUSAL_FILE)).unwrap();

    assert_eq!(
        block_reason(fixture.block()).as_deref(),
        Some(WRITER_REASON)
    );
}

#[test]
fn a_valid_freeze_record_lets_the_writer_stop() {
    let fixture = StopFixture::new(SessionType::Contract);
    assert!(fixture.block().is_some());
    fixture.new_heartbeat();
    let record = FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: STAGE_ID.to_owned(),
        session_id: SESSION_ID.to_owned(),
        frozen_at: timestamp(),
        base: "main".to_owned(),
        files: Vec::new(),
        contracts: Vec::new(),
    };
    contract_store::write_freeze(fixture.work.path(), &record, &[]).unwrap();

    assert_eq!(fixture.block(), None);
}

#[test]
fn a_malformed_freeze_record_lets_the_writer_stop() {
    let fixture = StopFixture::new(SessionType::Contract);
    let contracts = contract_store::stage_dir(fixture.work.path(), STAGE_ID);
    fs::create_dir_all(&contracts).unwrap();
    fs::write(contracts.join("freeze.json"), b"invalid JSON").unwrap();

    assert_eq!(fixture.block(), None);
}

#[test]
fn a_writer_with_a_live_child_can_stop() {
    let fixture = StopFixture::new(SessionType::Contract);
    start_agent(&fixture, "agent-a", 5);

    assert_eq!(fixture.block(), None);
}

#[test]
fn a_writer_with_background_tasks_can_stop_without_spending_the_budget() {
    let fixture = StopFixture::new(SessionType::Contract);
    let scratch = safe_open_dirfd(&fixture.scratch).unwrap();

    assert_eq!(fixture.block_with_tasks(1), None);
    assert_eq!(read_marker(&scratch).unwrap(), None);
    assert!(fixture.block().is_some());
}

#[test]
fn writer_blocks_share_the_marker_budget_and_heartbeat_rule() {
    let fixture = StopFixture::new(SessionType::Contract);
    let scratch = safe_open_dirfd(&fixture.scratch).unwrap();

    for count in 1..=MAX_IDLE_STOP_BLOCKS {
        assert!(fixture.block().is_some(), "block {count}");
        assert_eq!(read_marker(&scratch).unwrap().unwrap().count, count);
        assert_eq!(fixture.block(), None, "heartbeat has not moved");
        fixture.new_heartbeat();
    }
    assert_eq!(fixture.block(), None, "block budget exhausted");
}

#[test]
fn a_same_session_subagent_heartbeat_can_block_once_per_timestamp() {
    let fixture = StopFixture::new(SessionType::Stage);
    let work = fixture.work.path();

    let mut heartbeat = read_heartbeat(&heartbeat_path(work, STAGE_ID)).unwrap();
    heartbeat.session_id = "other-session".to_owned();
    write_heartbeat(work, &heartbeat).unwrap();
    assert_eq!(fixture.block(), None);

    heartbeat.session_id = SESSION_ID.to_owned();
    heartbeat.subagent = true;
    write_heartbeat(work, &heartbeat).unwrap();
    assert!(fixture.block().is_some());
    assert_eq!(fixture.block(), None);

    heartbeat.timestamp += chrono::Duration::milliseconds(1);
    write_heartbeat(work, &heartbeat).unwrap();
    assert!(fixture.block().is_some());
}

#[test]
fn unknown_native_children_map_to_none_and_let_the_session_stop() {
    let fixture = StopFixture::new(SessionType::Stage);
    let work = fixture.work.path();
    let native_stage = crate::native_worker::store::stage_dir(work, STAGE_ID);
    fs::create_dir_all(native_stage.parent().unwrap()).unwrap();
    fs::write(&native_stage, b"not a worker directory").unwrap();

    assert_eq!(children_quiet(work, STAGE_ID, SESSION_ID), None);
    assert_eq!(fixture.block(), None);

    fs::remove_file(native_stage).unwrap();
    assert!(fixture.block().is_some());
}

#[test]
fn each_block_records_the_incremented_count_until_the_limit() {
    let fixture = StopFixture::new(SessionType::Stage);
    let work = fixture.work.path();
    let mut heartbeat = read_heartbeat(&heartbeat_path(work, STAGE_ID)).unwrap();
    let scratch = safe_open_dirfd(&fixture.scratch).unwrap();

    for expected in 1..=MAX_IDLE_STOP_BLOCKS {
        assert!(fixture.block().is_some(), "block {expected}");
        assert_eq!(read_marker(&scratch).unwrap().unwrap().count, expected);
        heartbeat.timestamp += chrono::Duration::milliseconds(1);
        write_heartbeat(work, &heartbeat).unwrap();
    }
    assert_eq!(fixture.block(), None);
    assert_eq!(
        read_marker(&scratch).unwrap().unwrap().count,
        MAX_IDLE_STOP_BLOCKS
    );
}

#[test]
fn background_tasks_get_their_own_reason_and_name_the_stage() {
    let reason = decide(
        "test-stage",
        &StopFacts {
            background_tasks: 2,
            ..blocking()
        },
    )
    .unwrap();
    assert!(reason.contains("test-stage"));
    assert!(reason.contains("2 background task"));
    assert!(reason.contains("not counted"));
    assert!(reason.contains("loom stage complete test-stage"));
    assert!(reason.contains("loom stage block test-stage"));
    assert_ne!(reason, decide("test-stage", &blocking()).unwrap());
}

#[test]
fn background_tasks_do_not_lift_the_limit_or_the_heartbeat_rule() {
    let spent = StopFacts {
        background_tasks: 2,
        blocks_so_far: MAX_IDLE_STOP_BLOCKS,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &spent), None);

    let no_tool_since = StopFacts {
        background_tasks: 2,
        worked_since_last_block: false,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &no_tool_since), None);
}

#[test]
fn background_task_count_reads_the_stop_payload() {
    assert_eq!(background_task_count(&json!({})), Some(0));
    assert_eq!(
        background_task_count(&json!({"stop_hook_active": false})),
        Some(0)
    );
    assert_eq!(
        background_task_count(&json!({"background_tasks": null})),
        Some(0)
    );
    assert_eq!(
        background_task_count(&json!({"background_tasks": []})),
        Some(0)
    );
    assert_eq!(
        background_task_count(&json!({"background_tasks": [{"id": "a"}, {"id": "b"}]})),
        Some(2)
    );
    assert_eq!(
        background_task_count(&json!({"background_tasks": "two"})),
        None
    );
    assert_eq!(
        background_task_count(&json!({"background_tasks": {}})),
        None
    );
}

#[test]
fn background_tasks_block_once_per_session_without_spending_the_limit() {
    let fixture = StopFixture::new(SessionType::Stage);
    let scratch = safe_open_dirfd(&fixture.scratch).unwrap();

    assert!(fixture.block_with_tasks(2).is_some());
    let marker = read_marker(&scratch).unwrap().unwrap();
    assert_eq!((marker.count, marker.background_notice_sent), (0, true));

    for _ in 0..4 {
        fixture.new_heartbeat();
        assert_eq!(fixture.block_with_tasks(2), None);
    }
    assert_eq!(read_marker(&scratch).unwrap().unwrap().count, 0);

    fixture.new_heartbeat();
    assert!(fixture.block().is_some());
    let marker = read_marker(&scratch).unwrap().unwrap();
    assert_eq!((marker.count, marker.background_notice_sent), (1, true));
}

#[test]
fn a_decision_with_a_sent_notice_lets_background_waiters_stop_only() {
    let sent = StopFacts {
        background_tasks: 2,
        background_notice_sent: true,
        ..blocking()
    };
    assert_eq!(decide("test-stage", &sent), None);
    let idle = StopFacts {
        background_tasks: 0,
        ..sent
    };
    assert!(decide("test-stage", &idle).is_some());
}

fn start_agent(fixture: &StopFixture, agent: &str, age_secs: i64) {
    let started = Utc::now() - chrono::Duration::seconds(age_secs);
    write_start(
        fixture.work.path(),
        STAGE_ID,
        SESSION_ID,
        PARENT,
        agent,
        started,
    )
    .unwrap();
}

fn stop_agent(fixture: &StopFixture, agent: &str, age_secs: i64) {
    let observed = Utc::now() - chrono::Duration::seconds(age_secs);
    append_stop(
        fixture.work.path(),
        STAGE_ID,
        SESSION_ID,
        PARENT,
        agent,
        observed,
    )
    .unwrap();
}

#[test]
fn a_running_subagent_never_blocks_however_often_the_heartbeat_moves() {
    let fixture = StopFixture::new(SessionType::Stage);
    start_agent(&fixture, "agent-a", 5);
    for _ in 0..5 {
        fixture.new_heartbeat();
        assert_eq!(fixture.block(), None);
    }
}

#[test]
fn a_stopped_subagent_lets_the_counted_block_resume_up_to_the_limit() {
    let fixture = StopFixture::new(SessionType::Stage);
    let scratch = safe_open_dirfd(&fixture.scratch).unwrap();
    start_agent(&fixture, "agent-a", 20);
    fixture.new_heartbeat();
    assert_eq!(fixture.block(), None);

    stop_agent(&fixture, "agent-a", 10);
    for expected in 1..=MAX_IDLE_STOP_BLOCKS {
        fixture.new_heartbeat();
        assert!(fixture.block().is_some(), "block {expected}");
        assert_eq!(read_marker(&scratch).unwrap().unwrap().count, expected);
    }
    fixture.new_heartbeat();
    assert_eq!(fixture.block(), None);
}

#[test]
fn a_start_past_the_bound_no_longer_holds_the_session() {
    let fixture = StopFixture::new(SessionType::Stage);
    let bound = unpaired_start_bound(fixture.work.path(), STAGE_ID);
    start_agent(&fixture, "agent-a", bound.num_seconds() + 60);
    assert!(fixture.block().is_some());
}

#[test]
fn every_concurrent_subagent_must_stop_before_the_block_resumes() {
    let fixture = StopFixture::new(SessionType::Stage);
    start_agent(&fixture, "agent-a", 30);
    start_agent(&fixture, "agent-b", 29);
    stop_agent(&fixture, "agent-a", 10);
    fixture.new_heartbeat();
    assert_eq!(fixture.block(), None);

    stop_agent(&fixture, "agent-b", 5);
    fixture.new_heartbeat();
    assert!(fixture.block().is_some());
}

#[test]
fn a_companion_writer_is_blocked_by_its_own_heartbeat() {
    let fixture = StopFixture::new(SessionType::Stage);
    let work = fixture.work.path();
    let writer_id = "writer-session";
    let writer_scratch = work.join(writer_id);
    fs::create_dir(&writer_scratch).unwrap();
    fs::set_permissions(&writer_scratch, fs::Permissions::from_mode(0o700)).unwrap();
    let stage = crate::fs::stage_store::update_stage(STAGE_ID, work, |stage| {
        stage.unit_record.contract_session = Some(writer_id.to_owned());
        Ok(())
    })
    .unwrap();
    let save_writer = |session_type| {
        save_session(
            &Session {
                id: writer_id.to_owned(),
                stage_id: Some(STAGE_ID.to_owned()),
                status: SessionStatus::Running,
                session_type,
                ..Session::new()
            },
            work,
        )
        .unwrap();
    };
    save_writer(SessionType::Contract);
    let mut writer_hb = Heartbeat::new(STAGE_ID.to_owned(), writer_id.to_owned());
    writer_hb.timestamp = timestamp();
    let writer_hb_path = contract_heartbeat_path(work, STAGE_ID);
    fs::write(
        &writer_hb_path,
        serde_json::to_string_pretty(&writer_hb).unwrap(),
    )
    .unwrap();

    let blocked = block_line(work, STAGE_ID, writer_id, &writer_scratch, 0);
    assert_eq!(block_reason(blocked).as_deref(), Some(WRITER_REASON));

    fs::remove_file(&writer_hb_path).unwrap();
    assert_eq!(
        block_line(work, STAGE_ID, writer_id, &writer_scratch, 0),
        None
    );

    save_writer(SessionType::Stage);
    assert!(stop_role(&stage, work, writer_id).is_none());
}

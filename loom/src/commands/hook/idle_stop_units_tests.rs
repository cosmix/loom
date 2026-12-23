use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::{read_marker, unit_stop_reason, MAX_UNIT_STOP_BLOCKS, UNIT_MARKER_NAME};
use crate::commands::hook::idle_stop::block_line;
use crate::fs::safe_fs::safe_open_dirfd;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::create_stage;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::units::Lane;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::monitor::{heartbeat_path, write_heartbeat, Heartbeat};
use crate::subagent_lifecycle::claude_running::tests::write_start;
use crate::units::queue::{self, QueueEntry, UnitKind, UnitState};
use crate::units::token::{self, ClaimToken};

const STAGE_ID: &str = "test-stage";
const SESSION_ID: &str = "test-session";

fn at(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_700_000_000 + secs, 0).unwrap()
}

fn make_entry(unit_id: &str) -> QueueEntry {
    let brief = format!("docs/briefs/{unit_id}.md");
    QueueEntry {
        id: unit_id.to_owned(),
        kind: UnitKind::Implement,
        lane: Lane::Haiku,
        agent_type: Some("loom-software-developer".to_owned()),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        brief: brief.clone(),
        plan_brief: brief,
        after: Vec::new(),
        owns: vec![format!("src/{unit_id}.rs")],
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Admitted,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

fn make_token(unit_id: &str) -> ClaimToken {
    let brief = format!("docs/briefs/{unit_id}.md");
    ClaimToken {
        unit_id: unit_id.to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: "loom-software-developer".to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: token::prompt_head(STAGE_ID, unit_id, 1, &brief),
        scope: None,
        admitted_at: at(0),
    }
}

fn setup_dirs() -> (TempDir, PathBuf) {
    let work = TempDir::new().unwrap();
    let scratch = work.path().join(SESSION_ID);
    fs::create_dir(&scratch).unwrap();
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).unwrap();
    (work, scratch)
}

fn seed_queue_and_tokens(work: &Path, unit_ids: &[&str]) -> Vec<ClaimToken> {
    queue::update(work, STAGE_ID, |q| {
        for unit_id in unit_ids {
            q.units.push(make_entry(unit_id));
        }
        Ok(())
    })
    .unwrap();
    unit_ids
        .iter()
        .map(|unit_id| {
            let tok = make_token(unit_id);
            token::write(work, STAGE_ID, &tok).unwrap();
            tok
        })
        .collect()
}

fn setup_stage_session(work: &Path) {
    create_stage(
        &Stage {
            id: STAGE_ID.to_owned(),
            status: StageStatus::Executing,
            session: Some(SESSION_ID.to_owned()),
            ..Stage::new(STAGE_ID.to_owned(), None)
        },
        work,
    )
    .unwrap();
    save_session(
        &Session {
            id: SESSION_ID.to_owned(),
            stage_id: Some(STAGE_ID.to_owned()),
            status: SessionStatus::Running,
            session_type: SessionType::Stage,
            ..Session::new()
        },
        work,
    )
    .unwrap();
    let mut hb = Heartbeat::new(STAGE_ID.to_owned(), SESSION_ID.to_owned());
    hb.timestamp = at(0);
    hb.progress_at = Some(hb.timestamp);
    write_heartbeat(work, &hb).unwrap();
}

fn reason_of(line: Option<String>) -> Option<String> {
    line.map(|line| {
        let decision: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(decision["decision"], "block");
        decision["reason"].as_str().unwrap().to_owned()
    })
}

#[test]
fn admitted_units_block_the_stop_with_their_lines() {
    let (work, scratch) = setup_dirs();
    let tokens = seed_queue_and_tokens(work.path(), &["w1", "w2"]);
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();

    let reason = unit_stop_reason(work.path(), STAGE_ID, &scratch_fd).unwrap();
    assert!(reason.contains(&token::spawn_line(&tokens[0], None)));
    assert!(reason.contains(&token::spawn_line(&tokens[1], None)));
    assert!(reason.contains("loom subagents watch --queue"));
}

#[test]
fn admitted_units_block_a_stop_three_times() {
    let (work, scratch) = setup_dirs();
    seed_queue_and_tokens(work.path(), &["w1"]);
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();
    let hb_path = heartbeat_path(work.path(), STAGE_ID);

    for call in 1..=4 {
        let mut hb = Heartbeat::new(STAGE_ID.to_owned(), SESSION_ID.to_owned());
        hb.timestamp = at(60 * call);
        hb.progress_at = Some(hb.timestamp);
        write_heartbeat(work.path(), &hb).unwrap();
        assert!(hb_path.is_file());

        let result = unit_stop_reason(work.path(), STAGE_ID, &scratch_fd);
        if call <= i64::from(MAX_UNIT_STOP_BLOCKS) {
            assert!(result.is_some(), "call {call} should block");
        } else {
            assert_eq!(result, None, "call {call} should not block");
        }
    }
}

#[test]
fn the_block_ends_when_the_units_are_spawned() {
    let (work, scratch) = setup_dirs();
    seed_queue_and_tokens(work.path(), &["w1"]);
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();

    assert!(unit_stop_reason(work.path(), STAGE_ID, &scratch_fd).is_some());
    assert_eq!(read_marker(&scratch_fd).unwrap(), Some(1));

    token::claim(work.path(), STAGE_ID, "w1").unwrap().unwrap();
    assert_eq!(unit_stop_reason(work.path(), STAGE_ID, &scratch_fd), None);
    assert_eq!(read_marker(&scratch_fd).unwrap(), Some(1));
}

#[test]
fn a_claimed_unit_does_not_block() {
    let (work, scratch) = setup_dirs();
    seed_queue_and_tokens(work.path(), &["w1"]);
    token::claim(work.path(), STAGE_ID, "w1").unwrap().unwrap();
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();

    assert_eq!(unit_stop_reason(work.path(), STAGE_ID, &scratch_fd), None);
}

#[test]
fn a_stage_without_a_queue_never_blocks() {
    let (work, scratch) = setup_dirs();
    token::write(work.path(), STAGE_ID, &make_token("w1")).unwrap();
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();

    assert_eq!(unit_stop_reason(work.path(), STAGE_ID, &scratch_fd), None);
}

#[test]
fn a_malformed_marker_counts_as_spent() {
    let (work, scratch) = setup_dirs();
    seed_queue_and_tokens(work.path(), &["w1"]);
    fs::write(scratch.join(UNIT_MARKER_NAME), b"x\n").unwrap();
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();

    assert_eq!(unit_stop_reason(work.path(), STAGE_ID, &scratch_fd), None);
}

#[test]
fn the_idle_marker_is_untouched() {
    let (work, scratch) = setup_dirs();
    seed_queue_and_tokens(work.path(), &["w1"]);
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();

    assert!(unit_stop_reason(work.path(), STAGE_ID, &scratch_fd).is_some());
    assert!(!scratch.join(".idle-stop").exists());
}

#[test]
fn a_filed_dispute_answers_before_the_unit_rule() {
    let (work, scratch) = setup_dirs();
    setup_stage_session(work.path());
    seed_queue_and_tokens(work.path(), &["w1"]);

    let req_id = crate::relay::new_request_id();
    let filings =
        std::collections::BTreeMap::from([(req_id.as_str(), "loom stage dispute-criterion")]);
    let round = json!({
        "v": 2,
        "stage_id": STAGE_ID,
        "session_id": SESSION_ID,
        "disputes": [],
        "filings": filings,
    });
    fs::write(scratch.join("verdict-wait-round.json"), round.to_string()).unwrap();
    let inbox = work.path().join("inbox").join(SESSION_ID);
    fs::create_dir_all(&inbox).unwrap();
    fs::write(inbox.join(format!("{req_id}.json")), b"{}").unwrap();

    let reason = reason_of(block_line(work.path(), STAGE_ID, SESSION_ID, &scratch, 0)).unwrap();
    assert!(
        reason.contains("loom stage verdict test-stage --wait 540"),
        "{reason}"
    );
    assert!(!scratch.join(UNIT_MARKER_NAME).exists());
}

#[test]
fn a_unit_block_comes_before_the_children_quiet_gate() {
    let (work, scratch) = setup_dirs();
    setup_stage_session(work.path());
    let tokens = seed_queue_and_tokens(work.path(), &["w1"]);

    // A live subagent holds the children-quiet gate open, yet the unit rule still blocks.
    let started = Utc::now() - chrono::Duration::seconds(5);
    write_start(
        work.path(),
        STAGE_ID,
        SESSION_ID,
        "parent-uuid-a",
        "agent-a",
        started,
    )
    .unwrap();

    let reason = reason_of(block_line(work.path(), STAGE_ID, SESSION_ID, &scratch, 0)).unwrap();
    assert!(
        reason.contains(&token::spawn_line(&tokens[0], None)),
        "{reason}"
    );
    assert!(reason.contains("loom subagents watch --queue"), "{reason}");
    assert!(!scratch.join(".idle-stop").exists());
}

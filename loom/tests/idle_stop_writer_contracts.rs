//! Contract `contract-writer-stop-blocks-until-freeze`: the built
//! `loom hook idle-stop` blocks an unattended contract writer of an
//! `Executing` stage while no freeze record exists, through the same marker,
//! budget and once-per-heartbeat rule as a stage session, and leaves the
//! stage session's own reason exactly as it is.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chrono::Utc;
use loom::fs::session_files::save_session;
use loom::fs::stage_store::save_stage;
use loom::models::session::{Session, SessionStatus, SessionType};
use loom::models::stage::{Stage, StageStatus};
use loom::orchestrator::monitor::{heartbeat_path, read_heartbeat, write_heartbeat, Heartbeat};
use loom::verify::contracts::store::{
    load_freeze, write_freeze, FreezeRecord, FREEZE_RECORD_VERSION,
};
use serde_json::Value;
use tempfile::TempDir;

const STAGE: &str = "s1";
const SESSION: &str = "sess-1";

/// The stage-session reason `loom hook idle-stop` prints for stage `s1` today.
const STAGE_SESSION_REASON: &str = "Stage s1 is still Executing and this session runs unattended: \
nobody reads a final message. End in a recorded state. (1) Finish: commit, then \
`loom stage complete s1`. (2) A wrong check, contract, finding or integrity event: file the \
dispute that names it; a refused commit does not stop a filing. (3) Something only a person \
can give (a credential, a host install, a decision, a denied permission): `loom stage block s1 \
\"<what is needed and why>\"`, or AskUserQuestion when one answer unblocks you. If a background \
command or agent of yours is still running, wait for it; this notice does not repeat until the \
session records a new heartbeat.";

struct StopFixture {
    _dir: TempDir,
    work: PathBuf,
    scratch: PathBuf,
}

impl StopFixture {
    /// Stage `s1` Executing with session `sess-1` of `session_type`, a
    /// heartbeat, no children, no host job, and a 0700 scratch directory
    /// named for the session under its own parent.
    fn new(session_type: SessionType) -> Self {
        let dir = TempDir::new().expect("create fixture dir");
        let root = fs::canonicalize(dir.path()).expect("canonicalize fixture dir");
        let work = root.join("repo/.loom/work");
        fs::create_dir_all(&work).expect("create work dir");
        let stage = Stage {
            id: STAGE.to_string(),
            status: StageStatus::Executing,
            session: Some(SESSION.to_string()),
            ..Stage::new(STAGE.to_string(), None)
        };
        save_stage(&stage, &work).expect("save stage");
        let scratch = root.join("scratch").join(SESSION);
        fs::create_dir_all(&scratch).expect("create scratch dir");
        fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).expect("chmod scratch");
        let fixture = Self {
            _dir: dir,
            work,
            scratch,
        };
        fixture.set_session_type(session_type);
        write_heartbeat(
            &fixture.work,
            &Heartbeat::new(STAGE.to_string(), SESSION.to_string()),
        )
        .expect("write heartbeat");
        fixture
    }

    fn set_session_type(&self, session_type: SessionType) {
        let session = Session {
            id: SESSION.to_string(),
            stage_id: Some(STAGE.to_string()),
            status: SessionStatus::Running,
            session_type,
            ..Session::new()
        };
        save_session(&session, &self.work).expect("save session");
    }

    /// The session records a tool call: its heartbeat timestamp moves on.
    fn new_heartbeat(&self) {
        let path = heartbeat_path(&self.work, STAGE);
        let mut heartbeat = read_heartbeat(&path).expect("read heartbeat");
        heartbeat.timestamp += chrono::Duration::milliseconds(5);
        write_heartbeat(&self.work, &heartbeat).expect("rewrite heartbeat");
    }

    /// Runs the built `loom hook idle-stop` on a Stop payload and returns the
    /// block reason it printed, or `None` when it printed nothing.
    fn stop(&self) -> Option<String> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_loom"))
            .args(["hook", "idle-stop"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.scratch.parent().expect("scratch parent"))
            .env("LOOM_STAGE_ID", STAGE)
            .env("LOOM_SESSION_ID", SESSION)
            .env("LOOM_WORK_DIR", &self.work)
            .env("LOOM_SCRATCH_DIR", &self.scratch)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn loom hook idle-stop");
        let payload =
            br#"{"hook_event_name":"Stop","session_id":"claude-1","stop_hook_active":false}"#;
        let mut stdin = child.stdin.take().expect("hook stdin");
        stdin.write_all(payload).expect("write Stop payload");
        drop(stdin);
        let output = child.wait_with_output().expect("wait for idle-stop");
        assert!(output.status.success(), "idle-stop must always exit 0");
        let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
        let line = stdout.trim();
        if line.is_empty() {
            return None;
        }
        let decision: Value = serde_json::from_str(line).expect("one JSON object");
        assert_eq!(decision["decision"], "block", "{line}");
        Some(decision["reason"].as_str().expect("reason").to_string())
    }

    fn freeze_dir(&self) -> PathBuf {
        self.work.join("contracts").join(STAGE)
    }
}

fn assert_writer_reason(reason: &str) {
    let lower = reason.to_lowercase();
    for needle in [
        "loom stage contracts freeze s1",
        "do not commit",
        "loom stage block s1",
    ] {
        assert!(
            lower.contains(needle),
            "writer reason lacks {needle:?}: {reason}"
        );
    }
}

fn valid_freeze_record(work: &Path) {
    let record = FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: STAGE.to_string(),
        session_id: SESSION.to_string(),
        frozen_at: Utc::now(),
        base: "main".to_string(),
        files: Vec::new(),
        contracts: Vec::new(),
    };
    write_freeze(work, &record, &[]).expect("write freeze record");
    assert!(matches!(load_freeze(work, STAGE), Ok(Some(_))));
}

/// The whole contract in one test, the one loom runs: a stage session keeps
/// its reason first, so a writer change cannot hide a stage-session change.
#[test]
fn contract_writer_stop_blocks_until_freeze() {
    stage_sessions_keep_their_reason_and_merge_sessions_stop();
    writer_is_blocked_once_per_heartbeat_up_to_the_budget();
    writer_blocks_spend_the_marker_a_stage_session_uses();
    a_recorded_or_unreadable_freeze_lets_the_writer_stop();
    a_refused_freeze_gets_the_rerun_reason();
}

fn writer_is_blocked_once_per_heartbeat_up_to_the_budget() {
    let fixture = StopFixture::new(SessionType::Contract);
    let first = fixture
        .stop()
        .expect("an unfrozen contract writer is blocked");
    assert_writer_reason(&first);
    assert_eq!(
        fixture.stop(),
        None,
        "no new heartbeat since the last block"
    );

    fixture.new_heartbeat();
    assert_writer_reason(&fixture.stop().expect("second block after a new heartbeat"));
    fixture.new_heartbeat();
    assert_writer_reason(&fixture.stop().expect("third block after a new heartbeat"));
    fixture.new_heartbeat();
    assert_eq!(fixture.stop(), None, "the budget of three blocks is spent");
}

fn writer_blocks_spend_the_marker_a_stage_session_uses() {
    let fixture = StopFixture::new(SessionType::Contract);
    assert!(fixture.stop().is_some(), "first writer block");
    fixture.new_heartbeat();
    assert!(fixture.stop().is_some(), "second writer block");

    fixture.set_session_type(SessionType::Stage);
    fixture.new_heartbeat();
    assert!(
        fixture.stop().is_some(),
        "third block, now as a stage session"
    );
    fixture.new_heartbeat();
    assert_eq!(
        fixture.stop(),
        None,
        "writer and stage blocks share one budget"
    );
}

fn a_recorded_or_unreadable_freeze_lets_the_writer_stop() {
    let frozen = StopFixture::new(SessionType::Contract);
    assert!(frozen.stop().is_some(), "blocked before the freeze");
    frozen.new_heartbeat();
    valid_freeze_record(&frozen.work);
    assert_eq!(frozen.stop(), None, "a frozen writer may stop");

    let unreadable = StopFixture::new(SessionType::Contract);
    fs::create_dir_all(unreadable.freeze_dir()).expect("create contracts dir");
    fs::write(unreadable.freeze_dir().join("freeze.json"), b"{ not json")
        .expect("write invalid freeze record");
    assert_eq!(
        unreadable.stop(),
        None,
        "an unreadable freeze record counts as frozen"
    );
}

fn a_refused_freeze_gets_the_rerun_reason() {
    let fixture = StopFixture::new(SessionType::Contract);
    fs::write(
        fixture.scratch.join("contract-freeze-refused.txt"),
        "a contract test passes before the implementation exists\n",
    )
    .expect("record a refusal");
    let reason = fixture.stop().expect("a refused writer is blocked");
    assert_writer_reason(&reason);
    let lower = reason.to_lowercase();
    assert!(lower.contains("refused"), "names the refusal: {reason}");
    assert!(
        lower.contains("same flags"),
        "says to rerun with the same flags: {reason}"
    );
}

fn stage_sessions_keep_their_reason_and_merge_sessions_stop() {
    let stage = StopFixture::new(SessionType::Stage);
    let reason = stage.stop().expect("an idle stage session is blocked");
    assert_eq!(reason, STAGE_SESSION_REASON);
    assert!(!reason.to_lowercase().contains("freeze"), "{reason}");

    let merge = StopFixture::new(SessionType::Merge);
    assert_eq!(merge.stop(), None, "a merge session is never blocked");
}

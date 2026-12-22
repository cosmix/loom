//! Tests for `loom handoff`: identity resolution, and the turn-ending
//! transition that a sandboxed worktree session cannot always write.

use super::*;
use crate::models::stage::StageStatus;
use crate::test_git::{git, TestRepo};
use serial_test::serial;

/// Restores cwd on drop. `execute()` resolves its work dir from the process
/// cwd, so the test below must mutate process-global state and clean up
/// after itself even on panic (mirrors `commands/memory/handlers/tests.rs`).
pub(super) struct CwdGuard {
    original_dir: std::path::PathBuf,
}

impl CwdGuard {
    pub(super) fn new() -> Self {
        Self {
            original_dir: env::current_dir().unwrap(),
        }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        env::set_current_dir(&self.original_dir).unwrap();
    }
}

#[test]
fn test_resolve_stage_id_from_arg() {
    let stage_arg = Some("test-stage".to_string());
    let result = resolve_stage_id(&stage_arg);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "test-stage");
}

#[test]
#[serial]
fn test_resolve_stage_id_from_env() {
    let original = env::var("LOOM_STAGE_ID").ok();
    env::set_var("LOOM_STAGE_ID", "env-stage");
    let stage_arg = None;
    let result = resolve_stage_id(&stage_arg);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "env-stage");
    // Restore original value
    match original {
        Some(val) => env::set_var("LOOM_STAGE_ID", val),
        None => env::remove_var("LOOM_STAGE_ID"),
    }
}

#[test]
#[serial]
fn test_resolve_stage_id_missing() {
    let original = env::var("LOOM_STAGE_ID").ok();
    env::remove_var("LOOM_STAGE_ID");
    let stage_arg = None;
    let result = resolve_stage_id(&stage_arg);
    assert!(result.is_err());
    // Restore original value
    if let Some(val) = original {
        env::set_var("LOOM_STAGE_ID", val);
    }
}

#[test]
fn test_resolve_session_id_from_arg() {
    let session_arg = Some("test-session".to_string());
    let result = resolve_session_id(&session_arg);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "test-session");
}

#[test]
fn test_build_handoff_content() {
    let session_id = "test-session".to_string();
    let stage_id = "test-stage".to_string();

    let content = HandoffContent::new(session_id.clone(), stage_id.clone())
        .with_goals("Test goals".to_string())
        .with_current_branch(Some("main".to_string()))
        .with_files_modified(vec!["file1.rs".to_string(), "file2.rs".to_string()]);

    assert_eq!(content.session_id, session_id);
    assert_eq!(content.stage_id, stage_id);
    assert_eq!(content.goals, "Test goals");
    assert_eq!(content.current_branch, Some("main".to_string()));
    assert_eq!(content.files_modified.len(), 2);
}

#[test]
fn ceiling_trigger_marks_an_executing_stage_needing_handoff() {
    use crate::fs::stage_store::create_stage;

    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path();
    let mut stage = Stage::new("ceiling".to_string(), None);
    stage.id = "ceiling".to_string();
    stage.session = Some("implementer".to_string());
    stage.status = StageStatus::Executing;
    create_stage(&stage, work_dir).unwrap();

    end_turn_for_handoff(
        "ceiling",
        "implementer",
        work_dir,
        Path::new("ceiling-handoff-001.md"),
    )
    .unwrap();

    let reloaded = load_stage("ceiling", work_dir).unwrap();
    assert_eq!(reloaded.status, StageStatus::NeedsHandoff);
}

/// The contract writer's ceiling handoff continues the writer alone: the
/// stage belongs to the stage session, which keeps working.
#[test]
fn a_ceiling_handoff_by_another_session_leaves_the_stage_executing() {
    use crate::fs::stage_store::create_stage;

    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path();
    let mut stage = Stage::new("beside".to_string(), None);
    stage.id = "beside".to_string();
    stage.status = StageStatus::Executing;
    stage.session = Some("implementer".to_string());
    stage.unit_record.contract_session = Some("writer".to_string());
    create_stage(&stage, work_dir).unwrap();

    end_turn_for_handoff(
        "beside",
        "writer",
        work_dir,
        Path::new("beside-handoff-001.md"),
    )
    .unwrap();

    let reloaded = load_stage("beside", work_dir).unwrap();
    assert_eq!(reloaded.status, StageStatus::Executing);
}

#[test]
fn ceiling_trigger_leaves_a_stage_that_already_moved_on() {
    use crate::fs::stage_store::create_stage;

    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path();
    let mut stage = Stage::new("done".to_string(), None);
    stage.id = "done".to_string();
    stage.session = Some("implementer".to_string());
    stage.status = StageStatus::Completed;
    create_stage(&stage, work_dir).unwrap();

    end_turn_for_handoff(
        "done",
        "implementer",
        work_dir,
        Path::new("done-handoff-001.md"),
    )
    .expect("a stage that already moved on is a benign no-op, not a failure");

    let reloaded = load_stage("done", work_dir).unwrap();
    assert_eq!(reloaded.status, StageStatus::Completed);
}

#[test]
fn a_failed_transition_is_an_error_that_says_the_document_stands() {
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path();
    // No stage record at all: `update_stage` cannot read-modify-write one,
    // which is the same failure class as being unable to write it.
    let error = end_turn_for_handoff(
        "unwritable",
        "implementer",
        work_dir,
        Path::new("/w/.loom/work/handoffs/unwritable-handoff-002.md"),
    )
    .expect_err("a transition that did not happen must not report success");

    let rendered = format!("{error:#}");
    assert!(
        rendered.contains("Could not mark stage 'unwritable' NeedsHandoff"),
        "{rendered}"
    );
    assert!(
        rendered.contains("unwritable-handoff-002.md"),
        "the agent must be told the document it wrote still stands: {rendered}"
    );
    assert!(
        rendered.contains("End your turn now"),
        "the message must not read as 'retry the handoff': {rendered}"
    );
}

#[test]
#[serial]
fn a_cli_handoff_for_a_stage_with_a_journal_carries_its_memory() {
    use crate::fs::memory::{append_entry, MemoryEntry, MemoryEntryType};
    use crate::fs::stage_store::create_stage;

    let _guard = CwdGuard::new();
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("config.toml"), "").unwrap();

    let mut stage = Stage::new("journaled".to_string(), None);
    stage.id = "journaled".to_string();
    create_stage(&stage, &work_dir).unwrap();

    let entry = MemoryEntry::new(
        MemoryEntryType::Note,
        "found: the handoff wiring test itself".to_string(),
    );
    append_entry(&work_dir, "journaled", &entry).unwrap();

    env::set_current_dir(temp.path()).unwrap();
    execute(
        Some("journaled".to_string()),
        Some("some-session".to_string()),
        "manual".to_string(),
        None,
    )
    .unwrap();

    let handoffs_dir = work_dir.join("handoffs");
    let handoff_file = std::fs::read_dir(&handoffs_dir)
        .unwrap()
        .find_map(|entry| entry.ok().map(|e| e.path()))
        .expect("execute() should have written a handoff file");
    let handoff_contents = std::fs::read_to_string(&handoff_file).unwrap();

    assert!(
        handoff_contents.contains("## Stage Memory"),
        "a CLI handoff for a stage with a journal must carry it: {handoff_contents}"
    );
}

#[test]
fn only_the_ceiling_trigger_stamps_the_agent_ceiling_origin() {
    assert_eq!(
        origin_for(CEILING_TRIGGER),
        Some(HandoffOrigin::AgentCeiling)
    );
    for routine in ["precompact", "session_end", "manual"] {
        assert_eq!(
            origin_for(routine),
            None,
            "'{routine}' documents a session that keeps working"
        );
    }
}

#[derive(Default)]
struct VecSink {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl RelaySink for VecSink {
    fn stdout(&mut self) -> &mut dyn std::io::Write {
        &mut self.stdout
    }
    fn stderr(&mut self) -> &mut dyn std::io::Write {
        &mut self.stderr
    }
}

fn stage_context(scratch: &Path, worktree: &Path) -> RelayContext {
    RelayContext {
        session_id: "session-1".to_string(),
        scratch_dir: scratch.to_path_buf(),
        stage_id: Some("stage-a".to_string()),
        session_type: Some("stage".to_string()),
        worktree_path: Some(worktree.to_path_buf()),
        work_dir: None,
    }
}

/// In Relay mode, `execute` must not build or write a handoff document at
/// all: it relays the request and the daemon builds the document from the
/// session's own state (section 5, `loom handoff` row).
#[test]
fn relay_mode_writes_exactly_one_handoff_ticket_and_no_document() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    let scratch_root = TempDir::new().unwrap();
    let scratch = scratch_root.path().join("session-1");
    fs::create_dir(&scratch).unwrap();
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).unwrap();
    let worktree = TempDir::new().unwrap();
    let context = stage_context(&scratch, worktree.path());
    let mut sink = VecSink::default();

    execute_with_mode(
        Some("stage-a".to_string()),
        Some("session-1".to_string()),
        "precompact".to_string(),
        Some("note".to_string()),
        RelayMode::Relay(context),
        worktree.path(),
        &mut sink,
    )
    .unwrap();

    let tickets: Vec<_> = fs::read_dir(&scratch)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(tickets.len(), 1);
    let bytes = fs::read(&tickets[0]).unwrap();
    let ticket = crate::relay::Ticket::decode(&bytes).unwrap();
    assert_eq!(ticket.kind, RequestKind::Handoff);
    let decoded: HandoffRequest = serde_json::from_value(ticket.payload).unwrap();
    assert_eq!(decoded.trigger, "precompact");
    assert_eq!(decoded.message.as_deref(), Some("note"));

    assert!(
        !worktree.path().join(".loom").exists(),
        "relay mode must not create any handoff document on disk"
    );
    let stderr_text = String::from_utf8(sink.stderr).unwrap();
    assert!(!stderr_text.contains("End your turn"));
}

#[test]
fn relay_mode_marks_a_ceiling_trigger_end_turn() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    let scratch_root = TempDir::new().unwrap();
    let scratch = scratch_root.path().join("session-1");
    fs::create_dir(&scratch).unwrap();
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).unwrap();
    let worktree = TempDir::new().unwrap();
    let context = stage_context(&scratch, worktree.path());
    let mut sink = VecSink::default();

    execute_with_mode(
        Some("stage-a".to_string()),
        Some("session-1".to_string()),
        CEILING_TRIGGER.to_string(),
        None,
        RelayMode::Relay(context),
        worktree.path(),
        &mut sink,
    )
    .unwrap();

    let stderr_text = String::from_utf8(sink.stderr).unwrap();
    assert!(stderr_text.contains("End your turn only after the confirmation."));
}

#[test]
fn an_adjudication_session_is_refused_before_any_ticket_is_written() {
    use crate::models::session::SessionType;
    use crate::relay::emit::test_support::context_for;
    use std::fs;

    let fixture = context_for(SessionType::Adjudication);
    let mut sink = VecSink::default();

    let error = execute_with_mode(
        Some("stage-a".to_string()),
        Some("session-1".to_string()),
        "manual".to_string(),
        None,
        RelayMode::Relay(fixture.context.clone()),
        &fixture.cwd,
        &mut sink,
    )
    .unwrap_err();

    assert!(error.to_string().contains("may not relay"));
    assert_eq!(
        fs::read_dir(&fixture.context.scratch_dir).unwrap().count(),
        0
    );
}

#[test]
fn modified_files_returns_unquoted_paths_and_rename_destinations() {
    let temp = tempfile::TempDir::new().unwrap();
    let root = temp.path();
    std::fs::write(root.join("old name.txt"), "tracked\n").unwrap();
    TestRepo::builder().no_seed().init_in(root);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    git(root, &["mv", "old name.txt", "new name.txt"]);
    std::fs::write(root.join("quote\"d.txt"), "untracked\n").unwrap();
    assert_eq!(
        modified_files_in(root).unwrap(),
        ["new name.txt", "quote\"d.txt"]
    );
}

//! Regression test for retiring an untracked session on stage completion.

use std::path::Path;
use std::time::Duration;

use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::save_stage;
use crate::models::session::{Session, SessionExitReason, SessionStatus};
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::ExecutionGraph;
use crate::test_stand_in::{orphan, require_orphan_signals};

use super::Orchestrator;

/// The merged, finished knowledge stage `test-stage` naming `session_id`.
fn save_stage_naming(work_dir: &Path, session_id: &str) {
    let mut stage = Stage::new("test-stage".to_string(), None);
    stage.id = "test-stage".to_string();
    stage.status = StageStatus::Completed;
    stage.stage_type = StageType::Knowledge;
    stage.merged = true;
    stage.session = Some(session_id.to_string());
    save_stage(&stage, work_dir).unwrap();
}

fn orchestrator_in(repo_root: &Path, work_dir: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work_dir.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        kill_confirm_timeout: Duration::from_millis(300),
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

#[test]
fn a_completed_stage_kills_the_untracked_session_it_names() {
    require_orphan_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();

    let mut session = Session::new();
    session.assign_to_stage("test-stage".to_string());
    session.status = SessionStatus::Running;
    save_session(&session, &work_dir).unwrap();
    let signals_dir = work_dir.join("signals");
    std::fs::create_dir_all(&signals_dir).unwrap();
    let signal = signals_dir.join(format!("{}.md", session.id));
    std::fs::write(&signal, "signal").unwrap();

    let stand_in = orphan();
    write_test_pid_identity(&work_dir, &session, stand_in.pid()).unwrap();
    assert!(crate::process::is_process_alive(stand_in.pid()));

    save_stage_naming(&work_dir, &session.id);
    let mut orchestrator = orchestrator_in(temp.path(), &work_dir);
    assert!(!orchestrator.active_sessions.contains_key("test-stage"));

    orchestrator.handle_stage_completed("test-stage").unwrap();

    assert!(
        orchestrator
            .backend
            .wait_session_gone(&session, Duration::from_secs(2))
            .unwrap(),
        "the untracked session process must be gone after stage completion"
    );
    assert!(!signal.exists());
    let recorded = load_session_exact(&work_dir, &session.id).unwrap().unwrap();
    assert_eq!(
        (recorded.status, recorded.exit_reason),
        (SessionStatus::Completed, Some(SessionExitReason::Completed))
    );
}

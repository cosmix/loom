//! Utility functions for E2E tests

use anyhow::{Context, Result};
use loom::fs::stage_store::update_stage;
use loom::models::stage::{Stage, StageStatus, StageType};
use loom::stage_state::transition_stage;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// Complete a stage following the proper state machine transitions.
///
/// Transitions: Ready -> Executing -> Completed.
/// Also sets merged = true which is required for dependents to be triggered.
/// Flips `stage_type` to `Knowledge` so that the git ancestry check added in
/// Fix 9 (PLAN-fix-phantom-merge.md) is bypassed (knowledge stages have no
/// branch by design; these E2E tests do not initialize a real git repo).
/// Real-git regression tests for ancestry verification live separately.
/// Returns the completed stage.
pub fn complete_stage(stage_id: &str, work_dir: &Path) -> Result<Stage> {
    // First transition to Executing (required before Completed)
    transition_stage(stage_id, StageStatus::Executing, work_dir)
        .with_context(|| format!("Failed to transition {stage_id} to Executing"))?;

    // Then transition to Completed
    transition_stage(stage_id, StageStatus::Completed, work_dir)
        .with_context(|| format!("Failed to transition {stage_id} to Completed"))?;

    // Set merged = true (required for dependents to be satisfied).
    // Set stage_type = Knowledge so the git ancestry check is bypassed.
    update_stage(stage_id, work_dir, |stage| {
        stage.merged = true;
        stage.stage_type = StageType::Knowledge;
        Ok(())
    })
    .with_context(|| format!("Failed to mark stage {stage_id} as merged"))
}

/// Polls a predicate function until it returns true or timeout is reached
///
/// Useful for waiting for asynchronous operations to complete in tests
pub fn wait_for_condition<F>(predicate: F, timeout_ms: u64) -> Result<()>
where
    F: Fn() -> bool,
{
    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);

    while start.elapsed() < timeout {
        if predicate() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }

    anyhow::bail!("Timeout waiting for condition after {timeout_ms}ms")
}

/// Writes a signal file to .loom/work/signals/{session_id}.md
pub fn create_signal_file(work_dir: &Path, session_id: &str, content: &str) -> Result<()> {
    let signals_dir = work_dir.join(".loom").join("work").join("signals");
    std::fs::create_dir_all(&signals_dir).context("Failed to create signals directory")?;

    let signal_path = signals_dir.join(format!("{session_id}.md"));

    std::fs::write(&signal_path, content)
        .with_context(|| format!("Failed to write signal file: {}", signal_path.display()))?;

    Ok(())
}

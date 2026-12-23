//! Contract for the unit tick on an idle daemon: with a stage queued and none
//! executing, a tick neither panics nor writes a unit queue file.

use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::fs::stage_store::save_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::core::{Orchestrator, OrchestratorConfig};
use crate::plan::{schema::StageDefinition, ExecutionGraph};

fn work_dir(temp: &TempDir) -> PathBuf {
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    work_dir
}

fn orchestrator(temp: &TempDir) -> Orchestrator {
    let definition = StageDefinition {
        id: "stage-1".to_string(),
        name: "stage-1".to_string(),
        working_dir: ".".to_string(),
        ..Default::default()
    };
    let graph = ExecutionGraph::build(vec![definition]).unwrap();
    let config = OrchestratorConfig {
        work_dir: work_dir(temp),
        repo_root: temp.path().to_path_buf(),
        enable_skill_routing: false,
        manual_mode: true,
        auto_merge: false,
        ..Default::default()
    };
    Orchestrator::new(config, graph).unwrap()
}

fn save_queued_stage(work_dir: &Path) {
    let stage = Stage {
        id: "stage-1".to_string(),
        name: "stage-1".to_string(),
        status: StageStatus::Queued,
        ..Stage::default()
    };
    save_stage(&stage, work_dir).unwrap();
}

fn queue_files_under(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            queue_files_under(&path, found);
        } else if path.file_name().and_then(|name| name.to_str()) == Some("queue.json") {
            found.push(path);
        }
    }
}

fn assert_idle_tick_wrote_nothing(work_dir: &Path, pass: &str) {
    let stages = crate::units::queue::stages(work_dir);
    assert!(
        stages.is_empty(),
        "{pass}: the idle tick queued stages {stages:?}"
    );
    let mut files = Vec::new();
    queue_files_under(work_dir, &mut files);
    assert!(
        files.is_empty(),
        "{pass}: the idle tick wrote queue files {files:?}"
    );
}

/// With a stage queued and none executing, two unit ticks neither panic nor
/// write a unit queue file.
#[test]
fn the_tick_runs_on_an_idle_daemon() {
    let temp = tempfile::tempdir().unwrap();
    let mut orchestrator = orchestrator(&temp);
    let work = orchestrator.config.work_dir.clone();
    save_queued_stage(&work);
    orchestrator.tick_units();
    assert_idle_tick_wrote_nothing(&work, "first pass");
    orchestrator.tick_units();
    assert_idle_tick_wrote_nothing(&work, "second pass");
}

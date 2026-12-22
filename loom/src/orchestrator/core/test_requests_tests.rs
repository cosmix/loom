use std::fs;

use serial_test::serial;

use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::test_jobs::wire::{self, RequestFile};
use crate::host_verify::test_jobs::{job_ids, load_record};
use crate::host_verify::tests_complete_support::{Fixture, STAGE};
use crate::host_verify::JobState;
use crate::models::stage::StageType;
use crate::orchestrator::core::{Orchestrator, OrchestratorConfig};
use crate::orchestrator::liveness::LivenessService;
use crate::plan::ExecutionGraph;
use crate::relay::new_request_id;

fn orchestrator_for(fx: &Fixture, alive: bool) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: fx.work_dir.clone(),
        repo_root: fx.repo.clone(),
        enable_skill_routing: false,
        ..Default::default()
    };
    let graph = ExecutionGraph::build(Vec::new()).unwrap();
    let mut orchestrator = Orchestrator::new(config, graph).unwrap();
    orchestrator.liveness = LivenessService::fixed_for_tests(alive);
    orchestrator
}

#[test]
#[serial]
fn drain_test_requests_skips_a_stage_whose_session_is_dead() {
    let fx = Fixture::new(StageType::Standard, 2);
    let dir = fx.worktree.join(TEST_REQUEST_DIR);
    fs::create_dir(&dir).unwrap();
    let request = dir.join(wire::request_name(&new_request_id()));
    let file = RequestFile {
        argv: vec!["true".to_string()],
        dir: String::new(),
        timeout_secs: None,
    };
    fs::write(&request, serde_json::to_vec(&file).unwrap()).unwrap();
    let stages = [STAGE.to_string()];

    orchestrator_for(&fx, false).drain_test_requests(&stages);
    assert!(request.exists());
    assert!(job_ids(&fx.work_dir, STAGE).unwrap().is_empty());

    orchestrator_for(&fx, true).drain_test_requests(&stages);
    assert!(!request.exists());
    let job = job_ids(&fx.work_dir, STAGE).unwrap().pop().unwrap();
    let record = load_record(&fx.work_dir, STAGE, &job).unwrap().unwrap();
    assert_eq!(record.state, JobState::Queued);
    let excludes = fs::read_to_string(fx.repo.join(".git/info/exclude")).unwrap();
    assert!(excludes.contains(TEST_REQUEST_DIR), "{excludes}");
}

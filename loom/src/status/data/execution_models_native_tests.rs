use super::*;
use crate::test_native_seed::seed_invocation;

fn fixture(started: bool) -> (tempfile::TempDir, WorkDir) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".loom/work");
    std::fs::create_dir_all(&root).unwrap();
    let work = WorkDir::new(&root).unwrap();
    seed_invocation(work.root(), "s1", started);
    (temp, work)
}

#[test]
fn native_model_is_listed_as_requested() {
    let (_temp, work) = fixture(true);
    assert_eq!(
        execution_models_for_stage(&work, "s1"),
        ["gpt-6.1-terra/xhigh (requested)"]
    );
}

#[test]
fn native_requested_model_follows_spawn_models() {
    let (_temp, work) = fixture(true);
    let stage = work.root().join("subagents/s1");
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(stage.join("spawns.jsonl"), "{\"model\":\"sonnet\"}\n").unwrap();
    assert_eq!(
        execution_models_for_stage(&work, "s1"),
        ["sonnet", "gpt-6.1-terra/xhigh (requested)"]
    );
}

#[test]
fn worker_without_a_thread_lists_no_model() {
    let (_temp, work) = fixture(false);
    assert!(execution_models_for_stage(&work, "s1").is_empty());
}

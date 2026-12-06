//! Topic target tests for `loom knowledge update`.

use super::tests::setup_test_env;
use super::update;
use crate::fs::knowledge::KnowledgeDir;
use serial_test::serial;
use std::fs;

#[test]
#[serial]
fn test_update_topic_target_writes_under_category_dir() {
    let (_temp_dir, test_dir) = setup_test_env();
    let original_dir = std::env::current_dir().expect("Failed to get current dir");
    std::env::set_current_dir(&test_dir).expect("Failed to change dir");

    KnowledgeDir::new(".")
        .unwrap()
        .initialize()
        .expect("Failed to initialize knowledge");
    let result = update(
        "architecture/merge-flow".to_string(),
        Some("## Merge Flow\n\nDetails about the merge flow.".to_string()),
    );
    assert!(result.is_ok(), "update() to a topic failed: {result:?}");

    let topic_path = test_dir.join("doc/loom/knowledge/architecture/merge-flow.md");
    assert!(topic_path.exists(), "topic file should be created");
    let content = fs::read_to_string(&topic_path).unwrap();
    assert!(content.contains("Details about the merge flow"));

    std::env::set_current_dir(original_dir).expect("Failed to restore dir");
}

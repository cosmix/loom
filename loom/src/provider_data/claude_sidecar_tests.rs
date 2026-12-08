//! What the sidecar reader keeps from `agent-<id>.meta.json`, and what it
//! refuses.

use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::claude_sidecar::{read_sidecar, Sidecar};

/// A temp dir and the transcript path whose sidecar is `agent-a1.meta.json`.
fn transcript() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("agent-a1.jsonl");
    (temp, path)
}

fn read_with(sidecar: &str) -> Option<Sidecar> {
    let (_temp, path) = transcript();
    fs::write(path.with_file_name("agent-a1.meta.json"), sidecar).unwrap();
    read_sidecar(&path)
}

fn with_parent(parent: Value) -> Sidecar {
    let meta = json!({ "agentType": "loom-software-engineer", "parentAgentId": parent });
    read_with(&meta.to_string()).expect("a parseable sidecar is read")
}

#[test]
fn symlinked_sidecar_is_ignored() {
    let (temp, path) = transcript();
    let outside = temp.path().join("outside.json");
    fs::write(&outside, json!({"agentType": "loom-advisor"}).to_string()).unwrap();
    std::os::unix::fs::symlink(&outside, path.with_file_name("agent-a1.meta.json")).unwrap();

    assert!(read_sidecar(&path).is_none());
}

#[test]
fn spawned_agent_type_outranks_a_teammate_name() {
    let teammate = include_str!("../plan_server/pressure/fixtures/teammate.meta.json");

    let found = read_with(teammate).and_then(|sidecar| sidecar.agent_type);

    assert_eq!(found.as_deref(), Some("general-purpose"));
}

#[test]
fn malformed_sidecar_is_not_read() {
    assert!(read_with(r#"{"agentType":"#).is_none());
}

#[test]
fn oversize_sidecar_is_not_read() {
    let meta = json!({ "parentAgentId": "a0", "description": "x".repeat(64 * 1024) });

    assert!(read_with(&meta.to_string()).is_none());
}

#[test]
fn a_safe_parent_id_is_kept() {
    let sidecar = with_parent(json!("a0000000000000001"));

    assert_eq!(
        sidecar.parent_agent_id.as_deref(),
        Some("a0000000000000001")
    );
}

#[test]
fn an_unsafe_parent_id_is_dropped_and_the_rest_survives() {
    let hostile = [
        json!("../x"),
        json!("a\u{7}b"),
        json!(""),
        json!("a".repeat(129)),
        json!(17),
    ];
    for parent in hostile {
        let sidecar = with_parent(parent.clone());

        assert_eq!(sidecar.parent_agent_id, None, "{parent}");
        assert_eq!(
            sidecar.agent_type.as_deref(),
            Some("loom-software-engineer")
        );
    }
}

use super::*;
use serde_json::json;

fn line(role: &str, content: Value) -> String {
    json!({"type":role,"timestamp":"2020-01-01T00:00:00.000Z","message":{"role":role,"content":content}}).to_string()
}
fn write_transcript(dir: &Path, message: &str, resumed: bool) -> std::path::PathBuf {
    let path = dir.join("agent-x.jsonl");
    let mut rows = vec![
        line("user", json!("prompt")),
        line(
            "assistant",
            json!([{"type":"tool_use","id":"a","name":"SubagentHandback","input":{"message":message}}]),
        ),
        line(
            "user",
            json!([{"type":"tool_result","tool_use_id":"a","content":"ok"}]),
        ),
        json!({"type":"attachment"}).to_string(),
    ];
    if resumed {
        rows.push(line("user", json!("continue")));
    }
    fs::write(&path, rows.join("\n") + "\n").unwrap();
    path
}
#[test]
fn a_handed_back_transcript_is_done_with_its_message() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_transcript(dir.path(), "report body", false);
    let summary = analyze(&path, "x".into(), DEFAULT_DONE_DEBOUNCE_SECS, None).unwrap();
    assert_eq!(summary.state, SubagentState::Done);
    assert_eq!(summary.final_report.as_deref(), Some("report body"));
}
#[test]
fn a_blank_handback_message_is_done_without_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_transcript(dir.path(), "  ", false);
    let summary = analyze(&path, "x".into(), DEFAULT_DONE_DEBOUNCE_SECS, None).unwrap();
    assert_eq!(summary.state, SubagentState::Done);
    assert_eq!(summary.final_report, None);
}
#[test]
fn a_resumed_transcript_is_not_done_by_handback() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_transcript(dir.path(), "report body", true);
    let summary = analyze(&path, "x".into(), DEFAULT_DONE_DEBOUNCE_SECS, None).unwrap();
    assert_ne!(summary.state, SubagentState::Done);
}

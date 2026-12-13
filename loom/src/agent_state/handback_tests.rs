use super::*;
use serde_json::json;

fn call(id: &str, message: &str) -> Value {
    json!({"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":id,"name":"SubagentHandback","input":{"message":message}}]}})
}
fn result(id: &str) -> Value {
    json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"ok"}]}})
}
fn text(role: &str) -> Value {
    json!({"type":role,"message":{"role":role,"content":[{"type":"text","text":"continue"}]}})
}
#[test]
fn a_handback_followed_by_its_result_and_bookkeeping_is_terminal() {
    assert!(handed_back(&[
        call("a", "done"),
        result("a"),
        json!({"type":"attachment"}),
        json!({"type":"api-request"})
    ]));
}
#[test]
fn a_handback_with_nothing_after_it_is_terminal() {
    assert!(handed_back(&[call("a", "done")]));
}
#[test]
fn a_trailing_assistant_text_turn_keeps_it_terminal() {
    assert!(handed_back(&[call("a", "done"), text("assistant")]));
}
#[test]
fn a_later_user_message_makes_it_non_terminal() {
    for row in [
        text("user"),
        json!({"type":"user","message":{"content":"continue"}}),
    ] {
        assert!(!handed_back(&[call("a", "done"), row]));
    }
}
#[test]
fn a_later_tool_call_makes_it_non_terminal() {
    assert!(!handed_back(&[
        call("a", "done"),
        json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"b","name":"Read"}]}})
    ]));
}
#[test]
fn an_error_result_is_not_terminal() {
    let mut row = result("a");
    row["message"]["content"][0]["is_error"] = json!(true);
    assert!(!handed_back(&[call("a", "done"), row]));
}
#[test]
fn a_result_for_another_id_is_not_terminal() {
    assert!(!handed_back(&[call("a", "done"), result("b")]));
}
#[test]
fn an_empty_result_array_is_not_terminal() {
    assert!(!handed_back(&[
        call("a", "done"),
        json!({"type":"user","message":{"content":[]}})
    ]));
}
#[test]
fn the_last_handback_wins() {
    assert!(handed_back(&[
        call("a", "a"),
        result("a"),
        text("user"),
        call("b", "b"),
        result("b")
    ]));
    assert!(!handed_back(&[
        call("a", "a"),
        result("a"),
        call("b", "b"),
        text("user")
    ]));
}
#[test]
fn a_handback_inside_a_user_row_never_counts() {
    let mut row = call("a", "done");
    row["type"] = json!("user");
    assert!(!handed_back(&[row]));
}
#[test]
fn no_handback_is_not_terminal() {
    assert!(!handed_back(&[]));
    assert!(!handed_back(&[text("user"), text("assistant")]));
}
#[test]
fn the_report_is_the_message_and_blank_gives_none() {
    assert_eq!(
        handback_report(&[call("a", "done")]).as_deref(),
        Some("done")
    );
    for message in ["", "  "] {
        assert_eq!(handback_report(&[call("a", message)]), None);
    }
    assert_eq!(handback_report(&[call("a", "done"), text("user")]), None);
}
#[test]
fn a_missing_unreadable_or_torn_file_is_not_handed_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("transcript");
    assert!(!transcript_handed_back(&path));
    std::fs::write(&path, "{\"type\":").unwrap();
    assert!(!transcript_handed_back(&path));
}
#[test]
fn a_fifo_without_a_writer_is_not_handed_back_and_does_not_block() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("transcript.jsonl");
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: c_path is a valid NUL-terminated path, and mkfifo only reads it.
    assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(transcript_handed_back(&path)));

    let handed_back = receiver.recv_timeout(std::time::Duration::from_secs(5));

    assert_eq!(handed_back, Ok(false));
}
#[test]
fn the_real_fixture_is_terminal() {
    assert!(transcript_handed_back(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl"
    ))));
}
#[test]
fn a_file_tail_window_keeps_a_late_handback() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("transcript");
    let mut file = std::fs::File::create(&path).unwrap();
    let row = format!(
        "{}\n",
        json!({"type":"assistant","message":{"content":[{"type":"text","text":"x".repeat(1024)}]}})
    );
    for _ in 0..600 {
        file.write_all(row.as_bytes()).unwrap();
    }
    writeln!(file, "{}\n{}", call("a", "done"), result("a")).unwrap();
    assert!(transcript_handed_back(&path));
}
#[test]
fn progress_is_done_while_handed_back_and_not_after_a_resume() {
    use crate::agent_state::{AgentProgress, SubagentState};
    let mut progress = AgentProgress::default();
    let now = chrono::Utc::now();
    for row in [call("a", "done"), result("a"), json!({"type":"attachment"})] {
        progress.observe(&row);
        assert_eq!(progress.state(now, 180), SubagentState::Done);
    }
    progress.observe(&text("user"));
    assert_eq!(progress.state(now, 180), SubagentState::Generating);
}

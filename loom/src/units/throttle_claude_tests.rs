use super::*;
use chrono::{DateTime, Utc};
use serde_json::json;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use tempfile::TempDir;

const PARENT: &str = "parent-a";
const AGENT: &str = "a1";
const FIRST_TIME: &str = "2026-12-07T10:00:00.000Z";
const SECOND_TIME: &str = "2026-12-07T10:01:00.000Z";
const OVERLOADED: &str = "API Error: 529 Overloaded";

fn transcript(root: &Path) -> PathBuf {
    let dir = root.join(PARENT).join("subagents");
    fs::create_dir_all(&dir).unwrap();
    dir.join(format!("agent-{AGENT}.jsonl"))
}

fn api_error(ts: &str, code: Option<&str>, text: &str) -> Value {
    let mut row = json!({
        "type": "assistant",
        "uuid": ts,
        "timestamp": ts,
        "isApiErrorMessage": true,
        "message": { "content": [{ "type": "text", "text": text }] },
    });
    if let Some(code) = code {
        row["error"] = json!(code);
    }
    row
}

fn api_error_row(ts: &str, code: Option<&str>, text: &str) -> String {
    format!("{}\n", api_error(ts, code, text))
}

fn append(path: &Path, text: &str) {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
}

fn read(path: &Path, offset: u64) -> ClaudeRead {
    claude_rows(path, PARENT, AGENT, offset).unwrap()
}

fn at(ts: &str) -> DateTime<Utc> {
    ts.parse().unwrap()
}

#[test]
fn a_529_row_is_one_signal_at_its_row_time() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let row = api_error_row(FIRST_TIME, Some("server_error"), OVERLOADED);
    append(&path, &row);

    let got = read(&path, 0);
    assert_eq!(
        got.signals,
        vec![ThrottleSignal {
            provider: Implementer::Claude,
            at: at(FIRST_TIME),
            source: ThrottleSource::ClaudeApiError,
        }]
    );
    assert_eq!(got.offset, fs::metadata(&path).unwrap().len());
}

#[test]
fn a_string_content_row_is_read() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let mut row = api_error(FIRST_TIME, None, "");
    row["message"]["content"] = json!("API Error: 429 Too Many Requests");
    append(&path, &format!("{row}\n"));

    assert_eq!(read(&path, 0).signals.len(), 1);
}

#[test]
fn an_error_code_can_signal_without_matching_text() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    append(
        &path,
        &api_error_row(FIRST_TIME, Some("rate_limit_error"), "Request failed"),
    );

    assert_eq!(read(&path, 0).signals.len(), 1);
}

#[test]
fn only_text_blocks_are_classified() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let mut row = api_error(FIRST_TIME, None, "");
    row["message"]["content"] = json!([
        { "type": "text", "text": "API Error" },
        { "type": "thinking", "text": "API Error: 429 Too Many Requests" },
    ]);
    append(&path, &format!("{row}\n"));

    row["timestamp"] = json!(SECOND_TIME);
    row["message"]["content"][1]["type"] = json!("text");
    append(&path, &format!("{row}\n"));

    let got = read(&path, 0);
    assert_eq!(got.signals.len(), 1);
    assert_eq!(got.signals[0].at, at(SECOND_TIME));
}

#[test]
fn rows_without_the_api_error_flag_are_ignored() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let mut row = api_error(FIRST_TIME, None, "A 429 response means a rate limit.");
    row.as_object_mut().unwrap().remove("isApiErrorMessage");
    append(&path, &format!("{row}\n"));
    row["isApiErrorMessage"] = json!(false);
    append(&path, &format!("{row}\n"));

    let got = read(&path, 0);
    assert!(got.signals.is_empty());
    assert_eq!(got.offset, fs::metadata(&path).unwrap().len());
}

#[test]
fn authentication_and_network_rows_are_no_throttle() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let rows = [
        api_error_row(
            FIRST_TIME,
            Some("authentication_failed"),
            "Login reached its time limit · Please run /login",
        ),
        api_error_row(
            FIRST_TIME,
            None,
            "API Error: Connection error. Can't reach the API server",
        ),
        api_error_row(SECOND_TIME, None, "Connection lost mid-response"),
    ]
    .concat();
    append(&path, &rows);

    assert!(read(&path, 0).signals.is_empty());
}

#[test]
fn a_row_without_a_timestamp_is_skipped() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let mut row = api_error(FIRST_TIME, Some("server_error"), OVERLOADED);
    row.as_object_mut().unwrap().remove("timestamp");
    append(&path, &format!("{row}\n"));

    let got = read(&path, 0);
    assert!(got.signals.is_empty());
    assert_eq!(got.offset, fs::metadata(&path).unwrap().len());
}

#[test]
fn a_torn_last_line_is_left_for_the_next_read() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let first = api_error_row(FIRST_TIME, Some("server_error"), OVERLOADED);
    let second = api_error_row(SECOND_TIME, Some("server_error"), OVERLOADED);
    let (head, tail) = second.split_at(second.len() / 2);
    append(&path, &first);
    append(&path, head);

    let initial = read(&path, 0);
    assert_eq!(initial.signals.len(), 1);
    assert_eq!(initial.signals[0].at, at(FIRST_TIME));
    assert_eq!(initial.offset, first.len() as u64);

    append(&path, tail);
    let completed = read(&path, initial.offset);
    assert_eq!(completed.signals.len(), 1);
    assert_eq!(completed.signals[0].at, at(SECOND_TIME));
    assert_eq!(completed.offset, fs::metadata(&path).unwrap().len());
}

#[test]
fn a_second_read_returns_only_appended_rows() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    append(
        &path,
        &api_error_row(FIRST_TIME, Some("server_error"), OVERLOADED),
    );

    let initial = read(&path, 0);
    assert_eq!(initial.signals.len(), 1);
    let idle = read(&path, initial.offset);
    assert!(idle.signals.is_empty());
    assert_eq!(idle.offset, initial.offset);

    append(
        &path,
        &api_error_row(SECOND_TIME, None, "API Error: 429 Too Many Requests"),
    );
    let appended = read(&path, idle.offset);
    assert_eq!(appended.signals.len(), 1);
    assert_eq!(appended.signals[0].at, at(SECOND_TIME));
    assert_eq!(appended.offset, fs::metadata(&path).unwrap().len());
}

#[test]
fn a_window_without_a_newline_is_skipped() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    append(&path, &format!("{}\n", "x".repeat(600 * 1024)));
    append(
        &path,
        &api_error_row(FIRST_TIME, Some("server_error"), OVERLOADED),
    );

    let first = read(&path, 0);
    assert!(first.signals.is_empty());
    assert_eq!(first.offset, MAX_CLAUDE_READ_BYTES);

    let second = read(&path, first.offset);
    assert_eq!(second.signals.len(), 1);
    assert_eq!(second.offset, fs::metadata(&path).unwrap().len());
}

#[test]
fn a_shorter_file_is_read_again_from_the_start() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let first = api_error_row(FIRST_TIME, Some("server_error"), OVERLOADED);
    let second = api_error_row(SECOND_TIME, Some("server_error"), OVERLOADED);
    append(&path, &first);
    append(&path, &second);
    let initial = read(&path, 0);
    assert_eq!(initial.signals.len(), 2);

    fs::write(&path, &second).unwrap();
    let rewritten = read(&path, initial.offset);
    assert_eq!(rewritten.signals.len(), 1);
    assert_eq!(rewritten.signals[0].at, at(SECOND_TIME));
    assert_eq!(rewritten.offset, second.len() as u64);
}

#[test]
fn an_unproven_path_reads_nothing() {
    let root = TempDir::new().unwrap();
    let proven = transcript(root.path());
    let other_agent = proven.with_file_name("agent-other.jsonl");
    let wrong_extension = proven.with_extension("json");
    let relative = proven.strip_prefix("/").unwrap();
    let row = api_error_row(FIRST_TIME, Some("server_error"), OVERLOADED);
    append(&other_agent, &row);
    append(&wrong_extension, &row);

    let offset = 7;
    for path in [&other_agent, relative, &wrong_extension] {
        let got = read(path, offset);
        assert!(got.signals.is_empty(), "{}", path.display());
        assert_eq!(got.offset, offset, "{}", path.display());
    }
}

#[test]
fn a_symlinked_transcript_reads_nothing() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());
    let target = root.path().join("elsewhere.jsonl");
    append(
        &target,
        &api_error_row(FIRST_TIME, Some("server_error"), OVERLOADED),
    );
    symlink(target, &path).unwrap();

    let got = read(&path, 7);
    assert!(got.signals.is_empty());
    assert_eq!(got.offset, 7);
}

#[test]
fn a_missing_transcript_reads_nothing() {
    let root = TempDir::new().unwrap();
    let path = transcript(root.path());

    let got = read(&path, 7);
    assert!(got.signals.is_empty());
    assert_eq!(got.offset, 7);
}

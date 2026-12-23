//! Contracts of stage throttle-signals: `claude_rows` reads each Claude throttle row
//! once, from its offset, at the row's own time, and only through a proven transcript
//! path; auth, network and ordinary rows are no signal; each read is bounded.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::json;
use tempfile::TempDir;

use crate::models::stage::Implementer;
use crate::test_private_dirs::{create_dirs, private_tempdir};
use crate::units::throttle::{
    claude_rows, ClaudeRead, ThrottleSignal, ThrottleSource, MAX_CLAUDE_READ_BYTES,
};

const PARENT: &str = "parent-a";
const AGENT: &str = "a1";
const TS1: &str = "2026-12-07T10:00:00.000Z";
const TS2: &str = "2026-12-07T10:05:00.000Z";
const TS3: &str = "2026-12-07T10:10:00.000Z";
const TS4: &str = "2026-12-07T10:15:00.000Z";
const TS5: &str = "2026-12-07T10:20:00.000Z";
const OVERLOAD_CODE: Option<&str> = Some("server_error");
const OVERLOAD_TEXT: &str = "API Error: 529 Overloaded";

fn temp_root() -> (TempDir, PathBuf) {
    let temp = private_tempdir();
    let root = fs::canonicalize(temp.path()).expect("a canonical temp root");
    (temp, root)
}

/// `root/parent-a/subagents/agent-a1.jsonl`, with its directories created.
fn transcript(root: &Path) -> PathBuf {
    let dir = root.join(PARENT).join("subagents");
    create_dirs(&dir).expect("the subagents directory");
    dir.join(format!("agent-{AGENT}.jsonl"))
}

/// One compact JSON line ending in `\n`, shaped like a Claude transcript row.
fn row(ts: &str, code: Option<&str>, text: &str, api_error: bool) -> String {
    let mut value = json!({
        "type": "assistant",
        "uuid": format!("uuid-{ts}"),
        "timestamp": ts,
        "message": {"role": "assistant", "content": [{"type": "text", "text": text}]},
    });
    if let Some(code) = code {
        value["error"] = json!(code);
    }
    if api_error {
        value["isApiErrorMessage"] = json!(true);
    }
    format!("{value}\n")
}

fn overload_row(ts: &str) -> String {
    row(ts, OVERLOAD_CODE, OVERLOAD_TEXT, true)
}

fn append(path: &Path, text: &str) {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .expect("an appended transcript");
}

fn read_as(path: &Path, agent: &str, offset: u64) -> ClaudeRead {
    claude_rows(path, PARENT, agent, offset).unwrap()
}

fn read(path: &Path, offset: u64) -> ClaudeRead {
    read_as(path, AGENT, offset)
}

fn at(ts: &str) -> DateTime<Utc> {
    ts.parse().expect("a UTC timestamp")
}

fn overload(ts: &str) -> ThrottleSignal {
    ThrottleSignal {
        provider: Implementer::Claude,
        at: at(ts),
        source: ThrottleSource::ClaudeApiError,
    }
}

fn file_len(path: &Path) -> u64 {
    fs::metadata(path).expect("the transcript metadata").len()
}

#[test]
fn claude_reader_reads_appended_rows_once() {
    let (_temp, root) = temp_root();
    let path = transcript(&root);
    let first = overload_row(TS1);
    let second = overload_row(TS2);
    let (second_head, second_tail) = second.split_at(second.len() / 2);
    append(&path, &format!("{first}{second_head}"));

    let head = read(&path, 0);
    assert_eq!(
        head.signals,
        vec![overload(TS1)],
        "only the complete row is read"
    );
    assert_eq!(
        head.offset,
        first.len() as u64,
        "the offset stops after the complete row, before the torn line"
    );

    append(&path, second_tail);
    let tail = read(&path, head.offset);
    assert_eq!(
        tail.signals,
        vec![overload(TS2)],
        "the completed row is read once, at its own timestamp"
    );
    let end = file_len(&path);
    assert_eq!(tail.offset, end, "the offset reaches the end of the file");

    let again = read(&path, tail.offset);
    assert!(
        again.signals.is_empty(),
        "a reread from the end finds no row: {:?}",
        again.signals
    );
    assert_eq!(again.offset, end, "an idle read keeps the offset");
}

#[test]
fn claude_reader_never_follows_an_unproven_or_linked_path() {
    let (_temp, root) = temp_root();
    let path = transcript(&root);
    append(&path, &overload_row(TS1));
    for offset in [0, 7] {
        let got = read_as(&path, "other", offset);
        assert!(
            got.signals.is_empty(),
            "an agent id not in the path is no signal: {:?}",
            got.signals
        );
        assert_eq!(got.offset, offset, "the offset is returned as given");
    }

    let relative = PathBuf::from("parent-a/subagents/agent-a1.jsonl");
    let relative_read = claude_rows(&relative, PARENT, AGENT, 0).unwrap();
    assert!(
        relative_read.signals.is_empty(),
        "a relative path is no signal"
    );
    assert_eq!(
        relative_read.offset, 0,
        "a relative path returns the offset as given"
    );

    let (_linked_temp, linked_root) = temp_root();
    let linked_path = transcript(&linked_root);
    let elsewhere = linked_root.join("elsewhere.jsonl");
    append(&elsewhere, &overload_row(TS1));
    symlink(&elsewhere, &linked_path).expect("a symlink at the proven name");
    for offset in [0, 7] {
        let got = read(&linked_path, offset);
        assert!(
            got.signals.is_empty(),
            "a symlink is never followed: {:?}",
            got.signals
        );
        assert_eq!(got.offset, offset, "a symlink returns the offset as given");
    }

    let control = read(&path, 0);
    assert_eq!(
        control.signals,
        vec![overload(TS1)],
        "the control transcript is readable"
    );
}

#[test]
fn claude_auth_network_and_ordinary_rows_are_no_signal() {
    let (_temp, root) = temp_root();
    let path = transcript(&root);
    let rows = [
        row(
            TS1,
            Some("authentication_failed"),
            "Login reached its time limit · Please run /login",
            true,
        ),
        row(TS2, None, "Can't reach the API server", true),
        row(TS3, None, "Connection lost mid-response", true),
        row(
            TS4,
            None,
            "Rate limit docs: a 429 response means the quota is spent",
            false,
        ),
    ]
    .concat();
    append(&path, &rows);

    let quiet = read(&path, 0);
    assert!(
        quiet.signals.is_empty(),
        "auth, network and ordinary rows are no signal: {:?}",
        quiet.signals
    );
    assert_eq!(
        quiet.offset,
        file_len(&path),
        "the offset reaches the end of the file"
    );

    append(&path, &overload_row(TS5));
    let control = read(&path, quiet.offset);
    assert_eq!(
        control.signals,
        vec![overload(TS5)],
        "an overload row after them is one signal"
    );
}

#[test]
fn claude_reader_bounds_each_read() {
    let (_temp, root) = temp_root();
    let path = transcript(&root);
    append(&path, &format!("{}\n", "x".repeat(600 * 1024)));
    append(&path, &overload_row(TS1));

    let first = read(&path, 0);
    assert!(
        first.signals.is_empty(),
        "a long line yields no signal in the first read"
    );
    assert_eq!(
        first.offset, MAX_CLAUDE_READ_BYTES,
        "one read stops at the byte bound, not at the end of the long line"
    );

    let second = read(&path, first.offset);
    assert_eq!(
        second.signals,
        vec![overload(TS1)],
        "the next read skips the rest of the long line and finds the row"
    );
    assert_eq!(
        second.offset,
        file_len(&path),
        "the offset reaches the end of the file"
    );
}

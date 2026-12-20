//! The print result parser and the bounded stdout collector.

use std::io::{BufReader, Cursor, Read};

use super::parse::collect_into;
use super::{
    collect_result_lines, parse_print_outcome, AgyUsage, PrintStatus, AGY_RESULT_LINE_MAX,
};

const SUCCESS: &str = r#"{"event":"result","result":{"status":"SUCCESS","response":"OK","duration_seconds":1.5,"usage":{"input_tokens":10,"output_tokens":4,"thinking_tokens":1,"cache_read_tokens":2,"total_tokens":14}}}"#;
const MIB: usize = 1024 * 1024;

fn error_text(stdout: &str) -> String {
    let error = parse_print_outcome(stdout.as_bytes()).expect_err("a refused result");
    format!("{error:#}")
}

#[test]
fn error_status_carries_its_error_and_finished_reason() {
    let stdout = r#"{"event":"init"}
{"event":"result","result":{"status":"ERROR","response":"","error":"quota exhausted","finished_reason":"FAILED"}}
"#;
    let outcome = parse_print_outcome(stdout.as_bytes()).expect("an error result still parses");
    assert_eq!(outcome.status, PrintStatus::Error);
    assert_eq!(outcome.error.as_deref(), Some("quota exhausted"));
    assert_eq!(outcome.finished_reason.as_deref(), Some("FAILED"));
    assert_eq!(outcome.usage, AgyUsage::default());
}

#[test]
fn a_line_that_is_not_json_before_the_result_is_skipped() {
    let stdout = format!("warning: not json at all\n{{\"event\":\n{SUCCESS}\n");
    let outcome = parse_print_outcome(stdout.as_bytes()).expect("the result survives");
    assert_eq!(outcome.status, PrintStatus::Success);
    assert_eq!(outcome.response, "OK");
}

#[test]
fn a_result_line_without_a_newline_at_eof_parses() {
    let outcome = parse_print_outcome(SUCCESS.as_bytes()).expect("an unterminated result line");
    assert_eq!(outcome.usage.total_tokens, 14);
    assert_eq!(outcome.usage.cache_read_tokens, 2);
    assert!((outcome.duration_secs - 1.5).abs() < f64::EPSILON);
}

#[test]
fn missing_usage_fields_are_zero() {
    let stdout = r#"{"event":"result","result":{"status":"SUCCESS","usage":{"input_tokens":7}}}"#;
    let outcome = parse_print_outcome(stdout.as_bytes()).expect("a sparse result");
    let expected = AgyUsage {
        input_tokens: 7,
        ..AgyUsage::default()
    };
    assert_eq!(outcome.usage, expected);
    assert_eq!(outcome.response, "");
    assert_eq!(outcome.finished_reason, None);
    assert!(outcome.duration_secs.abs() < f64::EPSILON);
}

#[test]
fn an_unknown_status_is_an_error_naming_it() {
    let text = error_text(r#"{"event":"result","result":{"status":"PARTIAL"}}"#);
    assert!(text.contains("PARTIAL"), "the status is named: {text}");
}

#[test]
fn a_result_event_without_a_result_object_is_refused() {
    let text = error_text(r#"{"event":"result","result":"done"}"#);
    assert!(text.contains("no result object"), "{text}");
}

#[test]
fn no_result_line_is_an_error() {
    let text = error_text("{\"event\":\"init\"}\n");
    assert!(text.contains("agy printed no result event"), "{text}");
}

#[test]
fn collect_drops_overlong_line_then_keeps_result() {
    let mut stdout = vec![b'x'; 9 * MIB];
    stdout.push(b'\n');
    stdout.extend_from_slice(SUCCESS.as_bytes());
    stdout.push(b'\n');
    let kept = collect_result_lines(Cursor::new(stdout)).expect("collected");
    assert_eq!(kept, SUCCESS.as_bytes(), "only the result line is kept");
    assert!(kept.len() < 1024);
}

#[test]
fn collect_keeps_result_before_unterminated_overlong_tail() {
    let mut stdout = SUCCESS.as_bytes().to_vec();
    stdout.push(b'\n');
    stdout.extend(std::iter::repeat_n(b'y', 9 * MIB));
    let kept = collect_result_lines(Cursor::new(stdout)).expect("collected");
    assert_eq!(kept, SUCCESS.as_bytes());
}

#[test]
fn collect_judges_a_result_at_eof_without_a_newline() {
    let stdout = format!("{{\"event\":\"init\"}}\n{SUCCESS}");
    let kept = collect_result_lines(Cursor::new(stdout.into_bytes())).expect("collected");
    assert_eq!(kept, SUCCESS.as_bytes());
}

#[test]
fn collect_returns_empty_without_a_result() {
    let kept =
        collect_result_lines(Cursor::new(b"{\"event\":\"init\"}\n".to_vec())).expect("collected");
    assert!(kept.is_empty());
}

#[test]
fn the_line_cap_is_a_published_constant() {
    assert_eq!(AGY_RESULT_LINE_MAX, 8 * MIB);
}

/// `remaining` bytes of one unterminated line, served in 64 KiB reads.
struct Endless {
    remaining: usize,
}

impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let served = buf.len().min(64 * 1024).min(self.remaining);
        buf[..served].fill(b'z');
        self.remaining -= served;
        Ok(served)
    }
}

#[test]
fn collect_retains_at_most_the_line_cap() {
    let reader = BufReader::with_capacity(
        64 * 1024,
        Endless {
            remaining: 64 * MIB,
        },
    );
    let mut line = Vec::new();
    let kept = collect_into(reader, &mut line, MIB).expect("collected");
    assert!(kept.is_empty(), "an unterminated overlong line is dropped");
    assert!(
        line.capacity() <= 2 * MIB + 64 * 1024,
        "the line buffer grew to {} bytes",
        line.capacity()
    );
}

use super::{parse_line, AgyLine};
use crate::native_worker::model::{EventRecord, NativeEvent, Outcome};
use crate::tokens::model::TokenUsage;
use chrono::{TimeZone, Utc};

const AT: i64 = 1_788_523_200;

fn record(event: NativeEvent) -> String {
    let record = EventRecord {
        seq: 3,
        at: Utc.timestamp_opt(AT, 0).single().expect("timestamp"),
        event,
    };
    serde_json::to_string(&record).expect("serialises")
}

fn usage_event(model: &str, effort: &str) -> NativeEvent {
    NativeEvent::Usage {
        turn_id: "p1".into(),
        model: model.into(),
        effort: effort.into(),
        input: 5,
        cache_read: 6,
        cache_write: 7,
        output: 8,
        thought: 3,
        child: None,
    }
}

#[test]
fn a_usage_line_gives_its_fields_with_thought_left_inside_output() {
    let line = record(usage_event("gemini-helium", "high"));
    let AgyLine::Usage {
        timestamp, usage, ..
    } = parse_line(&line)
    else {
        panic!("not a usage line: {line}");
    };
    assert_eq!(timestamp, AT);
    assert_eq!(
        usage,
        TokenUsage {
            input: 5,
            cache_write: 7,
            cache_read: 6,
            output: 8
        }
    );
}

#[test]
fn started_and_terminal_lines_are_other() {
    let started = record(NativeEvent::ThreadStarted {
        thread_id: "s1".into(),
    });
    assert_eq!(parse_line(&started), AgyLine::Other);
    let terminal = record(NativeEvent::Terminal {
        outcome: Outcome::Succeeded,
        reason: "done".into(),
    });
    assert_eq!(parse_line(&terminal), AgyLine::Other);
}

#[test]
fn a_torn_line_is_unreadable_only_when_it_is_a_usage_line() {
    let usage = record(usage_event("m", "e"));
    assert_eq!(parse_line(&usage[..usage.len() - 10]), AgyLine::Unreadable);
    let started = record(NativeEvent::ThreadStarted {
        thread_id: "session-one".into(),
    });
    assert_eq!(parse_line(&started[..started.len() - 6]), AgyLine::Other);
}

#[test]
fn control_characters_in_model_and_effort_pass_through() {
    let line = record(usage_event("gem\u{1b}[31mini", "hi\ngh"));
    let AgyLine::Usage { model, effort, .. } = parse_line(&line) else {
        panic!("not a usage line");
    };
    assert_eq!(model, "gem\u{1b}[31mini");
    assert_eq!(effort, "hi\ngh");
}

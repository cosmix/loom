//! Contract: an agy journal line maps to the tracker's token fields.

use super::{parse_line, AgyLine};
use crate::native_worker::model::{EventRecord, NativeEvent};
use crate::tokens::model::TokenUsage;
use chrono::{TimeZone, Utc};

const AT: i64 = 1_788_523_200;

fn record_line(seq: u64, event: NativeEvent) -> String {
    let record = EventRecord {
        seq,
        at: Utc.timestamp_opt(AT, 0).single().expect("valid timestamp"),
        event,
    };
    serde_json::to_string(&record).expect("event record serialises")
}

fn usage_line() -> String {
    record_line(
        2,
        NativeEvent::Usage {
            turn_id: "p1".into(),
            model: "gemini-helium".into(),
            effort: "high".into(),
            input: 100,
            cache_read: 400,
            cache_write: 30,
            output: 50,
            thought: 20,
            child: None,
        },
    )
}

#[test]
fn agy_usage_line_maps_fields() {
    let line = usage_line();
    match parse_line(&line) {
        AgyLine::Usage {
            timestamp,
            model,
            effort,
            usage,
        } => {
            assert_eq!(timestamp, AT);
            assert_eq!(model, "gemini-helium");
            assert_eq!(effort, "high");
            let expected = TokenUsage {
                input: 100,
                cache_write: 30,
                cache_read: 400,
                output: 50,
            };
            assert_eq!(usage, expected, "thought stays inside output");
        }
        _ => panic!("a usage record must parse as Usage: {line}"),
    }

    let started = record_line(
        1,
        NativeEvent::ThreadStarted {
            thread_id: "37c1f8fb-5be4-4d0e-9a51-0c2f6e1d8b47".into(),
        },
    );
    assert!(
        matches!(parse_line(&started), AgyLine::Other),
        "a record that is not usage is Other"
    );

    let truncated = &line[..line.len() / 2 + 20];
    assert!(truncated.contains("\"kind\":\"usage\""));
    assert!(
        matches!(parse_line(truncated), AgyLine::Unreadable),
        "a torn usage line is Unreadable"
    );
}

use serde_json::{json, Value};

use super::live_writing::{NoticeKind, NoticeRange, WritingMessage};
use super::message::{ClientMessage, PlanMessage};

const NOTICE: &str = include_str!("fixtures/live-notice.json");
const OTHERS: &str = include_str!("fixtures/live-notice-others.json");
const REPOSITORY: &str = include_str!("fixtures/live-notice-repository.json");

#[test]
fn test_live_notice_fixtures_match_both_wire_copies() {
    assert_eq!(
        NOTICE,
        include_str!("../../../../web/src/plan/api/fixtures/live-notice.json")
    );
    assert_eq!(
        OTHERS,
        include_str!("../../../../web/src/plan/api/fixtures/live-notice-others.json")
    );
    assert_eq!(
        REPOSITORY,
        include_str!("../../../../web/src/plan/api/fixtures/live-notice-repository.json")
    );
}

#[test]
fn test_round_trip_merge_notices_carry_the_merge_time() {
    for (fixture, notice) in [
        (
            OTHERS,
            NoticeKind::OthersChanged {
                merged_at_ms: 1_760_000_000_123,
            },
        ),
        (
            REPOSITORY,
            NoticeKind::RepositoryChanged {
                merged_at_ms: 1_760_000_000_123,
            },
        ),
    ] {
        let expected: Value = serde_json::from_str(fixture).unwrap();
        let message: PlanMessage = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(
            message,
            PlanMessage::LiveWriting(WritingMessage::Notice {
                path: "product/alpha/a.md".into(),
                range: Some(NoticeRange { start: 2, end: 8 }),
                notice,
            }),
        );
        assert_eq!(serde_json::to_value(message).unwrap(), expected);
        let mut without_time = expected;
        without_time["notice"]
            .as_object_mut()
            .unwrap()
            .remove("merged_at_ms");
        assert!(serde_json::from_value::<PlanMessage>(without_time).is_err());
    }
}

#[test]
fn test_round_trip_live_writing_notice() {
    let expected: Value = serde_json::from_str(NOTICE).unwrap();
    let message: PlanMessage = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(
        message,
        PlanMessage::LiveWriting(WritingMessage::Notice {
            path: "product/alpha/a.md".into(),
            range: Some(NoticeRange { start: 2, end: 8 }),
            notice: NoticeKind::ClaudeChanged {
                turn: "session/turn".into(),
            },
        }),
    );
    assert_eq!(serde_json::to_value(message).unwrap(), expected);
}

#[test]
fn test_round_trip_write_now_command() {
    let mut expected = json!({
        "type": "live_writing",
        "command": "write_now",
        "path": "product/alpha/a.md"
    });
    let command: ClientMessage = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(serde_json::to_value(command).unwrap(), expected);
    expected["unexpected"] = json!(true);
    assert!(serde_json::from_value::<ClientMessage>(expected).is_err());
}

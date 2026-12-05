use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::history::{
    ComparisonView, FeatureHistoryPage, HistoryPage, RestorePreview, RestoreReply, RestoreRequest,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    history_page: HistoryPage,
    feature_page: FeatureHistoryPage,
    comparison: ComparisonView,
    restore_preview: RestorePreview,
    restore_request: RestoreRequest,
    restore_reply: RestoreReply,
}

fn assert_fixture<T: DeserializeOwned + Serialize>(fixture: &str) {
    let expected: Value = serde_json::from_str(fixture).unwrap();
    let value: T = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(serde_json::to_value(value).unwrap(), expected);
}

#[test]
fn test_history_fixture_matches_both_wire_copies() {
    let fixture = include_str!("fixtures/history.json");
    assert_eq!(
        fixture,
        include_str!("../../../../web/src/plan/api/fixtures/history.json")
    );
    assert_fixture::<Fixture>(fixture);
}

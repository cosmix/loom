use super::hosted::{LevelsView, PeopleView, RolesView};
use super::message::PlanMessage;

fn assert_fixture<T: serde::de::DeserializeOwned + serde::Serialize>(fixture: &str) {
    let expected: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let view: T = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(serde_json::to_value(view).unwrap(), expected);
}

#[test]
fn test_round_trip_membership_views() {
    assert_fixture::<RolesView>(include_str!(
        "../../../../web/src/plan/api/fixtures/roles.json"
    ));
    assert_fixture::<PeopleView>(include_str!(
        "../../../../web/src/plan/api/fixtures/people.json"
    ));
    assert_fixture::<LevelsView>(include_str!(
        "../../../../web/src/plan/api/fixtures/levels.json"
    ));
}

#[test]
fn test_round_trip_membership_frames() {
    for fixture in [
        include_str!("../../../../web/src/plan/api/fixtures/membership-changed.json"),
        include_str!("../../../../web/src/plan/api/fixtures/members-changed.json"),
        include_str!("../../../../web/src/plan/api/fixtures/level-changed.json"),
    ] {
        assert_fixture::<PlanMessage>(fixture);
    }
}

#[test]
fn test_round_trip_signed_out_frame() {
    assert_fixture::<PlanMessage>(include_str!(
        "../../../../web/src/plan/api/fixtures/signed-out.json"
    ));
}

#[test]
fn test_reject_unknown_fields_in_signed_out_frame() {
    assert!(serde_json::from_value::<PlanMessage>(serde_json::json!({
        "type": "signed_out", "unexpected": true
    }))
    .is_err());
}

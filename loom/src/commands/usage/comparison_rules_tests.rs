use serde_json::{json, Value};

use crate::commands::usage::comparison_eval;
use crate::commands::usage::comparison_schema::{ComparisonArtifact, ComparisonReport, Outcome};

const VALID: &str =
    include_str!("../../../tests/fixtures/token_optimization/comparison/valid_improvement.json");

fn fixture() -> Value {
    serde_json::from_str(VALID).expect("valid fixture")
}

fn evaluate(value: Value) -> ComparisonReport {
    let artifact: ComparisonArtifact = serde_json::from_value(value).expect("artifact decodes");
    comparison_eval::evaluate(artifact)
}

#[test]
fn assignment_comparison_preserves_fixed_associations() {
    use super::assignments_comparable;
    use crate::commands::usage::comparison_schema::{
        InterventionDimension as Change, ProviderAssignment,
    };

    let mut artifact: ComparisonArtifact = serde_json::from_value(fixture()).unwrap();
    let assignments = |value| -> Vec<ProviderAssignment> { serde_json::from_value(value).unwrap() };
    let baseline = assignments(json!([
        {"provider":"claude", "model":"a", "effort":"low"},
        {"provider":"codex", "model":"b", "effort":"high"}
    ]));
    let effort_swap = assignments(json!([
        {"provider":"claude", "model":"a", "effort":"high"},
        {"provider":"codex", "model":"b", "effort":"low"}
    ]));
    let model_swap = assignments(json!([
        {"provider":"claude", "model":"b", "effort":"low"},
        {"provider":"codex", "model":"a", "effort":"high"}
    ]));
    let mut reversed = baseline.clone();
    reversed.reverse();
    artifact.intervention.changed_dimensions.clear();
    assert!(assignments_comparable(&artifact, &baseline, &reversed));
    assert!(!assignments_comparable(&artifact, &baseline, &effort_swap));
    assert!(!assignments_comparable(&artifact, &baseline, &model_swap));
    artifact.intervention.changed_dimensions = vec![Change::EffortAssignment];
    assert!(assignments_comparable(&artifact, &baseline, &effort_swap));
    assert!(!assignments_comparable(&artifact, &baseline, &model_swap));
    artifact.intervention.changed_dimensions = vec![Change::ProviderAssignment];
    let reassigned = assignments(json!([
        {"provider":"claude", "model":"b", "effort":"high"},
        {"provider":"codex", "model":"a", "effort":"low"}
    ]));
    assert!(assignments_comparable(&artifact, &baseline, &reassigned));
    assert!(!assignments_comparable(&artifact, &baseline, &effort_swap));
}

/// Four copies of the fixture pair whose candidate output sits 19, 22, 18 and
/// 21 tokens below the baseline's 40; with resident input 130 against 150, the
/// candidate net totals sit 39, 42, 38 and 41 below. No quota observations.
fn net_total_fixture() -> Value {
    let mut value = fixture();
    let template = value["pairs"][0].clone();
    let reductions = [19, 22, 18, 21];
    let pairs = reductions
        .iter()
        .enumerate()
        .map(|(index, reduction)| {
            let mut pair = template.clone();
            pair["work_unit_id"] = json!(format!("unit-{index}"));
            pair["baseline"]["run_id"] = json!(format!("base-{index}"));
            pair["candidate"]["run_id"] = json!(format!("candidate-{index}"));
            for side in ["baseline", "candidate"] {
                pair[side]["quota_observations"] = Value::Null;
            }
            let tokens = &mut pair["candidate"]["provider_tokens"]["claude"];
            tokens["output_tokens"] = json!(40 - reduction);
            pair
        })
        .collect::<Vec<_>>();
    value["pairs"] = Value::Array(pairs);
    value["intervention"]["token_rule"] = json!("net-total");
    value
}

#[test]
fn undeclared_rules_leave_the_report_unchanged() {
    let undeclared = serde_json::to_value(evaluate(fixture())).expect("report serializes");
    let mut explicit = fixture();
    explicit["intervention"]["token_rule"] = json!("dominance");
    explicit["intervention"]["latency_tolerance_ms"] = Value::Null;
    let explicit = serde_json::to_value(evaluate(explicit)).expect("report serializes");

    assert_eq!(undeclared, explicit);
    assert!(undeclared.get("net_total").is_none());
    assert!(undeclared.get("latency").is_none());
    assert_eq!(undeclared["verdict"], json!("supported-candidate"));
}

#[test]
fn net_total_support_does_not_need_quota_observations() {
    let report = evaluate(net_total_fixture());

    assert_eq!(
        report.net_total.as_ref().map(|net| net.verdict),
        Some(Outcome::SupportedCandidate)
    );
    assert_eq!(report.subscription_verdict, Outcome::Inconclusive);
    assert_eq!(report.verdict, Outcome::SupportedCandidate);
}

#[test]
fn net_total_rejects_when_one_pair_review_failed() {
    let mut value = net_total_fixture();
    value["pairs"][0]["candidate"]["reviewed_dimensions"][0]["verdict"] = json!("failed");

    assert_eq!(evaluate(value).verdict, Outcome::Rejected);
}

/// The net-total fixture with pair 0's quota observations restored and its
/// candidate consumption raised from 2% to 10% against the baseline's 4%.
fn net_total_with_quota_regression() -> Value {
    let original = fixture();
    let mut value = net_total_fixture();
    for side in ["baseline", "candidate"] {
        value["pairs"][0][side]["quota_observations"] =
            original["pairs"][0][side]["quota_observations"].clone();
    }
    value["pairs"][0]["candidate"]["quota_observations"][0]["used_percent_end"] = json!(30.0);
    value
}

#[test]
fn net_total_rejects_a_subscription_regression_despite_a_supported_net_total() {
    let report = evaluate(net_total_with_quota_regression());

    assert_eq!(
        report.net_total.as_ref().map(|net| net.verdict),
        Some(Outcome::SupportedCandidate)
    );
    assert_eq!(report.subscription_verdict, Outcome::Rejected);
    assert!(report
        .reason_codes
        .contains(&"subscription-consumption-regression"));
    assert_eq!(report.verdict, Outcome::Rejected);
}

#[test]
fn net_total_excludes_a_pair_with_incomplete_accounting() {
    let mut value = net_total_fixture();
    value["pairs"][0]["candidate"]["accounting_complete"] = json!(false);
    value["pairs"][0]["candidate"]["accounting_provenance"] = json!("partial");

    let report = evaluate(value);
    let net_total = report.net_total.as_ref().expect("net-total summary");

    assert_eq!(net_total.verdict, Outcome::Inconclusive);
    assert_eq!(net_total.reason_codes, vec!["net-total-excluded-pairs"]);
    assert!(net_total.providers.is_empty());
    assert!(report.reason_codes.contains(&"net-total-excluded-pairs"));
    assert_ne!(report.verdict, Outcome::SupportedCandidate);
    assert_eq!(report.verdict, Outcome::Inconclusive);
}

#[test]
fn a_declared_latency_tolerance_accepts_a_small_slowdown() {
    let mut slower = fixture();
    slower["pairs"][0]["candidate"]["critical_path_ms"] = json!(1_001);
    let undeclared = evaluate(slower.clone());
    slower["intervention"]["latency_tolerance_ms"] = json!(5);
    let declared = evaluate(slower);

    assert_eq!(undeclared.verdict, Outcome::Rejected);
    assert_ne!(declared.verdict, Outcome::Rejected);
    assert!(declared.latency.is_some());
}

#[test]
fn one_second_resets_at_jitter_compares_and_301_seconds_crosses() {
    let mut jitter = fixture();
    jitter["pairs"][0]["candidate"]["quota_observations"][0]["resets_at"] = json!(2_001);
    let jitter = evaluate(jitter);
    let mut crossing = fixture();
    crossing["pairs"][0]["candidate"]["quota_observations"][0]["resets_at"] = json!(2_301);
    let crossing = evaluate(crossing);

    assert_eq!(jitter.subscription_verdict, Outcome::SupportedCandidate);
    assert!(jitter.reason_codes.is_empty());
    assert_eq!(crossing.subscription_verdict, Outcome::Inconclusive);
    assert!(crossing.reason_codes.contains(&"quota-reset-crossing"));
}

#[test]
fn observation_intervals_within_one_poll_compare() {
    let mut near = fixture();
    near["pairs"][0]["candidate"]["quota_observations"][0]["observed_end_at"] = json!(1_400);
    let near = evaluate(near);
    let mut far = fixture();
    far["pairs"][0]["candidate"]["quota_observations"][0]["observed_end_at"] = json!(1_481);
    let far = evaluate(far);

    assert!(!near.reason_codes.contains(&"quota-interval-mismatch"));
    assert_eq!(near.subscription_verdict, Outcome::SupportedCandidate);
    assert!(far.reason_codes.contains(&"quota-interval-mismatch"));
}

#[test]
fn a_resets_at_difference_of_exactly_300_seconds_compares() {
    let mut edge = fixture();
    edge["pairs"][0]["candidate"]["quota_observations"][0]["resets_at"] = json!(2_300);
    let edge = evaluate(edge);

    assert!(!edge.reason_codes.contains(&"quota-reset-crossing"));
    assert_eq!(edge.subscription_verdict, Outcome::SupportedCandidate);
}

#[test]
fn an_interval_length_difference_of_exactly_180_seconds_compares() {
    // The baseline interval is 100 s long, so 1_200..1_480 differs by 180 s.
    let mut edge = fixture();
    edge["pairs"][0]["candidate"]["quota_observations"][0]["observed_end_at"] = json!(1_480);
    let edge = evaluate(edge);

    assert!(!edge.reason_codes.contains(&"quota-interval-mismatch"));
    assert_eq!(edge.subscription_verdict, Outcome::SupportedCandidate);
}

#[test]
fn a_changed_environment_makes_the_pair_incomparable() {
    let same = evaluate(fixture());
    let mut changed = fixture();
    changed["pairs"][0]["candidate"]["environment_id"] = json!("linux-arm-test");
    let changed = evaluate(changed);

    assert!(!same.reason_codes.contains(&"incomparable-environment"));
    assert!(changed.reason_codes.contains(&"incomparable-environment"));
}

/// The fixture pair as a Codex run with 100 input tokens, 40 of them cached,
/// on each side; `writes` are the baseline and candidate cache writes, taken
/// out of fresh input.
fn codex_fixture(writes: [Option<u64>; 2]) -> Value {
    let mut value = fixture();
    for (side, write) in ["baseline", "candidate"].into_iter().zip(writes) {
        let run = &mut value["pairs"][0][side];
        run["assignments"][0]["provider"] = json!("codex");
        run["quota_observations"] = Value::Null;
        let fresh = 60 - write.unwrap_or(0);
        run["provider_tokens"] = json!({"codex": {
            "input_tokens": 100,
            "fresh_input_tokens": fresh,
            "cache_creation_input_tokens": write,
            "cache_read_input_tokens": 40,
            "cache_write_5m_input_tokens": null,
            "cache_write_1h_input_tokens": null,
            "output_tokens": 10,
            "thinking_output_tokens": 2,
            "resident_input_tokens": 100,
            "total_tokens": 110
        }});
    }
    value
}

#[test]
fn a_codex_cache_write_is_part_of_input() {
    let report = evaluate(codex_fixture([Some(10), Some(10)]));

    assert!(!report.reason_codes.contains(&"invalid-token-vector"));
    assert!(report.reason_codes.contains(&"no-token-proxy-reduction"));
}

#[test]
fn moving_codex_fresh_input_into_cache_writes_is_not_a_reduction() {
    let report = evaluate(codex_fixture([None, Some(10)]));

    assert_eq!(report.token_proxy_verdict, Outcome::Inconclusive);
    assert!(report.reason_codes.contains(&"token-dimension-tradeoff"));
}

fn agy_vector(total: u64, thinking: u64) -> Value {
    json!({
        "input_tokens": 530,
        "fresh_input_tokens": 100,
        "cache_creation_input_tokens": 30,
        "cache_read_input_tokens": 400,
        "cache_write_5m_input_tokens": null,
        "cache_write_1h_input_tokens": null,
        "output_tokens": 50,
        "thinking_output_tokens": thinking,
        "resident_input_tokens": 530,
        "total_tokens": total
    })
}

/// The fixture pair as a run on Claude, Codex and agy on both sides.
fn three_provider_fixture(agy: Value, assigned: &[&str]) -> Value {
    let mut value = codex_fixture([Some(10), Some(10)]);
    let claude = fixture()["pairs"][0]["baseline"]["provider_tokens"]["claude"].clone();
    for side in ["baseline", "candidate"] {
        let run = &mut value["pairs"][0][side];
        let codex = run["provider_tokens"]["codex"].clone();
        run["assignments"] = assigned
            .iter()
            .map(|provider| json!({"provider": provider, "model": "m", "effort": "high"}))
            .collect();
        run["provider_tokens"] = json!({"claude": claude, "codex": codex, "agy": agy.clone()});
    }
    value
}

#[test]
fn three_provider_run_has_no_invalid_token_vector() {
    let report = evaluate(three_provider_fixture(
        agy_vector(580, 20),
        &["claude", "codex", "agy"],
    ));

    assert!(!report.reason_codes.contains(&"invalid-token-vector"));
    assert!(!report.reason_codes.contains(&"provider-evidence-mismatch"));
}

#[test]
fn malformed_agy_vector_is_still_invalid() {
    let assigned = ["claude", "codex", "agy"];
    for agy in [agy_vector(581, 20), agy_vector(580, 51)] {
        let report = evaluate(three_provider_fixture(agy, &assigned));
        assert!(report.reason_codes.contains(&"invalid-token-vector"));
    }
}

#[test]
fn vector_for_an_unassigned_provider_is_a_mismatch() {
    let report = evaluate(three_provider_fixture(
        agy_vector(580, 20),
        &["claude", "codex"],
    ));

    assert!(report.reason_codes.contains(&"provider-evidence-mismatch"));
}

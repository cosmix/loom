//! Contract for the agreement of the review-round cap with the review gate: a
//! round whose only items were `minor` findings counts as a round for the cap
//! but leaves no open finding, so four such rounds never exhaust `ReviewChurn`
//! and the gate passes, while one `major` finding left open exhausts the cap
//! and fails the gate.

use chrono::Utc;
use serde_json::{json, Value};
use std::path::Path;
use tempfile::TempDir;

use loom::models::stage::{Stage, StageType};
use loom::verify::review::churn::load_review_churn;
use loom::verify::review::fingerprint::{fingerprint_from, ChangeFingerprint};
use loom::verify::review::gate;
use loom::verify::review::report::{parse_review, ParsedReview};
use loom::verify::review::store::{
    finding_id, open_findings, write_round, RecordedFinding, ReviewRound, RECORD_VERSION,
};

const STAGE: &str = "s1";

fn finding(file: &str, line: u32, claim: &str, severity: &str) -> Value {
    json!({
        "file": file,
        "line": line,
        "claim": claim,
        "scenario": format!("calling it with bad input -> {claim}"),
        "severity": severity,
    })
}

fn parse(findings: &[Value]) -> ParsedReview {
    let body = json!({ "findings": findings });
    let text = format!("Review notes\n\n```loom-review\n{body}\n```\n");
    parse_review(&text).expect("a well-formed loom-review block parses")
}

fn current() -> ChangeFingerprint {
    fingerprint_from("base", &[("a.rs".to_string(), Some(b"fn a() {}".to_vec()))])
}

fn stage() -> Stage {
    Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Default::default()
    }
}

/// Record `parsed` as well-formed unscoped round `number` at `current`.
fn record(work_dir: &Path, number: u32, current: &ChangeFingerprint, parsed: &ParsedReview) {
    let findings = parsed
        .findings
        .iter()
        .enumerate()
        .map(|(index, finding)| RecordedFinding {
            id: finding_id(number, index + 1),
            finding: finding.clone(),
        })
        .collect();
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: format!("reviewer-{number}"),
        harvested_at: Utc::now(),
        fingerprint: current.value.clone(),
        base: current.base.clone(),
        behaviour: current.behaviour.clone(),
        files: current.files.clone(),
        scope: None,
        malformed: None,
        findings,
        resolved: parsed.resolved.clone(),
        unresolved: parsed.unresolved.clone(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(work_dir, STAGE, &round).expect("write review round");
}

/// Rounds 1 to 4, each holding one minor finding on b.rs line k (written
/// `Minor` in round 2 and ` minor ` in round 3); with `open_major`, round 2's
/// block also holds a major finding on a.rs line 1 that no later round resolves.
fn record_rounds(work_dir: &Path, current: &ChangeFingerprint, open_major: bool) {
    for k in 1..=4u32 {
        let severity = match k {
            2 => "Minor",
            3 => " minor ",
            _ => "minor",
        };
        let claim = format!("b{k}() ignores errors");
        let mut findings = vec![finding("b.rs", k, &claim, severity)];
        if open_major && k == 2 {
            findings.push(finding("a.rs", 1, "a() panics on empty input", "major"));
        }
        record(work_dir, k, current, &parse(&findings));
    }
}

#[test]
fn minor_only_rounds_never_exhaust_the_review_cap_and_an_open_major_does() {
    let current = current();

    let clean = TempDir::new().expect("create work dir");
    record_rounds(clean.path(), &current, false);
    let churn = load_review_churn(clean.path(), STAGE, None).expect("load review churn");
    assert_eq!((churn.counted, churn.open), (4, 0), "{churn:?}");
    assert!(!churn.exhausted(), "{churn:?}");
    let open = open_findings(clean.path(), STAGE).expect("read open findings");
    assert!(open.is_empty(), "{} finding(s) open", open.len());
    gate::check(&stage(), clean.path(), &current).expect("minor-only rounds pass the gate");

    let blocked = TempDir::new().expect("create work dir");
    record_rounds(blocked.path(), &current, true);
    let churn = load_review_churn(blocked.path(), STAGE, None).expect("load review churn");
    assert_eq!((churn.counted, churn.open), (4, 1), "{churn:?}");
    assert!(churn.exhausted(), "{churn:?}");
    let error = gate::check(&stage(), blocked.path(), &current)
        .expect_err("an open major finding fails the gate");
    let message = format!("{error:#}");
    assert!(message.contains("F-2-1"), "{message}");
}

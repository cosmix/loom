//! Contracts for review severities: a finding whose severity, trimmed and
//! ASCII-lowercased, is exactly `minor` is parsed into a `[minor] ` suggestion
//! and never reaches the findings list, so the review gate never sees it; every
//! other severity, missing, empty and unknown ones included, stays a finding
//! and blocks `gate::check` until it is closed.

use chrono::Utc;
use serde_json::{json, Value};
use std::path::Path;
use tempfile::TempDir;

use loom::models::review::Finding;
use loom::models::stage::{Stage, StageType};
use loom::verify::review::fingerprint::{fingerprint_from, ChangeFingerprint};
use loom::verify::review::gate;
use loom::verify::review::report::{parse_review, ParsedReview, Suggestion};
use loom::verify::review::store::{
    finding_id, write_round, RecordedFinding, ReviewRound, RECORD_VERSION,
};

const STAGE: &str = "s1";
const MINOR_PREFIX: &str = "[minor] ";

/// One valid finding: a file, a line, a claim and a scenario, with `severity`
/// written only when it is `Some`.
fn finding(file: &str, line: u32, claim: &str, severity: Option<&str>) -> Value {
    let mut value = json!({
        "file": file,
        "line": line,
        "claim": claim,
        "scenario": format!("calling it with bad input -> {claim}"),
    });
    if let Some(severity) = severity {
        value["severity"] = json!(severity);
    }
    value
}

/// Parse a reviewer's final text whose `loom-review` block holds `findings`
/// and resolves `resolved`.
fn parse(findings: &[Value], resolved: &[&str]) -> ParsedReview {
    let body = json!({ "findings": findings, "resolved": resolved });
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

fn recorded(round: u32, findings: &[Finding]) -> Vec<RecordedFinding> {
    findings
        .iter()
        .enumerate()
        .map(|(index, finding)| RecordedFinding {
            id: finding_id(round, index + 1),
            finding: finding.clone(),
        })
        .collect()
}

/// Record `parsed` as well-formed unscoped round `number` at `current`.
fn record(work_dir: &Path, number: u32, current: &ChangeFingerprint, parsed: &ParsedReview) {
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
        findings: recorded(number, &parsed.findings),
        resolved: parsed.resolved.clone(),
        unresolved: parsed.unresolved.clone(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(work_dir, STAGE, &round).expect("write review round");
}

fn assert_minor_suggestion(suggestions: &[Suggestion], file: &str, line: u32, claim: &str) {
    let suggestion = suggestions
        .iter()
        .find(|s| s.file.as_deref() == Some(file))
        .unwrap_or_else(|| panic!("no suggestion for {file}: {suggestions:?}"));
    assert_eq!(suggestion.line, Some(line), "{suggestion:?}");
    assert!(suggestion.text.starts_with(MINOR_PREFIX), "{suggestion:?}");
    assert!(suggestion.text.contains(claim), "{suggestion:?}");
}

#[test]
fn a_minor_finding_is_recorded_as_a_suggestion_and_never_blocks_the_gate() {
    let parsed = parse(
        &[
            finding("a.rs", 1, "a() panics on empty input", Some("major")),
            finding("b.rs", 9, "b() ignores errors", Some("minor")),
            finding("c.rs", 3, "c() leaks a handle", Some(" Minor ")),
        ],
        &[],
    );
    assert_eq!(parsed.findings.len(), 1, "{:?}", parsed.findings);
    assert_eq!(parsed.findings[0].file, "a.rs", "{:?}", parsed.findings);
    assert_eq!(parsed.suggestions.len(), 2, "{:?}", parsed.suggestions);
    assert_minor_suggestion(&parsed.suggestions, "b.rs", 9, "b() ignores errors");
    assert_minor_suggestion(&parsed.suggestions, "c.rs", 3, "c() leaks a handle");

    let dir = TempDir::new().expect("create work dir");
    let current = current();
    record(dir.path(), 1, &current, &parsed);
    let error = gate::check(&stage(), dir.path(), &current).expect_err("an open major blocks");
    let message = format!("{error:#}");
    assert!(message.contains("F-1-1"), "{message}");
    assert!(!message.contains("b() ignores errors"), "{message}");

    let minor_only = parse(
        &[finding("b.rs", 9, "b() ignores errors", Some("minor"))],
        &["F-1-1"],
    );
    assert!(minor_only.findings.is_empty(), "{:?}", minor_only.findings);
    record(dir.path(), 2, &current, &minor_only);
    gate::check(&stage(), dir.path(), &current)
        .expect("a round resolving the major and holding only a minor passes the gate");
}

/// A round at one fingerprint holding the one finding of `parsed` keeps the
/// gate failing, and the failure names the finding.
fn assert_gate_blocks(parsed: &ParsedReview, severity: Option<&str>) {
    let dir = TempDir::new().expect("create work dir");
    let current = current();
    record(dir.path(), 1, &current, parsed);
    let error = gate::check(&stage(), dir.path(), &current)
        .expect_err("a finding of any severity but minor blocks");
    let message = format!("{error:#}");
    assert!(
        message.contains("F-1-1"),
        "severity {severity:?}: {message}"
    );
}

#[test]
fn a_missing_empty_or_unknown_severity_blocks_and_only_minor_is_advisory() {
    let blocking = [
        (None, "unspecified"),
        (Some(""), "unspecified"),
        (Some("trivial"), "unspecified"),
        (Some("urgent"), "unspecified"),
        (Some("critical"), "critical"),
        (Some("major"), "major"),
    ];
    for (severity, expected) in blocking {
        let parsed = parse(&[finding("a.rs", 4, "a() drops input", severity)], &[]);
        assert_eq!(
            parsed.findings.len(),
            1,
            "severity {severity:?}: {parsed:?}"
        );
        assert_eq!(
            parsed.findings[0].severity, expected,
            "severity {severity:?}"
        );
        assert!(
            parsed.suggestions.is_empty(),
            "severity {severity:?}: {parsed:?}"
        );
        assert_gate_blocks(&parsed, severity);
    }
    for severity in ["minor", " MINOR ", "Minor"] {
        let parsed = parse(
            &[finding("a.rs", 4, "a() drops input", Some(severity))],
            &[],
        );
        assert!(
            parsed.findings.is_empty(),
            "severity {severity:?}: {parsed:?}"
        );
        assert_eq!(
            parsed.suggestions.len(),
            1,
            "severity {severity:?}: {parsed:?}"
        );
        let text = &parsed.suggestions[0].text;
        assert!(
            text.starts_with(MINOR_PREFIX),
            "severity {severity:?}: {text}"
        );
    }
}

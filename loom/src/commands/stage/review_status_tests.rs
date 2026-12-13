//! `freshness_report`'s baseline selection: the delta it prints must anchor
//! on the latest well-formed unscoped round, matching the review gate's own
//! selector (DESIGN D12), even when the true latest round is malformed or
//! scoped.

use super::*;

fn fingerprint(value: &str, files: &[(&str, &str)]) -> ChangeFingerprint {
    ChangeFingerprint {
        value: value.to_string(),
        behaviour: files
            .iter()
            .map(|(path, hash)| (path.to_string(), hash.to_string()))
            .collect(),
        base: "main".to_string(),
        files: files
            .iter()
            .map(|(path, hash)| (path.to_string(), hash.to_string()))
            .collect(),
    }
}

fn round(number: u32, at: &ChangeFingerprint, malformed: Option<&str>) -> ReviewRound {
    ReviewRound {
        version: 1,
        round: number,
        agent_id: format!("agent-{number}"),
        harvested_at: chrono::Utc::now(),
        fingerprint: at.value.clone(),
        base: at.base.clone(),
        behaviour: at.behaviour.clone(),
        files: at.files.clone(),
        malformed: malformed.map(str::to_string),
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

#[test]
fn freshness_reports_exempt_paths_using_the_gate_predicate() {
    let before = crate::verify::review::fingerprint::fingerprint_from(
        "base",
        &[
            ("a.rs".into(), Some(b"fn a() {}\n".to_vec())),
            ("doc/x.md".into(), Some(b"old".to_vec())),
        ],
    );
    let after = crate::verify::review::fingerprint::fingerprint_from(
        "base",
        &[
            ("a.rs".into(), Some(b"fn a() {}\n".to_vec())),
            ("doc/x.md".into(), Some(b"new".to_vec())),
        ],
    );
    let report = freshness_report(&[round(1, &before, None)], &after).join("\n");
    assert!(report.contains("current fingerprint: yes"), "{report}");
    assert!(report.contains("prose changes alone"), "{report}");
    assert!(
        !report.contains("a.rs") && report.contains("doc/x.md"),
        "{report}"
    );
    let mut changed_base = after;
    changed_base.base = "other".into();
    let report = freshness_report(&[round(1, &before, None)], &changed_base).join("\n");
    assert!(report.contains("current fingerprint: no"), "{report}");
    assert!(!report.contains("changes alone"), "{report}");
}

#[test]
fn freshness_requires_review_after_source_comment_changes() {
    let before = crate::verify::review::fingerprint::fingerprint_from(
        "base",
        &[("a.rs".into(), Some(b"fn a() {}\n".to_vec()))],
    );
    let after = crate::verify::review::fingerprint::fingerprint_from(
        "base",
        &[("a.rs".into(), Some(b"// note\nfn a() {}\n".to_vec()))],
    );

    let report = freshness_report(&[round(1, &before, None)], &after).join("\n");

    assert!(report.contains("current fingerprint: no"), "{report}");
    assert!(!report.contains("changes alone"), "{report}");
    assert!(report.contains("a.rs"), "{report}");
}

#[test]
fn delta_is_measured_from_the_last_well_formed_round_when_the_latest_round_is_malformed() {
    let f1 = fingerprint("sha256:f1", &[("a.rs", "h1")]);
    let f2 = fingerprint("sha256:f2", &[("a.rs", "h1"), ("b.rs", "h2")]);
    let well_formed = round(1, &f1, None);
    let malformed = round(2, &f2, Some("no loom-review block"));

    let report = freshness_report(&[well_formed, malformed], &f2).join("\n");

    assert!(report.contains("malformed"), "report: {report}");
    assert!(report.contains("measured from round 1"), "report: {report}");
    assert!(report.contains("b.rs"), "report: {report}");
}

#[test]
fn delta_covers_every_file_when_no_well_formed_round_is_recorded() {
    let only = fingerprint("sha256:f1", &[("a.rs", "h1")]);
    let malformed = round(1, &only, Some("no loom-review block"));

    let report = freshness_report(&[malformed], &only).join("\n");

    assert!(
        report.contains("no unscoped well-formed round is recorded"),
        "report: {report}"
    );
    assert!(report.contains("a.rs"), "report: {report}");
}

#[test]
fn delta_uses_the_latest_round_directly_when_it_is_well_formed() {
    let f1 = fingerprint("sha256:f1", &[("a.rs", "h1")]);
    let f2 = fingerprint("sha256:f2", &[("a.rs", "h1"), ("b.rs", "h2")]);
    let round1 = round(1, &f1, None);

    let report = freshness_report(&[round1], &f2).join("\n");

    assert!(!report.contains("measured from round"), "report: {report}");
    assert!(report.contains("b.rs"), "report: {report}");
}

#[test]
fn a_scoped_round_is_labelled_and_is_not_the_baseline() {
    let f1 = fingerprint("sha256:f1", &[("a.rs", "h1")]);
    let f2 = fingerprint("sha256:f2", &[("a.rs", "h1"), ("b.rs", "h2")]);
    let whole = round(1, &f1, None);
    let mut scoped = round(2, &f2, None);
    scoped.scope = Some(vec!["b.rs".to_string()]);

    assert_eq!(scope_label(&whole), None);
    assert_eq!(
        scope_label(&scoped).as_deref(),
        Some("  scoped to 1 file(s): b.rs")
    );
    let report = freshness_report(&[whole, scoped.clone()], &f2).join("\n");
    assert!(report.contains("round 2 is scoped"), "report: {report}");
    assert!(report.contains("measured from round 1"), "report: {report}");
    assert!(report.contains("  b.rs"), "report: {report}");

    scoped.scope = Some((1..=7).map(|n| format!("{n}.rs")).collect());
    assert_eq!(
        scope_label(&scoped).as_deref(),
        Some("  scoped to 7 file(s): 1.rs, 2.rs, 3.rs, 4.rs, 5.rs, ...")
    );
}

/// A full-change round `number` raising one finding, harvested at `at`.
fn counted_round(number: u32, at: chrono::DateTime<chrono::Utc>) -> ReviewRound {
    let mut recorded = round(number, &fingerprint("sha256:f", &[("a.py", "h")]), None);
    recorded.version = store::RECORD_VERSION;
    recorded.harvested_at = at;
    recorded.findings = vec![store::RecordedFinding {
        id: format!("F-{number}-1"),
        finding: crate::models::review::Finding {
            severity: "high".to_string(),
            file: "a.py".to_string(),
            line: 1,
            claim: format!("claim {number}"),
            scenario: Some("a scenario".to_string()),
            rule: None,
        },
    }];
    recorded
}

fn budget_line_of(rounds: &[ReviewRound], released_at: chrono::DateTime<chrono::Utc>) -> String {
    let work_dir = tempfile::TempDir::new().unwrap();
    for recorded in rounds {
        store::write_round(work_dir.path(), "s1", recorded).unwrap();
    }
    let mut stage = Stage {
        id: "s1".to_string(),
        ..Stage::default()
    };
    stage.retry.review_release_at = Some(released_at);
    review_budget_line(work_dir.path(), &stage).unwrap()
}

#[test]
fn the_budget_line_counts_full_rounds_since_the_release() {
    let release = chrono::Utc::now();
    let later = release + chrono::Duration::seconds(5);
    let mut scoped = counted_round(3, later);
    scoped.scope = Some(vec!["a.py".to_string()]);
    let before = counted_round(1, release - chrono::Duration::seconds(5));

    let line = budget_line_of(&[before, counted_round(2, later), scoped], release);

    assert_eq!(
        line,
        "Review budget: 1 of 4 full-change review rounds used since the last release \
         (3 findings open); scoped rounds do not count."
    );
}

#[test]
fn the_budget_line_warns_at_three_counted_rounds() {
    let release = chrono::Utc::now();
    let later = release + chrono::Duration::seconds(5);
    let rounds: Vec<_> = (1..=3).map(|n| counted_round(n, later)).collect();

    let line = budget_line_of(&rounds, release);

    assert!(line.contains("3 of 4"), "{line}");
    assert!(
        line.ends_with(
            " The next full-change round that leaves a finding open parks the stage \
             for an operator."
        ),
        "{line}"
    );
}

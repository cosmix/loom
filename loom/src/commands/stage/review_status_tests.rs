//! `coverage_report`, `scope_label`, and `review_budget_line`: per-file review
//! coverage and budget reporting for `loom stage review status`.

use super::*;

fn fingerprint(files: &[(&str, &str)]) -> ChangeFingerprint {
    let entries: Vec<(String, Option<Vec<u8>>)> = files
        .iter()
        .map(|(path, content)| ((*path).to_string(), Some(content.as_bytes().to_vec())))
        .collect();
    fingerprint::fingerprint_from("base", &entries)
}

fn round(number: u32, at: &ChangeFingerprint, malformed: Option<&str>) -> ReviewRound {
    ReviewRound {
        version: store::RECORD_VERSION,
        round: number,
        agent_id: format!("agent-{number}"),
        harvested_at: chrono::Utc::now(),
        fingerprint: at.value.clone(),
        base: at.base.clone(),
        files: at.files.clone(),
        malformed: malformed.map(str::to_string),
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
        dropped_scope: Vec::new(),
    }
}

#[test]
fn coverage_lists_each_due_file_with_its_reason() {
    let before = fingerprint(&[("a.rs", "fn a() {}\n")]);
    let after = fingerprint(&[("a.rs", "// note\nfn a() {}\n")]);

    let report = coverage_report(&[round(1, &before, None)], &after).join("\n");

    assert!(report.contains("Unscoped round: round 1"), "{report}");
    assert!(report.contains("Files due for review: 1"), "{report}");
    assert!(
        report.contains("  a.rs  changed since the rounds that reviewed it"),
        "{report}"
    );
    assert!(!report.contains("Files covered:"), "{report}");

    let dropped = fingerprint(&[]);
    let report = coverage_report(&[round(1, &before, None)], &dropped).join("\n");
    assert!(report.contains("Files due for review: 1"), "{report}");
    assert!(
        report.contains("  a.rs  no longer changed by the stage; only an unscoped round covers it"),
        "{report}"
    );
}

#[test]
fn coverage_names_the_round_that_covers_each_file() {
    let first = fingerprint(&[("a.rs", "fn a() {}\n"), ("b.rs", "fn b() { 1 }\n")]);
    let second = fingerprint(&[("a.rs", "fn a() {}\n"), ("b.rs", "fn b() { 2 }\n")]);
    let whole = round(1, &first, None);
    let mut scoped = round(2, &second, None);
    scoped.scope = Some(vec!["b.rs".to_string()]);

    let report = coverage_report(&[whole, scoped], &second).join("\n");

    assert!(report.contains("Unscoped round: round 1"), "{report}");
    assert!(report.contains("Files due for review: none"), "{report}");
    assert!(report.contains("Files covered:"), "{report}");
    assert!(report.contains("  a.rs  round 1"), "{report}");
    assert!(report.contains("  b.rs  round 2"), "{report}");
}

#[test]
fn coverage_marks_prose_exempt() {
    let before = fingerprint(&[("a.rs", "fn a() {}\n"), ("doc/x.md", "old")]);
    let after = fingerprint(&[("a.rs", "fn a() {}\n"), ("doc/x.md", "new")]);

    let report = coverage_report(&[round(1, &before, None)], &after).join("\n");

    assert!(report.contains("Files due for review: none"), "{report}");
    assert!(report.contains("  a.rs  round 1"), "{report}");
    assert!(report.contains("  doc/x.md  prose"), "{report}");
}

#[test]
fn coverage_needs_an_unscoped_round() {
    let current = fingerprint(&[("a.rs", "fn a() {}\n"), ("b.rs", "fn b() {}\n")]);
    let malformed = round(1, &current, Some("no loom-review block"));
    let mut scoped = round(2, &current, None);
    scoped.scope = Some(vec!["a.rs".to_string()]);

    let report = coverage_report(&[malformed, scoped], &current).join("\n");

    assert!(
        report.contains(
            "Unscoped round: none (the gate needs one well-formed round without a scope)"
        ),
        "{report}"
    );
    assert!(report.contains("Files due for review: 1"), "{report}");
    assert!(
        report.contains("  b.rs  changed since the rounds that reviewed it"),
        "{report}"
    );
    assert!(report.contains("  a.rs  round 2"), "{report}");

    let mut inconsistent = round(1, &current, None);
    inconsistent.fingerprint = "sha256:wrong".to_string();
    let report = coverage_report(&[inconsistent], &current).join("\n");
    assert!(
        report.contains("Unscoped round: none whose files hash to its fingerprint"),
        "{report}"
    );
}

#[test]
fn a_scoped_round_is_labelled() {
    let current = fingerprint(&[("a.rs", "fn a() {}\n"), ("b.rs", "fn b() {}\n")]);
    let whole = round(1, &current, None);
    let mut scoped = round(2, &current, None);
    scoped.scope = Some(vec!["b.rs".to_string()]);

    assert_eq!(scope_label(&whole), None);
    assert_eq!(
        scope_label(&scoped).as_deref(),
        Some("  scoped to 1 file(s): b.rs")
    );

    scoped.scope = Some((1..=7).map(|n| format!("{n}.rs")).collect());
    assert_eq!(
        scope_label(&scoped).as_deref(),
        Some("  scoped to 7 file(s): 1.rs, 2.rs, 3.rs, 4.rs, 5.rs, ...")
    );
}

/// A round `number` raising one finding on `a.py`, harvested at `at`.
fn counted_round(number: u32, at: chrono::DateTime<chrono::Utc>) -> ReviewRound {
    let mut recorded = round(number, &fingerprint(&[("a.py", "x = 1\n")]), None);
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
fn the_budget_line_counts_rounds_per_file_since_the_release() {
    let release = chrono::Utc::now();
    let later = release + chrono::Duration::seconds(5);
    let mut scoped = counted_round(3, later);
    scoped.scope = Some(vec!["a.py".to_string()]);
    let before = counted_round(1, release - chrono::Duration::seconds(5));

    let line = budget_line_of(&[before, counted_round(2, later), scoped], release);

    assert_eq!(
        line,
        "Review budget: 2 of 4 review rounds since the last release reviewed a.py \
         (3 findings open)."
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
            " The next round that brings a file to 4 and leaves a finding open parks the stage \
             for an operator."
        ),
        "{line}"
    );
}

#[test]
fn coverage_notes_a_base_move_it_cannot_compare() {
    let content = Some(b"fn a() {}\n".to_vec());
    let current = fingerprint::fingerprint_from("other", &[("a.rs".to_string(), content)]);
    let before = fingerprint(&[("a.rs", "fn a() {}\n")]);

    // The wrapper's stage has no worktree, so the two bases cannot be read.
    let report = coverage_report(&[round(1, &before, None)], &current).join("\n");

    assert!(
        report.contains(
            "Note: the base commit moved from base to other and the bases could not be compared: "
        ),
        "{report}"
    );
}

#[test]
fn coverage_labels_a_frozen_file() {
    use crate::verify::contracts::store::{
        write_freeze, FreezeRecord, FrozenFile, FREEZE_RECORD_VERSION,
    };
    let work_dir = tempfile::TempDir::new().unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        ..Stage::default()
    };
    let content = b"fn frozen() {}\n".to_vec();
    let record = FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: stage.id.clone(),
        session_id: "session".to_string(),
        frozen_at: chrono::Utc::now(),
        base: "base".to_string(),
        files: vec![FrozenFile {
            path: "c.rs".to_string(),
            sha256: crate::utils::sha256_hex(&content),
        }],
        contracts: Vec::new(),
    };
    write_freeze(work_dir.path(), &record, &[("c.rs".to_string(), content)]).unwrap();
    let before = fingerprint(&[("a.rs", "fn a() {}\n")]);
    let after = fingerprint(&[("a.rs", "fn a() {}\n"), ("c.rs", "fn frozen() {}\n")]);

    let rounds = [round(1, &before, None)];
    let report = super::super::coverage_report(&stage, work_dir.path(), &rounds, &after);

    assert!(report.contains(&"  c.rs  frozen".to_string()), "{report:?}");
}

/// Stage `s1` reviewed its own `shared.rs`, then merged a target branch that
/// changed the same file and kept its own bytes.
#[test]
fn coverage_labels_a_file_the_target_branch_also_changed() {
    use crate::git::target_guard::test_support::{commit_file, git};
    use crate::verify::contracts::test_support::{contract_worktree, pinned};
    let temp = tempfile::TempDir::new().unwrap();
    let project = temp.path().join("repo");
    let worktree = contract_worktree(&project, "s1");
    let work_dir = project.join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        worktree: Some("s1".to_string()),
        ..Stage::default()
    };
    let observe = || fingerprint::compute_local(&pinned(&worktree), "main").unwrap();
    commit_file(&worktree, "shared.rs", "fn reviewed() {}\n");
    let rounds = [round(1, &observe(), None)];
    commit_file(&project, "shared.rs", "fn target() {}\n");
    git(
        &worktree,
        &["merge", "-q", "--no-edit", "-X", "ours", "main"],
    );

    let report = super::super::coverage_report(&stage, &work_dir, &rounds, &observe());

    let line = "  shared.rs  also changed on the target branch".to_string();
    assert!(report.contains(&line), "{report:?}");
}

#[test]
fn labels_dropped_paths_and_empty_scope() {
    let mut round: ReviewRound = serde_json::from_value(serde_json::json!({
        "version": 1, "round": 1, "agent_id": "a", "harvested_at": "2026-01-01T00:00:00Z",
        "fingerprint": "hash", "files": {}, "scope": [], "malformed": null,
        "findings": [], "resolved": [], "unresolved": [], "suggestion_memory_ids": [],
        "dropped_scope": ["unchanged.txt"]
    }))
    .unwrap();
    assert_eq!(
        scope_label(&round).as_deref(),
        Some("  scoped to no changed file  unchanged scope paths: unchanged.txt")
    );
    round.scope = Some(vec!["changed.txt".into()]);
    assert_eq!(
        scope_label(&round).as_deref(),
        Some("  scoped to 1 file(s): changed.txt  unchanged scope paths: unchanged.txt")
    );
}

#[test]
fn dropped_paths_past_the_limit_are_elided() {
    let mut round = round(1, &fingerprint(&[]), None);
    round.scope = Some(Vec::new());
    round.dropped_scope = (1..=7).map(|n| format!("{n}.rs")).collect();
    assert_eq!(
        scope_label(&round).as_deref(),
        Some(
            "  scoped to no changed file  unchanged scope paths: \
             1.rs, 2.rs, 3.rs, 4.rs, 5.rs, ..."
        )
    );
}

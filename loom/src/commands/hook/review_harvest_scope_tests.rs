//! Scoped harvests the contracts leave out: a scope naming an unchanged file, a
//! repeated scoped stop, the unscoped control and a moved base.

use super::*;

/// `REVIEW` with a `scope` naming `CONTRACT_FILE`.
const SCOPED_REVIEW: &str = "One finding.\n\n```loom-review\n\
    {\"findings\":[{\"severity\":\"major\",\"file\":\"a.rs\",\"line\":1,\
    \"claim\":\"a() lost its body\",\"scenario\":\"calling a() does nothing\",\"rule\":null}],\
    \"suggestions\":[{\"file\":\"a.rs\",\"line\":2,\"text\":\"name the\\nhelper\"}],\
    \"resolved\":[],\"unresolved\":[],\"scope\":[\"tests/x_contract.rs\"]}\n```\n";

#[test]
fn a_scope_with_changed_and_unchanged_files_keeps_findings_and_coverage() {
    let review = SCOPED_REVIEW.replace(
        CONTRACT_FILE,
        &format!("{CONTRACT_FILE}\",\"README-not-changed.md"),
    );
    let fixture = fixture(2, &review);
    harvest(&fixture.work_dir, &fixture.input).unwrap();
    let rounds = store::load_rounds(&fixture.work_dir, STAGE).unwrap();
    let round = &rounds[0];
    assert_eq!(
        round.scope.as_deref(),
        Some(&[CONTRACT_FILE.to_string()][..])
    );
    assert_eq!(round.dropped_scope, ["README-not-changed.md"]);
    assert_eq!(round.findings.len(), 1);
    let current = ChangeFingerprint {
        value: round.fingerprint.clone(),
        base: round.base.clone(),
        files: round.files.clone(),
    };
    let coverage =
        crate::verify::review::coverage::file_coverage(&rounds, &current, &Default::default());
    assert!(coverage.iter().any(|file| {
        file.path == CONTRACT_FILE
            && matches!(
                file.coverage,
                crate::verify::review::coverage::Coverage::Covered { round: 1 }
            )
    }));
}

#[test]
fn a_scope_of_only_unchanged_files_keeps_findings_without_unscoped_coverage() {
    let review = SCOPED_REVIEW.replace(CONTRACT_FILE, "README-not-changed.md");
    let fixture = fixture(2, &review);

    harvest(&fixture.work_dir, &fixture.input).unwrap();
    let rounds = store::load_rounds(&fixture.work_dir, STAGE).unwrap();
    assert_eq!(rounds[0].scope, Some(vec![]));
    assert_eq!(rounds[0].dropped_scope, ["README-not-changed.md"]);
    assert_eq!(rounds[0].findings.len(), 1);
    assert!(!store::has_unscoped_round(&fixture.work_dir, STAGE).unwrap());
}

#[test]
fn old_record_without_dropped_scope_parses() {
    let fixture = fixture(2, SCOPED_REVIEW);
    harvest(&fixture.work_dir, &fixture.input).unwrap();
    let rounds = store::load_rounds(&fixture.work_dir, STAGE).unwrap();
    let json = serde_json::to_value(&rounds[0]).unwrap();
    assert!(json.get("dropped_scope").is_none());
    let parsed: store::ReviewRound = serde_json::from_value(json).unwrap();
    assert!(parsed.dropped_scope.is_empty());
}

#[test]
fn a_repeated_scoped_stop_is_a_duplicate() {
    let fixture = fixture(2, SCOPED_REVIEW);

    harvest(&fixture.work_dir, &fixture.input).unwrap();
    let repeat = harvest(&fixture.work_dir, &fixture.input).unwrap();

    assert_eq!(repeat, Harvest::Duplicate { round: 1 });
}

#[test]
fn an_unscoped_report_is_still_refused_after_another_file_changed() {
    let fixture = fixture(2, REVIEW);
    fs::write(
        fixture.worktree.join("changed.txt"),
        "written by a worker\n",
    )
    .unwrap();

    let error = harvest(&fixture.work_dir, &fixture.input).unwrap_err();

    assert_eq!(failure_cause(&error), Some("worktree_changed"));
}

#[test]
fn a_moved_base_or_a_reverted_scope_file_breaks_the_scope() {
    let reviewed = ChangeFingerprint {
        value: "sha256:1".to_string(),
        base: "base".to_string(),
        files: [("a.rs".to_string(), "h1".to_string())].into(),
    };
    let covered = ["a.rs".to_string()];
    let mut current = reviewed.clone();
    assert!(scope::scope_intact(&covered, &reviewed, &current));

    current.base = "moved".to_string();
    assert!(!scope::scope_intact(&covered, &reviewed, &current));

    current.base = reviewed.base.clone();
    current.files.clear();
    assert!(!scope::scope_intact(&covered, &reviewed, &current));
}

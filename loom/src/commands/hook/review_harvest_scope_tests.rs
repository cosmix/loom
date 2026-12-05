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
fn a_scope_naming_an_unchanged_file_makes_the_round_malformed() {
    let review = SCOPED_REVIEW.replace(CONTRACT_FILE, "README-not-changed.md");
    let fixture = fixture(2, &review);

    let outcome = harvest(&fixture.work_dir, &fixture.input).unwrap();

    let Harvest::Recorded {
        malformed: Some(reason),
        ..
    } = &outcome
    else {
        panic!("an unchanged scope file was accepted: {outcome:?}");
    };
    assert!(reason.contains("had not changed"), "{reason}");
    let rounds = store::load_rounds(&fixture.work_dir, STAGE).unwrap();
    assert_eq!(rounds[0].scope, None);
    assert!(rounds[0].findings.is_empty());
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
        behaviour: Default::default(),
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

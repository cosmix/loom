use super::*;
use crate::verify::review::fingerprint::fingerprint_from;
use crate::verify::review::store::RECORD_VERSION;

fn snapshot(base: &str, files: &[(&str, &str)]) -> ChangeFingerprint {
    let entries: Vec<_> = files
        .iter()
        .map(|(path, content)| (path.to_string(), Some(content.as_bytes().to_vec())))
        .collect();
    fingerprint_from(base, &entries)
}

fn review(number: u32, at: &ChangeFingerprint, scope: Option<&[&str]>) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: "reviewer".to_string(),
        harvested_at: chrono::DateTime::UNIX_EPOCH,
        fingerprint: at.value.clone(),
        base: at.base.clone(),
        behaviour: at.behaviour.clone(),
        files: at.files.clone(),
        scope: scope.map(|paths| paths.iter().map(|path| path.to_string()).collect()),
        malformed: None,
        findings: vec![],
        resolved: vec![],
        unresolved: vec![],
        suggestion_memory_ids: vec![],
    }
}

fn file(path: &str, coverage: Coverage) -> FileCoverage {
    FileCoverage {
        path: path.to_string(),
        coverage,
    }
}

#[test]
fn an_unscoped_round_covers_every_file_at_its_digest() {
    let current = snapshot("base", &[("b.rs", "b"), ("a.rs", "a")]);
    let rounds = [review(1, &current, None)];
    let exempt = Exempt::default();
    assert!(due_files(&rounds, &current, &exempt).is_empty());
    assert_eq!(
        file_coverage(&rounds, &current, &exempt),
        [
            file("a.rs", Coverage::Covered { round: 1 }),
            file("b.rs", Coverage::Covered { round: 1 }),
        ]
    );
}

#[test]
fn an_edited_file_is_due_until_a_round_records_its_new_digest() {
    let before = snapshot("base", &[("a.rs", "v1")]);
    let current = snapshot("base", &[("a.rs", "v2")]);
    let rounds = [review(1, &before, None), review(2, &current, None)];
    let exempt = Exempt::default();
    assert_eq!(due_files(&rounds[..1], &current, &exempt), ["a.rs"]);
    assert!(due_files(&rounds, &current, &exempt).is_empty());
}

#[test]
fn a_scoped_round_covers_only_its_scope_files() {
    let before = snapshot("base", &[("a.rs", "v1"), ("b.rs", "v1")]);
    let current = snapshot("base", &[("a.rs", "v2"), ("b.rs", "v2")]);
    let rounds = [
        review(1, &before, None),
        review(2, &current, Some(&["a.rs"])),
    ];
    assert_eq!(
        file_coverage(&rounds, &current, &Exempt::default()),
        [
            file("a.rs", Coverage::Covered { round: 2 }),
            file("b.rs", Coverage::Due(DueReason::Unreviewed)),
        ]
    );
}

#[test]
fn the_latest_covering_round_is_named() {
    let current = snapshot("base", &[("a.rs", "v1"), ("b.rs", "v1")]);
    let rounds = [
        review(1, &current, None),
        review(2, &current, Some(&["a.rs"])),
        review(3, &current, Some(&["b.rs"])),
    ];
    assert_eq!(
        file_coverage(&rounds, &current, &Exempt::default()),
        [
            file("a.rs", Coverage::Covered { round: 2 }),
            file("b.rs", Coverage::Covered { round: 3 }),
        ]
    );
    assert_eq!(latest_full(&rounds), Some(&rounds[0]));
}

#[test]
fn prose_is_never_due_and_protected_markdown_is() {
    let current = snapshot(
        "base",
        &[("doc/x.md", "doc"), ("skills/a/SKILL.md", "skill")],
    );
    assert_eq!(
        file_coverage(&[], &current, &Exempt::default()),
        [
            file("doc/x.md", Coverage::Prose),
            file("skills/a/SKILL.md", Coverage::Due(DueReason::Unreviewed)),
        ]
    );
    assert_eq!(
        due_files(&[], &current, &Exempt::default()),
        ["skills/a/SKILL.md"]
    );
}

#[test]
fn a_deleted_file_is_covered_only_as_deleted() {
    let before = snapshot("base", &[("a.rs", "v1")]);
    let deleted = fingerprint_from("base", &[("a.rs".to_string(), None)]);
    let absent = snapshot("base", &[]);
    let rounds = [
        review(1, &before, None),
        review(2, &deleted, Some(&["a.rs"])),
    ];
    let exempt = Exempt::default();
    assert_eq!(due_files(&rounds[..1], &deleted, &exempt), ["a.rs"]);
    assert_eq!(
        file_coverage(&rounds, &deleted, &exempt),
        [file("a.rs", Coverage::Covered { round: 2 })]
    );
    assert_eq!(due_files(&rounds, &before, &exempt), ["a.rs"]);
    assert_eq!(
        file_coverage(&rounds[..1], &absent, &exempt),
        [file("a.rs", Coverage::Due(DueReason::NoLongerChanged))]
    );
    let rounds = [rounds[0].clone(), review(2, &absent, None)];
    assert!(due_files(&rounds, &absent, &exempt).is_empty());
}

#[test]
fn a_version_an_earlier_round_saw_is_due_again_after_a_later_round() {
    let first = snapshot("base", &[("a.rs", "v1")]);
    let second = snapshot("base", &[("a.rs", "v2")]);
    let rounds = [review(1, &first, None), review(2, &second, Some(&["a.rs"]))];
    let exempt = Exempt::default();
    assert_eq!(
        file_coverage(&rounds, &first, &exempt),
        [file("a.rs", Coverage::Due(DueReason::Unreviewed))]
    );
    assert_eq!(
        file_coverage(&rounds, &second, &exempt),
        [file("a.rs", Coverage::Covered { round: 2 })]
    );
}

#[test]
fn a_reviewed_change_put_back_to_its_base_content_is_due_until_an_unscoped_round() {
    let initial = snapshot("base", &[("a.rs", "v1")]);
    let with_fix = snapshot("base", &[("a.rs", "v2"), ("auth.rs", "fix")]);
    let current = snapshot("base", &[("a.rs", "v2")]);
    let rounds = [
        review(1, &initial, None),
        review(2, &with_fix, Some(&["a.rs", "auth.rs"])),
        review(3, &current, None),
    ];
    let exempt = Exempt::default();
    assert_eq!(
        file_coverage(&rounds[..2], &current, &exempt),
        [
            file("a.rs", Coverage::Covered { round: 2 }),
            file("auth.rs", Coverage::Due(DueReason::NoLongerChanged)),
        ]
    );
    assert!(due_files(&rounds, &current, &exempt).is_empty());
}

#[test]
fn a_round_without_a_base_or_with_a_forged_fingerprint_covers_nothing() {
    let current = snapshot("base", &[("a.rs", "actual")]);
    let empty_base = snapshot("", &[("a.rs", "actual")]);
    let mut forged = review(2, &current, None);
    forged.fingerprint = snapshot("base", &[("a.rs", "other")]).value;
    for rejected in [review(1, &empty_base, None), forged] {
        let rounds = [rejected];
        assert!(!consistent(&rounds[0]));
        assert_eq!(latest_full(&rounds), None);
        assert_eq!(due_files(&rounds, &current, &Exempt::default()), ["a.rs"]);
    }
}

#[test]
fn a_malformed_round_covers_nothing() {
    let current = snapshot("base", &[("a.rs", "v1")]);
    let malformed = ReviewRound {
        malformed: Some("missing review block".to_string()),
        ..review(2, &current, None)
    };
    let exempt = Exempt::default();
    assert_eq!(
        due_files(std::slice::from_ref(&malformed), &current, &exempt),
        ["a.rs"]
    );
    let rounds = [review(1, &current, None), malformed];
    assert_eq!(latest_full(&rounds), Some(&rounds[0]));
    assert_eq!(
        file_coverage(&rounds, &current, &exempt),
        [file("a.rs", Coverage::Covered { round: 1 })]
    );
}

/// `round` as a well-formed round that covers nothing: once with an empty
/// base, once with a fingerprint its files do not hash to.
fn unusable(round: &ReviewRound) -> [ReviewRound; 2] {
    let (mut no_base, mut forged) = (round.clone(), round.clone());
    no_base.base = String::new();
    forged.fingerprint = snapshot("base", &[("other.rs", "other")]).value;
    for round in [&no_base, &forged] {
        assert!(round.is_well_formed() && !consistent(round));
    }
    [no_base, forged]
}

/// The last well-formed round that reviewed a file decides. When it is
/// unusable it covers nothing, and no older round covers the file for it.
#[test]
fn an_unusable_later_round_leaves_its_files_due() {
    let first = snapshot("base", &[("a.rs", "v1"), ("b.rs", "v1")]);
    let second = snapshot("base", &[("a.rs", "v2"), ("b.rs", "v1")]);
    let exempt = Exempt::default();
    for later in unusable(&review(2, &second, None)) {
        let rounds = [review(1, &first, None), later, review(3, &first, None)];
        assert_eq!(due_files(&rounds[..2], &first, &exempt), ["a.rs", "b.rs"]);
        assert!(due_files(&rounds, &first, &exempt).is_empty());
    }
    for later in unusable(&review(2, &second, Some(&["a.rs"]))) {
        let rounds = [review(1, &first, None), later];
        assert_eq!(
            file_coverage(&rounds, &first, &exempt),
            [
                file("a.rs", Coverage::Due(DueReason::Unreviewed)),
                file("b.rs", Coverage::Covered { round: 1 }),
            ]
        );
    }
}

/// A change taken back out stays due when the last round that reviewed it is
/// unusable, until a usable unscoped round sees the change without it.
#[test]
fn an_unusable_round_does_not_clear_a_dropped_change() {
    let before = snapshot("base", &[("a.rs", "v1")]);
    let current = snapshot("base", &[]);
    let exempt = Exempt::default();
    let first = review(1, &before, None);
    for (earlier, seen) in [(vec![first], &current), (vec![], &before)] {
        for later in unusable(&review(2, seen, None)) {
            let mut rounds = earlier.clone();
            rounds.push(later);
            assert_eq!(
                file_coverage(&rounds, &current, &exempt),
                [file("a.rs", Coverage::Due(DueReason::NoLongerChanged))]
            );
            rounds.push(review(3, &current, None));
            assert!(due_files(&rounds, &current, &exempt).is_empty());
        }
    }
}

#[test]
fn an_intact_frozen_file_is_exempt_only_on_the_latest_full_rounds_base() {
    let current = snapshot("base", &[("contract.rs", "replacement")]);
    let exempt = Exempt {
        frozen: current.files.clone(),
        ..Exempt::default()
    };
    let other_base = snapshot("other-base", &[]);
    let rounds = [
        review(1, &snapshot("base", &[]), None),
        review(2, &other_base, None),
    ];
    assert_eq!(
        file_coverage(&rounds[..1], &current, &exempt),
        [file("contract.rs", Coverage::Frozen)]
    );
    for reviews in [&rounds[..0], &rounds[..]] {
        assert_eq!(
            file_coverage(reviews, &current, &exempt),
            [file("contract.rs", Coverage::Due(DueReason::Unreviewed))]
        );
    }
}

#[test]
fn a_moved_base_covers_only_files_the_target_left_alone() {
    let entries = [("a.rs", "v1"), ("b.rs", "v1")];
    let before = snapshot("base", &entries);
    let current = snapshot("new", &entries);
    let rounds = [review(1, &before, None)];
    let exempt = Exempt {
        moves: BTreeMap::from([(
            before.base.clone(),
            Ok(MovedBase {
                between: BTreeSet::from(["a.rs".to_string()]),
                ..MovedBase::default()
            }),
        )]),
        ..Exempt::default()
    };
    assert_eq!(
        file_coverage(&rounds, &current, &exempt),
        [
            file("a.rs", Coverage::Due(DueReason::TargetChanged)),
            file("b.rs", Coverage::Covered { round: 1 }),
        ]
    );
}

#[test]
fn an_unreadable_moved_base_covers_nothing() {
    let entries = [("a.rs", "v1")];
    let before = snapshot("base", &entries);
    let current = snapshot("new", &entries);
    let rounds = [review(1, &before, None)];
    let exempt = Exempt {
        moves: BTreeMap::from([(before.base.clone(), Err("unreadable base".to_string()))]),
        ..Exempt::default()
    };
    assert_eq!(
        file_coverage(&rounds, &current, &exempt),
        [file("a.rs", Coverage::Due(DueReason::Unreviewed))]
    );
}

#[test]
fn a_dropped_change_is_due_unless_the_new_base_holds_it() {
    let before = snapshot("base", &[("a.rs", "v1")]);
    let current = snapshot("new", &[]);
    let rounds = [review(1, &before, None)];
    let seen = before.files["a.rs"].as_str();
    for (held, expected) in [
        (Some(seen), vec![]),
        (
            Some("other"),
            vec![file("a.rs", Coverage::Due(DueReason::NoLongerChanged))],
        ),
    ] {
        let exempt = Exempt {
            moves: BTreeMap::from([(
                before.base.clone(),
                Ok(MovedBase {
                    between: BTreeSet::from(["a.rs".to_string()]),
                    held: BTreeMap::from([("a.rs".to_string(), held.map(str::to_owned))]),
                }),
            )]),
            ..Exempt::default()
        };
        assert_eq!(file_coverage(&rounds, &current, &exempt), expected);
    }
}

#[test]
fn exempt_for_stage_reads_no_git_without_a_moved_base() {
    let temp = tempfile::tempdir().unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        ..Stage::default()
    };
    let current = snapshot("base", &[("a.rs", "v1")]);
    let rounds = [review(1, &current, None)];
    assert_eq!(
        Exempt::for_stage(&stage, temp.path(), &rounds, &current),
        Exempt::default()
    );
}

use super::*;
use crate::models::review::{Finding, RulingKind};
use crate::verify::review::store::{
    finding_id, CarriedFinding, RecordedFinding, Ruling, RECORD_VERSION,
};
use crate::verify::review::verdict_records::{append_carried, append_rulings};
use chrono::Duration;

const FILE: &str = "src/a.rs";

fn round(number: u32, raised: usize) -> ReviewRound {
    let findings = (1..=raised)
        .map(|k| RecordedFinding {
            id: finding_id(number, k),
            finding: Finding {
                severity: "minor".to_string(),
                file: FILE.to_string(),
                line: 1,
                claim: format!("defect {k} in round {number}"),
                scenario: None,
                rule: None,
            },
        })
        .collect();
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: format!("reviewer-{number}"),
        harvested_at: DateTime::from_timestamp(i64::from(number) * 60, 0).unwrap(),
        fingerprint: "sha256:0000".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        scope: None,
        malformed: None,
        findings,
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

fn churn(rounds: &[ReviewRound], released_at: Option<DateTime<Utc>>) -> ReviewChurn {
    let rulings = Rulings::default();
    let carried = Carried::default();
    let result = review_churn(rounds, &rulings, &carried, released_at);
    assert_eq!(
        result.open,
        store::open_among(rounds, &rulings, &carried).len()
    );
    result
}

#[test]
fn no_rounds_use_no_budget() {
    let empty = churn(&[], None);
    assert_eq!((empty.counted, empty.open), (0, 0));
    assert!(empty.rounds.is_empty());
    assert!(!empty.exhausted());
}

#[test]
fn four_full_rounds_with_open_findings_exhaust_the_budget() {
    let rounds: Vec<_> = (1..=4).map(|n| round(n, 2)).collect();
    let three = churn(&rounds[..3], None);
    assert_eq!((three.counted, three.open), (3, 6));
    assert_eq!(three.file, None);
    assert!(!three.exhausted());
    assert_eq!(
        three.budget_line(),
        "Review budget: 3 of 4 review rounds since the last release reviewed the whole change \
         (6 findings open). The next round that brings a file to 4 and leaves a finding open \
         parks the stage for an operator."
    );

    let four = churn(&rounds, None);
    assert_eq!((four.counted, four.open), (4, 8));
    assert_eq!(four.file, None);
    assert!(four.exhausted());
    assert_eq!(
        four.budget_line(),
        "Review budget: 4 of 4 review rounds since the last release reviewed the whole change \
         (8 findings open)."
    );
}

#[test]
fn a_clean_fourth_round_with_only_a_suggestion_does_not_park() {
    let mut rounds: Vec<_> = (1..=3).map(|n| round(n, 1)).collect();
    let mut fourth = round(4, 0);
    fourth.resolved = (1..=3).map(|n| finding_id(n, 1)).collect();
    fourth.suggestion_memory_ids.push("suggestion".to_string());
    rounds.push(fourth);

    let settled = churn(&rounds, None);
    assert_eq!((settled.counted, settled.open), (4, 0));
    assert!(!settled.exhausted());
}

fn mixed_rounds() -> Vec<ReviewRound> {
    (1..=7)
        .map(|n| ReviewRound {
            scope: matches!(n, 2 | 4 | 5).then(|| vec![FILE.to_string()]),
            ..round(n, 1)
        })
        .collect()
}

#[test]
fn scoped_rounds_count_for_the_files_they_review() {
    let mut rounds = mixed_rounds();
    let six = churn(&rounds[..6], None);
    assert_eq!((six.counted, six.open), (6, 6));
    assert_eq!(six.rounds, [1, 2, 3, 4, 5, 6]);
    assert_eq!(six.file.as_deref(), Some(FILE));
    assert!(six.exhausted());
    assert_eq!(
        six.park_reason("s1"),
        "review round cap: 6 review rounds since the last release (rounds 1, 2, 3, 4, 5, 6) \
         reviewed src/a.rs and still leave 6 findings open. Read loom stage review status s1, \
         then approve (fresh session; failed-run, review and dispute budgets released), \
         force-complete or reject the review"
    );

    rounds.reverse();
    let seven = churn(&rounds, None);
    assert_eq!((seven.counted, seven.open), (7, 7));
    assert_eq!(seven.rounds, [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(seven.file.as_deref(), Some(FILE));
    assert!(seven.exhausted());
}

#[test]
fn only_harvests_strictly_after_release_count_and_all_findings_survive() {
    let rounds = mixed_rounds();
    let third = rounds[2].harvested_at;
    for release in [third, third + Duration::seconds(30)] {
        let after = churn(&rounds, Some(release));
        assert_eq!((after.counted, after.open), (4, 7));
        assert_eq!(after.rounds, [4, 5, 6, 7]);
        assert_eq!(after.file.as_deref(), Some(FILE));
        assert!(after.exhausted());
    }
}

#[test]
fn a_malformed_full_round_does_not_spend_budget() {
    let mut rounds: Vec<_> = (1..=3).map(|n| round(n, 1)).collect();
    rounds.push(ReviewRound {
        malformed: Some("no loom-review block".to_string()),
        ..round(4, 0)
    });
    let result = churn(&rounds, None);
    assert_eq!(result.counted, 3);
    assert_eq!(result.rounds, [1, 2, 3]);
    assert!(!result.exhausted());
}

#[test]
fn a_scoped_resolution_can_clear_exhaustion() {
    let mut rounds = vec![round(1, 1), round(2, 0), round(3, 0), round(4, 0)];
    assert!(churn(&rounds, None).exhausted());
    rounds.push(ReviewRound {
        scope: Some(vec![FILE.to_string()]),
        resolved: vec![finding_id(1, 1)],
        ..round(5, 0)
    });
    let result = churn(&rounds, None);
    assert_eq!((result.counted, result.open), (5, 0));
    assert_eq!(result.file.as_deref(), Some(FILE));
    assert!(!result.exhausted());
}

#[test]
fn one_scoped_round_per_unit_raises_no_file_above_one() {
    let units = ["u1.rs", "u2.rs", "u3.rs", "u4.rs", "u5.rs", "u6.rs"];
    let rounds: Vec<_> = (1u32..)
        .zip(units)
        .map(|(n, unit)| ReviewRound {
            scope: Some(vec![unit.to_string()]),
            ..round(n, usize::from(n == 1))
        })
        .collect();
    let result = churn(&rounds, None);
    assert_eq!((result.counted, result.open), (1, 1));
    assert_eq!(result.file.as_deref(), Some("u1.rs"));
    assert_eq!(result.rounds, [1]);
    assert!(!result.exhausted());
}

#[test]
fn the_walk_counts_four_only_for_the_fixed_unit() {
    let units = ["u1.rs", "u2.rs", "u3.rs", "u4.rs", "u5.rs", "u6.rs"];
    let mut rounds: Vec<_> = (1u32..)
        .zip(units)
        .map(|(n, unit)| ReviewRound {
            scope: Some(vec![unit.to_string()]),
            ..round(n, usize::from(n == 3))
        })
        .collect();
    rounds.push(round(7, 0));
    let before_fixes = churn(&rounds, None);
    assert_eq!(before_fixes.counted, 2);
    assert_eq!(before_fixes.file.as_deref(), Some("u1.rs"));
    assert_eq!(before_fixes.rounds, [1, 7]);
    assert!(!before_fixes.exhausted());

    for n in [8, 9] {
        rounds.push(ReviewRound {
            scope: Some(vec!["u3.rs".to_string()]),
            ..round(n, 0)
        });
    }
    let after_fixes = churn(&rounds, None);
    assert_eq!((after_fixes.counted, after_fixes.open), (4, 1));
    assert_eq!(after_fixes.file.as_deref(), Some("u3.rs"));
    assert_eq!(after_fixes.rounds, [3, 7, 8, 9]);
    assert!(after_fixes.exhausted());
}

#[test]
fn a_tie_names_the_first_path() {
    let rounds = vec![
        ReviewRound {
            scope: Some(vec!["src/b.rs".to_string()]),
            ..round(1, 1)
        },
        ReviewRound {
            scope: Some(vec!["src/b.rs".to_string()]),
            ..round(2, 0)
        },
        ReviewRound {
            scope: Some(vec!["src/a.rs".to_string()]),
            ..round(3, 0)
        },
        ReviewRound {
            scope: Some(vec!["src/a.rs".to_string()]),
            ..round(4, 0)
        },
    ];
    let result = churn(&rounds, None);
    assert_eq!((result.counted, result.open), (2, 1));
    assert_eq!(result.file.as_deref(), Some("src/a.rs"));
    assert_eq!(result.rounds, [3, 4]);
    assert_eq!(
        result.budget_line(),
        "Review budget: 2 of 4 review rounds since the last release reviewed src/a.rs \
         (1 findings open)."
    );
}

#[test]
fn loading_churn_applies_rulings_and_carried_findings() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let work = tmp.path();
    let rounds = [round(1, 1), round(2, 0)];
    for round in &rounds {
        store::write_round(work, "s1", round)?;
    }
    let rulings = Rulings {
        version: RECORD_VERSION,
        rulings: vec![Ruling {
            finding: finding_id(1, 1),
            ruling: RulingKind::Dismiss,
            target_stage: None,
            dispute: 1,
        }],
    };
    append_rulings(work, "s1", &rulings.rulings)?;
    let dismissed = load_review_churn(work, "s1", None)?;
    assert_eq!(dismissed.open, 0);
    assert_eq!(
        dismissed.open,
        store::open_among(&rounds, &rulings, &Carried::default()).len()
    );

    let carried = Carried {
        version: RECORD_VERSION,
        carried: vec![CarriedFinding {
            id: "other/F-1-1".to_string(),
            origin_stage: "other".to_string(),
            finding: rounds[0].findings[0].finding.clone(),
            dispute: 1,
        }],
    };
    append_carried(work, "s1", &carried.carried)?;
    let loaded = load_review_churn(work, "s1", Some(rounds[0].harvested_at))?;
    assert_eq!(loaded.rounds, [2]);
    assert_eq!(loaded.open, 1);
    assert_eq!(
        loaded.open,
        store::open_among(&rounds, &rulings, &carried).len()
    );
    Ok(())
}

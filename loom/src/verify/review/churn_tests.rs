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
    assert!(!three.exhausted());
    assert_eq!(
        three.budget_line(),
        "Review budget: 3 of 4 full-change review rounds used since the last release \
         (6 findings open); scoped rounds do not count. The next full-change round that \
         leaves a finding open parks the stage for an operator."
    );

    let four = churn(&rounds, None);
    assert_eq!((four.counted, four.open), (4, 8));
    assert!(four.exhausted());
    assert_eq!(
        four.budget_line(),
        "Review budget: 4 of 4 full-change review rounds used since the last release \
         (8 findings open); scoped rounds do not count."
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
fn scoped_rounds_contribute_findings_without_spending_budget() {
    let mut rounds = mixed_rounds();
    let six = churn(&rounds[..6], None);
    assert_eq!((six.counted, six.open), (3, 6));
    assert_eq!(six.rounds, [1, 3, 6]);
    assert!(!six.exhausted());

    rounds.reverse();
    let seven = churn(&rounds, None);
    assert_eq!((seven.counted, seven.open), (4, 7));
    assert_eq!(seven.rounds, [1, 3, 6, 7]);
    assert!(seven.exhausted());
    assert_eq!(
        seven.park_reason("s1"),
        "review round cap: 4 full-change review rounds since the last release (rounds 1, 3, 6, 7) \
         still leave 7 findings open; scoped rounds do not count. Read loom stage review status \
         s1, then approve (fresh session; failed-run, review and dispute budgets released), \
         force-complete or reject the review"
    );
}

#[test]
fn only_harvests_strictly_after_release_count_and_all_findings_survive() {
    let rounds = mixed_rounds();
    let third = rounds[2].harvested_at;
    for release in [third, third + Duration::seconds(30)] {
        let after = churn(&rounds, Some(release));
        assert_eq!((after.counted, after.open), (2, 7));
        assert_eq!(after.rounds, [6, 7]);
        assert!(!after.exhausted());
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
    assert_eq!((result.counted, result.open), (4, 0));
    assert!(!result.exhausted());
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

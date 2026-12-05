//! The review-round store: `record_round` serializes concurrent recorders.

use super::*;
use std::sync::Barrier;
use std::time::Duration;
use tempfile::TempDir;

const STAGE: &str = "s1";
const AGENT: &str = "reviewer";
const FINGERPRINT: &str = "sha256:0000";

fn round(number: u32) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: AGENT.to_string(),
        harvested_at: Utc::now(),
        fingerprint: FINGERPRINT.to_string(),
        base: String::new(),
        behaviour: BTreeMap::new(),
        files: BTreeMap::new(),
        malformed: None,
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

/// The review harvest's rule: a recorded round of the same agent at the same
/// fingerprint is the review being recorded again.
fn decide(number: u32, recorded: &[ReviewRound]) -> Result<RoundDecision> {
    // Widen the window between reading the rounds and writing one, so a
    // `record_round` that released its lock in between would let several
    // recorders see no round and each write one.
    std::thread::sleep(Duration::from_millis(20));
    let repeat = recorded
        .iter()
        .find(|r| r.agent_id == AGENT && r.fingerprint == FINGERPRINT);
    Ok(match repeat {
        Some(existing) => RoundDecision::Duplicate(existing.round),
        None => RoundDecision::Record(Box::new(round(number))),
    })
}

#[test]
fn concurrent_recorders_of_one_review_write_one_round() {
    let tmp = TempDir::new().unwrap();
    let work_dir = tmp.path();
    let recorders = 4;
    let start = Barrier::new(recorders);

    let decisions: Vec<RoundDecision> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..recorders)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    record_round(work_dir, STAGE, decide).unwrap()
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).collect()
    });

    let written: Vec<u32> = decisions
        .iter()
        .filter_map(|d| match d {
            RoundDecision::Record(round) => Some(round.round),
            RoundDecision::Duplicate(_) => None,
        })
        .collect();
    let duplicates = decisions
        .iter()
        .filter(|d| matches!(d, RoundDecision::Duplicate(1)))
        .count();
    assert_eq!(written, vec![1], "{decisions:?}");
    assert_eq!(duplicates, recorders - 1, "{decisions:?}");
    let rounds = load_rounds(work_dir, STAGE).unwrap();
    let recorded: Vec<(u32, &str)> = rounds
        .iter()
        .map(|r| (r.round, r.agent_id.as_str()))
        .collect();
    assert_eq!(recorded, vec![(1, AGENT)]);
}

#[test]
fn a_record_without_scope_loads_as_unscoped() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("reviews").join(STAGE);
    std::fs::create_dir_all(&dir).unwrap();
    let json = r#"{"version":1,"round":1,"agent_id":"reviewer",
        "harvested_at":"2026-01-01T00:00:00Z","fingerprint":"sha256:0000","files":{},
        "malformed":null,"findings":[],"resolved":[],"unresolved":[],
        "suggestion_memory_ids":[]}"#;
    std::fs::write(dir.join("round-1.json"), json).unwrap();

    let rounds = load_rounds(tmp.path(), STAGE).unwrap();

    assert_eq!(rounds[0].scope, None);
    assert!(rounds[0].counts_for_gate());
}

fn scoped(number: u32) -> ReviewRound {
    ReviewRound {
        scope: Some(vec!["src/a.rs".to_string()]),
        ..round(number)
    }
}

fn malformed(number: u32) -> ReviewRound {
    ReviewRound {
        malformed: Some("no loom-review block".to_string()),
        ..round(number)
    }
}

#[test]
fn a_scope_round_trips() {
    let tmp = TempDir::new().unwrap();
    write_round(tmp.path(), STAGE, &scoped(1)).unwrap();

    let rounds = load_rounds(tmp.path(), STAGE).unwrap();

    assert_eq!(rounds[0].scope, Some(vec!["src/a.rs".to_string()]));
    assert!(rounds[0].is_scoped());
}

#[test]
fn has_unscoped_round_counts_only_well_formed_unscoped() {
    let cases = [
        (vec![], false),
        (vec![scoped(1)], false),
        (vec![malformed(1)], false),
        (vec![malformed(1), scoped(2)], false),
        (vec![round(1)], true),
    ];
    for (rounds, expected) in cases {
        let tmp = TempDir::new().unwrap();
        for recorded in &rounds {
            write_round(tmp.path(), STAGE, recorded).unwrap();
        }
        let found = has_unscoped_round(tmp.path(), STAGE).unwrap();
        assert_eq!(found, expected, "{rounds:?}");
    }
}

#[test]
fn a_scoped_round_finding_stays_open() {
    let mut first = scoped(1);
    first.findings = vec![RecordedFinding {
        id: finding_id(1, 1),
        finding: Finding {
            severity: "major".to_string(),
            file: "src/a.rs".to_string(),
            line: 1,
            claim: "breaks".to_string(),
            scenario: Some("input -> failure".to_string()),
            rule: None,
        },
    }];

    let open = open_among(&[first, round(2)], &Rulings::default(), &Carried::default());

    let ids: Vec<&str> = open.iter().map(|finding| finding.id.as_str()).collect();
    assert_eq!(ids, ["F-1-1"]);
}

#[test]
fn a_scoped_resolved_closes_only_a_finding_on_a_scope_file() {
    let mut first = round(1);
    first.findings = vec![RecordedFinding {
        id: finding_id(1, 1),
        finding: Finding {
            severity: "major".to_string(),
            file: "b.rs".to_string(),
            line: 1,
            claim: "breaks".to_string(),
            scenario: Some("input -> failure".to_string()),
            rule: None,
        },
    }];
    let carried = Carried {
        version: RECORD_VERSION,
        carried: vec![CarriedFinding {
            id: "other/F-1-1".to_string(),
            origin_stage: "other".to_string(),
            finding: first.findings[0].finding.clone(),
            dispute: 1,
        }],
    };
    let cases: [(&[&str], &[&str]); 2] = [
        (&["a.rs"], &["F-1-1", "other/F-1-1"]),
        (&["a.rs", "b.rs"], &[]),
    ];
    for (scope, expected) in cases {
        let later = ReviewRound {
            scope: Some(scope.iter().map(|path| path.to_string()).collect()),
            resolved: vec![finding_id(1, 1), "other/F-1-1".to_string()],
            ..round(2)
        };

        let open = open_among(&[first.clone(), later], &Rulings::default(), &carried);

        let ids: Vec<&str> = open.iter().map(|finding| finding.id.as_str()).collect();
        assert_eq!(ids, expected, "{scope:?}");
    }
}

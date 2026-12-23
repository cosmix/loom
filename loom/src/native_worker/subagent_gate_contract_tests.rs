//! Contracts of stage native-subagents; written by its contract writer.

use chrono::{DateTime, TimeZone, Utc};
use tempfile::TempDir;

use super::model::{NativeChild, Provider};
use super::subagent_gate::{
    decide, evaluate, load_record, record_path, save_record, state, void_record, GateState,
    ProbeFacts, ProbeRecord, ProbeVerdict, SubagentLaunch,
};
use crate::tokens::children::ChildTokens;
use crate::user_config::redirect_user_config;

const VERSION: &str = "codex-cli 1.0.0";
const FIRST: &str = "thread-a";
const SECOND: &str = "thread-b";
const OVERLAP: [(&str, bool); 4] = [
    (FIRST, true),
    (SECOND, true),
    (FIRST, false),
    (SECOND, false),
];

fn at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap()
}

// constructed, not observed
fn child(id: &str) -> NativeChild {
    NativeChild {
        id: id.to_owned(),
        title: Some("task".to_owned()),
        parent: None,
        live: false,
        ended: true,
        first_seen: at(),
    }
}

// constructed, not observed
fn tokens(id: &str) -> ChildTokens {
    ChildTokens {
        unit_id: "w1".to_owned(),
        child_id: id.to_owned(),
        reported: true,
        total: 100,
        replayed_rows: 0,
    }
}

fn lives(events: &[(&str, bool)]) -> Vec<(String, bool)> {
    events
        .iter()
        .map(|(id, live)| ((*id).to_owned(), *live))
        .collect()
}

// constructed, not observed
fn family() -> ProbeFacts {
    ProbeFacts {
        provider: Provider::Codex,
        children: vec![child(FIRST), child(SECOND)],
        lives: lives(&OVERLAP),
        tokens: vec![tokens(FIRST), tokens(SECOND)],
        log_capped: false,
        unattributed: Some(Vec::new()),
    }
}

fn changed(change: impl FnOnce(&mut ProbeFacts)) -> ProbeFacts {
    let mut facts = family();
    change(&mut facts);
    facts
}

fn assert_reason(facts: &ProbeFacts, parts: &[&str]) {
    let reasons = evaluate(facts);
    assert!(
        reasons
            .iter()
            .any(|reason| parts.iter().all(|part| reason.contains(part))),
        "no reason holds {parts:?}: {reasons:?}"
    );
}

// constructed, not observed
fn record(verdict: ProbeVerdict) -> ProbeRecord {
    let reasons = match verdict {
        ProbeVerdict::Pass => Vec::new(),
        _ => vec!["the probe did not pass".to_owned()],
    };
    ProbeRecord {
        v: 1,
        provider: Provider::Codex,
        program_version: VERSION.to_owned(),
        loom_version: env!("CARGO_PKG_VERSION").to_owned(),
        probed_at: at(),
        verdict,
        reasons,
        children: Vec::new(),
        capture: None,
    }
}

fn decided(key_on: bool, record: Option<&ProbeRecord>, installed: &str) -> SubagentLaunch {
    decide(Provider::Codex, key_on, record, Ok(installed))
}

fn assert_family_fails_closed() {
    assert_eq!(evaluate(&family()), Vec::<String>::new());
    let broken = [
        changed(|f| {
            f.children.clear();
            f.lives.clear();
            f.tokens.clear();
        }),
        changed(|f| {
            f.children.truncate(1);
            f.lives = lives(&[(FIRST, true), (FIRST, false)]);
            f.tokens.truncate(1);
        }),
        changed(|f| {
            f.children[1].ended = false;
            f.lives = lives(&OVERLAP[..3]);
        }),
        changed(|f| f.tokens.clear()),
        changed(|f| f.tokens.iter_mut().for_each(|t| t.reported = false)),
    ];
    for facts in &broken {
        assert!(!evaluate(facts).is_empty(), "passed: {facts:?}");
    }
}

fn assert_decision_fails_closed() {
    let pass = record(ProbeVerdict::Pass);
    let control = decided(true, Some(&pass), VERSION);
    assert!(control.on, "{control:?}");
    assert!(!decided(false, Some(&pass), VERSION).on);
    let missing = decided(true, None, VERSION);
    assert!(!missing.on);
    let reason = missing.off_reason.unwrap_or_default();
    assert!(reason.starts_with("no probe yet"), "{reason}");
    assert!(!decided(true, Some(&pass), "codex-cli 2.0.0").on);
    assert!(!decided(true, Some(&record(ProbeVerdict::Fail)), VERSION).on);
    assert!(!decided(true, Some(&record(ProbeVerdict::NotRun)), VERSION).on);
}

#[test]
fn gate_fails_closed() {
    assert_family_fails_closed();
    assert_decision_fails_closed();
}

#[test]
fn a_hidden_child_record_fails_the_gate() {
    assert_eq!(evaluate(&family()), Vec::<String>::new());
    let one = changed(|f| f.unattributed = Some(vec!["thread-x".to_owned()]));
    assert_reason(&one, &["1 record"]);
    let two = changed(|f| {
        f.unattributed = Some(vec!["thread-x".to_owned(), "thread-y".to_owned()]);
    });
    assert_reason(&two, &["2 record"]);
    let unknown = changed(|f| f.unattributed = None);
    assert_reason(&unknown, &["cannot tell"]);
}

fn assert_never_together() {
    let in_turn = changed(|f| {
        f.lives = lives(&[
            (FIRST, true),
            (FIRST, false),
            (SECOND, true),
            (SECOND, false),
        ]);
    });
    assert_reason(&in_turn, &["at the same time"]);
    let nested = changed(|f| f.children[1].parent = Some(FIRST.to_owned()));
    assert_reason(&nested, &["at the same time"]);
}

fn assert_missing_reports() {
    let no_start = changed(|f| {
        f.lives = lives(&[(FIRST, true), (SECOND, false), (FIRST, false)]);
    });
    assert_reason(&no_start, &["child-2", "no start"]);
    let ran_again = changed(|f| {
        f.children[0].ended = false;
        f.lives = lives(&[
            (FIRST, true),
            (SECOND, true),
            (FIRST, false),
            (FIRST, true),
            (SECOND, false),
        ]);
    });
    assert_reason(&ran_again, &["child-1", "no end"]);
}

#[test]
fn children_that_did_not_run_together_fail_the_gate() {
    assert_eq!(evaluate(&family()), Vec::<String>::new());
    assert_never_together();
    assert_missing_reports();
}

fn assert_void_without_a_record_writes_nothing(home: &TempDir) {
    void_record(Provider::Codex, "nothing to void").expect("void with no record");
    let path = record_path(Provider::Codex).expect("record path");
    assert!(path.starts_with(home.path()), "{}", path.display());
    assert!(!path.exists(), "{}", path.display());
    assert_eq!(load_record(Provider::Codex).expect("load"), None);
}

fn decide_from_disk() -> SubagentLaunch {
    let saved = load_record(Provider::Codex).expect("load");
    decided(true, saved.as_ref(), VERSION)
}

#[test]
fn a_voided_record_keeps_subagents_off() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    assert_void_without_a_record_writes_nothing(&home);

    save_record(&record(ProbeVerdict::Pass)).expect("save");
    let before = decide_from_disk();
    assert!(before.on, "{before:?}");

    let reason = "unit w1 of stage s: 1 record(s) belong to no reported subagent";
    void_record(Provider::Codex, reason).expect("void");
    let after = decide_from_disk();
    assert!(!after.on, "{after:?}");
    let off_reason = after.off_reason.unwrap_or_default();
    assert!(off_reason.contains(reason), "{off_reason}");
    let shown = state(Provider::Codex);
    assert!(matches!(shown, GateState::Off(_)), "{shown:?}");
}

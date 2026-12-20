//! The supervisor loop over an agy manifest: the ACP reducer drives a scripted
//! agy acp peer through success, refusal, a closed peer and the deadline.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use super::{run_session, settle};
use crate::native_worker::boundary::Quiescence;
use crate::native_worker::index::{stage_disposition, unit_state, NativeDisposition};
use crate::native_worker::machine::HANDOFF_PROMPT;
use crate::native_worker::model::{NativeEvent, Outcome, Ownership, NATIVE_DEADLINE_SECS};
use crate::native_worker::protocol::wire::SandboxMode;
use crate::native_worker::store::{read_events, read_report};

// The frozen contract file declares the same harness privately in its own module, so these
// tests load another copy; revisit if the harness gains a shared declaration.
#[allow(clippy::duplicate_mod, dead_code)]
#[path = "../testkit/mod.rs"]
mod testkit;

use testkit::peer::{acp_chunk, acp_tool_call, AcpPrompt, SESSION};
use testkit::{agy_invocation, agy_invocation_with, End, ScriptedPeer, SteppingClock, STAGE, UNIT};

fn events(dir: &Path) -> Vec<NativeEvent> {
    read_events(dir)
        .expect("events")
        .into_iter()
        .map(|record| record.event)
        .collect()
}

fn run(dir: &Path, peer: &mut ScriptedPeer, clock: &SteppingClock) -> (Outcome, String) {
    let (outcome, reason) =
        run_session(dir, peer, clock, SandboxMode::WorkspaceWrite).expect("run_session");
    let methods = peer.sent_methods();
    assert!(
        !methods.contains(&"thread/start"),
        "a Codex frame reached agy: {methods:?}"
    );
    (outcome, reason)
}

fn end_turn(updates: Vec<Vec<u8>>) -> AcpPrompt {
    AcpPrompt {
        updates,
        stop_reason: "end_turn",
    }
}

fn usages(events: &[NativeEvent]) -> Vec<&NativeEvent> {
    events
        .iter()
        .filter(|e| matches!(e, NativeEvent::Usage { .. }))
        .collect()
}

fn position(events: &[NativeEvent], wanted: impl Fn(&NativeEvent) -> bool) -> usize {
    events
        .iter()
        .position(wanted)
        .unwrap_or_else(|| panic!("event missing from {events:?}"))
}

/// Exactly one Usage, carrying the manifest's pair and the scripted prompt's tokens.
fn assert_helium_usage(events: &[NativeEvent]) {
    let usages = usages(events);
    assert_eq!(usages.len(), 1, "{events:?}");
    let NativeEvent::Usage {
        model,
        effort,
        input,
        cache_read,
        cache_write,
        output,
        thought,
        ..
    } = usages[0]
    else {
        unreachable!()
    };
    assert_eq!((model.as_str(), effort.as_str()), ("gemini-helium", "high"));
    assert_eq!(
        (*input, *cache_read, *cache_write, *output, *thought),
        (15122, 17133, 0, 188, 81)
    );
}

#[test]
#[serial_test::serial]
fn agy_run_succeeds_journals_its_usage_and_settles() {
    let record = agy_invocation();
    let updates = vec![acp_tool_call("t1"), acp_chunk("Parser done.")];
    let mut peer = ScriptedPeer::acp(vec![end_turn(updates)], End::Silent);
    let (outcome, reason) = run(&record.dir, &mut peer, &SteppingClock::new(&[]));
    assert_eq!(outcome, Outcome::Succeeded, "reason: {reason}");

    let events = events(&record.dir);
    let started = NativeEvent::ThreadStarted {
        thread_id: SESSION.into(),
    };
    let order = [
        position(&events, |e| *e == started),
        position(&events, |e| matches!(e, NativeEvent::TurnStarted { .. })),
        position(
            &events,
            |e| matches!(e, NativeEvent::TurnCompleted { status, .. } if status == "end_turn"),
        ),
        position(&events, |e| matches!(e, NativeEvent::Usage { .. })),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{events:?}");
    assert_helium_usage(&events);
    let (text, _) = read_report(&record.dir, 1 << 20)
        .expect("report")
        .expect("a report");
    assert_eq!(text, "Parser done.");

    settle(&record.dir, outcome, &reason, Quiescence::Released).expect("settle");
    let state = unit_state(&record.work, STAGE, UNIT)
        .expect("index")
        .expect("unit");
    assert_eq!(state.outcome, Some(Outcome::Succeeded));
    assert_eq!(state.ownership, Ownership::Released);
    assert!(state.report.is_some(), "the index lost the report");
    assert_eq!(
        stage_disposition(&record.work, STAGE),
        NativeDisposition::None
    );
}

#[test]
#[serial_test::serial]
fn agy_set_model_refusal_fails_the_run() {
    let record = agy_invocation();
    let mut peer = ScriptedPeer::acp(vec![end_turn(Vec::new())], End::Silent).refusing(
        "session/set_model",
        -32602,
        "Unknown model ID: gemini-helium-high",
    );
    let (outcome, reason) = run(&record.dir, &mut peer, &SteppingClock::new(&[]));
    assert_eq!(outcome, Outcome::Failed, "reason: {reason}");
    assert!(reason.contains("Unknown model ID"), "{reason}");
    assert!(
        !peer.sent_methods().contains(&"session/prompt"),
        "a prompt followed a refused model"
    );
}

#[test]
#[serial_test::serial]
fn agy_closed_peer_fails_the_run() {
    let record = agy_invocation();
    let mut peer = ScriptedPeer::acp(Vec::new(), End::Close);
    let (outcome, reason) = run(&record.dir, &mut peer, &SteppingClock::new(&[]));
    assert_eq!(outcome, Outcome::Failed, "reason: {reason}");
    assert_eq!(reason, "agy acp closed its output");
}

#[test]
#[serial_test::serial]
fn agy_deadline_cancels_then_sends_the_handoff_prompt() {
    let record = agy_invocation();
    let past_deadline = Duration::from_secs(NATIVE_DEADLINE_SECS + 1);
    let clock = SteppingClock::new(&[past_deadline, Duration::from_millis(10)]);
    let prompts = vec![
        AcpPrompt {
            updates: vec![acp_chunk("Half way.")],
            stop_reason: "cancelled",
        },
        end_turn(vec![acp_chunk("Tests remain.")]),
    ];
    let mut peer = ScriptedPeer::acp(prompts, End::Silent).arming(&clock);
    let (outcome, reason) = run(&record.dir, &mut peer, &clock);
    assert_eq!(outcome, Outcome::TimedOut, "reason: {reason}");

    let methods = peer.sent_methods();
    let cancel = methods
        .iter()
        .position(|m| *m == "session/cancel")
        .expect("session/cancel sent");
    let prompts: Vec<&Value> = peer
        .sent
        .iter()
        .filter(|f| f["method"] == "session/prompt")
        .collect();
    assert_eq!(prompts.len(), 2, "{methods:?}");
    let handoff = methods
        .iter()
        .rposition(|m| *m == "session/prompt")
        .expect("hand-off prompt");
    assert!(cancel < handoff, "{methods:?}");
    let text = prompts[1]["params"]["prompt"][0]["text"].as_str();
    assert_eq!(text, Some(HANDOFF_PROMPT));
}

#[test]
#[serial_test::serial]
fn agy_session_uses_the_manifests_non_default_pair() {
    let record = agy_invocation_with("gemini-4-carbon", "low");
    let mut peer = ScriptedPeer::acp(vec![end_turn(vec![acp_chunk("Done.")])], End::Silent);
    let (outcome, reason) = run(&record.dir, &mut peer, &SteppingClock::new(&[]));
    assert_eq!(outcome, Outcome::Succeeded, "reason: {reason}");
    let set_model: Vec<&Value> = peer
        .sent
        .iter()
        .filter(|f| f["method"] == "session/set_model")
        .collect();
    assert_eq!(set_model.len(), 1, "{:?}", peer.sent);
    assert_eq!(set_model[0]["params"]["modelId"], "gemini-4-carbon-low");
    let events = events(&record.dir);
    let usages = usages(&events);
    assert!(!usages.is_empty(), "{events:?}");
    for usage in usages {
        let NativeEvent::Usage { model, effort, .. } = usage else {
            unreachable!()
        };
        assert_eq!(
            (model.as_str(), effort.as_str()),
            ("gemini-4-carbon", "low")
        );
    }
}

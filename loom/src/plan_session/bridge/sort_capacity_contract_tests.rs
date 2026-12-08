//! Contract: a findings sort shares the background slot with a summary rebuild and never takes
//! the chat's place, so the person's chat starts and stays while a sort runs.

use super::fake_host::*;
use super::BridgeError;
use crate::plan_session::kind::SessionKind;

fn assert_busy(h: &Harness, kind: SessionKind, why: &str) {
    let started = h.bridge.start_session(h.request(kind, OPENING, false));
    assert!(
        matches!(started, Err(BridgeError::Busy(_))),
        "{why}: {started:?}"
    );
}

fn assert_starts(h: &Harness, kind: SessionKind, why: &str) {
    let started = h.bridge.start_session(h.request(kind, OPENING, false));
    assert!(started.is_ok(), "{why}: {started:?}");
}

#[test]
fn a_sort_shares_the_background_slot_and_never_takes_the_chat() {
    let sorting = Harness::ready(|_| {});
    sorting.start(SessionKind::FindingsSort);
    assert_busy(&sorting, SessionKind::Summary, "a summary beside a sort");
    assert_busy(&sorting, SessionKind::FindingsSort, "a second sort");
    assert_starts(&sorting, SessionKind::Authoring, "a chat beside a sort");

    let summarizing = Harness::ready(|_| {});
    summarizing.start(SessionKind::Summary);
    assert_busy(
        &summarizing,
        SessionKind::FindingsSort,
        "a sort beside a summary",
    );
    assert_starts(
        &summarizing,
        SessionKind::Authoring,
        "a chat beside a summary",
    );

    let both = Harness::ready(|_| {});
    let chat = both.idle(SessionKind::Authoring);
    let before = both.bridge.chat_snapshot(true);
    let sort = both.start(SessionKind::FindingsSort);
    settle();
    assert_eq!(
        both.bridge.chat_session_id().as_deref(),
        Some(chat.id.as_str())
    );
    assert_eq!(
        both.bridge.chat_snapshot(true),
        before,
        "the chat snapshot changed"
    );
    assert_eq!(
        both.bridge.chat_snapshot_of(&sort.id),
        None,
        "a sort has no chat snapshot"
    );
}

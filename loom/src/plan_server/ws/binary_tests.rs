//! Queue behaviour of the pointer frames: replacement per sender and class, and the gone sample.

use super::*;
use crate::plan_server::ids::{BrowserId, ConnCtx, PublicId};

fn open(hub: &PlanHub) -> (ConnId, BrowserId) {
    let browser = BrowserId::mint().unwrap();
    let conn = ConnCtx {
        browser: browser.clone(),
        id: ConnId(1),
        public_id: PublicId::mint(),
        person: None,
        sign_out_url: None,
    };
    let _text = hub.register(&conn);
    (conn.id, browser)
}

fn pointer(slot: u16, sample: &[u8]) -> Arc<[u8]> {
    let stamped = [&slot.to_le_bytes()[..], sample].concat();
    frame::encode(Kind::Pointer, 0, &stamped).into()
}

#[test]
fn test_presence_overflow_preserves_document_delivery() {
    let hub = PlanHub::new();
    let (conn, browser) = open(&hub);
    let docs = hub.register_binary(conn);
    let presence = hub.register_presence(conn);
    for i in 0..=BINARY_QUEUE_DEPTH {
        hub.send_binary_to_conns(&[conn], Arc::from([2 + (i % 2) as u8, 0, 0, 0]));
    }
    let doc = Arc::from([0, 1, 0, 7]);
    hub.send_binary_to_conns(&[conn], Arc::clone(&doc));
    assert_eq!(hub.connections_of(&browser), 1);
    assert_eq!(docs.try_recv().unwrap(), doc);
    assert_eq!(presence.pointers.try_iter().count(), POINTER_QUEUE_DEPTH);
}

#[test]
fn test_newer_pointer_replaces_queued_one_per_sender_and_class() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    let sent = [
        pointer(1, &[0, 5, 0, 7, 0, 0, 0, 0]),
        pointer(2, &[0, 5, 0, 1, 0, 0, 0, 0]),
        pointer(1, &[0x10, 5, 0, 2, 5, 0, 9]),
        pointer(1, &[0, 5, 0, 8, 0, 0, 0, 0]),
        pointer(1, &[0x10, 5, 0, 3, 5, 0, 4]),
        pointer(2, &[POINTER_GONE]),
    ];
    for frame in &sent {
        hub.send_binary_to_conns(&[conn], frame.clone());
    }
    let delivered: Vec<_> = presence.pointers.try_iter().map(|f| f.bytes).collect();
    assert_eq!(
        delivered,
        [sent[3].clone(), sent[4].clone(), sent[5].clone()]
    );
    hub.send_binary_to_conns(&[conn], sent[0].clone());
    assert_eq!(presence.pointers.try_recv().unwrap().bytes, sent[0]);
}

fn drain(presence: &PresenceInbox) -> Vec<Arc<[u8]>> {
    presence
        .pointers
        .try_iter()
        .filter(PointerFrame::current)
        .map(|f| f.bytes)
        .collect()
}

#[test]
fn test_gone_drops_the_senders_queued_selection_and_nothing_of_it_follows() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    let gone = pointer(1, &[POINTER_GONE]);
    for frame in [
        pointer(1, &[0, 5, 0, 7, 0, 0, 0, 0]),
        pointer(1, &[0x11, 5, 0, 2, 5, 0, 9]),
        gone.clone(),
    ] {
        hub.send_binary_to_conns(&[conn], frame);
    }
    assert_eq!(drain(&presence), std::slice::from_ref(&gone));

    // A selection queued after the gone is newer than it and is delivered after it.
    let other = pointer(2, &[0, 5, 0, 1, 0, 0, 0, 0]);
    let fresh = pointer(1, &[0x11, 5, 0, 3, 5, 0, 4]);
    for frame in [
        pointer(1, &[0x11, 5, 0, 2, 5, 0, 9]),
        other.clone(),
        gone.clone(),
        fresh.clone(),
    ] {
        hub.send_binary_to_conns(&[conn], frame);
    }
    assert_eq!(drain(&presence), [other, gone, fresh]);
}

#[test]
fn test_left_replaces_the_queued_mouse_and_keeps_the_queued_selection() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    let selection = pointer(1, &[0x11, 5, 0, 2, 6, 0, 9]);
    let left = pointer(1, &[POINTER_LEFT]);
    for frame in [
        pointer(1, &[0, 5, 0, 7, 0, 0, 0, 0]),
        selection.clone(),
        left.clone(),
    ] {
        hub.send_binary_to_conns(&[conn], frame);
    }
    assert_eq!(drain(&presence), [left, selection]);
}

#[test]
fn test_a_queued_gone_is_never_replaced_by_a_later_mouse_or_left_sample() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    let gone = pointer(1, &[POINTER_GONE]);
    let mouse = pointer(1, &[0, 5, 0, 7, 0, 0, 0, 0]);
    let left = pointer(1, &[POINTER_LEFT]);
    let selection = pointer(1, &[0x11, 5, 0, 2, 5, 0, 9]);
    for frame in [mouse.clone(), selection, gone.clone(), mouse.clone()] {
        hub.send_binary_to_conns(&[conn], frame);
    }
    // The newer mouse sample is delivered behind the gone, not in its place.
    assert_eq!(drain(&presence), [gone.clone(), mouse.clone()]);

    for frame in [
        gone.clone(),
        left.clone(),
        mouse.clone(),
        gone.clone(),
        left.clone(),
    ] {
        hub.send_binary_to_conns(&[conn], frame);
    }
    // A second gone withdraws the queued mouse and "left"; the last "left" follows it.
    assert_eq!(drain(&presence), [gone, left]);
}

#[test]
fn test_queued_gone_is_delivered_after_the_anchors_change() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    let gone = pointer(3, &[POINTER_GONE]);
    hub.send_binary_to_conns(&[conn], pointer(4, &[0, 5, 0, 7, 0, 0, 0, 0]));
    hub.send_binary_to_conns(&[conn], pointer(3, &[0, 5, 0, 7, 0, 0, 0, 0]));
    hub.send_binary_to_conns(&[conn], gone.clone());
    hub.anchors_changed(conn);
    assert_eq!(drain(&presence), [gone]);
}

#[test]
fn test_full_queue_keeps_replacing_queued_senders_without_growing() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    for slot in 0..POINTER_QUEUE_DEPTH as u16 + 4 {
        hub.send_binary_to_conns(&[conn], pointer(slot, &[0, 5, 0, 1, 0, 0, 0, 0]));
    }
    let newest = pointer(0, &[0, 5, 0, 99, 0, 0, 0, 0]);
    hub.send_binary_to_conns(&[conn], newest.clone());
    let delivered: Vec<_> = presence.pointers.try_iter().map(|f| f.bytes).collect();
    assert_eq!(delivered.len(), POINTER_QUEUE_DEPTH);
    assert_eq!(delivered[0], newest);
    // A sender dropped while the queue was full is queued again once there is room.
    let late = POINTER_QUEUE_DEPTH as u16 + 1;
    hub.send_binary_to_conns(&[conn], pointer(late, &[0, 5, 0, 2, 0, 0, 0, 0]));
    assert_eq!(presence.pointers.try_iter().count(), 1);
}

/// Fills the queue with `POINTER_QUEUE_DEPTH` senders, the first being slot 1's selection.
fn fill_with_selection_of_slot_one(hub: &PlanHub, conn: ConnId) -> Vec<Arc<[u8]>> {
    let mut sent = vec![pointer(1, &[0x11, 5, 0, 2, 5, 0, 9])];
    for slot in 100..100 + POINTER_QUEUE_DEPTH as u16 - 1 {
        sent.push(pointer(slot, &[0, 5, 0, 1, 0, 0, 0, 0]));
    }
    for frame in &sent {
        hub.send_binary_to_conns(&[conn], frame.clone());
    }
    sent
}

#[test]
fn test_gone_that_finds_the_queue_full_is_delivered_by_the_next_drain() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    let sent = fill_with_selection_of_slot_one(&hub, conn);
    let gone = pointer(1, &[POINTER_GONE]);
    hub.send_binary_to_conns(&[conn], gone.clone());
    // The selection was withdrawn and nothing else of the slot is queued: only the gone tells
    // the receiver to clear it.
    let mut expected: Vec<_> = sent[1..].to_vec();
    expected.push(gone.clone());
    assert_eq!(drain(&presence), expected);
    assert!(drain(&presence).is_empty());
    // A repeated gone is one entry, not a pile.
    for _ in 0..3 {
        hub.send_binary_to_conns(&[conn], pointer(1, &[0x11, 5, 0, 2, 5, 0, 9]));
        hub.send_binary_to_conns(&[conn], gone.clone());
    }
    assert!(drain(&presence).ends_with(std::slice::from_ref(&gone)));
}

#[test]
fn test_unqueued_gone_goes_ahead_of_the_slots_later_samples() {
    let hub = PlanHub::new();
    let (conn, _) = open(&hub);
    let presence = hub.register_presence(conn);
    fill_with_selection_of_slot_one(&hub, conn);
    let gone = pointer(1, &[POINTER_GONE]);
    let fresh = pointer(1, &[0x11, 5, 0, 3, 5, 0, 4]);
    hub.send_binary_to_conns(&[conn], gone.clone());
    // Still full: a sample of the slot is dropped rather than queued where the gone could not follow.
    hub.send_binary_to_conns(&[conn], fresh.clone());
    let mut frames = presence.pointers.try_iter();
    frames.next();
    frames.next();
    // Room again: the gone is queued first, then the newer selection behind it.
    hub.send_binary_to_conns(&[conn], fresh.clone());
    let rest: Vec<_> = frames.map(|f| f.bytes).collect();
    assert_eq!(rest[rest.len() - 2..], [gone, fresh]);
}

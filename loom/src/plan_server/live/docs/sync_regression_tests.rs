use super::*;
use crate::plan_server::live::frame::{encode, Kind};
use std::time::Duration;

#[test]
fn test_frame_refuses_hidden_surrogate_split() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("a😀b")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert(&mut txn, 2, "X");
    root.remove_range(&mut txn, 2, 1);
    assert_invalid_frame(&docs, &peer, &opened, txn.encode_update_v1());
    Ok(())
}

#[test]
fn test_frame_panic_retires_subscribers_and_receipts() -> Result<()> {
    let (dir, docs, taps, peer) = fixture("text")?;
    let other = Peer {
        conn: ConnId(2),
        person: peer.person.clone(),
    };
    let opened = docs.open(&peer, PATH).expect("open");
    let second = docs.open(&other, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert(&mut txn, 0, "edit");
    let frame = update_frame(second.channel, txn.encode_update_v1());
    assert_eq!(docs.frame(&other, &frame), FrameOutcome::Applied);
    docs.set_colour_source(Arc::new(|_, _| panic!("colour source failed")));
    let invalid = encode(Kind::DocAwareness, opened.channel, &[]);
    assert!(matches!(
        docs.frame(&peer, &invalid),
        FrameOutcome::Refused(_)
    ));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("doc").join(PATH))?,
        "edittext"
    );
    for (peer, channel) in [(&peer, opened.channel), (&other, second.channel)] {
        // The refusal follows the receipt wait on another thread; an Ack, if any, precedes it.
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let refused = |sent: &[Sent]| {
            sent.iter().any(|m| matches!(m,
                Sent::Json(PlanMessage::Live(LiveMessage::EditRefused {channel: c, ..})) if *c == channel))
        };
        while !refused(&taps.sent(peer.conn)) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let sent = taps.sent(peer.conn);
        assert!(refused(&sent), "no EditRefused for channel {channel}");
        assert!(!sent.iter().any(|m| matches!(m,
            Sent::Json(PlanMessage::Live(LiveMessage::Ack {channel: c, ..})) if *c == channel)));
    }
    Ok(())
}

#[test]
fn test_channel_lookup_skips_busy_unrelated_document() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("text")?;
    docs.open(&peer, PATH).expect("open");
    let entry = docs.entry(Path::new(PATH)).expect("open entry");
    let busy = lock(&entry);
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let path = docs.channel_path(&peer, 999);
        let _ = tx.send(path);
    });
    let result = rx.recv_timeout(Duration::from_secs(1));
    drop(busy);
    worker.join().expect("lookup completed");
    assert_eq!(result?, None);
    Ok(())
}

fn insert(docs: &LiveDocs, peer: &Peer, opened: &Opened, text: &str) -> Result<FrameOutcome> {
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert(&mut txn, 0, text);
    Ok(docs.frame(peer, &update_frame(opened.channel, txn.encode_update_v1())))
}

fn replica_id(docs: &LiveDocs) -> yrs::ClientID {
    let entry = docs.entry(Path::new(PATH)).expect("open entry");
    let state = lock(&entry);
    let replica = state.replica.as_ref().expect("preview replica retained");
    assert_eq!(encoded_state(replica), encoded_state(&state.doc));
    replica.client_id()
}

#[test]
fn test_replica_follows_server_edits_disk_merge_and_size_correction() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("base")?;
    let path = Path::new(PATH);
    let opened = docs.open(&peer, PATH).expect("open");
    assert_eq!(insert(&docs, &peer, &opened, "1")?, FrameOutcome::Applied);
    let replica = replica_id(&docs);
    docs.apply_as(path, Author::Repository, "applied")?;
    assert_eq!(replica_id(&docs), replica);
    docs.replace_as(path, Author::Repository, 0..7, "applied", "replaced")?
        .expect("matching replacement");
    assert_eq!(replica_id(&docs), replica);
    let saved = docs.save_as(
        path,
        Author::Repository,
        &normalized_hash("replaced"),
        "saved",
    )?;
    assert!(matches!(saved, SaveAs::Saved { .. }));
    assert_eq!(replica_id(&docs), replica);
    docs.merge_from_disk(path, "merged", Author::Repository)?
        .expect("open");
    assert_eq!(replica_id(&docs), replica);
    let current = docs.open(&peer, PATH).expect("fresh client");
    let oversized = "x".repeat(doc::MAX_EDIT_BYTES);
    assert_eq!(
        insert(&docs, &peer, &current, &oversized)?,
        FrameOutcome::Refused(Refusal {
            reason: "too_large".into()
        })
    );
    assert_eq!(replica_id(&docs), replica);
    assert_eq!(insert(&docs, &peer, &current, "2")?, FrameOutcome::Applied);
    assert_eq!(docs.text(path).as_deref(), Some("2merged"));
    assert_eq!(replica_id(&docs), replica);
    Ok(())
}

#[test]
fn test_frame_refuses_surrogate_insert_and_delete_boundaries() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("a😀b")?;
    let opened = docs.open(&peer, PATH).expect("open");
    for (pos, delete) in [(2, false), (1, true), (2, true)] {
        let client = seeded_client(&opened.step2)?;
        let root = client.get_or_insert_text("text");
        let mut txn = client.transact_mut();
        if delete {
            root.remove_range(&mut txn, pos, 1);
        } else {
            root.insert(&mut txn, pos, "X");
        }
        assert_invalid_frame(&docs, &peer, &opened, txn.encode_update_v1());
    }
    assert_eq!(
        insert(&docs, &peer, &opened, "valid")?,
        FrameOutcome::Applied
    );
    assert_eq!(docs.text(Path::new(PATH)).as_deref(), Some("valida😀b"));
    Ok(())
}

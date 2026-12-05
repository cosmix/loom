use super::*;
use crate::plan_server::live::disk::DiskMerger;
use crate::plan_server::live::frame::{encode, Kind};
use yrs::encoding::write::Write;

const WIDE_CLIENT: u64 = 1 << 60;

fn insert_at(docs: &LiveDocs, peer: &Peer, opened: &Opened, at: u32, text: &str) -> FrameOutcome {
    let client = seeded_client(&opened.step2).expect("seed client");
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert(&mut txn, at, text);
    docs.frame(peer, &update_frame(opened.channel, txn.encode_update_v1()))
}

// "# Plan\n" and 100-byte lines up to `len` bytes, ending in a newline.
fn plan_text(len: usize) -> String {
    let line = format!("{}\n", "a".repeat(99));
    let mut text = String::from("# Plan\n");
    while text.len() + line.len() < len {
        text.push_str(&line);
    }
    text.push_str(&"b".repeat(len - text.len() - 1));
    text.push('\n');
    text
}

#[test]
fn test_disk_merge_keeps_live_text_within_the_edit_limit() -> Result<()> {
    let base = plan_text(doc::MAX_EDIT_BYTES - 300);
    let (dir, docs, _, peer) = fixture(&base)?;
    let path = Path::new(PATH);
    let opened = docs.open(&peer, PATH).expect("open");
    let typed = format!("{}\n", "e".repeat(199));
    let end = base.len() as u32;
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert(&mut txn, end, &typed);
    let frame = update_frame(opened.channel, txn.encode_update_v1());
    drop(txn);
    assert_eq!(docs.frame(&peer, &frame), FrameOutcome::Applied);
    let disk = format!("# Plan\n{}\n{}", "D".repeat(199), &base[7..]);
    fs::write(dir.path().join("doc").join(PATH), &disk)?;
    let merger = DiskMerger::for_tests(docs.clone(), Arc::default());
    assert!(
        merger.merge_now(path).is_err(),
        "an oversized merge applied"
    );
    let live = docs.text(path).expect("still open");
    assert!(
        live.len() <= doc::MAX_EDIT_BYTES,
        "live text {}",
        live.len()
    );
    assert_eq!(live, format!("{base}{typed}"));
    assert!(docs.write_now(path, WriteReason::CtrlS).is_err());
    assert_eq!(fs::read_to_string(dir.path().join("doc").join(PATH))?, disk);
    let mut txn = client.transact_mut();
    root.remove_range(&mut txn, end, typed.len() as u32);
    let frame = update_frame(opened.channel, txn.encode_update_v1());
    assert_eq!(docs.frame(&peer, &frame), FrameOutcome::Applied);
    merger.merge_now(path)?;
    assert_eq!(docs.text(path).as_deref(), Some(disk.as_str()));
    let current = docs.open(&peer, PATH).expect("fresh client");
    assert_eq!(
        insert_at(&docs, &peer, &current, 0, "x"),
        FrameOutcome::Applied
    );
    assert!(matches!(
        docs.write_now(path, WriteReason::CtrlS)?,
        WriteOutcome::Written { .. }
    ));
    Ok(())
}

#[test]
fn test_shrinking_edit_over_the_limit_is_applied() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("start\n")?;
    let path = Path::new(PATH);
    let opened = docs.open(&peer, PATH).expect("open");
    let state = {
        let entry = docs.entry(path).expect("open entry");
        let mut entry = lock(&entry);
        let root = entry.doc.get_or_insert_text("text");
        let filler = "z".repeat(doc::MAX_EDIT_BYTES + 100);
        root.insert(&mut entry.doc.transact_mut(), 6, &filler);
        entry.replica = None;
        encoded_state(&entry.doc)
    };
    let before = docs.text(path).expect("open").len();
    assert!(before > doc::MAX_EDIT_BYTES);
    let client = seeded_client(&state)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.remove_range(&mut txn, 0, 7);
    let frame = update_frame(opened.channel, txn.encode_update_v1());
    assert_eq!(docs.frame(&peer, &frame), FrameOutcome::Applied);
    assert_eq!(docs.text(path).expect("open").len(), before - 7);
    Ok(())
}

#[test]
fn test_inbound_carriage_return_is_refused() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("# A\nline\n")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert(&mut txn, 4, "x\ry ");
    assert_invalid_frame(&docs, &peer, &opened, txn.encode_update_v1());
    let text = docs.text(Path::new(PATH)).expect("open");
    assert!(!text.contains('\r'), "{text:?}");
    Ok(())
}

fn viewer_fixture() -> Result<(TempDir, Arc<LiveDocs>, Peer, Opened)> {
    let dir = TempDir::new()?;
    fs::create_dir_all(dir.path().join("doc/product/f"))?;
    fs::write(dir.path().join("doc").join(PATH), "text")?;
    let roles = Arc::new(|person: &PersonId, _: &Path| {
        Some(if person.0 == "viewer" {
            FeatureRole::Viewer
        } else {
            FeatureRole::Editor
        })
    });
    let (docs, _) = LiveDocs::tapped_for_tests(dir.path(), roles);
    let editor = Peer {
        conn: ConnId(1),
        person: PersonId("writer".into()),
    };
    docs.open(&editor, PATH).expect("editor opens");
    let viewer = Peer {
        conn: ConnId(2),
        person: PersonId("viewer".into()),
    };
    let opened = docs.open(&viewer, PATH).expect("viewer opens");
    Ok((dir, docs, viewer, opened))
}

fn assert_kept(docs: &LiveDocs, opened: &Opened) {
    let entry = docs.entry(Path::new(PATH)).expect("document still open");
    assert_eq!(lock(&entry).incarnation, opened.incarnation);
    assert_eq!(docs.text(Path::new(PATH)).as_deref(), Some("text"));
}

fn awareness(client: u64, json: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.write_var(1u32);
    bytes.write_var(client);
    bytes.write_var(1u32);
    bytes.write_string(json);
    bytes
}

#[test]
fn test_wide_awareness_client_id_keeps_the_document() -> Result<()> {
    let (_dir, docs, viewer, opened) = viewer_fixture()?;
    let frame = encode(
        Kind::DocAwareness,
        opened.channel,
        &awareness(WIDE_CLIENT, "{}"),
    );
    assert_eq!(docs.frame(&viewer, &frame), FrameOutcome::Dropped);
    assert_kept(&docs, &opened);
    let item = serde_json::json!({ "item": { "client": WIDE_CLIENT, "clock": 0 }, "assoc": 0 });
    let state = serde_json::json!({ "cursor": { "anchor": item, "head": item } });
    let frame = encode(
        Kind::DocAwareness,
        opened.channel,
        &awareness(73, &state.to_string()),
    );
    assert_eq!(docs.frame(&viewer, &frame), FrameOutcome::Dropped);
    assert_kept(&docs, &opened);
    Ok(())
}

#[test]
fn test_wide_state_vector_client_id_refuses_only_the_sender() -> Result<()> {
    let (_dir, docs, viewer, opened) = viewer_fixture()?;
    let mut vector = Vec::new();
    vector.write_var(1u32);
    vector.write_var(WIDE_CLIENT);
    vector.write_var(0u32);
    let mut message = Vec::new();
    message.write_var(yrs::sync::protocol::MSG_SYNC_STEP_1);
    message.write_buf(&vector);
    let frame = encode(Kind::Sync, opened.channel, &message);
    assert_eq!(
        docs.frame(&viewer, &frame),
        FrameOutcome::Refused(Refusal {
            reason: "invalid".into()
        })
    );
    assert_kept(&docs, &opened);
    Ok(())
}

#[test]
fn test_update_with_wide_or_overflowing_delete_set_is_refused() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("base")?;
    let opened = docs.open(&peer, PATH).expect("open");
    for (client, clock) in [(WIDE_CLIENT, 0u32), (7, u32::MAX)] {
        let mut update = Vec::new();
        update.write_var(0u32);
        update.write_var(1u32);
        update.write_var(client);
        update.write_var(1u32);
        update.write_var(clock);
        update.write_var(1u32);
        assert_invalid_frame(&docs, &peer, &opened, update);
    }
    Ok(())
}

#[test]
fn test_forget_written_hash_keeps_a_newer_write() -> Result<()> {
    let (_dir, docs, _, _) = fixture("base")?;
    let path = Path::new(PATH);
    docs.apply_as(path, Author::Repository, "one")?;
    let seen = docs.written_hash(path).expect("first write recorded");
    docs.apply_as(path, Author::Repository, "two")?;
    let newer = disk_io::revision("two");
    docs.forget_written_hash_if(path, Some(seen.as_str()));
    assert!(docs.is_written_hash(path, &newer));
    docs.forget_written_hash_if(path, Some(newer.as_str()));
    assert!(!docs.is_written_hash(path, &newer));
    Ok(())
}

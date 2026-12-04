use super::*;
use std::time::Duration;

#[test]
fn test_write_completion_retains_newer_edits_until_their_write() -> Result<()> {
    let (dir, docs, _, peer) = fixture("base")?;
    let path = Path::new(PATH);
    let first = docs.open(&peer, PATH).expect("open");
    docs.set_writer(Arc::new(FailingWriter(AtomicUsize::default())));
    docs.apply_as(path, Author::Repository, "first")?;
    let take = docs.take_for_write(path).expect("dirty");
    docs.apply_as(path, Author::Repository, "second")?;
    docs.close(&peer, first.channel);
    let file = dir.path().join("doc").join(path);
    fs::write(&file, &*take.text)?;
    docs.finish_write(path, &take, Some(disk_io::revision(&take.text)));
    let reopened = docs.open(&peer, PATH).expect("reopen");
    assert_eq!(first.incarnation, reopened.incarnation);
    assert_eq!(docs.text(path).as_deref(), Some("second"));
    docs.close(&peer, reopened.channel);
    let second = docs.take_for_write(path).expect("newer edit still dirty");
    docs.finish_write(path, &second, None);
    assert!(docs.text(path).is_some());
    fs::write(file, &*second.text)?;
    let hash = disk_io::revision(&second.text);
    docs.finish_write(path, &second, Some(hash.clone()));
    assert!(docs.text(path).is_none());
    assert!(docs.is_written_hash(path, &hash));
    Ok(())
}

#[test]
fn test_merge_rejects_foreign_base_and_preserves_input_for_retry() -> Result<()> {
    let (dir, docs, taps, peer) = fixture("base")?;
    docs.open(&peer, PATH).expect("open");
    let path = Path::new(PATH);
    let entry = docs.entry(path).expect("entry");
    let original = lock(&entry).base.clone();
    lock(&entry).base = merge::Base::capture(&merge::new_doc("unrelated"));
    let file = dir.path().join("doc").join(path);
    fs::write(&file, "external")?;
    let disk = fs::read_to_string(&file)?;
    assert!(docs
        .merge_from_disk(path, &disk, Author::Repository)
        .is_err());
    assert_eq!(docs.text(path).as_deref(), Some("base"));
    assert_eq!(fs::read_to_string(&file)?, disk);
    assert!(taps.events().is_empty());
    lock(&entry).base = original;
    let merged = docs
        .merge_from_disk(path, &disk, Author::Repository)?
        .expect("open");
    assert_eq!(&*merged.after, "external");
    assert!(matches!(
        taps.events().as_slice(),
        [LiveEvent::BeforeMerge { .. }, LiveEvent::Merged { .. }]
    ));
    Ok(())
}

#[test]
fn test_listeners_deliver_nested_edit_after_panicking_listener() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("base")?;
    let path = Path::new(PATH);
    docs.open(&peer, PATH).expect("open");
    docs.subscribe_edits(Box::new(|_| panic!("listener failed")));
    let weak = Arc::downgrade(&docs);
    docs.subscribe_edits(Box::new(move |batch| {
        if batch.seq == 1 {
            weak.upgrade()
                .expect("registry")
                .apply_as(&batch.path, Author::Repository, "nested")
                .expect("nested edit");
        }
    }));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let sub = docs.subscribe_edits(Box::new(move |batch| lock(&log).push(batch.seq)));
    let worker = docs.clone();
    let (done, completion) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(worker.apply_as(path, Author::Repository, "first"));
    });
    completion.recv_timeout(Duration::from_secs(5))??;
    assert_eq!(*lock(&seen), [1, 2]);
    docs.unsubscribe(sub);
    docs.apply_as(path, Author::Repository, "third")?;
    assert_eq!(*lock(&seen), [1, 2]);
    Ok(())
}

#[test]
fn test_rebuild_ignores_active_edit_and_retires_idle_channel() -> Result<()> {
    let (dir, docs, _, peer) = fixture("base")?;
    let path = Path::new(PATH);
    let first = docs.open(&peer, PATH).expect("open");
    docs.apply_as(path, Author::Repository, "new")?;
    assert!(!docs.rebuild_if_large(path, 0, Duration::from_secs(60)));
    assert!(docs.rebuild_if_large(path, 0, Duration::ZERO));
    assert!(docs.channel_path(&peer, first.channel).is_none());
    assert_eq!(
        fs::read_to_string(dir.path().join("doc").join(path))?,
        "new"
    );
    let reopened = docs.open(&peer, PATH).expect("reopen");
    assert_ne!(reopened.incarnation, first.incarnation);
    assert_eq!(docs.text(path).as_deref(), Some("new"));
    Ok(())
}

#[test]
fn test_closed_replacements_share_one_checked_revision() -> Result<()> {
    let (dir, docs, taps, _) = fixture("x🥐\r\n")?;
    let path = Path::new(PATH);
    let start = std::sync::Barrier::new(2);
    let replace = || {
        start.wait();
        docs.replace_as(path, Author::Repository, 1..5, "🥐", "café")
    };
    let (one, two) = std::thread::scope(|scope| {
        let other = scope.spawn(replace);
        (replace(), other.join().expect("concurrent replace"))
    });
    let accepted = [one?, two?].into_iter().flatten().collect::<Vec<_>>();
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0].seq, 1);
    assert_eq!(
        fs::read_to_string(dir.path().join("doc").join(path))?,
        "xcafé\r\n"
    );
    assert!(matches!(
        taps.events().as_slice(),
        [LiveEvent::Written { .. }]
    ));
    Ok(())
}

#[test]
fn test_merge_keeps_listener_sequence_across_last_close() -> Result<()> {
    let (dir, docs, _, peer) = fixture("base")?;
    let path = Path::new(PATH);
    let opened = docs.open(&peer, PATH).expect("open");
    let batches = Arc::new(Mutex::new(Vec::new()));
    let log = batches.clone();
    docs.subscribe_edits(Box::new(move |b| lock(&log).push(b.seq)));
    docs.apply_as(path, Author::Repository, "first")?;
    docs.write_now(path, WriteReason::Pause)?;
    fs::write(dir.path().join("doc").join(path), "external")?;
    docs.merge_from_disk(path, "external", Author::Repository)?;
    docs.close(&peer, opened.channel);
    assert!(docs.text(path).is_none());
    docs.apply_as(path, Author::Repository, "closed")?;
    docs.open(&peer, PATH).expect("reopen");
    docs.apply_as(path, Author::Repository, "open")?;
    assert_eq!(*lock(&batches), [1, 2, 3]);
    Ok(())
}

#[test]
fn test_open_returned_file_before_watcher_keeps_old_channel_read_only() -> Result<()> {
    let (dir, docs, _, peer) = fixture("original")?;
    let path = Path::new(PATH);
    let file = dir.path().join("doc").join(path);
    let old = docs.open(&peer, PATH).unwrap();
    docs.apply_as(path, Author::Person(peer.person.clone()), "last typing")?;
    fs::remove_file(&file)?;
    assert!(docs.mark_removed(path).is_some());
    fs::write(file, "returned")?;
    let new = docs.open(&peer, PATH).unwrap();
    assert_ne!(old.incarnation, new.incarnation);
    assert!(new.editable);
    assert_eq!(docs.text(path).as_deref(), Some("returned"));
    let (_, old_entry) = docs.channel_entry(&peer, old.channel).expect("old reader");
    let update = encoded_state(&merge::new_doc("stale edit"));
    assert!(matches!(
        docs.frame(&peer, &update_frame(old.channel, update)),
        FrameOutcome::Refused(_)
    ));
    assert_eq!(lock(&old_entry).text(), "last typing");
    docs.close(&peer, old.channel);
    assert!(docs.channel_entry(&peer, old.channel).is_none());
    assert_eq!(docs.subscribers(path).len(), 1);
    Ok(())
}

#[test]
fn test_write_completion_after_merge_uses_the_written_base() -> Result<()> {
    let (dir, docs, _, peer) = fixture("middle\n")?;
    let path = Path::new(PATH);
    let file = dir.path().join("doc").join(path);
    docs.open(&peer, PATH).unwrap();
    docs.apply_as(path, Author::Person(peer.person.clone()), "typed\nmiddle\n")?;
    let take = docs.take_for_write(path).expect("dirty");
    fs::write(&file, "middle\ntail\n")?;
    docs.merge_from_disk(path, &fs::read_to_string(&file)?, Author::Repository)?;
    fs::write(&file, &*take.text)?;
    docs.finish_write(path, &take, Some(disk_io::revision(&take.text)));
    fs::write(&file, "changed\nmiddle\n")?;
    docs.merge_from_disk(path, &fs::read_to_string(file)?, Author::Repository)?;
    assert_eq!(docs.text(path).as_deref(), Some("changed\nmiddle\ntail\n"));
    Ok(())
}

#[test]
fn test_closed_save_returns_http_hash_and_tracks_exact_disk_revision() -> Result<()> {
    let (_dir, docs, _, _) = fixture("body  \r\n")?;
    let path = Path::new(PATH);
    let text = "next\t\n";
    let saved = docs.save_as(path, Author::Repository, &normalized_hash("body\n"), text)?;
    assert_eq!(
        saved,
        SaveAs::Saved {
            hash: normalized_hash(text)
        }
    );
    assert!(docs.is_written_hash(path, &disk_io::revision(text)));
    assert!(!docs.is_written_hash(path, &normalized_hash(text)));
    assert_eq!(
        docs.save_as(path, Author::Repository, "stale", "")?,
        SaveAs::Conflict {
            current_text: text.into(),
            current_hash: normalized_hash(text),
        }
    );
    Ok(())
}

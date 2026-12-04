use super::*;
use crate::plan_server::records::schema;
use crate::test_git::TestRepo;
use tempfile::TempDir;

const DOC: &str = "product/f/a.md";
const FILE: &str = "doc/product/f/a.md";

fn db(dir: &TempDir) -> Result<Arc<Records>> {
    Ok(Arc::new(Records::open(dir.path(), &schema::all_parts())?))
}

fn repo() -> TestRepo {
    TestRepo::builder()
        .seed(FILE, "seed\n", "initial document")
        .create()
}

fn pause() -> VersionKind {
    VersionKind::Edit {
        cause: EditCause::Pause,
    }
}

fn save(v: &Versions, text: &str, kind: VersionKind) -> Result<VersionId> {
    std::fs::write(v.root.join(FILE), text)?;
    v.make(Path::new(DOC), kind)?
        .context("expected a checkpoint")
}

#[test]
fn restores_after_a_writer_checkpoint_and_deduplicates_retries() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let path = Path::new(DOC);
    let first = save(&v, "one\n", pause())?;
    save(&v, "two\n", pause())?;
    let checkpoint = save(&v, "one\n", pause())?;
    let by = PersonId("ada".into());
    let kind = VersionKind::Restore {
        by: by.clone(),
        from: first,
        block: None,
    };
    let spans = vec![AuthorSpan {
        len: 4,
        author: Author::Person(by.clone()),
    }];
    let restored = v
        .make_from(path, kind.clone(), Arc::from("one\n"), spans)?
        .unwrap();
    assert_ne!(checkpoint, restored);
    assert_eq!(v.make(path, kind)?, None);
    let page = Page {
        kind: Some(KindFilter::Restore),
        person: Some(by),
        before: None,
    };
    assert_eq!(v.timeline(path, page.clone())?[0].id, restored);
    assert!(v
        .timeline(
            path,
            Page {
                person: Some(PersonId("other".into())),
                ..page
            }
        )?
        .is_empty());
    assert_eq!(v.text_at(path, &restored)?, v.text_at(path, &checkpoint)?);
    Ok(())
}

fn checkpoint(v: &Versions, group: &VersionId, id: VersionId, time: u64) -> Result<()> {
    let row = VersionRow {
        id,
        path: DOC.into(),
        group: group.clone(),
        kind: pause(),
        people: vec![],
        made_at: time,
        added: 0,
        removed: 0,
        commit: None,
    };
    store::insert(&v.records, &Scope::Feature("f".into()), &row, &[], "")
}

#[test]
fn page_cursors_skip_whole_groups_across_the_branch_boundary() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let path = Path::new(DOC);
    let (commit, time, _) = git::branch_commits(repo.path(), path, 0, 1)?.pop().unwrap();
    let tail = VersionId("oldest".into());
    checkpoint(&v, &tail, tail.clone(), time - 1)?;
    for n in 1..PAGE_GROUPS {
        let group = VersionId(format!("group-{n}"));
        checkpoint(&v, &group, group.clone(), time + n as u64)?;
    }
    let first = VersionId("group-1".into());
    let member = VersionId("member".into());
    checkpoint(&v, &first, member.clone(), time + 1)?;
    let rows = v.timeline(path, Page::default())?;
    assert_eq!(rows.len(), PAGE_GROUPS + 1);
    assert_eq!(rows.last().unwrap().id, commit);
    assert_eq!(rows.last().unwrap().added, 1);
    assert_eq!(v.group(path, &first)?.len(), 2);
    assert_eq!(
        v.group(path, &commit)?[0].commit.as_ref().unwrap().message,
        "initial document"
    );
    let page = Page {
        before: Some(member),
        ..Page::default()
    };
    assert_eq!(v.timeline(path, page)?[0].id, commit);
    std::fs::remove_file(repo.path().join(FILE))?;
    let following = v.feature_history("f", Some(commit))?;
    assert_eq!(following.len(), 1);
    assert_eq!(following[0].id, tail);
    Ok(())
}

fn save_turn(v: &Versions, turn: &str) -> Result<(VersionId, VersionId)> {
    let start = save(
        v,
        "before",
        VersionKind::Edit {
            cause: EditCause::TurnStart { turn: turn.into() },
        },
    )?;
    let end = save(
        v,
        "after",
        VersionKind::ClaudeTurn {
            turn: turn.into(),
            chat: "c".into(),
            asker: None,
        },
    )?;
    Ok((start, end))
}

#[test]
fn reindex_rebuilds_groups_hashes_and_durable_endpoints_once() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let turn = "turn-1";
    let path = Path::new(DOC);
    let (start, end) = save_turn(&v, turn)?;
    let fresh = TempDir::new()?;
    let rebuilt = Versions::for_tests(repo.path(), db(&fresh)?);
    rebuilt.reindex_refs()?;
    let rows = rebuilt.timeline(path, Page::default())?;
    assert_eq!(rebuilt.group(path, &start)?.len(), 1);
    let turns = rebuilt.timeline(
        path,
        Page {
            kind: Some(KindFilter::ClaudeTurn),
            ..Page::default()
        },
    )?;
    assert_eq!(turns.iter().map(|row| &row.id).collect::<Vec<_>>(), [&end]);
    assert_eq!(rebuilt.make(path, pause())?, None);
    assert_eq!(
        rebuilt.turn_range(turn, path),
        Some((start.clone(), end.clone()))
    );
    let cmp = rebuilt.compare(path, &start, Side::Version(end))?;
    assert!(
        matches!(&cmp.passages[0].author, Some(Author::Claude { turn: key, .. }) if key == turn)
    );
    rebuilt.reindex_refs()?;
    assert_eq!(rebuilt.timeline(path, Page::default())?, rows);
    rebuilt.delete_feature("f")?;
    rebuilt.reindex_refs()?;
    assert!(!rebuilt.owns(path, &start)?);
    assert!(rebuilt.turn_range(turn, path).is_none());
    Ok(())
}

#[test]
fn cross_scope_move_keeps_blobs_and_turn_range_after_deletion_and_gc() -> Result<()> {
    use crate::plan_server::live::docs::{LiveEvent, LiveEvents};
    let repo = repo();
    let dir = TempDir::new()?;
    let docs = LiveDocs::for_tests(repo.path(), Arc::new(|_, _| None));
    let events = LiveEvents::default();
    let v = Versions::for_tests_with(repo.path(), db(&dir)?, &events, &docs);
    let path = Path::new(DOC);
    let first = save(&v, "first", pause())?;
    let end = save(&v, "second", pause())?;
    store::record_turn_path(&v.records, "f", "turn", path, &first, Some(&end))?;
    let dest = Path::new("product/other/renamed.md");
    std::fs::create_dir(repo.path().join("doc/product/other"))?;
    std::fs::rename(repo.path().join(FILE), repo.path().join("doc").join(dest))?;
    events.emit(LiveEvent::Moved {
        from: path.into(),
        to: dest.into(),
    });
    v.drain_for_tests();
    v.delete_feature("f")?;
    repo.git(&["gc", "--prune=now"]);
    let keep = format!("refs/loom/versions/keep/{}", end.0);
    assert_eq!(repo.git(&["rev-parse", &keep]), end.0);
    v.reindex_refs()?;
    assert!(!v.owns(path, &first)?);
    assert_eq!(v.text_at(dest, &first)?, "first");
    assert_eq!(v.turn_range("turn", dest), Some((first, end)));
    assert!(v.turn_range("turn", path).is_none());
    Ok(())
}

#[test]
fn running_turn_tracks_overlapping_turns_before_the_queue_drains() -> Result<()> {
    use crate::plan_server::live::docs::{LiveEvent, LiveEvents};
    let repo = repo();
    let dir = TempDir::new()?;
    let docs = LiveDocs::for_tests(repo.path(), Arc::new(|_, _| None));
    let events = LiveEvents::default();
    let v = Versions::for_tests_with(repo.path(), db(&dir)?, &events, &docs);
    let path = Path::new(DOC);
    for turn in ["one", "two"] {
        events.emit(LiveEvent::TurnStarted {
            turn: turn.into(),
            chat: "chat".into(),
            feature: Some("f".into()),
            asker: None,
        });
        assert_eq!(v.running_turn(path), Some(("chat".into(), turn.into())));
    }
    for (turn, remaining) in [("two", Some(("chat".into(), "one".into()))), ("one", None)] {
        events.emit(LiveEvent::TurnEnded {
            turn: turn.into(),
            chat: "chat".into(),
            asker: None,
            paths: vec![],
        });
        assert_eq!(v.running_turn(path), remaining);
    }
    v.drain_for_tests();
    assert!(store::started_at(&v.records, "one")?.is_some());
    Ok(())
}

#[test]
fn shutdown_write_closes_an_unchanged_burst_after_a_bad_request() -> Result<()> {
    use crate::plan_server::live::docs::{LiveEvent, LiveEvents, WriteReason};
    let repo = repo();
    let dir = TempDir::new()?;
    let docs = LiveDocs::for_tests(repo.path(), Arc::new(|_, _| None));
    let events = LiveEvents::default();
    let v = Versions::for_tests_with(repo.path(), db(&dir)?, &events, &docs);
    for (reason, len) in [
        (WriteReason::Interval, 99),
        (WriteReason::Interval, 4),
        (WriteReason::Interval, 4),
        (WriteReason::Shutdown, 4),
        (WriteReason::Shutdown, 4),
    ] {
        events.emit(LiveEvent::Written {
            path: DOC.into(),
            reason,
            text: Arc::from("same"),
            spans: vec![AuthorSpan {
                len,
                author: Author::Repository,
            }],
        });
    }
    v.drain_for_tests();
    let rows = store::by_path(&v.records, Path::new(DOC), 0, 10)?;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].kind, pause());
    assert_eq!(rows[0].group, rows[1].id);
    Ok(())
}

#[test]
fn interval_then_restore_then_identical_writer_pause_keeps_restore_visible() -> Result<()> {
    use crate::plan_server::live::docs::{LiveEvent, LiveEvents, WriteReason};
    let repo = repo();
    let dir = TempDir::new()?;
    let docs = LiveDocs::for_tests(repo.path(), Arc::new(|_, _| None));
    let events = LiveEvents::default();
    let v = Versions::for_tests_with(repo.path(), db(&dir)?, &events, &docs);
    v.drain_for_tests();
    let from = save(&v, "one", pause())?;
    save(
        &v,
        "two",
        VersionKind::Edit {
            cause: EditCause::Interval,
        },
    )?;
    let restored = save(
        &v,
        "one",
        VersionKind::Restore {
            by: PersonId("ada".into()),
            from,
            block: None,
        },
    )?;
    events.emit(LiveEvent::Written {
        path: DOC.into(),
        reason: WriteReason::Pause,
        text: Arc::from("one"),
        spans: vec![AuthorSpan {
            len: 3,
            author: Author::Repository,
        }],
    });
    v.drain_for_tests();
    let path = Path::new(DOC);
    let next = store::by_path(&v.records, path, 0, 1)?.remove(0);
    assert_eq!(next.id, restored);
    assert_eq!(next.group, restored);
    let after = save(&v, "three", pause())?;
    assert_eq!(v.group(path, &restored)?.len(), 1);
    let fresh = TempDir::new()?;
    let rebuilt = Versions::for_tests(repo.path(), db(&fresh)?);
    rebuilt.reindex_refs()?;
    assert_eq!(rebuilt.group(path, &restored)?.len(), 1);
    assert_eq!(rebuilt.group(path, &after)?.len(), 1);
    Ok(())
}

#[test]
fn reindex_repairs_later_scopes_after_invalid_history() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let versions = Versions::for_tests(repo.path(), db(&dir)?);
    let id = save(&versions, "good", pause())?;
    repo.git(&["update-ref", "refs/loom/versions/features/bad", "HEAD"]);
    let fresh = TempDir::new()?;
    let rebuilt = Versions::for_tests(repo.path(), db(&fresh)?);
    rebuilt.reindex_refs()?;
    assert_eq!(rebuilt.text_at(Path::new(DOC), &id)?, "good");
    Ok(())
}

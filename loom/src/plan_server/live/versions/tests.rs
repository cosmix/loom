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
fn test_settle_publishes_after_an_identical_write_checkpoint() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let path = Path::new(DOC);
    let checkpoint = save(&v, "settled text\n", pause())?;
    let kind = VersionKind::Settle {
        by: PersonId("ada".into()),
        settled: true,
    };
    let settled = v
        .make(path, kind.clone())?
        .context("expected a settle version")?;
    assert_ne!(settled, checkpoint);
    assert_eq!(v.text_at(path, &settled)?, v.text_at(path, &checkpoint)?);
    let row = &v.group(path, &settled)?[0];
    assert_eq!(row.kind, kind);
    assert_eq!(row.id, settled);
    Ok(())
}

#[test]
fn test_restores_after_a_writer_checkpoint_and_deduplicates_retries() -> Result<()> {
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
fn test_page_cursors_skip_whole_groups_across_the_branch_boundary() -> Result<()> {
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
fn test_reindex_resumes_rows_a_kill_left_out_with_counts_and_last_hash() -> Result<()> {
    // `VersionFault` is process-wide: this path is used by no other test.
    const RESUMED: &str = "product/f/resumed.md";
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let path = Path::new(RESUMED);
    let file = repo.path().join("doc").join(RESUMED);
    std::fs::write(&file, "one\ntwo\nthree\n")?;
    v.make(path, pause())?.context("expected a version")?;
    VersionFault::stop_after_ref(path);
    for text in [
        "one\n2\nthree\nfour",
        "zero\none\n2\nthree\nfour\n",
        "zero\n",
    ] {
        std::fs::write(&file, text)?;
        let stopped = v.make(path, pause());
        assert!(stopped.is_err(), "{stopped:?}");
    }
    VersionFault::clear(path);
    v.reindex_refs()?;
    let rows = v.timeline(path, Page::default())?;
    let counts: Vec<_> = rows.iter().map(|row| (row.added, row.removed)).collect();
    assert_eq!(counts, [(0, 4), (2, 1), (2, 1), (3, 0)]);
    assert_eq!(v.text_at(path, &rows[0].id)?, "zero\n");
    assert_eq!(
        v.make(path, pause())?,
        None,
        "the newest row carries the text hash"
    );
    Ok(())
}

#[test]
fn test_reindex_rebuilds_groups_hashes_and_durable_endpoints_once() -> Result<()> {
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
fn test_cross_scope_move_keeps_blobs_and_turn_range_after_deletion_and_gc() -> Result<()> {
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
fn test_running_turn_tracks_overlapping_turns_before_the_queue_drains() -> Result<()> {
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
fn test_shutdown_write_closes_an_unchanged_burst_after_a_bad_request() -> Result<()> {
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
fn test_interval_then_restore_then_identical_writer_pause_keeps_restore_visible() -> Result<()> {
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
fn test_reindex_repairs_later_scopes_after_invalid_history() -> Result<()> {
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

#[test]
fn test_reindex_stops_at_the_first_indexed_commit() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let path = Path::new(DOC);
    let old = save(&v, "one\n", pause())?;
    let indexed = save(&v, "two\n", pause())?;
    let meta = git::VersionMeta {
        path: DOC.into(),
        kind: pause(),
        author: Author::Repository,
        made_at: store::last(&v.records, path)?.unwrap().made_at + 1,
    };
    let unindexed =
        git::commit_version(repo.path(), &Scope::Feature("f".into()), &meta, "three\n")?;
    v.records.write(|tx| -> Result<()> {
        tx.execute("DELETE FROM live_versions WHERE id=?", [&old.0])?;
        Ok(())
    })?;
    v.reindex_refs()?;
    assert!(
        store::by_id(&v.records, &unindexed)?.is_some(),
        "the tip is repaired"
    );
    assert!(store::by_id(&v.records, &indexed)?.is_some());
    assert!(
        store::by_id(&v.records, &old)?.is_none(),
        "the walk ends at the first indexed commit"
    );
    assert_eq!(store::last(&v.records, path)?.unwrap().id, unindexed);
    Ok(())
}

#[test]
fn test_latest_prefers_a_commit_in_the_same_second_as_a_version() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let path = Path::new(DOC);
    let hidden = save(&v, "hidden\n", pause())?;
    let made_at = store::last(&v.records, path)?.unwrap().made_at;
    // The commit is stamped with the version's own second, so its time is at or below made_at.
    let date = format!("@{} +0000", made_at / 1000);
    std::fs::write(repo.path().join(FILE), "committed\n")?;
    repo.git(&["add", "--", FILE]);
    let env = [
        ("GIT_COMMITTER_DATE", date.as_str()),
        ("GIT_AUTHOR_DATE", date.as_str()),
    ];
    crate::test_git::git_with_env(repo.path(), &["commit", "-q", "-m", "same second"], &env);
    let commit = VersionId(repo.git(&["rev-parse", "HEAD"]));
    assert_ne!(v.latest(path)?, Some(hidden));
    assert_eq!(v.latest(path)?, Some(commit));
    Ok(())
}

/// A hosted server whose project is a repository, as the history route tests build it.
fn hosted_server() -> crate::plan_server::RunningServer {
    use crate::test_git::{git, RepoBuilder};
    let server = crate::plan_server::tests::support::serve_hosted_with("ada", &[]);
    let root = server.ctx.root();
    RepoBuilder::default().no_seed().init_in(root);
    std::fs::write(root.join(".git/info/exclude"), "runtime/\n").unwrap();
    git(root, &["add", "--", "doc"]);
    git(root, &["commit", "-q", "-m", "versions fixture"]);
    server
}

#[test]
fn test_shutdown_write_after_the_drain_marker_is_versioned_before_stop_returns() {
    use crate::plan_server::live::docs::{LiveEvent, WriteReason};
    use std::sync::atomic::{AtomicBool, Ordering};
    let name = "test_shutdown_write_after_the_drain_marker_is_versioned_before_stop_returns";
    if crate::plan_server::tests::support::skip(name) {
        return;
    }
    const ALPHA: &str = "product/alpha/index.md";
    let server = hosted_server();
    let ctx = server.ctx.clone();
    let events = ctx.services().live().unwrap().events.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    // Stands in for the live writer's last loop: it emits only after stop_workers begins,
    // well after the FinishTurns drain marker.
    let writer = std::thread::spawn(move || {
        while !stopping.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(300));
        let text: Arc<str> = Arc::from("# alpha\n\nwritten at shutdown\n");
        let spans = vec![AuthorSpan {
            len: text.len(),
            author: Author::Person(PersonId("ada".into())),
        }];
        events.emit(LiveEvent::Written {
            path: ALPHA.into(),
            text,
            spans,
            reason: WriteReason::Shutdown,
        });
    });
    ctx.own_worker("test shutdown writer", writer, Some(stop));
    server.stop().unwrap();
    let records = Records::of(&ctx).unwrap();
    let rows = store::by_path(&records, Path::new(ALPHA), 0, 10).unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].kind, pause());
    let v = Versions::for_tests(ctx.root(), records);
    let text = v.text_at(Path::new(ALPHA), &rows[0].id).unwrap();
    assert_eq!(text, "# alpha\n\nwritten at shutdown\n");
}

#[test]
fn test_a_deleted_brief_resolves_to_its_plan_under_a_configured_docs_root() {
    let repo = TestRepo::builder()
        .seed("docs/loom/knowledge/INDEX.md", "# Index\n", "add knowledge")
        .create();
    repo.commit_file("docs/plans/PLAN-x.md", "# Plan X\n", "add plan");
    let dir = TempDir::new().unwrap();
    let v = Versions::for_tests(repo.path(), db(&dir).unwrap());

    let scope = v
        .resolve_scope(
            Path::new("plans/briefs/x/b.md"),
            Path::new("docs/plans/briefs/x/b.md"),
            true,
        )
        .unwrap();

    assert_eq!(scope, Some(Scope::Plan("x".into())));
}

#[test]
fn test_reindex_counts_lines_as_live_publication_does() -> Result<()> {
    let repo = repo();
    let dir = TempDir::new()?;
    let v = Versions::for_tests(repo.path(), db(&dir)?);
    let path = Path::new(DOC);
    save(&v, "X\nX\nA\nA\nA\n", pause())?;
    save(&v, "X\nA\nA\nA\nX\n", pause())?;
    let fresh = TempDir::new()?;
    let rebuilt = Versions::for_tests(repo.path(), db(&fresh)?);
    rebuilt.reindex_refs()?;
    let counts = |v: &Versions| -> Result<Vec<_>> {
        let rows = v.timeline(path, Page::default())?;
        Ok(rows
            .iter()
            .map(|r| (r.id.clone(), r.added, r.removed))
            .collect())
    };
    assert_eq!(counts(&rebuilt)?, counts(&v)?);
    Ok(())
}

#[test]
fn test_resumed_and_whole_reindex_diff_against_the_greatest_made_at() -> Result<()> {
    let repo = repo();
    let scope = Scope::Feature("f".into());
    let at = |made_at, text: &str| {
        let meta = git::VersionMeta {
            path: DOC.into(),
            kind: pause(),
            author: Author::Repository,
            made_at,
        };
        git::commit_version(repo.path(), &scope, &meta, text)
    };
    at(100, "a\n")?;
    at(50, "a\nb\nc\n")?;
    let dir = TempDir::new()?;
    let resumed = Versions::for_tests(repo.path(), db(&dir)?);
    resumed.reindex_refs()?;
    let tip = at(200, "a\nd\n")?;
    resumed.reindex_refs()?;
    let fresh = TempDir::new()?;
    let whole = Versions::for_tests(repo.path(), db(&fresh)?);
    whole.reindex_refs()?;
    for v in [&resumed, &whole] {
        let row = store::by_id(&v.records, &tip)?.context("tip indexed")?;
        assert_eq!((row.added, row.removed), (1, 0), "diffed against \"a\\n\"");
    }
    Ok(())
}

//! Contracts for `live::versions`: hidden-ref commits that leave the branch alone, versions at
//! section 07's moments, last-writer attribution, restore (whole and one block), reindexing and
//! repair of the records rows from the hidden refs, durable turn ranges and branch commits.
//!
//! Every path handed to `Versions` and `LiveDocs` is doc-relative (`product/f/a.md` names
//! `<root>/doc/product/f/a.md`), as `LiveEvent` paths are. `Versions::timeline` lists every
//! version of the path (one row per version, newest first); `VersionRow` carries `id`, `kind` and
//! `group`. `Versions::for_tests(root, db)` has no live documents and reads the file;
//! `for_tests_with` reads `LiveDocs` for open documents. Neither reindexes on its own.
//! `VersionId` is `Clone`; `VersionKind` and `Passage` are `Debug`. `VersionFault` is a process-wide
//! test switch: `stop_after_ref(path)` until `clear(path)`.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tempfile::TempDir;

use super::{BlockRef, EditCause, Page, Side, VersionFault, VersionId, VersionKind, Versions};
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{
    AuthorSpan, LiveDocs, LiveEvent, LiveEvents, Peer, WriteReason,
};
use crate::plan_server::records::{schema, Records};
use crate::planning::trace::settle::settled_marks;
use crate::test_git::{git, git_checked, git_unchecked, git_with_env, TestRepo};

const A: &str = "product/f/a.md";
const B: &str = "product/f/b.md";
const GONE: &str = "product/f/gone.md";
/// Only the fault contract uses this path: `VersionFault` is process-wide, keyed by path.
const FAULTED: &str = "product/f/fault.md";
const HIDDEN_REF: &str = "refs/loom/versions/features/f";
const TURN: &str = "s1/t1";

/// A repository whose one commit on `main` holds `doc/product/f/index.md` (feature `f`).
fn repo() -> TestRepo {
    TestRepo::builder()
        .seed("doc/product/f/index.md", "# f\n", "Initial commit")
        .create()
}

fn records_in(dir: &Path) -> Arc<Records> {
    Arc::new(Records::open(dir, &schema::all_parts()).expect("open the records store"))
}

fn write_doc(root: &Path, rel: &str, text: &str) {
    let file = root.join("doc").join(rel);
    fs::create_dir_all(file.parent().expect("parent")).expect("create doc dirs");
    fs::write(file, text).expect("write the document");
}

fn read_doc(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join("doc").join(rel)).expect("read the document")
}

fn pid(id: &str) -> PersonId {
    PersonId(id.to_owned())
}

fn person(id: &str) -> Author {
    Author::Person(pid(id))
}

fn claude(turn: &str) -> Author {
    Author::Claude {
        chat: "c1".to_owned(),
        turn: turn.to_owned(),
        asker: None,
    }
}

fn pause() -> VersionKind {
    VersionKind::Edit {
        cause: EditCause::Pause,
    }
}

fn spans(runs: &[(usize, Author)]) -> Vec<AuthorSpan> {
    runs.iter()
        .map(|(len, author)| AuthorSpan {
            len: *len,
            author: author.clone(),
        })
        .collect()
}

fn whole(text: &str, author: Author) -> Vec<AuthorSpan> {
    spans(&[(text.len(), author)])
}

fn all() -> Page {
    Page {
        before: None,
        kind: None,
        person: None,
    }
}

fn ids(versions: &Versions, rel: &str) -> Vec<String> {
    versions
        .timeline(Path::new(rel), all())
        .expect("timeline")
        .into_iter()
        .map(|row| row.id.0)
        .collect()
}

fn text_at(versions: &Versions, rel: &str, id: &VersionId) -> String {
    versions.text_at(Path::new(rel), id).expect("text at")
}

/// Write `text` to the file, then version it.
fn version(versions: &Versions, root: &Path, rel: &str, text: &str) -> VersionId {
    write_doc(root, rel, text);
    versions
        .make(Path::new(rel), pause())
        .expect("make")
        .expect("a new version")
}

/// Every listed person is an editor of every feature; anyone else is a viewer.
fn live_docs(root: &Path, editors: &[&str]) -> Arc<LiveDocs> {
    let editors: Vec<PersonId> = editors.iter().map(|id| pid(id)).collect();
    LiveDocs::for_tests(
        root,
        Arc::new(move |who: &PersonId, _: &Path| {
            Some(if editors.contains(who) {
                FeatureRole::Editor
            } else {
                FeatureRole::Viewer
            })
        }),
    )
}

fn open(docs: &LiveDocs, rel: &str, who: &str) {
    let peer = Peer {
        conn: ConnId(1),
        person: pid(who),
    };
    docs.open(&peer, rel).expect("open the live document");
}

fn set_live(docs: &LiveDocs, rel: &str, text: &str) {
    docs.apply_as(Path::new(rel), person("ed"), text)
        .expect("apply to the live document");
}

fn live_text(docs: &LiveDocs, rel: &str) -> String {
    docs.text(Path::new(rel)).expect("the document is open")
}

fn written(rel: &str, text: &str, reason: WriteReason) -> LiveEvent {
    LiveEvent::Written {
        path: PathBuf::from(rel),
        text: Arc::from(text),
        spans: whole(text, person("ed")),
        reason,
    }
}

fn find(haystack: &str, needle: &str) -> Range<usize> {
    let start = haystack.find(needle).expect("needle in the text");
    start..start + needle.len()
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

/// Every passage of `to` overlapping `needle` names `author`, and at least one does.
fn assert_named(
    versions: &Versions,
    from: &VersionId,
    to: &VersionId,
    needle: &str,
    author: Author,
) {
    let cmp = versions
        .compare(Path::new(A), from, Side::Version(to.clone()))
        .expect("compare");
    let target = find(&cmp.after, needle);
    let named: Vec<Option<Author>> = cmp
        .passages
        .iter()
        .filter(|p| overlaps(&p.after, &target))
        .map(|p| p.author.clone())
        .collect();
    assert!(
        !named.is_empty(),
        "a passage over {needle:?}: {:?}",
        cmp.passages
    );
    for got in named {
        assert_eq!(got, Some(author.clone()), "the passage over {needle:?}");
    }
}

/// HEAD, the branch ref, the staged names and the porcelain status.
fn branch_state(root: &Path) -> Vec<Vec<u8>> {
    [
        &["rev-parse", "HEAD"][..],
        &["rev-parse", "refs/heads/main"],
        &["diff", "--cached", "--name-only"],
        &["status", "--porcelain"],
    ]
    .iter()
    .map(|args| git_checked(root, args).stdout)
    .collect()
}

#[test]
fn version_commit_leaves_branch_index_and_tree_alone() {
    let repo = repo();
    let root = repo.path();
    repo.commit_file("doc/product/f/a.md", "one\n", "add a");
    write_doc(root, A, "one two\n");
    fs::write(root.join("unrelated.txt"), "staged\n").expect("write unrelated");
    git(root, &["add", "--", "unrelated.txt"]);
    let before = branch_state(root);
    let db = TempDir::new().expect("records dir");
    let versions = Versions::for_tests(root, records_in(db.path()));

    let id = versions
        .make(Path::new(A), pause())
        .expect("make")
        .expect("the edit makes a version");

    assert_eq!(branch_state(root), before, "HEAD, branch, index and tree");
    assert_eq!(git(root, &["rev-parse", HIDDEN_REF]), id.0);
    let shown = git_checked(root, &["show", &format!("{}:doc/{A}", id.0)]).stdout;
    assert_eq!(String::from_utf8_lossy(&shown), "one two\n");
}

#[test]
fn unchanged_text_makes_no_version() {
    let repo = repo();
    let db = TempDir::new().expect("records dir");
    let versions = Versions::for_tests(repo.path(), records_in(db.path()));
    write_doc(repo.path(), A, "steady\n");

    let first = versions.make(Path::new(A), pause()).expect("first make");
    let second = versions.make(Path::new(A), pause()).expect("second make");

    assert!(first.is_some(), "the first make records the text");
    assert!(second.is_none(), "an unchanged text makes no version");
    assert_eq!(ids(&versions, A).len(), 1);
}

#[test]
fn comparison_names_the_last_writer() {
    let repo = repo();
    let root = repo.path();
    let db = TempDir::new().expect("records dir");
    let versions = Versions::for_tests(root, records_in(db.path()));
    let x = person("x");
    let make = |text: &str, runs: &[(usize, Author)]| {
        write_doc(root, A, text);
        versions
            .make_with_spans(Path::new(A), pause(), &spans(runs))
            .expect("make with spans")
            .expect("a new version")
    };
    let v1 = make("one two three\n", &[(14, x.clone())]);
    let v2 = make(
        "one TWO three\n",
        &[(4, x.clone()), (3, person("p")), (7, x.clone())],
    );
    let v3 = make(
        "one deux 3\n",
        &[
            (4, x.clone()),
            (4, person("q")),
            (1, x.clone()),
            (1, person("q")),
            (1, x),
        ],
    );

    assert_named(&versions, &v1, &v3, "deux", person("q"));
    assert_named(&versions, &v1, &v3, "3", person("q"));
    assert_named(&versions, &v1, &v2, "TWO", person("p"));
}

/// Lines that are neither blank nor `Settled:` lines.
fn body_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with("Settled:"))
        .collect()
}

#[test]
fn restore_keeps_the_settled_line() {
    let repo = repo();
    let root = repo.path();
    let db = TempDir::new().expect("records dir");
    let versions = Versions::for_tests(root, records_in(db.path()));
    let v1_text = "# A\n\nfirst body\n";
    let v1 = version(&versions, root, A, v1_text);
    write_doc(
        root,
        A,
        "# A\n\nSettled: abc123abc123\n\nfirst body edited\n",
    );
    let docs = live_docs(root, &["ed"]);
    open(&docs, A, "ed");

    versions
        .restore(&docs, &pid("ed"), Path::new(A), v1.clone(), None)
        .expect("restore v1");

    let restored = live_text(&docs, A);
    assert_eq!(
        restored.lines().nth(2),
        Some("Settled: abc123abc123"),
        "{restored:?}"
    );
    assert_eq!(settled_marks(&restored).len(), 1, "{restored:?}");
    assert_eq!(body_lines(&restored), body_lines(v1_text), "{restored:?}");
    let rows = versions.timeline(Path::new(A), all()).expect("timeline");
    assert!(
        matches!(&rows[0].kind, VersionKind::Restore { from, .. } if from.0 == v1.0),
        "a Restore row naming v1 heads the timeline: {:?}",
        rows[0].kind
    );

    let v2_text = "# A\n\nSettled: 0dd999000999\n\nsecond body\n";
    let v2 = version(&versions, root, A, v2_text);
    set_live(&docs, A, "# A\n\nthird body\n");
    versions
        .restore(&docs, &pid("ed"), Path::new(A), v2, None)
        .expect("restore v2");

    let restored = live_text(&docs, A);
    assert!(settled_marks(&restored).is_empty(), "{restored:?}");
    assert_eq!(body_lines(&restored), body_lines(v2_text), "{restored:?}");
}

#[test]
fn removed_document_restores_at_its_last_path() {
    let repo = repo();
    let root = repo.path();
    let db = TempDir::new().expect("records dir");
    let versions = Versions::for_tests(root, records_in(db.path()));
    version(&versions, root, GONE, "# gone\n\nfirst\n");
    let last = version(&versions, root, GONE, "# gone\n\nlast words\n");
    fs::remove_file(root.join("doc").join(GONE)).expect("delete the file");

    assert_eq!(
        ids(&versions, GONE).len(),
        2,
        "the history outlives the file"
    );
    let docs = live_docs(root, &["ed"]);
    versions
        .restore(&docs, &pid("ed"), Path::new(GONE), last, None)
        .expect("restore the removed document");

    assert_eq!(read_doc(root, GONE), "# gone\n\nlast words\n");
}

fn turn_started() -> LiveEvent {
    LiveEvent::TurnStarted {
        turn: TURN.to_owned(),
        chat: "c1".to_owned(),
        asker: None,
        feature: Some("f".to_owned()),
    }
}

fn turn_ended(paths: &[&str]) -> LiveEvent {
    LiveEvent::TurnEnded {
        turn: TURN.to_owned(),
        chat: "c1".to_owned(),
        asker: None,
        paths: paths.iter().map(PathBuf::from).collect(),
    }
}

/// Emit section 07's moments for A, changing the text between each; the queue runs only after
/// the last one, so a version must hold the text of its moment.
fn emit_every_moment(events: &LiveEvents, docs: &LiveDocs) {
    events.emit(written(A, "t1\n", WriteReason::Pause));
    events.emit(written(A, "t2\n", WriteReason::LastClose));
    set_live(docs, A, "t3\n");
    events.emit(turn_started());
    set_live(docs, A, "t4\n");
    events.emit(turn_ended(&[A]));
    set_live(docs, A, "later\n");
    let carried = |text: &str| (PathBuf::from(A), Arc::<str>::from(text));
    let (path, text) = carried("t5\n");
    let spans = whole(&text, person("ed"));
    events.emit(LiveEvent::BeforeMerge { path, text, spans });
    let (path, text) = carried("t6\n");
    let spans = whole(&text, Author::Repository);
    let author = Author::Repository;
    events.emit(LiveEvent::Merged {
        path,
        author,
        text,
        spans,
    });
    let (path, last_text) = carried("t7\n");
    let spans = whole(&last_text, person("ed"));
    events.emit(LiveEvent::Removed {
        path,
        last_text,
        spans,
    });
}

const MOMENTS_NEWEST_FIRST: [fn(&VersionKind) -> bool; 7] = [
    |k| {
        matches!(
            k,
            VersionKind::Edit {
                cause: EditCause::Removed
            }
        )
    },
    |k| matches!(k, VersionKind::RepositoryChange),
    |k| {
        matches!(
            k,
            VersionKind::Edit {
                cause: EditCause::BeforeMerge
            }
        )
    },
    |k| matches!(k, VersionKind::ClaudeTurn { turn, .. } if turn == TURN),
    |k| {
        matches!(
            k,
            VersionKind::Edit {
                cause: EditCause::TurnStart { .. }
            }
        )
    },
    |k| {
        matches!(
            k,
            VersionKind::Edit {
                cause: EditCause::LastClose
            }
        )
    },
    |k| {
        matches!(
            k,
            VersionKind::Edit {
                cause: EditCause::Interval
            }
        )
    },
];

#[test]
fn triggers_make_versions_at_section_07_moments() {
    let repo = repo();
    let root = repo.path();
    write_doc(root, A, "t0\n");
    let db = TempDir::new().expect("records dir");
    let docs = live_docs(root, &["ed"]);
    open(&docs, A, "ed");
    let events = LiveEvents::default();
    let versions = Versions::for_tests_with(root, records_in(db.path()), &events, &docs);

    emit_every_moment(&events, &docs);
    set_live(&docs, A, "queue ran\n");
    versions.drain_for_tests();

    let rows = versions.timeline(Path::new(A), all()).expect("timeline");
    let kinds: Vec<bool> = rows
        .iter()
        .zip(MOMENTS_NEWEST_FIRST)
        .map(|(row, expected)| expected(&row.kind))
        .collect();
    let listed: Vec<_> = rows.iter().map(|row| format!("{:?}", row.kind)).collect();
    assert_eq!(rows.len(), 7, "{listed:?}");
    assert!(kinds.iter().all(|ok| *ok), "kinds newest first: {listed:?}");
    let texts: Vec<String> = rows
        .iter()
        .map(|row| text_at(&versions, A, &row.id))
        .collect();
    assert_eq!(
        texts,
        ["t7\n", "t6\n", "t5\n", "t4\n", "t3\n", "t2\n", "t1\n"]
    );
}

/// Three Claude-turn versions of A, each made with one span naming its turn.
fn three_turns(versions: &Versions, root: &Path) -> Vec<VersionId> {
    ["t1", "t2", "t3"]
        .iter()
        .map(|turn| {
            write_doc(root, A, &format!("text of {turn}\n"));
            let kind = VersionKind::ClaudeTurn {
                turn: (*turn).to_owned(),
                chat: "c1".to_owned(),
                asker: None,
            };
            versions
                .make(Path::new(A), kind)
                .expect("make")
                .expect("a new version")
        })
        .collect()
}

#[test]
fn fresh_records_file_reindexes_hidden_refs() {
    let repo = repo();
    let root = repo.path();
    let first_db = TempDir::new().expect("records dir");
    let made = three_turns(
        &Versions::for_tests(root, records_in(first_db.path())),
        root,
    );
    drop(first_db);

    let fresh_db = TempDir::new().expect("fresh records dir");
    let versions = Versions::for_tests(root, records_in(fresh_db.path()));
    assert!(
        ids(&versions, A).is_empty(),
        "a fresh records file holds no rows"
    );
    versions.reindex_refs().expect("reindex");

    let newest_first: Vec<String> = made.iter().rev().map(|id| id.0.clone()).collect();
    assert_eq!(ids(&versions, A), newest_first);
    let rows = versions.timeline(Path::new(A), all()).expect("timeline");
    for (row, turn) in rows.iter().zip(["t3", "t2", "t1"]) {
        assert!(
            matches!(&row.kind, VersionKind::ClaudeTurn { turn: t, .. } if t == turn),
            "{:?}",
            row.kind
        );
    }
    assert_named(&versions, &made[0], &made[1], "t2", claude("t2"));
    assert_named(&versions, &made[1], &made[2], "t3", claude("t3"));
    versions.reindex_refs().expect("second reindex");
    assert_eq!(
        ids(&versions, A),
        newest_first,
        "a second reindex adds nothing"
    );
}

#[test]
fn every_write_is_recoverable() {
    let repo = repo();
    let root = repo.path();
    let db = TempDir::new().expect("records dir");
    let docs = live_docs(root, &["ed"]);
    let events = LiveEvents::default();
    let versions = Versions::for_tests_with(root, records_in(db.path()), &events, &docs);
    let saved = ["one\n", "one two\n", "one two three\n"];

    events.emit(written(A, saved[0], WriteReason::Interval));
    events.emit(written(A, saved[1], WriteReason::Interval));
    events.emit(written(A, saved[2], WriteReason::Pause));
    versions.drain_for_tests();

    let rows = versions.timeline(Path::new(A), all()).expect("timeline");
    assert_eq!(rows.len(), 3, "every saved state is a version");
    let texts: Vec<String> = rows
        .iter()
        .map(|row| text_at(&versions, A, &row.id))
        .collect();
    assert_eq!(texts, [saved[2], saved[1], saved[0]]);
    assert!(
        matches!(
            rows[0].kind,
            VersionKind::Edit {
                cause: EditCause::Interval
            }
        ),
        "the writer's pause write is a checkpoint in the burst: {:?}",
        rows[0].kind
    );
    for row in &rows {
        assert_eq!(
            row.group.0, rows[2].id.0,
            "one group, named by its first version"
        );
    }
}

fn hidden_ref(root: &Path) -> String {
    git(root, &["rev-parse", HIDDEN_REF])
}

/// One version of FAULTED, then a make stopped after update-ref; returns the commit the hidden
/// ref holds, which no row names. The store is closed on return.
fn publish_without_row(root: &Path, db: &Path) -> String {
    let versions = Versions::for_tests(root, records_in(db));
    let first = version(&versions, root, FAULTED, "first\n");
    write_doc(root, FAULTED, "second\n");
    VersionFault::stop_after_ref(Path::new(FAULTED));
    let _ = versions.make(Path::new(FAULTED), pause());
    VersionFault::clear(Path::new(FAULTED));
    let published = hidden_ref(root);
    assert_ne!(published, first.0, "update-ref ran before the stop");
    assert!(!ids(&versions, FAULTED).contains(&published), "no row yet");
    published
}

#[test]
fn interrupted_publication_is_repaired() {
    let repo = repo();
    let root = repo.path();
    let db = TempDir::new().expect("records dir");
    let published = publish_without_row(root, db.path());

    let versions = Versions::for_tests(root, records_in(db.path()));
    versions.reindex_refs().expect("reindex");
    let listed = ids(&versions, FAULTED);
    assert_eq!(listed.iter().filter(|id| **id == published).count(), 1);
    for id in &listed {
        let reachable = git_unchecked(root, &["merge-base", "--is-ancestor", id, HIDDEN_REF]);
        assert!(reachable.status.success(), "row {id} is on the hidden ref");
    }
}

/// Compared from `newer` to `older`, ' delta' is a deletion: an empty `after`, no author.
fn assert_delta_deleted(versions: &Versions, newer: &VersionId, older: &VersionId) {
    let back = versions
        .compare(Path::new(A), newer, Side::Version(older.clone()))
        .expect("compare the newer version with the older");
    let deletion = back
        .passages
        .iter()
        .find(|p| p.after.is_empty() && p.before.len() == 6);
    let deletion = deletion.unwrap_or_else(|| panic!("a deletion passage: {:?}", back.passages));
    assert!(back.before[deletion.before.clone()].contains("delt"));
    assert_eq!(deletion.author, None, "a deletion has no author");
}

#[test]
fn revert_block_maps_through_later_typing() {
    let repo = repo();
    let root = repo.path();
    let db = TempDir::new().expect("records dir");
    let versions = Versions::for_tests(root, records_in(db.path()));
    let v1 = version(&versions, root, A, "alpha beta gamma\n");
    let v2 = version(&versions, root, A, "alpha BETA gamma\n");
    let v3 = version(&versions, root, A, "alpha BETA gamma delta\n");
    let docs = live_docs(root, &["ed"]);
    open(&docs, A, "ed");
    set_live(&docs, A, "NEW alpha BETA gamma delta\n");

    let cmp = versions
        .compare(Path::new(A), &v1, Side::Version(v2.clone()))
        .expect("compare v1 with v2");
    let (before, after) = (6..10, 6..10);
    let found = cmp
        .passages
        .iter()
        .any(|p| p.before == before && p.after == after);
    assert!(found, "the beta/BETA passage: {:?}", cmp.passages);
    let revert = |before: Range<usize>, after: Range<usize>| {
        let block = BlockRef {
            to: Side::Version(v2.clone()),
            before,
            after,
        };
        versions.restore(&docs, &pid("ed"), Path::new(A), v1.clone(), Some(block))
    };
    assert!(
        revert(0..3, 0..3).is_err(),
        "a block matching no passage is refused"
    );
    assert_eq!(live_text(&docs, A), "NEW alpha BETA gamma delta\n");
    revert(before, after).expect("revert the block");
    assert_eq!(live_text(&docs, A), "NEW alpha beta gamma delta\n");
    assert_delta_deleted(&versions, &v3, &v1);
}

fn kind_of(versions: &Versions, rel: &str, id: &VersionId) -> VersionKind {
    let rows = versions.timeline(Path::new(rel), all()).expect("timeline");
    let row = rows.into_iter().find(|row| row.id.0 == id.0);
    row.unwrap_or_else(|| panic!("{} is in the timeline of {rel}", id.0))
        .kind
}

/// A turn changes the open A and the closed, never-versioned B, then the queue runs.
fn run_turn(events: &LiveEvents, docs: &LiveDocs, root: &Path) {
    events.emit(turn_started());
    let text: Arc<str> = Arc::from("b0\n");
    let spans = whole(&text, Author::Repository);
    events.emit(LiveEvent::BeforeMerge {
        path: B.into(),
        text,
        spans,
    });
    write_doc(root, B, "b1\n");
    let text: Arc<str> = Arc::from("b1\n");
    let spans = whole(&text, claude(TURN));
    events.emit(LiveEvent::Merged {
        path: B.into(),
        author: claude(TURN),
        text,
        spans,
    });
    docs.apply_as(Path::new(A), claude(TURN), "a1\n")
        .expect("Claude edits A");
    let mut write = written(A, "a1\n", WriteReason::Interval);
    if let LiveEvent::Written { spans, .. } = &mut write {
        *spans = whole("a1\n", claude(TURN));
    }
    events.emit(write);
    events.emit(turn_ended(&[A, B]));
}

#[test]
fn turn_range_covers_an_unopened_document() {
    let repo = repo();
    let root = repo.path();
    write_doc(root, A, "a0\n");
    write_doc(root, B, "b0\n");
    let db = TempDir::new().expect("records dir");
    let docs = live_docs(root, &["ed"]);
    open(&docs, A, "ed");
    let events = LiveEvents::default();
    {
        let first = Versions::for_tests_with(root, records_in(db.path()), &events, &docs);
        run_turn(&events, &docs, root);
        first.drain_for_tests();
    }

    let versions = Versions::for_tests(root, records_in(db.path()));
    let (b_start, b_end) = versions.turn_range(TURN, Path::new(B)).expect("B's range");
    assert_eq!(text_at(&versions, B, &b_start), "b0\n", "the baseline");
    assert_eq!(text_at(&versions, B, &b_end), "b1\n");
    assert!(matches!(
        kind_of(&versions, B, &b_end),
        VersionKind::ClaudeTurn { .. }
    ));
    let (a_start, a_end) = versions.turn_range(TURN, Path::new(A)).expect("A's range");
    assert_eq!(text_at(&versions, A, &a_start), "a0\n");
    assert!(matches!(
        kind_of(&versions, A, &a_start),
        VersionKind::Edit {
            cause: EditCause::TurnStart { .. }
        }
    ));
    assert_eq!(text_at(&versions, A, &a_end), "a1\n");
    assert!(matches!(
        kind_of(&versions, A, &a_end),
        VersionKind::ClaudeTurn { .. }
    ));
    for (rel, start, end, before, after) in [
        (B, &b_start, &b_end, "b0\n", "b1\n"),
        (A, &a_start, &a_end, "a0\n", "a1\n"),
    ] {
        let cmp = versions
            .compare(Path::new(rel), start, Side::Version(end.clone()))
            .expect("compare the turn's range");
        assert_eq!((cmp.before.as_str(), cmp.after.as_str()), (before, after));
        assert!(!cmp.passages.is_empty(), "the turn's change in {rel}");
    }
}

/// Commit A on the branch as Grace Hopper, dated after every version made so far.
fn branch_commit(root: &Path, text: &str) -> String {
    write_doc(root, A, text);
    git(root, &["add", "--", &format!("doc/{A}")]);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let date = format!("@{} +0000", now + 5);
    let env = [
        ("GIT_AUTHOR_NAME", "Grace Hopper"),
        ("GIT_AUTHOR_DATE", date.as_str()),
        ("GIT_COMMITTER_DATE", date.as_str()),
    ];
    git_with_env(root, &["commit", "-q", "-m", "branch change"], &env);
    git(root, &["rev-parse", "HEAD"])
}

#[test]
fn changed_since_sees_a_branch_commit() {
    let repo = repo();
    let root = repo.path();
    let db = TempDir::new().expect("records dir");
    let versions = Versions::for_tests(root, records_in(db.path()));
    let v = version(&versions, root, A, "versioned\n");
    let commit = branch_commit(root, "versioned\nthen committed\n");

    assert!(versions
        .changed_since(Path::new(A), &v)
        .expect("changed since"));
    let latest = versions
        .latest(Path::new(A))
        .expect("latest")
        .expect("a latest");
    assert_eq!(latest.0, commit);
    let pinned = versions
        .pin_current(Path::new(A), Author::Repository)
        .expect("pin current");
    assert_eq!(pinned.0, commit, "the current text is the commit's");
    let cmp = versions
        .compare(Path::new(A), &v, Side::Version(VersionId(commit)))
        .expect("compare with the commit");
    let inserted: Vec<_> = cmp
        .passages
        .iter()
        .filter(|p| !p.after.is_empty())
        .collect();
    assert!(!inserted.is_empty(), "{:?}", cmp.passages);
    for passage in inserted {
        assert_eq!(passage.author, Some(Author::Repository));
        assert_eq!(passage.git_author.as_deref(), Some("Grace Hopper"));
    }
}

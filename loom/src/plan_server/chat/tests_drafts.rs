//! The draft store's own limits: the caps on write and on read, files it must not trust,
//! session ids that would become paths, and the 30-day sweep.

use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::drafts::{self, Seed, MAX_FILE_BYTES, MAX_MESSAGES, MAX_MESSAGE_BYTES};
use super::tests::{browser, wait_for, Fixture};
use super::ChatState;
use crate::plan_session::scope::KickoffSize;

const SESSION: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";

fn dir(f: &Fixture) -> PathBuf {
    let dir = f.ctx.runtime().dir.join("kickoffs");
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A seed with no content, of a standalone plan.
fn seed() -> Seed {
    Seed {
        size: KickoffSize::Plan,
        messages: Vec::new(),
        attachments: Vec::new(),
        shape: None,
        target: None,
    }
}

fn body(session: &str, patch: Value) -> Value {
    let mut draft = json!({
        "session": session,
        "size": "plan",
        "started_at": "2026-11-04T10:47:11Z",
        "updated_at": "2026-11-04T10:50:00Z",
        "messages": ["first idea"],
        "shape": null,
        "live": false
    });
    for (key, value) in patch.as_object().into_iter().flatten() {
        draft[key] = value.clone();
    }
    draft
}

fn put(f: &Fixture, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir(f).join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn put_draft(f: &Fixture, session: &str, patch: Value) -> PathBuf {
    let text = serde_json::to_vec(&body(session, patch)).unwrap();
    put(f, &format!("{session}.json"), &text)
}

fn sessions(f: &Fixture) -> Vec<String> {
    let listed = drafts::list(&f.ctx, &ChatState::default());
    listed.into_iter().map(|view| view.session).collect()
}

#[test]
fn a_seeded_target_is_stored_by_create() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    let target = "doc/plans/PLAN-demo.md";
    let seed = Seed {
        target: Some(target.into()),
        ..seed()
    };

    drafts::create(&f.ctx, &state, SESSION, seed).unwrap();

    let draft = drafts::get(&f.ctx, &state, SESSION).unwrap();
    assert_eq!(draft.target.as_deref(), Some(target));
}

#[test]
fn messages_are_capped_on_write() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    let seed = Seed {
        messages: (0..45).map(|n| format!("m{n:02}")).collect(),
        target: None,
        ..seed()
    };
    drafts::create(&f.ctx, &state, SESSION, seed).unwrap();

    let draft = drafts::get(&f.ctx, &state, SESSION).unwrap();
    assert_eq!(draft.messages.len(), MAX_MESSAGES);
    assert_eq!(draft.messages[0], "m00", "the first message is kept");
    assert_eq!(draft.messages[1], "m06", "the oldest after it go first");
    assert_eq!(draft.messages[MAX_MESSAGES - 1], "m44");

    let long = "é".repeat(MAX_MESSAGE_BYTES);
    assert!(drafts::update(&f.ctx, &state, SESSION, |d| d.push_message(&long)));
    let draft = drafts::get(&f.ctx, &state, SESSION).unwrap();
    let last = draft.messages.last().unwrap();
    assert!(last.len() <= MAX_MESSAGE_BYTES, "{} bytes", last.len());
    assert!(last.ends_with(" […]"), "the cut is marked");
    assert!(last.starts_with('é'));
    assert_eq!(draft.messages[0], "m00");
}

#[test]
fn a_blank_message_is_not_recorded() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    drafts::create(&f.ctx, &state, SESSION, seed()).unwrap();

    drafts::update(&f.ctx, &state, SESSION, |d| d.push_message(" \n\t"));

    assert!(drafts::get(&f.ctx, &state, SESSION)
        .unwrap()
        .messages
        .is_empty());
}

/// Files that sit in the directory under a valid name but that the store must skip.
fn untrusted_files(f: &Fixture) -> Vec<PathBuf> {
    let shape = json!({"decisions": vec!["x"; 41]});
    let draft = |session: &str, patch: Value| put_draft(f, session, patch);
    vec![
        put(f, "33333333-3333-4333-8333-333333333333.json", b"not json"),
        put(
            f,
            "44444444-4444-4444-8444-444444444444.json",
            &vec![b' '; 300 * 1024],
        ),
        draft(
            "55555555-5555-4555-8555-555555555555",
            json!({"messages": vec!["m"; 41]}),
        ),
        draft(
            "66666666-6666-4666-8666-666666666666",
            json!({"messages": ["x".repeat(MAX_MESSAGE_BYTES + 1)]}),
        ),
        draft(
            "77777777-7777-4777-8777-777777777777",
            json!({"session": OTHER}),
        ),
        draft(
            "88888888-8888-4888-8888-888888888888",
            json!({"target": "../escape"}),
        ),
        draft(
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            json!({"shape": shape}),
        ),
        draft(
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
            json!({"updated_at": "yesterday"}),
        ),
    ]
}

/// Files whose names the store never reads.
fn ignored_files(f: &Fixture) -> Vec<PathBuf> {
    vec![
        put(f, "tmp-123-0-draft.json", b"{}"),
        put(f, "readme.txt", b"hello"),
        put_draft(f, "CCCCCCCC-CCCC-4CCC-8CCC-CCCCCCCCCCCC", json!({})),
    ]
}

#[test]
fn files_the_store_cannot_trust_are_skipped_and_left_in_place() {
    let f = Fixture::new(false);
    let skipped = untrusted_files(&f);
    let ignored = ignored_files(&f);
    put_draft(&f, SESSION, json!({}));

    assert_eq!(sessions(&f), vec![SESSION.to_owned()]);

    for path in skipped.iter().chain(&ignored) {
        assert!(path.exists(), "{} was removed", path.display());
    }
}

#[test]
fn a_session_id_that_is_not_canonical_never_becomes_a_path() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    let outside = f.ctx.runtime().dir.join("escape.json");
    fs::write(&outside, b"{}").unwrap();

    for session in [
        "../escape",
        "",
        "ABCDEF12-1111-4111-8111-111111111111",
        "1111",
    ] {
        assert!(drafts::create(&f.ctx, &state, session, seed()).is_err());
        assert!(drafts::get(&f.ctx, &state, session).is_none());
        assert!(!drafts::update(&f.ctx, &state, session, |d| d.live = false));
        assert!(!drafts::remove(&f.ctx, &state, session));
    }

    assert!(outside.exists());
    assert!(!f.ctx.runtime().dir.join("kickoffs").exists());
}

#[test]
fn an_update_never_recreates_a_draft_that_is_gone() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    drafts::create(&f.ctx, &state, SESSION, seed()).unwrap();
    assert!(drafts::remove(&f.ctx, &state, SESSION));

    assert!(!drafts::update(&f.ctx, &state, SESSION, |d| d.live = false));

    assert!(!dir(&f).join(format!("{SESSION}.json")).exists());
}

#[test]
fn the_sweep_removes_every_draft_untouched_for_thirty_days() {
    let f = Fixture::new(false);
    let old = "2020-01-01T00:00:00Z";
    let ended = put_draft(&f, SESSION, json!({"updated_at": old, "live": false}));
    let flagged = put_draft(&f, OTHER, json!({"updated_at": old, "live": true}));
    let recent = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let fresh = "33333333-3333-4333-8333-333333333333";
    let kept = put_draft(&f, fresh, json!({"updated_at": recent, "live": false}));
    let fresh_live = "44444444-4444-4444-8444-444444444444";
    let kept_live = put_draft(&f, fresh_live, json!({"updated_at": recent, "live": true}));

    drafts::sweep(&f.ctx);

    assert!(!ended.exists(), "an ended draft past 30 days goes");
    assert!(
        !flagged.exists(),
        "no session runs at start: the flag is stale"
    );
    assert!(kept.exists(), "a recent draft stays");
    assert!(kept_live.exists(), "a recent draft stays whatever its flag");
}

#[test]
fn a_draft_is_never_live_without_its_running_session() {
    let f = Fixture::new(false);
    put_draft(&f, SESSION, json!({"live": true}));

    let listed = drafts::list(&f.ctx, &ChatState::default());

    assert_eq!(listed.len(), 1);
    assert!(!listed[0].live, "nothing runs, whatever the file says");
}

#[test]
fn a_draft_created_for_a_session_that_is_not_running_is_stored_ended() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    assert_eq!(f.bridge.sole_session_id(), None);

    drafts::create(&f.ctx, &state, SESSION, seed()).unwrap();

    let stored = fs::read(dir(&f).join(format!("{SESSION}.json"))).unwrap();
    let stored: Value = serde_json::from_slice(&stored).unwrap();
    assert_eq!(stored["live"], false, "its Ended already came and went");
}

#[test]
fn a_draft_over_the_file_cap_loses_its_oldest_messages_and_still_reads_back() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    // Each quote escapes to two bytes, so 40 full messages encode past the cap.
    let message = "\"".repeat(MAX_MESSAGE_BYTES);
    let seed = Seed {
        messages: (0..MAX_MESSAGES)
            .map(|n| format!("{n:02}{message}"))
            .collect(),
        target: None,
        ..seed()
    };

    drafts::create(&f.ctx, &state, SESSION, seed).unwrap();

    let size = fs::metadata(dir(&f).join(format!("{SESSION}.json")))
        .unwrap()
        .len();
    assert!(size as usize <= MAX_FILE_BYTES, "{size} bytes");
    let draft = drafts::get(&f.ctx, &state, SESSION).expect("the file reads back");
    assert!(draft.messages.len() < MAX_MESSAGES);
    assert!(
        draft.messages[0].starts_with("00"),
        "the first message is kept"
    );
    let last = draft.messages.last().unwrap();
    assert!(last.starts_with("39"), "the newest message is kept");
}

#[test]
fn reading_a_landed_draft_deletes_it_and_tells_the_open_tabs() {
    let f = Fixture::new(false);
    let state = ChatState::default();
    drafts::create(&f.ctx, &state, SESSION, seed()).unwrap();
    drafts::update(&f.ctx, &state, SESSION, |d| {
        d.target = Some("doc/product/landed/index.md".to_owned());
        d.finished = true;
    });
    let tab = f.connect(&browser());
    let document = f.ctx.root().join("doc/product/landed/index.md");
    fs::create_dir_all(document.parent().unwrap()).unwrap();
    fs::write(&document, "# Landed\n").unwrap();

    assert!(drafts::get(&f.ctx, &state, SESSION).is_none());

    let shelf = wait_for("the shelf update", || {
        let frames = tab.frames();
        frames
            .into_iter()
            .find(|frame| frame["type"] == "kickoff_drafts")
    });
    assert_eq!(shelf["drafts"], json!([]));
}

const PLAN: &str = "doc/plans/PLAN-demo-work.md";

fn touch(f: &Fixture, relative: &str) {
    let path = f.ctx.root().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "# file\n").unwrap();
}

#[test]
fn a_document_without_a_finished_session_leaves_the_draft_listed() {
    let f = Fixture::new(false);
    put_draft(&f, SESSION, json!({"target": PLAN, "finished": false}));
    touch(&f, PLAN);

    assert_eq!(sessions(&f), vec![SESSION.to_owned()]);
    assert!(dir(&f).join(format!("{SESSION}.json")).exists());
}

#[test]
fn a_finished_session_whose_document_is_missing_has_not_landed() {
    let f = Fixture::new(false);
    put_draft(&f, SESSION, json!({"target": PLAN, "finished": true}));

    assert_eq!(sessions(&f), vec![SESSION.to_owned()]);
}

#[test]
fn a_finished_session_with_its_document_lands() {
    let f = Fixture::new(false);
    let path = put_draft(&f, SESSION, json!({"target": PLAN, "finished": true}));
    touch(&f, PLAN);

    assert!(sessions(&f).is_empty());
    assert!(!path.exists(), "the landed draft is deleted");
}

#[test]
fn a_locked_spelling_lands_a_draft_whose_session_did_not_finish() {
    for locked in [
        "doc/plans/IN_PROGRESS-PLAN-demo-work.md",
        "doc/plans/DONE-PLAN-demo-work.md",
        "doc/plans/RETIRED-PLAN-demo-work.md",
        "doc/plans/archive/DONE-PLAN-demo-work.md",
        "doc/plans/archive/PLAN-demo-work.md",
    ] {
        let f = Fixture::new(false);
        let path = put_draft(&f, SESSION, json!({"target": PLAN, "finished": false}));
        touch(&f, locked);

        assert!(sessions(&f).is_empty(), "{locked}");
        assert!(!path.exists(), "{locked}");
    }
}

#[test]
fn the_listed_size_is_the_drafts_not_the_agents() {
    let f = Fixture::new(false);
    let shape = json!({"size": "plan", "name": "demo-work", "proposal": false, "problem": "P"});
    put_draft(&f, SESSION, json!({"size": "feature", "shape": shape}));

    let listed = drafts::list(&f.ctx, &ChatState::default());

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].size, KickoffSize::Feature);
}

#[test]
fn a_draft_file_without_a_size_is_skipped_and_left_in_place() {
    let f = Fixture::new(false);
    let mut stored = body(SESSION, json!({}));
    stored.as_object_mut().unwrap().remove("size");
    let bytes = serde_json::to_vec(&stored).unwrap();
    let path = put(&f, &format!("{SESSION}.json"), &bytes);

    assert!(sessions(&f).is_empty());
    assert!(path.exists());
}

/// The project root as a git repository whose `HEAD` holds `committed` and nothing else.
fn repository_with(f: &Fixture, committed: &str) {
    use crate::test_git::{git, TestRepo};
    let root = f.ctx.root();
    TestRepo::builder().no_seed().init_in(root);
    let path = root.join(committed);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "# committed\n").unwrap();
    git(root, &["add", "--", committed]);
    git(root, &["commit", "-q", "-m", "committed work"]);
}

#[test]
fn the_start_clears_a_crashed_draft_flag_so_a_committed_target_lands() {
    let f = Fixture::new(false);
    let committed = "doc/product/alpha/index.md";
    repository_with(&f, committed);
    let recent = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let patch = json!({"live": true, "target": committed, "updated_at": recent});
    let crashed = put_draft(&f, SESSION, patch);
    let patch = json!({"live": true, "target": "doc/product/beta/index.md", "updated_at": recent});
    let open = put_draft(&f, OTHER, patch);

    let mut before = sessions(&f);
    before.sort_unstable();
    assert_eq!(
        before,
        [SESSION, OTHER],
        "a stored live flag keeps a committed draft listed"
    );
    drafts::sweep(&f.ctx);

    let stored: Value = serde_json::from_slice(&fs::read(&open).unwrap()).unwrap();
    assert_eq!(stored["live"], false, "the flag is cleared on the file");
    assert_eq!(sessions(&f), [OTHER], "the committed target's draft lands");
    assert!(!crashed.exists(), "the landed draft's file goes");
}

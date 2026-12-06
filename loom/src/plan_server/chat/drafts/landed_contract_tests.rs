//! Contract of a kickoff draft whose work is committed: a feature draft whose session is not
//! running and whose document is committed at `HEAD` has landed, whatever its `finished` flag
//! says, and leaves the list with its file. A document that exists but is not committed, or a
//! draft whose session is live, stays listed. "Delete for good" never unlinks a committed document.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::super::tests::Fixture;
use super::super::ChatState;
use super::{list, remove_written};
use crate::test_git::{git, TestRepo};

const ALPHA: &str = "doc/product/alpha/index.md";
const BETA: &str = "doc/product/beta/index.md";
const GAMMA: &str = "doc/product/gamma/index.md";
const DRAFT: &str = "11111111-1111-4111-8111-111111111111";
const LIVE: &str = "22222222-2222-4222-8222-222222222222";
const DONE: &str = "33333333-3333-4333-8333-333333333333";

fn draft_file(f: &Fixture, session: &str) -> PathBuf {
    let dir = f.ctx.runtime().dir.join("kickoffs");
    dir.join(format!("{session}.json"))
}

/// A feature draft file as `drafts::create` and a later end leave it; `patch` replaces keys.
fn write_draft(f: &Fixture, session: &str, target: &str, patch: Value) -> PathBuf {
    let mut draft = json!({
        "session": session,
        "size": "feature",
        "finished": false,
        "started_at": "2026-11-04T10:47:11Z",
        "updated_at": "2026-11-04T10:50:00Z",
        "messages": ["first idea"],
        "shape": {"size": "feature", "name": "alpha", "proposal": false,
            "problem": "A problem", "decisions": [], "questions": [], "sections": []},
        "attachments": [],
        "target": target,
        "live": false
    });
    for (key, value) in patch.as_object().into_iter().flatten() {
        draft[key] = value.clone();
    }
    let path = draft_file(f, session);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, serde_json::to_vec_pretty(&draft).unwrap()).unwrap();
    path
}

fn write_document(root: &Path, relative: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, format!("# {relative}\n")).unwrap();
    path
}

/// The project root as a git repository whose `HEAD` holds exactly `committed`.
fn repository(root: &Path, committed: &[&str]) {
    TestRepo::builder().no_seed().init_in(root);
    write_document(root, "README.md");
    git(root, &["add", "--", "README.md"]);
    for path in committed {
        write_document(root, path);
        git(root, &["add", "--", path]);
    }
    git(root, &["commit", "-q", "-m", "committed work"]);
}

fn listed_sessions(f: &Fixture) -> Vec<String> {
    let listed = list(&f.ctx, &ChatState::default());
    let mut sessions: Vec<String> = listed.into_iter().map(|d| d.session).collect();
    sessions.sort_unstable();
    sessions
}

#[test]
fn a_committed_feature_draft_that_never_finished_has_landed() {
    let f = Fixture::new(false);
    repository(f.ctx.root(), &[ALPHA]);
    let file = write_draft(&f, DRAFT, ALPHA, json!({}));

    let sessions = listed_sessions(&f);

    assert!(
        !sessions.iter().any(|s| s == DRAFT),
        "a draft whose document is committed at HEAD is still listed: {sessions:?}"
    );
    assert!(!file.exists(), "the landed draft's file is not deleted");
}

#[test]
fn an_uncommitted_or_live_draft_stays_while_a_committed_one_lands() {
    let f = Fixture::new(false);
    let root = f.ctx.root().to_path_buf();
    repository(&root, &[BETA, GAMMA]);
    write_document(&root, ALPHA);
    write_draft(&f, DRAFT, ALPHA, json!({}));
    write_draft(&f, LIVE, BETA, json!({"live": true}));
    // The control: committed and not live, so it lands; the two above stay only on their merits.
    write_draft(&f, DONE, GAMMA, json!({}));

    let sessions = listed_sessions(&f);

    assert_eq!(
        sessions,
        [DRAFT, LIVE],
        "the uncommitted draft and the live draft stay; the committed one lands"
    );
}

#[test]
fn delete_for_good_refuses_a_committed_document() {
    let f = Fixture::new(false);
    let root = f.ctx.root().to_path_buf();
    repository(&root, &[ALPHA]);
    let document = root.join(ALPHA);
    let before = fs::read(&document).unwrap();

    let removed = remove_written(&root, ALPHA);

    let error = removed.expect_err("a committed document was deleted");
    assert!(error.contains("is committed"), "{error}");
    assert!(error.contains(ALPHA), "the refusal names the path: {error}");
    assert_eq!(
        fs::read(&document).ok(),
        Some(before),
        "the document changed"
    );
}

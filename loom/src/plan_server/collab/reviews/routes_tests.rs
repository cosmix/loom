use std::{
    fs,
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};

use serde_json::{json, Value};

use crate::plan_server::collab::{
    comments,
    doc_key::doc_key,
    reviews::{panel, records},
};
use crate::plan_server::hosted::access::FeatureRole::{Commenter, Editor};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::{author::Author, docs::LiveEvent};
use crate::plan_server::records::Records;
use crate::plan_server::tests::support::{
    get_as, json_body, post_as, post_as_in, serve_hosted_seeded, skip, status, WAIT,
};
use crate::plan_server::RunningServer;
use crate::planning::sections::normalized_hash;
use crate::test_git::{git, git_with_env, TestRepo};

const DOC: &str = "doc/product/alpha/section_01.md";
const REL: &str = "product/alpha/section_01.md";
const VISION: &str = "doc/product/alpha/index.md";
const METAPLAN: &str = "doc/plans/alpha/index.md";
const TEXT: &str = "# Scope\n\nThe proposed scope.\n";
const OWNER: &str = "owner";
const REVIEWER: &str = "reviewer";
const JSON: &str = "application/json";

fn fixture() -> RunningServer {
    serve_hosted_seeded(
        OWNER,
        &[(REVIEWER, Commenter), ("editor", Editor)],
        seed_repository,
    )
}

fn seed_repository(root: &Path) {
    fs::create_dir_all(root.join("doc/product/alpha")).unwrap();
    fs::write(
        root.join(VISION),
        "# Alpha\n\n## Specification sections\n\n| # | Section |\n| --- | --- |\n| 01 | Scope |\n",
    )
    .unwrap();
    fs::write(root.join(DOC), TEXT).unwrap();
    fs::create_dir_all(root.join("doc/plans/alpha")).unwrap();
    fs::write(
        root.join(METAPLAN),
        "# Engineering\n\n## 1. First (`PLAN-first.md`)\n\nCovers: section_01\n",
    )
    .unwrap();
    fs::write(
        root.join("doc/plans/alpha/PLAN-first.md"),
        "# First\n\nImplements: section_01\n",
    )
    .unwrap();
    TestRepo::builder().no_seed().init_in(root);
    git(root, &["config", "core.hooksPath", ".git/hooks"]);
    git(root, &["add", "--", "doc"]);
    // Branch versions win timestamp ties with live versions made in the same second.
    git_with_env(
        root,
        &["commit", "-m", "Seed fixture"],
        &[
            ("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z"),
            ("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z"),
        ],
    );
}

fn post(server: &RunningServer, who: &str, path: &str, value: Value) -> String {
    post_as(server, who, path, JSON, &value.to_string())
}

fn check(response: &str, expected: u16) -> Value {
    assert_eq!(status(response), expected, "{response}");
    json_body(response)
}

fn change_request(client_id: &str) -> Value {
    json!({ "doc_path": DOC, "verdict": "changes", "client_id": client_id })
}

fn counts(server: &RunningServer) -> (usize, usize) {
    let key = doc_key(Path::new(DOC));
    Records::of(&server.ctx)
        .unwrap()
        .read(|conn| {
            let answers = records::answers_of(conn, "alpha", &key)?;
            let threads = comments::records::threads_of(conn, "alpha", Some(&key))?;
            anyhow::Ok((answers.len(), threads.len()))
        })
        .unwrap()
}

fn pin(server: &RunningServer) -> String {
    panel::versions(&server.ctx)
        .unwrap()
        .pin_current(Path::new(REL), Author::Person(PersonId(REVIEWER.into())))
        .unwrap()
        .0
}

/// Rewrite DOC on disk and return once the server has versioned the rewrite. The `doc/`
/// watcher merges a disk change up to a walk interval later and its version worker then
/// publishes it; a version pinned before that is no longer the latest once they finish.
fn rewrite_settled(server: &RunningServer, text: &str) {
    let (published, receive) = mpsc::channel();
    let live = server.ctx.services().live().unwrap();
    live.events.subscribe(Box::new(move |event| {
        if let LiveEvent::VersionPublished { path } = event {
            let _ = published.send(path.clone());
        }
    }));
    fs::write(server.ctx.root().join(DOC), text).unwrap();
    let versions = panel::versions(&server.ctx).unwrap();
    let path = Path::new(REL);
    loop {
        let published = receive
            .recv_timeout(WAIT)
            .expect("the server versions the rewrite");
        if published != path {
            continue;
        }
        let latest = versions.latest(path).unwrap().unwrap();
        if versions.text_at(path, &latest).unwrap() == text {
            return;
        }
    }
}

fn approve(server: &RunningServer, version: &str, client_id: &str) -> String {
    post(
        server,
        REVIEWER,
        "/api/reviews/answer",
        json!({
            "doc_path": DOC, "verdict": "approve", "version": version, "client_id": client_id
        }),
    )
}

#[test]
#[serial_test::serial]
fn test_review_reads_refuse_roles_and_mismatched_features() {
    if skip("test_review_reads_refuse_roles_and_mismatched_features") {
        return;
    }
    let server = fixture();
    check(
        &get_as(
            &server,
            REVIEWER,
            &format!("/api/reviews?feature=alpha&doc={DOC}"),
        ),
        200,
    );
    check(
        &get_as(
            &server,
            OWNER,
            &format!("/api/reviews?feature=beta&doc={DOC}"),
        ),
        404,
    );
    check(
        &get_as(
            &server,
            OWNER,
            &format!("/api/reviews/settle-preview?feature=beta&doc={DOC}"),
        ),
        404,
    );
    check(
        &get_as(
            &server,
            "editor",
            &format!("/api/reviews/settle-preview?feature=alpha&doc={DOC}"),
        ),
        403,
    );
    check(
        &get_as(&server, REVIEWER, "/api/reviews/candidates?feature=alpha"),
        403,
    );
    check(
        &get_as(&server, OWNER, "/api/reviews/snapshot?version=missing"),
        404,
    );
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_review_writes_refuse_viewers_and_nonowners() {
    if skip("test_review_writes_refuse_viewers_and_nonowners") {
        return;
    }
    let server = fixture();
    assert_nonowner_cannot_manage_requests(&server);
    let response = post_as_in(
        &server,
        "viewer",
        &["other-team"],
        "/api/reviews/answer",
        JSON,
        &change_request("viewer").to_string(),
    );
    check(&response, 403);
    let response = post(
        &server,
        OWNER,
        "/api/reviews/request",
        json!({
            "doc_path": DOC, "reviewers": ["viewer"],
        }),
    );
    assert_eq!(
        check(&response, 400)["message"],
        "Reviewers need comment rights."
    );
    let settle_path = format!("/api/settle?path={REL}&hash={}", normalized_hash(TEXT));
    check(&post_as(&server, "editor", &settle_path, JSON, ""), 403);
    server.stop().unwrap();
}

fn assert_nonowner_cannot_manage_requests(server: &RunningServer) {
    check(
        &post(
            server,
            REVIEWER,
            "/api/reviews/request",
            json!({
                "doc_path": DOC, "reviewers": [REVIEWER],
            }),
        ),
        403,
    );
    check(
        &post(
            server,
            REVIEWER,
            "/api/reviews/withdraw",
            json!({
                "doc_path": DOC, "reviewer": REVIEWER,
            }),
        ),
        403,
    );
}

#[test]
#[serial_test::serial]
fn test_review_answer_validates_characters_and_deduplicates_change_requests() {
    if skip("test_review_answer_validates_characters_and_deduplicates_change_requests") {
        return;
    }
    let server = fixture();
    let mut body = change_request("retry");
    check(
        &post(&server, REVIEWER, "/api/reviews/answer", body.clone()),
        400,
    );
    body["body"] = json!("é".repeat(10_001));
    check(
        &post(&server, REVIEWER, "/api/reviews/answer", body.clone()),
        400,
    );
    body["body"] = json!("é".repeat(10_000));
    body["note"] = json!("é".repeat(1_001));
    check(
        &post(&server, REVIEWER, "/api/reviews/answer", body.clone()),
        400,
    );
    body["body"] = json!("é".repeat(33_000));
    check(
        &post(&server, REVIEWER, "/api/reviews/answer", body.clone()),
        413,
    );
    body["body"] = json!("é".repeat(10_000));
    body["note"] = json!("é".repeat(1_000));
    assert_eq!(counts(&server), (0, 0));
    let first = check(
        &post(&server, REVIEWER, "/api/reviews/answer", body.clone()),
        200,
    );
    let retry = check(&post(&server, REVIEWER, "/api/reviews/answer", body), 200);
    assert_eq!(first, retry);
    assert_eq!(
        first["reviewers"][0]["history"].as_array().unwrap().len(),
        1
    );
    assert_eq!(counts(&server), (1, 1));
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_snapshot_refuses_a_row_for_a_missing_feature() {
    if skip("test_snapshot_refuses_a_row_for_a_missing_feature") {
        return;
    }
    let server = fixture();
    let version = "a".repeat(40);
    let store = Records::of(&server.ctx).unwrap();
    store
        .write(|tx| {
            records::insert_snapshot(
                tx,
                &records::SnapshotRow {
                    version: version.clone(),
                    feature: "missing".into(),
                    doc_key: "path:doc/product/missing/index.md".into(),
                    doc_path: "doc/product/missing/index.md".into(),
                    settled_by: PersonId(OWNER.into()),
                    settled_at: "2026-12-05T10:00:00Z".into(),
                    reviewers_json: "[]".into(),
                    open_threads: 0,
                },
            )
        })
        .unwrap();
    let response = get_as(
        &server,
        OWNER,
        &format!("/api/reviews/snapshot?version={version}&feature=alpha",),
    );
    check(&response, 404);
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_review_preview_and_settle_share_the_live_version_store() {
    if skip("test_review_preview_and_settle_share_the_live_version_store") {
        return;
    }
    let server = fixture();
    let version = pin(&server);
    check(&approve(&server, &version, "approved"), 200);
    let deadline = Instant::now() + Duration::from_secs(10);
    let preview = get_as(
        &server,
        OWNER,
        &format!("/api/reviews/settle-preview?feature=alpha&doc={DOC}"),
    );
    assert_eq!(check(&preview, 200)["reviewers"][0]["state"], "approved");
    let response = post_as(
        &server,
        OWNER,
        &format!(
            "/api/settle?path={REL}&hash={}&confirm=1",
            normalized_hash(TEXT),
        ),
        JSON,
        "",
    );
    check(&response, 200);
    assert!(
        Instant::now() < deadline,
        "preview and settle exceeded ten seconds"
    );
    let store = Records::of(&server.ctx).unwrap();
    let settled: String = store
        .read(|conn| {
            conn.query_row(
                "SELECT version FROM settle_snapshots WHERE feature = ?1 AND doc_key = ?2",
                rusqlite::params!["alpha", doc_key(Path::new(DOC))],
                |row| row.get(0),
            )
        })
        .unwrap();
    let snapshot = get_as(
        &server,
        "viewer",
        &format!("/api/reviews/snapshot?version={settled}"),
    );
    assert_eq!(check(&snapshot, 200)["reviewers"][0]["state"], "approved");
    assert_eq!(counts(&server), (1, 0));
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_approve_refuses_a_version_that_is_no_longer_current() {
    if skip("test_approve_refuses_a_version_that_is_no_longer_current") {
        return;
    }
    let server = fixture();
    let earlier = pin(&server);
    check(&approve(&server, &earlier, "initial"), 200);
    rewrite_settled(&server, "# Revised scope\n");
    let latest = pin(&server);
    assert_ne!(earlier, latest);
    let refused = approve(&server, &earlier, "old");
    assert_eq!(
        check(&refused, 409)["message"],
        "The document changed again."
    );
    assert_eq!(counts(&server), (1, 0));
    let panel = check(&approve(&server, &latest, "current"), 200);
    let history = panel["reviewers"][0]["history"].as_array().unwrap();
    assert_eq!(history[0]["version"], latest);
    assert_eq!(history[1]["version"], earlier);
    assert_eq!(counts(&server), (2, 0));
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_review_request_can_be_withdrawn_after_an_unrequested_answer() {
    if skip("test_review_request_can_be_withdrawn_after_an_unrequested_answer") {
        return;
    }
    let server = fixture();
    check(&approve(&server, &pin(&server), "approved"), 200);
    let response = post(
        &server,
        OWNER,
        "/api/reviews/request",
        json!({
            "doc_path": DOC, "reviewers": [REVIEWER],
        }),
    );
    let requested = check(&response, 200);
    assert_eq!(requested["reviewers"][0]["requested_by"]["id"], OWNER);
    let response = post(
        &server,
        OWNER,
        "/api/reviews/withdraw",
        json!({
            "doc_path": DOC, "reviewer": REVIEWER,
        }),
    );
    let withdrawn = check(&response, 200);
    assert_eq!(withdrawn["reviewers"][0]["state"], "withdrawn");
    assert_eq!(
        withdrawn["reviewers"][0]["history"][0]["verdict"],
        "approve"
    );
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_settle_preview_supports_vision_and_metaplan_without_review_requests() {
    if skip("test_settle_preview_supports_vision_and_metaplan_without_review_requests") {
        return;
    }
    let server = fixture();
    let store = Records::of(&server.ctx).unwrap();
    for doc in [VISION, METAPLAN] {
        store
            .write(|tx| {
                comments::threads::insert_change_request(
                    tx,
                    "alpha",
                    &doc_key(Path::new(doc)),
                    doc,
                    &PersonId(REVIEWER.into()),
                    "Open discussion",
                    "2026-12-05T10:00:00Z",
                )
            })
            .unwrap();
        let response = get_as(
            &server,
            OWNER,
            &format!("/api/reviews/settle-preview?feature=alpha&doc={doc}"),
        );
        let preview = check(&response, 200);
        assert_eq!(preview["reviewers"], json!([]));
        assert_eq!(preview["open_threads"], 1);
        assert!(!preview["warnings"].as_array().unwrap().is_empty());
        check(
            &post(
                &server,
                OWNER,
                "/api/reviews/request",
                json!({
                    "doc_path": doc, "reviewers": [REVIEWER],
                }),
            ),
            404,
        );
    }
    server.stop().unwrap();
}

#[path = "commit_routes_tests.rs"]
mod commits;
#[path = "version_push_tests.rs"]
mod version_push;

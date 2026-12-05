use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use super::super::records;
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::author::Author;
use crate::plan_server::records::Records;
use crate::plan_server::tests::support::{
    get_as, json_body, post_as, project, serve_hosted, skip, status,
};
use crate::plan_server::RunningServer;
use crate::planning::project::Project;
use crate::test_git::TestRepo;

const VISION: &str = "doc/product/alpha/index.md";
const SECTION: &str = "doc/product/alpha/section_01.md";
const SEEN: &str = "/api/seen?feature=alpha";
const INBOX: &str = "/api/inbox";

fn server(vision: &str) -> RunningServer {
    let root = project();
    fs::create_dir_all(root.path().join("doc/product/alpha")).unwrap();
    fs::write(root.path().join(VISION), vision).unwrap();
    TestRepo::builder().no_seed().init_in(root.path());
    let mut config = HostedConfig::for_tests(root.path().into());
    config.runtime_dir = Some(root.path().join("runtime"));
    config.inbox_read_period = Duration::from_secs(7 * 86_400);
    let server = serve_hosted(config);
    server.ctx.services().keep(Arc::new(root));
    server
}

fn check(response: String, expected: u16) -> Value {
    assert_eq!(status(&response), expected, "{response}");
    json_body(&response)
}

fn get(server: &RunningServer, who: &str, path: &str) -> Value {
    check(get_as(server, who, path), 200)
}

fn post(server: &RunningServer, who: &str, path: &str, body: Value, expected: u16) -> Value {
    check(
        post_as(server, who, path, "application/json", &body.to_string()),
        expected,
    )
}

fn refresh(server: &RunningServer) {
    *server.ctx.project_mut() = Project::load(server.ctx.root()).unwrap();
}

fn write_version(server: &RunningServer, path: &str, text: &str) -> String {
    fs::write(server.ctx.root().join(path), text).unwrap();
    refresh(server);
    let live = server.ctx.services().live().unwrap();
    live.versions
        .get()
        .unwrap()
        .pin_current(
            Path::new(path.strip_prefix("doc/").unwrap()),
            Author::Repository,
        )
        .unwrap()
        .0
}

fn baseline(server: &RunningServer, who: &str) -> Vec<records::SeenRow> {
    Records::of(&server.ctx)
        .unwrap()
        .read(|conn| records::seen(conn, &PersonId(who.into()), "alpha"))
        .unwrap()
}

#[test]
#[serial_test::serial]
fn test_open_empty_feature_before_first_document() {
    if skip("test_open_empty_feature_before_first_document") {
        return;
    }
    // Discovery needs a document to identify a feature. This vision exceeds
    // the version store's size limit, so the feature starts without versions.
    let server = server(&format!("# Alpha\n\n{}", "x".repeat(MAX_EDIT_BYTES)));
    assert_eq!(get(&server, "ada", SEEN), json!({"changed":[]}));
    assert!(Records::of(&server.ctx)
        .unwrap()
        .read(|conn| records::has_opened(conn, &PersonId("ada".into()), "alpha"))
        .unwrap());
    assert!(baseline(&server, "ada").is_empty());

    fs::write(server.ctx.root().join(SECTION), "# First section\n").unwrap();
    refresh(&server);
    let response = get(&server, "ada", SEEN);
    let changes = response["changed"].as_array().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["doc_key"], format!("path:{SECTION}"));
    assert_eq!(changes[0]["doc_path"], SECTION);
    assert!(changes[0]["from"].is_null());
    assert!(changes[0]["to"].is_string());
    assert!(baseline(&server, "ada").is_empty());
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_open_again_keeps_first_baseline() {
    if skip("test_open_again_keeps_first_baseline") {
        return;
    }
    let server = server("# Alpha\n");
    assert_eq!(get(&server, "ada", SEEN), json!({"changed":[]}));
    let before = baseline(&server, "ada");
    assert_eq!(before.len(), 1);
    let to = write_version(&server, VISION, "# Revised alpha\n");
    let changed = json!({"changed":[{
        "doc_key": format!("path:{VISION}"), "doc_path": VISION, "from": before[0].version, "to": to
    }]});
    assert_eq!(get(&server, "ada", SEEN), changed);
    assert_eq!(get(&server, "ada", SEEN), changed);
    assert_eq!(baseline(&server, "ada"), before);
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_mark_seen_older_version_for_current_person() {
    if skip("test_mark_seen_older_version_for_current_person") {
        return;
    }
    let server = server("# Alpha\n");
    get(&server, "ada", SEEN);
    get(&server, "bea", SEEN);
    let bea = baseline(&server, "bea");
    let old = write_version(&server, VISION, "# Comparison showed this\n");
    let latest = write_version(&server, VISION, "# A later edit\n");
    let input = |doc_path: &str| json!({"feature":"alpha","doc_path":doc_path,"version":old});
    assert_eq!(
        post(&server, "ada", "/api/seen", input(VISION), 200),
        json!({"ok":true})
    );
    assert_eq!(baseline(&server, "bea"), bea);
    assert_eq!(baseline(&server, "ada")[0].version, old);
    assert_eq!(get(&server, "ada", SEEN)["changed"][0]["from"], old);
    assert_eq!(get(&server, "ada", SEEN)["changed"][0]["to"], latest);

    write_version(&server, SECTION, "# Other document\n");
    post(&server, "ada", "/api/seen", input(SECTION), 404);
    post(
        &server,
        "ada",
        "/api/seen",
        input("doc/product/alpha/../alpha/index.md"),
        404,
    );
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_open_unknown_feature_returns_not_found() {
    if skip("test_open_unknown_feature_returns_not_found") {
        return;
    }
    let server = server("# Alpha\n");
    check(get_as(&server, "ada", "/api/seen?feature=missing"), 404);
    post(
        &server,
        "ada",
        "/api/seen/all?feature=missing",
        json!({}),
        404,
    );
    post(
        &server,
        "ada",
        "/api/seen",
        json!({"feature":"missing","doc_path":VISION,"version":null}),
        404,
    );
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_mark_removed_seen_then_mark_all_current() {
    if skip("test_mark_removed_seen_then_mark_all_current") {
        return;
    }
    let server = server("# Alpha\n");
    let section = write_version(&server, SECTION, "# An old section\n");
    get(&server, "ada", SEEN);
    let removal = json!({"feature":"alpha","doc_path":SECTION,"version":null});
    post(&server, "ada", "/api/seen", removal.clone(), 400);
    fs::remove_file(server.ctx.root().join(SECTION)).unwrap();
    refresh(&server);
    assert_eq!(
        get(&server, "ada", SEEN)["changed"],
        json!([{
            "doc_key": format!("path:{SECTION}"), "doc_path": SECTION, "from": section, "to": null
        }])
    );
    post(&server, "ada", "/api/seen", removal, 200);
    assert_eq!(get(&server, "ada", SEEN), json!({"changed":[]}));

    write_version(&server, SECTION, "# Restored section\n");
    post(
        &server,
        "ada",
        "/api/seen/all?feature=alpha",
        json!({}),
        200,
    );
    fs::remove_file(server.ctx.root().join(SECTION)).unwrap();
    fs::write(server.ctx.root().join(VISION), "# Unpinned revision\n").unwrap();
    refresh(&server);
    post(
        &server,
        "ada",
        "/api/seen/all?feature=alpha",
        json!({}),
        200,
    );
    assert_eq!(baseline(&server, "ada").len(), 1);
    assert_eq!(get(&server, "ada", SEEN), json!({"changed":[]}));
    server.stop().unwrap();
}

fn role_item(server: &RunningServer, who: &str) {
    Records::of(&server.ctx)
        .unwrap()
        .write(|tx| {
            tx.execute(
                "INSERT INTO role_log (feature, actor_id, subject_kind, subject, kind, role, at)
             VALUES ('alpha', 'owner', 'person', ?1, 'granted', 'editor', ?2)",
                rusqlite::params![who, chrono::Utc::now().to_rfc3339()],
            )
        })
        .unwrap();
}

#[test]
#[serial_test::serial]
fn test_mark_unread_reopens_only_current_persons_item() {
    if skip("test_mark_unread_reopens_only_current_persons_item") {
        return;
    }
    let server = server("# Alpha\n");
    role_item(&server, "ada");
    role_item(&server, "bea");
    let inbox = get(&server, "ada", INBOX);
    assert_eq!(inbox["read_period_days"], 7);
    assert_eq!(inbox["summary"]["unread"], 1);
    let key = &inbox["items"][0]["key"];
    assert_eq!(inbox["items"][0]["feature_name"], "Alpha");

    post(
        &server,
        "ada",
        "/api/inbox/read",
        json!({"keys":[key, "mention:chat:made-up"], "read":true}),
        200,
    );
    assert_eq!(get(&server, "ada", INBOX)["summary"]["unread"], 0);
    assert_eq!(get(&server, "bea", INBOX)["summary"]["unread"], 1);
    let db = Records::of(&server.ctx).unwrap();
    assert_eq!(
        db.read(|conn| records::reads(conn, &PersonId("ada".into())))
            .unwrap()
            .len(),
        1
    );
    post(
        &server,
        "ada",
        "/api/inbox/read",
        json!({"keys":[key], "read":false}),
        200,
    );
    assert_eq!(get(&server, "ada", INBOX)["summary"]["unread"], 1);
    post(&server, "ada", "/api/inbox/read-all", json!({}), 200);
    assert_eq!(get(&server, "ada", INBOX)["summary"]["unread"], 0);
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_list_hides_items_until_missing_feature_returns() {
    if skip("test_list_hides_items_until_missing_feature_returns") {
        return;
    }
    let server = server("# Alpha\n");
    role_item(&server, "ada");
    let before = get(&server, "ada", INBOX);
    assert_eq!(before["summary"]["unread"], 1);
    fs::remove_file(server.ctx.root().join(VISION)).unwrap();
    refresh(&server);
    let missing = get(&server, "ada", INBOX);
    assert_eq!(missing["items"], json!([]));
    assert_eq!(missing["summary"]["unread"], 0);
    post(&server, "ada", "/api/inbox/read-all", json!({}), 200);

    fs::write(server.ctx.root().join(VISION), "# Alpha\n").unwrap();
    refresh(&server);
    assert_eq!(get(&server, "ada", INBOX), before);
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_list_caps_items_to_the_newest_and_counts_the_whole_list() {
    if skip("test_list_caps_items_to_the_newest_and_counts_the_whole_list") {
        return;
    }
    let server = server("# Alpha\n");
    Records::of(&server.ctx)
        .unwrap()
        .write(|tx| {
            for n in 0..205 {
                let id = format!("t{n}");
                let at = format!("2026-12-05T10:{:02}:{:02}Z", n / 60, n % 60);
                tx.execute(
                    "INSERT INTO comment_threads (id, feature, doc_key, doc_path, kind, placement,
                        state, created_by, created_at, last_activity_at)
                     VALUES (?1, 'alpha', 'path:doc/product/alpha/index.md',
                        'doc/product/alpha/index.md', 'passage', 'anchored', 'open', 'bea', ?2, ?2)",
                    rusqlite::params![id, at],
                )?;
                tx.execute(
                    "INSERT INTO comments (id, thread, feature, author, body, mentions_json,
                        created_at) VALUES (?1, ?1, 'alpha', 'bea', ?1, '[\"ada\"]', ?2)",
                    rusqlite::params![id, at],
                )?;
            }
            Ok::<_, rusqlite::Error>(())
        })
        .unwrap();
    let inbox = get(&server, "ada", INBOX);
    let items = inbox["items"].as_array().unwrap();
    assert_eq!(items.len(), 200);
    assert_eq!(inbox["total"], 205);
    assert_eq!(items[0]["excerpt"], "t204");
    assert_eq!(items[199]["excerpt"], "t5");
    assert_eq!(inbox["summary"]["unread"], 205);
    assert_eq!(
        inbox["summary"]["per_feature"],
        json!([{"feature": "alpha", "unread": 205}])
    );
    server.stop().unwrap();
}

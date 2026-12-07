//! Contracts of stage membership-and-roles over real loopback sockets and the records store:
//! `creation-needs-owner-level`, `first-sign-in-becomes-superowner`, `superowners-setting-read`,
//! `last-superowner-cannot-step-down`, `nobody-lowers-another-owner`,
//! `grant-applies-at-first-sign-in`, `lowering-pushed-to-person`,
//! `missing-feature-hidden-then-returns`, `new-feature-under-old-name-inherits-nothing`,
//! `restored-feature-keeps-its-roles`, `pending-grant-claimed-after-install`,
//! `membership-hooks-see-committed-change` and `unowned-feature-run-by-superowners`.
//!
//! The fixture repository holds the features `alpha` and `beta`, each with a vision. A feature
//! leaves the checkout when its directory under `doc/product` is removed; the running watcher
//! delivers the batch, so a test waits for its visible effect instead of calling the hook.

use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use chrono::Utc;
use rusqlite::types::Value as SqlValue;
use serde_json::{json, Value};
use tempfile::TempDir;
use tungstenite::Message;

use super::creation::record_pending;
use super::levels::{on_level_change, LevelChange};
use super::{on_change, MembershipChange, MembershipChangeKind, RoleSubject};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::launch::start_hosted;
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::people::upsert_person;
use crate::plan_server::records::{schema, Records};
use crate::plan_server::tests::support::{
    connect_ws_as, cookie_header, get, get_as, json_body, post_as, post_json as post_with_cookie,
    read_until, serve_hosted, serve_hosted_with, skip, status, Socket,
};
use crate::plan_server::RunningServer;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under, server_runtime_paths};
use crate::test_git::{git, TestRepo};

const VISION: &str = "product/alpha/index.md";
const BETA_VISION: &str = "product/beta/index.md";
/// Longest a test waits for the watcher's batch or for a pushed frame.
const PATIENCE: Duration = Duration::from_secs(20);

// ---- fixture ----------------------------------------------------------------------------

fn vision_text(name: &str) -> String {
    format!("# {name}\n\nThe {name} sentinel sentence.\n")
}

fn write_visions(root: &Path) {
    for name in ["alpha", "beta"] {
        let dir = root.join("doc/product").join(name);
        std::fs::create_dir_all(&dir).expect("create the feature directory");
        std::fs::write(dir.join("index.md"), vision_text(name)).expect("write the vision");
    }
}

/// A git repository holding `alpha` and `beta`. `beta` is always committed; `alpha` only when
/// `commit_alpha` (a feature created in the planner arrives uncommitted).
fn fixture_repo(commit_alpha: bool) -> TempDir {
    let repo = tempfile::tempdir().expect("create the fixture repository");
    write_visions(repo.path());
    TestRepo::builder().no_seed().init_in(repo.path());
    let tracked = if commit_alpha {
        "doc"
    } else {
        "doc/product/beta"
    };
    git(repo.path(), &["add", "--", tracked]);
    git(repo.path(), &["commit", "-q", "-m", "fixture features"]);
    repo
}

fn config_for(repo: &Path, superowner: Option<&str>) -> HostedConfig {
    let mut config = HostedConfig::for_tests(repo.to_path_buf());
    config.superowners = superowner.map(str::to_owned).into_iter().collect();
    config
}

fn serve_fixture(commit_alpha: bool, superowner: Option<&str>) -> (TempDir, RunningServer) {
    let repo = fixture_repo(commit_alpha);
    let server = serve_hosted(config_for(repo.path(), superowner));
    (repo, server)
}

fn stop(server: RunningServer) {
    let drains = server.ctx.shutdown().begin(|_| {});
    server.stop_when_drained(drains).expect("stop the server");
}

// ---- requests ---------------------------------------------------------------------------

fn post_json(server: &RunningServer, person: &str, path: &str, body: &Value) -> String {
    post_as(server, person, path, "application/json", &body.to_string())
}

fn error_of(response: &str) -> String {
    json_body(response)["error"]
        .as_str()
        .unwrap_or_else(|| panic!("no error in {response}"))
        .to_owned()
}

fn hosted_info(server: &RunningServer, person: &str) -> Value {
    let response = get_as(server, person, "/api/server");
    assert_eq!(
        status(&response),
        200,
        "{person} on /api/server: {response}"
    );
    json_body(&response)["hosted"].clone()
}

fn level_of(server: &RunningServer, person: &str) -> Option<String> {
    hosted_info(server, person)["level"]
        .as_str()
        .map(str::to_owned)
}

fn may_create(server: &RunningServer, person: &str) -> bool {
    hosted_info(server, person)["may_create"] == json!(true)
}

fn features_of(server: &RunningServer, person: &str) -> Vec<Value> {
    let response = get_as(server, person, "/api/features");
    assert_eq!(
        status(&response),
        200,
        "{person} on /api/features: {response}"
    );
    json_body(&response)["features"]
        .as_array()
        .expect("a features array")
        .clone()
}

fn lists(server: &RunningServer, person: &str, feature: &str) -> bool {
    features_of(server, person)
        .iter()
        .any(|entry| entry["name"] == feature)
}

fn role_in_list(server: &RunningServer, person: &str, feature: &str) -> Option<String> {
    let features = features_of(server, person);
    let entry = features.iter().find(|entry| entry["name"] == feature)?;
    entry["role"].as_str().map(str::to_owned)
}

fn set_level(server: &RunningServer, actor: &str, person: &str, level: &str) -> String {
    let body = json!({ "person": person, "level": level });
    post_json(server, actor, "/api/levels/set", &body)
}

fn set_role(server: &RunningServer, actor: &str, feature: &str, who: &str, role: &str) -> String {
    let body = json!({ "feature": feature, "who": who, "role": role });
    post_json(server, actor, "/api/roles/set", &body)
}

fn grant(server: &RunningServer, actor: &str, feature: &str, who: &str, role: &str) {
    let response = set_role(server, actor, feature, who, role);
    assert_eq!(
        status(&response),
        200,
        "{actor} grants {who} {role}: {response}"
    );
}

/// Read `rel` as `person` for its hash, then save `text` over it.
fn save_as(server: &RunningServer, person: &str, rel: &str, text: &str) -> String {
    let doc = get_as(server, person, &format!("/api/doc?path={rel}"));
    assert_eq!(status(&doc), 200, "{person} reads {rel}: {doc}");
    let hash = json_body(&doc)["hash"].as_str().expect("a hash").to_owned();
    let path = format!("/api/save?path={rel}&hash={hash}");
    post_as(server, person, &path, "text/plain; charset=utf-8", text)
}

// ---- records ----------------------------------------------------------------------------

fn cell(value: SqlValue) -> String {
    match value {
        SqlValue::Null => "NULL".to_owned(),
        SqlValue::Integer(number) => number.to_string(),
        SqlValue::Real(number) => number.to_string(),
        SqlValue::Text(text) => text,
        SqlValue::Blob(_) => "<blob>".to_owned(),
    }
}

/// Every row of `sql` as text cells, NULL as "NULL".
fn query_rows(records: &Records, sql: &str, args: &[&str]) -> Vec<Vec<String>> {
    records
        .read(|conn| {
            let mut statement = conn.prepare(sql)?;
            let width = statement.column_count();
            let rows = statement.query_map(rusqlite::params_from_iter(args.iter()), |row| {
                (0..width)
                    .map(|index| row.get::<_, SqlValue>(index).map(cell))
                    .collect::<rusqlite::Result<Vec<_>>>()
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        })
        .expect("read the records")
}

fn rows(server: &RunningServer, sql: &str) -> Vec<Vec<String>> {
    let records = Records::of(&server.ctx).expect("a hosted planner has records");
    query_rows(&records, sql, &[])
}

fn role_log(server: &RunningServer, feature: &str) -> Vec<Vec<String>> {
    rows(
        server,
        &format!(
            "SELECT kind, subject_kind, subject, actor_id, role, IFNULL(invitee, 'NULL'), at \
             FROM role_log WHERE feature = '{feature}' ORDER BY id"
        ),
    )
}

fn grants_on(server: &RunningServer, feature: &str) -> Vec<Vec<String>> {
    rows(
        server,
        &format!(
            "SELECT person_id, role FROM role_grants WHERE feature = '{feature}' \
             ORDER BY person_id"
        ),
    )
}

fn pending_creations(server: &RunningServer) -> Vec<Vec<String>> {
    rows(server, "SELECT feature, person_id FROM pending_creations")
}

fn person_id(text: &str) -> PersonId {
    PersonId(text.to_owned())
}

fn wait_until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        if ready() {
            return;
        }
        sleep(Duration::from_millis(100));
    }
    panic!("timed out waiting for {what}");
}

/// ada (superowner) signs in, bo signs in and ada makes him an editor of alpha.
fn serve_with_bo_editor(commit_alpha: bool) -> (TempDir, RunningServer) {
    let (repo, server) = serve_fixture(commit_alpha, Some("ada"));
    assert_eq!(level_of(&server, "ada").as_deref(), Some("superowner"));
    assert!(lists(&server, "bo", "alpha"));
    grant(&server, "ada", "alpha", "bo", "editor");
    assert_eq!(
        role_in_list(&server, "bo", "alpha").as_deref(),
        Some("editor")
    );
    (repo, server)
}

fn remove_alpha(repo: &Path, server: &RunningServer) {
    std::fs::remove_dir_all(repo.join("doc/product/alpha")).expect("remove alpha");
    wait_until("alpha to leave the feature list", || {
        !lists(server, "bo", "alpha")
    });
}

// ---- levels -----------------------------------------------------------------------------

#[test]
fn creation_needs_owner_level() {
    if skip("creation_needs_owner_level") {
        return;
    }
    let (_repo, server) = serve_fixture(false, Some("ada"));
    assert!(may_create(&server, "ada"), "a superowner may create");
    assert!(!may_create(&server, "bo"), "a person with no level may not");

    let raised = set_level(&server, "ada", "bo", "owner");
    assert_eq!(status(&raised), 200, "{raised}");
    assert!(may_create(&server, "bo"), "an owner may create");

    let taken = record_pending(&server.ctx, &person_id("bo"), "alpha", "k1");
    assert!(taken.is_err(), "alpha already exists: {taken:?}");
    let rows_for_alpha = rows(
        &server,
        "SELECT * FROM pending_creations WHERE feature = 'alpha'",
    );
    assert!(
        rows_for_alpha.is_empty(),
        "a refused name left {rows_for_alpha:?}"
    );

    record_pending(&server.ctx, &person_id("ada"), "gamma", "k2").expect("a free name");
    assert_eq!(pending_creations(&server), vec![vec!["gamma", "ada"]]);
    stop(server);
}

#[test]
fn first_sign_in_becomes_superowner() {
    if skip("first_sign_in_becomes_superowner") {
        return;
    }
    let repo = fixture_repo(false);
    let server = serve_hosted(config_for(repo.path(), None));
    assert_eq!(level_of(&server, "ada").as_deref(), Some("superowner"));
    assert_eq!(
        level_of(&server, "bo"),
        None,
        "only the first person is raised"
    );
    stop(server);

    let server = serve_hosted(config_for(repo.path(), None));
    assert_eq!(
        level_of(&server, "cy"),
        None,
        "a later first-time person after a restart"
    );
    assert_eq!(level_of(&server, "ada").as_deref(), Some("superowner"));
    assert_eq!(level_of(&server, "bo"), None);
    stop(server);
}

#[test]
fn superowners_setting_read() {
    if skip("superowners_setting_read") {
        return;
    }
    let (_repo, server) = serve_fixture(false, Some("Bo@Example.com"));
    assert_eq!(
        level_of(&server, "ada"),
        None,
        "the setting stops the first sign-in raise"
    );
    assert_eq!(
        level_of(&server, "bo").as_deref(),
        Some("superowner"),
        "an email entry matches ignoring case"
    );

    let refused = set_level(&server, "bo", "bo", "none");
    assert_eq!(status(&refused), 409, "{refused}");
    assert_eq!(error_of(&refused), "configured_superowner", "{refused}");
    assert_eq!(level_of(&server, "bo").as_deref(), Some("superowner"));
    stop(server);
}

#[test]
fn last_superowner_cannot_step_down() {
    if skip("last_superowner_cannot_step_down") {
        return;
    }
    let (_repo, server) = serve_fixture(false, None);
    assert_eq!(level_of(&server, "ada").as_deref(), Some("superowner"));
    assert_eq!(level_of(&server, "bo"), None);

    let last = set_level(&server, "ada", "ada", "owner");
    assert_eq!(status(&last), 409, "{last}");
    assert_eq!(error_of(&last), "last_superowner", "{last}");

    let raised = set_level(&server, "ada", "bo", "superowner");
    assert_eq!(status(&raised), 200, "{raised}");
    let lowered = set_level(&server, "bo", "ada", "owner");
    assert_eq!(status(&lowered), 403, "{lowered}");
    assert_eq!(error_of(&lowered), "superowner_protected", "{lowered}");
    assert_eq!(level_of(&server, "ada").as_deref(), Some("superowner"));

    let stepped = set_level(&server, "ada", "ada", "owner");
    assert_eq!(status(&stepped), 200, "{stepped}");
    assert_eq!(level_of(&server, "ada").as_deref(), Some("owner"));
    assert_eq!(level_of(&server, "bo").as_deref(), Some("superowner"));
    stop(server);
}

// ---- roles ------------------------------------------------------------------------------

#[test]
fn nobody_lowers_another_owner() {
    if skip("nobody_lowers_another_owner") {
        return;
    }
    let server = serve_hosted_with(
        "ada",
        &[("bo", FeatureRole::Owner), ("cy", FeatureRole::Owner)],
    );
    for actor in ["bo", "ada"] {
        let refused = set_role(&server, actor, "alpha", "cy", "viewer");
        assert_eq!(status(&refused), 403, "{actor} lowers cy: {refused}");
        assert_eq!(error_of(&refused), "owner_protected", "{actor}: {refused}");
    }
    assert_eq!(
        grants_on(&server, "alpha"),
        vec![vec!["bo", "owner"], vec!["cy", "owner"]],
        "a refused change wrote nothing"
    );

    for person in ["cy", "bo"] {
        let own = set_role(&server, person, "alpha", person, "viewer");
        assert_eq!(status(&own), 200, "{person} lowers themself: {own}");
    }
    assert!(
        grants_on(&server, "alpha").is_empty(),
        "alpha keeps no owner grant"
    );

    let saved = save_as(&server, "ada", VISION, "# Alpha\n\nEdited by ada.\n");
    assert_eq!(
        status(&saved),
        200,
        "a superowner runs an unowned feature: {saved}"
    );
    let granted = set_role(&server, "ada", "alpha", "dee", "owner");
    assert_eq!(status(&granted), 200, "{granted}");
    stop(server);
}

#[test]
fn grant_applies_at_first_sign_in() {
    if skip("grant_applies_at_first_sign_in") {
        return;
    }
    let (_repo, server) = serve_fixture(false, Some("ada"));
    assert_eq!(level_of(&server, "ada").as_deref(), Some("superowner"));
    grant(&server, "ada", "alpha", "Bo@Example.com", "editor");
    let pending = role_log(&server, "alpha");
    assert_eq!(
        pending.len(),
        1,
        "one log row for the pending grant: {pending:?}"
    );
    let original_at = pending[0][6].clone();

    assert_eq!(
        role_in_list(&server, "bo", "alpha").as_deref(),
        Some("editor")
    );
    assert_eq!(
        role_log(&server, "alpha"),
        vec![vec![
            "granted".to_owned(),
            "person".to_owned(),
            "bo".to_owned(),
            "ada".to_owned(),
            "editor".to_owned(),
            "bo@example.com".to_owned(),
            original_at,
        ]],
        "the claim updates the grant's row in place"
    );
    stop(server);
}

// ---- pushes -----------------------------------------------------------------------------

/// Text frames (as JSON) read until one of type `kind` arrives or `window` passes, and
/// whether it arrived.
fn frames_until(socket: &mut Socket, kind: &str, window: Duration) -> (Vec<Value>, bool) {
    socket
        .get_mut()
        .set_read_timeout(Some(Duration::from_millis(100)))
        .expect("short read timeout");
    let deadline = Instant::now() + window;
    let mut frames = Vec::new();
    while Instant::now() < deadline {
        match socket.read() {
            Ok(Message::Text(text)) => {
                let frame: Value = serde_json::from_str(text.as_str()).expect("JSON frame");
                let found = frame["type"] == kind;
                frames.push(frame);
                if found {
                    return (frames, true);
                }
            }
            Ok(Message::Close(_)) | Err(tungstenite::Error::ConnectionClosed) => break,
            Ok(_) | Err(tungstenite::Error::Io(_)) => {}
            Err(other) => panic!("reading frames: {other}"),
        }
    }
    (frames, false)
}

fn frame_of<'a>(frames: &'a [Value], kind: &str) -> Option<&'a Value> {
    frames.iter().find(|frame| frame["type"] == kind)
}

#[test]
fn lowering_pushed_to_person() {
    if skip("lowering_pushed_to_person") {
        return;
    }
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let mut ada = connect_ws_as(&server, "ada");
    let mut bo = connect_ws_as(&server, "bo");
    // The upgrade answers before the hub registers the tab; `hello` is written after it, and a
    // browser reloads its roles on `hello`, so a change committed before then is not pushed.
    read_until(&mut ada, "hello");
    read_until(&mut bo, "hello");

    let lowered = set_role(&server, "ada", "alpha", "bo", "viewer");
    assert_eq!(status(&lowered), 200, "{lowered}");

    let (bo_frames, pushed) = frames_until(&mut bo, "membership_changed", Duration::from_secs(5));
    assert!(pushed, "bo received no membership_changed: {bo_frames:?}");
    let frame = frame_of(&bo_frames, "membership_changed").expect("the frame");
    assert_eq!(
        (&frame["feature"], &frame["role"]),
        (&json!("alpha"), &json!("viewer"))
    );

    let (mut ada_frames, listed) =
        frames_until(&mut ada, "members_changed", Duration::from_secs(5));
    assert!(listed, "ada received no members_changed: {ada_frames:?}");
    assert_eq!(
        frame_of(&ada_frames, "members_changed").expect("the frame")["feature"],
        "alpha"
    );
    ada_frames.extend(frames_until(&mut ada, "membership_changed", Duration::from_secs(1)).0);
    assert!(
        frame_of(&ada_frames, "membership_changed").is_none(),
        "the role frame went to someone but bo: {ada_frames:?}"
    );

    let save = save_as(&server, "bo", VISION, "# Alpha\n\nbo is a viewer now.\n");
    assert_eq!(status(&save), 403, "{save}");
    assert_eq!(error_of(&save), "forbidden_role", "{save}");
    let read = get_as(&server, "bo", &format!("/api/doc?path={VISION}"));
    assert_eq!(status(&read), 200, "a viewer still reads: {read}");
    stop(server);
}

// ---- features that leave and return -----------------------------------------------------

#[test]
fn missing_feature_hidden_then_returns() {
    if skip("missing_feature_hidden_then_returns") {
        return;
    }
    let (repo, server) = serve_with_bo_editor(false);
    remove_alpha(repo.path(), &server);
    let doc = get_as(&server, "bo", &format!("/api/doc?path={VISION}"));
    assert_eq!(
        (status(&doc), error_of(&doc).as_str()),
        (404, "not_found"),
        "{doc}"
    );
    let roles = get_as(&server, "bo", "/api/roles?feature=alpha");
    assert_eq!(
        (status(&roles), error_of(&roles).as_str()),
        (404, "not_found"),
        "{roles}"
    );

    write_visions(repo.path());
    wait_until("alpha to return", || lists(&server, "bo", "alpha"));
    assert_eq!(
        role_in_list(&server, "bo", "alpha").as_deref(),
        Some("editor")
    );
    let doc = get_as(&server, "bo", &format!("/api/doc?path={VISION}"));
    assert_eq!(status(&doc), 200, "{doc}");
    let roles = get_as(&server, "bo", "/api/roles?feature=alpha");
    assert_eq!(status(&roles), 200, "{roles}");
    assert_eq!(
        json_body(&roles)["grants"][0]["person"]["id"],
        "bo",
        "{roles}"
    );
    stop(server);
}

#[test]
fn new_feature_under_old_name_inherits_nothing() {
    if skip("new_feature_under_old_name_inherits_nothing") {
        return;
    }
    let (repo, server) = serve_with_bo_editor(false);
    assert!(
        !role_log(&server, "alpha").is_empty(),
        "alpha has a role log"
    );
    remove_alpha(repo.path(), &server);
    record_pending(&server.ctx, &person_id("cy"), "alpha", "k1").expect("alpha is free now");

    let dir = repo.path().join("doc/product/alpha");
    std::fs::create_dir_all(&dir).expect("create the kickoff directory");
    std::fs::write(dir.join("index.md"), "# Alpha, again\n\nA new feature.\n").expect("write");
    wait_until("cy to own the new alpha", || {
        grants_on(&server, "alpha") == vec![vec!["cy", "owner"]]
    });

    assert_eq!(
        role_in_list(&server, "bo", "alpha").as_deref(),
        Some("viewer")
    );
    let log = role_log(&server, "alpha");
    assert!(
        log.iter().all(|row| row[2] != "bo"),
        "the old log survived: {log:?}"
    );
    assert!(
        pending_creations(&server).is_empty(),
        "the pending row stayed"
    );
    stop(server);
}

#[test]
fn restored_feature_keeps_its_roles() {
    if skip("restored_feature_keeps_its_roles") {
        return;
    }
    let (repo, server) = serve_with_bo_editor(true);
    let log_before = role_log(&server, "alpha");
    assert!(!log_before.is_empty(), "alpha has a role log");
    remove_alpha(repo.path(), &server);
    record_pending(&server.ctx, &person_id("cy"), "alpha", "k1").expect("alpha is free now");

    git(repo.path(), &["checkout", "HEAD", "--", "doc"]);
    wait_until("the pending row to be settled", || {
        pending_creations(&server).is_empty()
    });

    assert_eq!(
        role_in_list(&server, "bo", "alpha").as_deref(),
        Some("editor")
    );
    assert_eq!(
        role_log(&server, "alpha"),
        log_before,
        "the role log changed"
    );
    assert_eq!(
        grants_on(&server, "alpha"),
        vec![vec!["bo", "editor"]],
        "cy has no grant"
    );
    stop(server);
}

// ---- claims and hooks -------------------------------------------------------------------

/// A records store with bo's people row and a pending grant for his email, written before the
/// planner starts, then served from it (ada, who never signs in, is the configured superowner
/// so that bo is not raised).
fn serve_over_seeded_store() -> (TempDir, TempDir, RunningServer) {
    let repo = fixture_repo(false);
    let home = tempfile::tempdir().expect("create the runtime base");
    let mut config = config_for(repo.path(), Some("ada"));
    config.runtime_dir = Some(home.path().to_path_buf());
    let runtime = runtime_paths_under(home.path(), repo.path()).expect("runtime paths");
    create_runtime_dir(&runtime).expect("create the runtime directory");

    let records = Records::open(&runtime.dir, &schema::all_parts()).expect("open the store");
    // The email equals the one the request carries, so the request is not a new person.
    let bo = Person {
        id: person_id("bo"),
        display_name: "bo@example.com".to_owned(),
        email: Some("bo@example.com".to_owned()),
        avatar: None,
        groups: Vec::new(),
    };
    upsert_person(&records, &bo, Utc::now()).expect("insert bo");
    records
        .write(|tx| {
            tx.execute(
                "INSERT INTO pending_grants (feature, invitee, role, granted_by, at) \
                 VALUES ('alpha', 'bo@example.com', 'editor', 'ada', '2026-01-01T00:00:00Z')",
                [],
            )
        })
        .expect("insert the pending grant");
    drop(records);
    (repo, home, serve_hosted(config))
}

#[test]
fn pending_grant_claimed_after_install() {
    if skip("pending_grant_claimed_after_install") {
        return;
    }
    let (_repo, _home, server) = serve_over_seeded_store();
    assert_eq!(
        grants_on(&server, "alpha"),
        vec![vec!["bo", "editor"]],
        "the load claims it, with no sign-in"
    );
    assert!(rows(&server, "SELECT * FROM pending_grants").is_empty());
    assert_eq!(
        role_in_list(&server, "bo", "alpha").as_deref(),
        Some("editor")
    );
    stop(server);
}

type Events = Arc<Mutex<Vec<String>>>;

/// The first cell of `sql`'s first row, read on a thread of its own: a hook called inside the
/// write transaction would block on the connection, and the test must fail rather than hang.
fn committed_row(records: Arc<Records>, sql: &'static str, args: Vec<String>) -> String {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let _ = sender.send(query_rows(&records, sql, &refs));
    });
    match receiver.recv_timeout(Duration::from_secs(3)) {
        Ok(rows) => rows
            .first()
            .map_or("absent".to_owned(), |row| row[0].clone()),
        Err(_) => "unreadable: the hook ran inside the write".to_owned(),
    }
}

fn actor_text(actor: &Option<PersonId>) -> &str {
    actor.as_ref().map_or("none", |person| person.0.as_str())
}

fn describe_change(ctx: &PlanContext, change: &MembershipChange) -> String {
    let records = Records::of(ctx).expect("hosted records");
    let (subject, row) = match &change.subject {
        RoleSubject::Person(id) => (
            format!("person:{}", id.0),
            committed_row(
                records,
                "SELECT role FROM role_grants WHERE feature = ?1 AND person_id = ?2",
                vec![change.feature.clone(), id.0.clone()],
            ),
        ),
        RoleSubject::Group(name) => (
            format!("group:{name}"),
            committed_row(
                records,
                "SELECT role FROM group_grants WHERE feature = ?1 AND group_name = ?2",
                vec![change.feature.clone(), name.clone()],
            ),
        ),
    };
    let kind = match change.kind {
        MembershipChangeKind::Granted => "Granted",
        MembershipChangeKind::RoleChanged => "RoleChanged",
    };
    let actor = actor_text(&change.actor);
    format!("{kind} {subject} {:?} actor:{actor} row:{row}", change.role)
}

fn describe_level(ctx: &PlanContext, change: &LevelChange) -> String {
    let records = Records::of(ctx).expect("hosted records");
    let row = committed_row(
        records,
        "SELECT level FROM levels WHERE person_id = ?1",
        vec![change.person.0.clone()],
    );
    let actor = actor_text(&change.actor);
    format!(
        "{} {:?} actor:{actor} row:{row}",
        change.person.0, change.level
    )
}

/// The way a later plan registers: on the context, before the load installs the planner.
fn serve_recording(repo: &Path) -> (RunningServer, Events, Events) {
    let config = config_for(repo, None);
    let (runtime, _) = server_runtime_paths(&config.repository).expect("runtime paths");
    create_runtime_dir(&runtime).expect("create the runtime directory");
    let server = start_hosted(
        Arc::new(config),
        runtime,
        Arc::default(),
        Box::new(|| ReadOnly::from_problems(Vec::new())),
    )
    .expect("start the hosted planner");
    let (roles, levels) = (Events::default(), Events::default());
    let sink = Arc::clone(&roles);
    on_change(
        &server.ctx,
        Box::new(move |ctx, change| {
            let line = describe_change(ctx, change);
            sink.lock().unwrap_or_else(|e| e.into_inner()).push(line);
        }),
    );
    let sink = Arc::clone(&levels);
    on_level_change(
        &server.ctx,
        Box::new(move |ctx, change| {
            let line = describe_level(ctx, change);
            sink.lock().unwrap_or_else(|e| e.into_inner()).push(line);
        }),
    );
    (server.loaded().expect("load the planner"), roles, levels)
}

fn recorded(events: &Events) -> Vec<String> {
    events.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[test]
fn membership_hooks_see_committed_change() {
    if skip("membership_hooks_see_committed_change") {
        return;
    }
    let repo = fixture_repo(false);
    let (server, roles, levels) = serve_recording(repo.path());
    assert_eq!(level_of(&server, "ada").as_deref(), Some("superowner"));
    assert!(lists(&server, "bo", "alpha"));
    for role in ["editor", "commenter", "viewer"] {
        grant(&server, "ada", "alpha", "bo", role);
    }
    let group = json!({ "feature": "alpha", "group": "design", "role": "commenter" });
    let response = post_json(&server, "ada", "/api/roles/set", &group);
    assert_eq!(status(&response), 200, "{response}");
    let raised = set_level(&server, "ada", "bo", "owner");
    assert_eq!(status(&raised), 200, "{raised}");
    grant(&server, "ada", "alpha", "cy@example.com", "editor");
    assert!(
        lists(&server, "cy", "alpha"),
        "cy signs in and claims the grant"
    );
    sleep(Duration::from_millis(300));

    assert_eq!(
        recorded(&levels),
        [
            "ada Some(Superowner) actor:none row:superowner",
            "bo Some(Owner) actor:ada row:owner",
        ]
    );
    assert_eq!(
        recorded(&roles),
        [
            "Granted person:bo Editor actor:ada row:editor",
            "RoleChanged person:bo Commenter actor:ada row:commenter",
            "RoleChanged person:bo Viewer actor:ada row:absent",
            "Granted group:design Commenter actor:ada row:commenter",
            "Granted person:cy Editor actor:none row:editor",
        ]
    );
    stop(server);
}

#[test]
fn unowned_feature_run_by_superowners() {
    if skip("unowned_feature_run_by_superowners") {
        return;
    }
    let (_repo, server) = serve_fixture(false, Some("ada"));
    for person in ["ada", "bo"] {
        assert!(
            lists(&server, person, "beta"),
            "beta is listed for {person}"
        );
        let response = get_as(&server, person, "/api/roles?feature=beta");
        assert_eq!(status(&response), 200, "{person}: {response}");
        let owners = json_body(&response)["owners"].clone();
        assert_eq!(owners, json!([]), "beta has no owner: {response}");
    }

    let saved = save_as(&server, "ada", BETA_VISION, "# Beta\n\nEdited by ada.\n");
    assert_eq!(status(&saved), 200, "a superowner edits it: {saved}");
    let refused = save_as(&server, "bo", BETA_VISION, "# Beta\n\nEdited by bo.\n");
    assert_eq!(status(&refused), 403, "nobody is handed it: {refused}");
    assert_eq!(error_of(&refused), "forbidden_role", "{refused}");

    grant(&server, "ada", "beta", "bo", "owner");
    let saved = save_as(&server, "bo", BETA_VISION, "# Beta\n\nEdited by bo.\n");
    assert_eq!(status(&saved), 200, "its owner edits it: {saved}");
    stop(server);
}

// ---- the @ list of people ---------------------------------------------------------------

fn people_named(response: &str) -> Vec<String> {
    json_body(response)["people"]
        .as_array()
        .unwrap_or_else(|| panic!("no people in {response}"))
        .iter()
        .map(|person| person["id"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn people_list_serves_a_viewer_with_no_grant() {
    if skip("people_list_serves_a_viewer_with_no_grant") {
        return;
    }
    let (_repo, server) = serve_fixture(true, Some("ada"));
    for person in ["ada", "bo"] {
        assert_eq!(status(&get_as(&server, person, "/api/server")), 200);
    }
    assert_eq!(
        grants_on(&server, "alpha"),
        Vec::<Vec<String>>::new(),
        "bo holds no grant on alpha"
    );
    let all = get_as(&server, "bo", "/api/people?q=");
    assert_eq!(status(&all), 200, "{all}");
    assert_eq!(people_named(&all), ["ada", "bo"], "{all}");
    let some = get_as(&server, "bo", "/api/people?q=b");
    assert_eq!(people_named(&some), ["bo"], "{some}");
    let unknown = get(&server, "/api/people?q=", "");
    assert_eq!(status(&unknown), 401, "no identity, no list: {unknown}");
    stop(server);
}

#[test]
fn people_list_on_an_open_planner_is_not_a_failure() {
    if skip("people_list_on_an_open_planner_is_not_a_failure") {
        return;
    }
    let repo = fixture_repo(true);
    let mut config = config_for(repo.path(), None);
    config.provider = None;
    let server = serve_hosted(config);
    let cookies = cookie_header(&get(&server, "/api/server", ""));
    let before = get(&server, "/api/people?q=", &cookies);
    assert_eq!(status(&before), 200, "{before}");
    assert!(people_named(&before).is_empty(), "{before}");

    let named = post_with_cookie(&server, "/api/nickname", &cookies, r#"{"nickname":"Ada"}"#);
    assert_eq!(status(&named), 200, "{named}");
    let after = get(&server, "/api/people?q=a", &cookies);
    assert_eq!(status(&after), 200, "{after}");
    assert_eq!(people_named(&after).len(), 1, "{after}");
    assert_eq!(json_body(&after)["people"][0]["display_name"], "Ada");
    let secret = person_cookie(&cookies);
    assert!(
        !after.contains(secret),
        "the people list leaks a cookie: {after}"
    );
    let me = get(&server, "/api/me", &cookies);
    assert!(!me.contains(secret), "/api/me leaks the cookie: {me}");
    assert_eq!(json_body(&me)["person"]["id"], people_named(&after)[0]);
    stop(server);
}

/// The value of the open planner's person cookie in a `Cookie` header.
fn person_cookie(cookies: &str) -> &str {
    cookies
        .split("; ")
        .find_map(|pair| pair.strip_prefix("loom_plan_visitor_")?.split_once('='))
        .map(|(_, value)| value)
        .expect("a person cookie")
}

#[test]
fn a_public_open_id_does_not_admit_its_owner() {
    if skip("a_public_open_id_does_not_admit_its_owner") {
        return;
    }
    let repo = fixture_repo(true);
    let mut config = config_for(repo.path(), None);
    config.provider = None;
    let server = serve_hosted(config);
    let ada = cookie_header(&get(&server, "/api/server", ""));
    let named = post_with_cookie(&server, "/api/nickname", &ada, r#"{"nickname":"Ada"}"#);
    assert_eq!(status(&named), 200, "{named}");
    let listed = get(&server, "/api/people?q=", &ada);
    let ada_id = people_named(&listed)[0].clone();
    let digest = ada_id.strip_prefix("nick:").expect("an open id");

    let port = server.local.port();
    let stranger = cookie_header(&get(&server, "/api/server", ""));
    let browser: Vec<&str> = stranger
        .split("; ")
        .filter(|pair| !pair.starts_with("loom_plan_visitor_"))
        .collect();
    for forged in [ada_id.as_str(), digest, &digest[..32]] {
        let cookie = format!("{}; loom_plan_visitor_{port}={forged}", browser.join("; "));
        let me = get(&server, "/api/me", &cookie);
        assert_eq!(status(&me), 200, "{me}");
        assert_ne!(
            json_body(&me)["person"]["id"],
            ada_id.as_str(),
            "{forged} admitted as Ada"
        );
    }
    stop(server);
}

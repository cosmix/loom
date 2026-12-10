//! Contracts for who may read and change what on a hosted planner, over real loopback
//! sockets: `viewer-reads-every-feature`, `missing-and-unknown-feature-look-alike`,
//! `role-table-enforced-on-routes`, `standalone-plans-need-owner-level`,
//! `chat-commands-checked`, `claude-absent-keeps-saves`, `group-role-applies-to-members`,
//! `doc-change-reaches-viewers`, `kickoff-chat-reaches-starter-only` and
//! `server-stopping-reaches-everyone`.
//!
//! Every scenario serves a repository this file builds (features `alpha` and `beta`, each
//! vision carrying a sentinel word, a section, a note and a standalone plan, committed), so the
//! paths and sentinels it reads are known. `ada` is the configured superowner; a person named
//! in no grant holds no role and no level.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tempfile::TempDir;
use tungstenite::Message;

use super::support::{
    connect_ws_as, cookie_header, get_as, json_body, origin, post_as, post_as_in, project, request,
    send, skip, status, Socket, WAIT,
};
use crate::plan_server::chat::guidance::{FixedGuidance, GuidanceProvider};
use crate::plan_server::chat::install_with;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{FeatureRole, RouteAccess};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::launch::{start_owned, Launch, Mode};
use crate::plan_server::loading::Install;
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::Records;
use crate::plan_server::routes::{all_routes, install_all, Method};
use crate::plan_server::wire::chat::ChatFrame;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::wire::server::{MissingPrereq, PrereqKind};
use crate::plan_server::{begin_shutdown, RunningServer};
use crate::plan_session::bridge::host::{LaunchSpec, SessionHost, Spawned};
use crate::plan_session::kind::SessionDir;
use crate::plan_session::model::{ChatDelta, Item};
use crate::planning::runtime::{create_runtime_dir, server_runtime_paths};
use crate::planning::sections::normalized_hash;
use crate::process::{IdentityStatus, ProcessIdentity};
use crate::test_git::{git, TestRepo};

const ALPHA_SENTINEL: &str = "zephyrquartzalpha";
const BETA_SENTINEL: &str = "zephyrquartzbeta";
/// Document paths relative to `doc/`, as `/api/doc` and `/api/save` take them.
const ALPHA_DOC: &str = "product/alpha/index.md";
const ALPHA_NOTE: &str = "product/alpha/thoughts.md";
const STANDALONE_DOC: &str = "plans/PLAN-standalone.md";
const TEXT: &str = "text/plain; charset=utf-8";
const JSON: &str = "application/json";
const ROLE_TOO_LOW: &str = "Your role in this feature does not allow this.";
const NO_FEATURE: &str = "No feature here.";
const CLAUDE_GONE: &str = "Claude is not available on this planner. Contact your administrator.";
const KICKOFF_LINE: &str = "kickoff-secret-line";

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().expect("a parent directory")).expect("create parents");
    std::fs::write(path, text).expect("write a fixture file");
}

fn vision(title: &str, sentinel: &str) -> String {
    format!("# {title}\n\nThis vision names {sentinel} once.\n")
}

/// A plan of one stage that validates, so a saved copy is never refused as invalid.
fn plan_text(title: &str) -> String {
    format!(
        "# {title}\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 1\n  stages:\n    \
         - id: stage-one\n      name: \"Stage One\"\n      stage_type: standard\n      \
         working_dir: \".\"\n      acceptance:\n        - \"true\"\n```\n\n\
         <!-- END loom METADATA -->\n"
    )
}

/// The committed fixture repository.
fn fixture() -> TempDir {
    let dir = project();
    let root = dir.path();
    put(
        root,
        "doc/product/alpha/index.md",
        &vision("Alpha", ALPHA_SENTINEL),
    );
    put(
        root,
        "doc/product/alpha/section_01.md",
        "# Alpha section\n\nAlpha body.\n",
    );
    put(
        root,
        "doc/product/alpha/thoughts.md",
        "# Alpha notes\n\nFirst thoughts.\n",
    );
    put(
        root,
        "doc/product/beta/index.md",
        &vision("Beta", BETA_SENTINEL),
    );
    put(
        root,
        "doc/plans/PLAN-standalone.md",
        &plan_text("Standalone plan"),
    );
    TestRepo::builder()
        .identity("Test", "test@example.com")
        .no_seed()
        .init_in(root);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn hosted_config(dir: &TempDir, superowner: &str) -> HostedConfig {
    let mut config = HostedConfig::for_tests(dir.path().to_path_buf());
    config.superowners = vec![superowner.to_owned()];
    config
}

/// `serve_hosted` with a chosen read-only check and install step, as `serve_hosted` builds it.
fn launch_hosted(
    config: HostedConfig,
    problems: Vec<MissingPrereq>,
    install: Install,
) -> RunningServer {
    let runtime = server_runtime_paths(&config.repository)
        .map(|(paths, _)| paths)
        .expect("resolve hosted runtime paths");
    create_runtime_dir(&runtime).expect("create hosted runtime directory");
    let config = Arc::new(config);
    start_owned(Launch {
        mode: Mode::Hosted(Arc::clone(&config)),
        runtime,
        root: config.repository.clone(),
        host: config.listen.ip(),
        port: config.port_fixed.then_some(config.listen.port()),
        read_only: Box::new(move || ReadOnly::from_problems(problems)),
        install,
        routes: all_routes(),
        ownership: Arc::default(),
    })
    .and_then(RunningServer::loaded)
    .expect("load the hosted planner")
}

fn post(
    server: &RunningServer,
    who: (&str, &[&str]),
    path: &str,
    ctype: &str,
    body: &str,
) -> String {
    match who {
        (person, []) => post_as(server, person, path, ctype, body),
        (person, groups) => post_as_in(server, person, groups, path, ctype, body),
    }
}

/// `ada` signs in, then grants each person the role on `alpha` and `beta`, and each grantee
/// signs in once so a pending grant applies. This is `serve_hosted_with` over this file's
/// fixture, whose contents the scenarios below read.
fn grant_all(server: &RunningServer, superowner: &str, grants: &[(&str, FeatureRole)]) {
    let signed_in = get_as(server, superowner, "/api/server");
    assert_eq!(status(&signed_in), 200, "{signed_in}");
    for (person, role) in grants {
        for feature in ["alpha", "beta"] {
            let body = json!({ "feature": feature, "who": person, "role": role });
            let granted = post_as(
                server,
                superowner,
                "/api/roles/set",
                JSON,
                &body.to_string(),
            );
            assert_eq!(
                status(&granted),
                200,
                "grant {person} {role:?} on {feature}: {granted}"
            );
        }
        assert_eq!(status(&get_as(server, person, "/api/server")), 200);
    }
}

/// Sign `person` in and give them the owner level, which an untargeted chat needs.
fn raise_to_owner(server: &RunningServer, superowner: &str, person: &str) {
    assert_eq!(status(&get_as(server, person, "/api/server")), 200);
    let body = json!({ "person": person, "level": "owner" });
    let raised = post_as(
        server,
        superowner,
        "/api/levels/set",
        JSON,
        &body.to_string(),
    );
    assert_eq!(status(&raised), 200, "raise {person} to owner: {raised}");
}

fn serve_roles(superowner: &str, grants: &[(&str, FeatureRole)]) -> (RunningServer, TempDir) {
    let dir = fixture();
    let server = launch_hosted(
        hosted_config(&dir, superowner),
        Vec::new(),
        Box::new(install_all),
    );
    grant_all(&server, superowner, grants);
    (server, dir)
}

/// `POST /api/save` of `text` for `doc` at the hash of the text on disk now.
fn save(
    server: &RunningServer,
    root: &Path,
    who: (&str, &[&str]),
    doc: &str,
    text: &str,
) -> String {
    let current = std::fs::read_to_string(root.join("doc").join(doc)).expect("the document");
    let target = format!("/api/save?path={doc}&hash={}", normalized_hash(&current));
    post(server, who, &target, TEXT, text)
}

fn expect_refused(response: &str, status_code: u16, code: &str, message: &str) {
    assert_eq!(status(response), status_code, "{response}");
    let body = json_body(response);
    assert_eq!(body["error"], code, "{response}");
    assert_eq!(body["message"], message, "{response}");
}

fn on_disk(root: &Path, doc: &str) -> String {
    std::fs::read_to_string(root.join("doc").join(doc)).expect("the document on disk")
}

fn wait_until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !ready() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn feature_names(server: &RunningServer, person: &str) -> Vec<String> {
    let listed = json_body(&get_as(server, person, "/api/features"));
    let names = listed["features"].as_array().expect("a features list");
    names
        .iter()
        .filter_map(|feature| feature["name"].as_str().map(str::to_owned))
        .collect()
}

/// Remove alpha's directories and wait until the watcher's batch has dropped it.
fn remove_alpha(server: &RunningServer, root: &Path) {
    std::fs::remove_dir_all(root.join("doc/product/alpha")).expect("remove alpha");
    wait_until("the batch that drops alpha", || {
        !feature_names(server, "ada").contains(&"alpha".to_owned())
    });
}

/// The routes carol is expected to read, with the parameters the scenario names.
fn query_of(path: &str, head: &str) -> String {
    let doc = format!("?path={ALPHA_DOC}");
    match path {
        "/api/doc" | "/api/diff/head" | "/api/settled-version" => format!("{path}{doc}"),
        "/api/search" => format!("{path}?q={ALPHA_SENTINEL}"),
        "/api/concept/" => format!("{path}overview/alpha/product"),
        "/api/comments/summary" => format!("{path}?feature=alpha&summary=overview/alpha/product"),
        "/api/reviews" | "/api/reviews/settle-preview" => {
            format!("{path}?feature=alpha&doc=doc/product/alpha/section_01.md")
        }
        "/api/trace/" => format!("{path}alpha"),
        "/api/ref" => format!("{path}?name=HEAD"),
        "/api/compare" => format!("{path}?commit={head}"),
        "/api/at-commit" => format!("{path}?commit={head}&path=doc/{ALPHA_DOC}"),
        "/api/built" => format!("{path}?section=product/alpha/section_01.md"),
        _ if path.ends_with('/') => format!("{path}alpha"),
        _ => format!("{path}?feature=alpha&path={ALPHA_DOC}"),
    }
}

/// GET routes that answer every signed-in person. Left out: the two the scenario names, which
/// need a turn; the session brief and a kickoff draft, which answer 404 for everyone while no
/// chat exists (Claude is absent in these tests); and the solo-only routes, which answer 403
/// to everyone on a hosted planner.
fn readable_routes() -> Vec<&'static str> {
    let skipped = [
        "/api/diff/turn",
        "/api/turn-sections",
        "/api/session/brief",
        "/api/kickoffs/",
        // These require a feature role above viewer.
        "/api/reviews/settle-preview",
        "/api/reviews/candidates",
        "/api/feature/changes",
        // A snapshot requires the version ID of a recorded settle.
        "/api/reviews/snapshot",
        // The nickname check answers 404 off an open planner; these tests sign people in.
        "/api/nickname",
    ];
    all_routes()
        .iter()
        .filter(|route| route.method == Method::Get && route.access != RouteAccess::SoloOnly)
        .map(|route| route.path)
        .filter(|path| !skipped.contains(path))
        .collect()
}

/// Carol calls every readable route with its parameters and gets a non-error answer.
fn assert_routes_readable(server: &RunningServer, head: &str) {
    let routes = readable_routes();
    for path in &routes {
        let target = query_of(path, head);
        let response = get_as(server, "carol", &target);
        assert!(
            (200..300).contains(&status(&response)),
            "carol GET {target}: {response}"
        );
    }
    for expected in [
        "/api/doc",
        "/api/search",
        "/api/features",
        "/api/trace/",
        "/api/at-commit",
        "/api/comments/summary",
        "/api/reviews",
    ] {
        assert!(
            routes.contains(&expected),
            "{expected} is not among {routes:?}"
        );
    }
}

#[test]
fn viewer_reads_every_feature() {
    if skip("viewer_reads_every_feature") {
        return;
    }
    let (server, dir) = serve_roles("ada", &[]);
    let head = git(dir.path(), &["rev-parse", "HEAD"]);
    assert_eq!(status(&get_as(&server, "carol", "/api/server")), 200);
    assert_routes_readable(&server, &head);
    for path in [
        "/api/reviews/settle-preview",
        "/api/reviews/candidates",
        "/api/feature/changes",
    ] {
        let target = query_of(path, &head);
        let response = get_as(&server, "carol", &target);
        assert_eq!(status(&response), 403, "carol GET {target}: {response}");
    }
    let doc = get_as(&server, "carol", &format!("/api/doc?path={ALPHA_DOC}"));
    assert!(
        doc.contains(ALPHA_SENTINEL),
        "alpha's sentinel is not in /api/doc: {doc}"
    );
    let found = get_as(&server, "carol", &format!("/api/search?q={ALPHA_SENTINEL}"));
    assert!(
        found.contains(ALPHA_SENTINEL),
        "alpha's sentinel is not in /api/search: {found}"
    );
    let listed = json_body(&get_as(&server, "carol", "/api/features"));
    for name in ["alpha", "beta"] {
        let card = listed["features"].as_array().expect("a features list");
        let card = card.iter().find(|card| card["name"] == name);
        assert_eq!(
            card.map(|card| &card["role"]),
            Some(&json!("viewer")),
            "{name}: {listed}"
        );
    }
    server.stop().expect("stop the server");
}

/// A request as `person` carrying `cookie` on every call, so two answers can be compared
/// byte for byte (a handler response can set a cookie when none is sent).
fn send_with_cookie(
    server: &RunningServer,
    person: &str,
    cookie: &str,
    method: &str,
    (path, body): (&str, Option<&str>),
) -> String {
    let (origin, user) = (origin(server), format!("X-Forwarded-User: {person}"));
    let email = format!("X-Forwarded-Email: {person}@example.com");
    let content_type = "Content-Type: application/json";
    let mut extra = vec![origin.as_str(), user.as_str(), email.as_str()];
    if body.is_some() {
        extra.push(content_type);
    }
    let raw = request(method, server, path, cookie, &extra, body.unwrap_or(""));
    send(server.local, raw.as_bytes())
}

fn count_rows(server: &RunningServer, sql: &str, params: &[&str]) -> i64 {
    let records = Records::of(&server.ctx).expect("hosted records");
    records
        .read(|conn| conn.query_row(sql, rusqlite::params_from_iter(params), |row| row.get(0)))
        .expect("count rows")
}

/// Nothing was recorded for `person`: no grant, no pending grant, no log row.
fn assert_nothing_recorded_for(server: &RunningServer, person: &str) {
    let rows = |table: &str, column: &str| {
        let sql = format!("SELECT COUNT(*) FROM {table} WHERE {column} = ?1");
        count_rows(server, &sql, &[person])
    };
    assert_eq!(rows("role_grants", "person_id"), 0, "a grant was written");
    assert_eq!(rows("pending_grants", "invitee"), 0, "a pending grant");
    assert_eq!(rows("role_log", "subject"), 0, "a log row was written");
}

#[test]
fn missing_and_unknown_feature_look_alike() {
    if skip("missing_and_unknown_feature_look_alike") {
        return;
    }
    let (server, dir) = serve_roles("ada", &[("bo", FeatureRole::Editor)]);
    remove_alpha(&server, dir.path());
    let carol = cookie_header(&get_as(&server, "carol", "/api/server"));
    let trace = |feature: &str| {
        let path = format!("/api/trace/{feature}");
        send_with_cookie(&server, "carol", &carol, "GET", (&path, None))
    };
    let (missing, unknown) = (trace("alpha"), trace("nosuch"));
    expect_refused(&missing, 404, "not_found", NO_FEATURE);
    assert_eq!(missing, unknown, "the trace of a missing feature differs");

    let ada = cookie_header(&get_as(&server, "ada", "/api/server"));
    let grant = |feature: &str| {
        let body = json!({ "feature": feature, "who": "carol", "role": "editor" }).to_string();
        let call = ("/api/roles/set", Some(body.as_str()));
        send_with_cookie(&server, "ada", &ada, "POST", call)
    };
    let (missing, unknown) = (grant("alpha"), grant("nosuch"));
    expect_refused(&missing, 404, "not_found", NO_FEATURE);
    assert_eq!(missing, unknown, "the role route tells the two apart");
    assert_nothing_recorded_for(&server, "carol");
    server.stop().expect("stop the server");
}

#[test]
fn role_table_enforced_on_routes() {
    if skip("role_table_enforced_on_routes") {
        return;
    }
    let (server, dir) = serve_roles("ada", &[]);
    let root = dir.path();
    let original = on_disk(root, ALPHA_DOC);
    let refused = save(
        &server,
        root,
        ("bo", &[]),
        ALPHA_DOC,
        "# Alpha by a viewer\n",
    );
    expect_refused(&refused, 403, "forbidden_role", ROLE_TOO_LOW);
    assert_eq!(
        on_disk(root, ALPHA_DOC),
        original,
        "a viewer's save reached the disk"
    );

    let grant = json!({ "feature": "alpha", "who": "bo", "role": "editor" }).to_string();
    let granted = post_as(&server, "ada", "/api/roles/set", JSON, &grant);
    assert_eq!(status(&granted), 200, "{granted}");
    let edited = "# Alpha by an editor\n";
    let saved = save(&server, root, ("bo", &[]), ALPHA_DOC, edited);
    assert_eq!(status(&saved), 200, "the editor's save: {saved}");
    assert_eq!(on_disk(root, ALPHA_DOC), edited);

    let target = format!(
        "/api/settle?path={ALPHA_DOC}&hash={}",
        normalized_hash(edited)
    );
    let settle = post_as(&server, "bo", &target, JSON, "");
    expect_refused(&settle, 403, "forbidden_role", ROLE_TOO_LOW);
    assert_eq!(
        on_disk(root, ALPHA_DOC),
        edited,
        "an editor's settle changed the document"
    );
    server.stop().expect("stop the server");
}

#[test]
fn standalone_plans_need_owner_level() {
    if skip("standalone_plans_need_owner_level") {
        return;
    }
    let (server, dir) = serve_roles("ada", &[]);
    let root = dir.path();
    let original = on_disk(root, STANDALONE_DOC);
    let first = plan_text("Plan by a person with no level");
    let refused = save(&server, root, ("bo", &[]), STANDALONE_DOC, &first);
    expect_refused(&refused, 403, "forbidden_role", ROLE_TOO_LOW);
    assert_eq!(
        on_disk(root, STANDALONE_DOC),
        original,
        "a save with no level reached the disk"
    );

    let raise = json!({ "person": "bo", "level": "owner" }).to_string();
    let raised = post_as(&server, "ada", "/api/levels/set", JSON, &raise);
    assert_eq!(status(&raised), 200, "{raised}");
    let second = plan_text("Plan by an owner");
    let saved = save(&server, root, ("bo", &[]), STANDALONE_DOC, &second);
    assert_eq!(status(&saved), 200, "the owner level's save: {saved}");
    assert_eq!(on_disk(root, STANDALONE_DOC), second);

    let read = get_as(&server, "carol", &format!("/api/doc?path={STANDALONE_DOC}"));
    assert_eq!(
        status(&read),
        200,
        "a person with no level reads the plan: {read}"
    );
    server.stop().expect("stop the server");
}

/// Counts the starts that reach the guidance step of `Bridge::start_session`, then fails them.
#[derive(Default)]
struct FailingGuidance {
    calls: AtomicUsize,
}

impl GuidanceProvider for FailingGuidance {
    fn authoring(
        &self,
        _ctx: &PlanContext,
        _dir: &SessionDir,
        _offer: Option<&str>,
        _first_message: Option<&str>,
        _feature: Option<&str>,
    ) -> anyhow::Result<crate::plan_session::bridge::LaunchGuidance> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        anyhow::bail!("scripted guidance failure")
    }

    fn closing_message(&self) -> String {
        String::new()
    }
}

/// A session host that launches nothing real: every spawn succeeds and counts.
#[derive(Default)]
struct QuietHost {
    spawns: AtomicU32,
}

impl SessionHost for QuietHost {
    fn spawn(&self, _spec: &LaunchSpec) -> anyhow::Result<Spawned> {
        let pid = 3_900_000 + self.spawns.fetch_add(1, Ordering::SeqCst);
        let start_time = Some(42);
        Ok(Spawned {
            identity: ProcessIdentity { pid, start_time },
        })
    }

    fn deliver(&self, _socket: &str, _target: &str, _text: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn interrupt(&self, _socket: &str, _target: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn teardown(&self, _socket: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn identity(&self, _identity: ProcessIdentity) -> IdentityStatus {
        IdentityStatus::VerifiedAlive
    }
}

/// An install step whose chat runs over `host` and `guidance`. The chat is wired before
/// `install_all`, whose own chat install then finds the bridge set and changes nothing.
fn chat_install(
    host: Arc<QuietHost>,
    guidance: Arc<dyn GuidanceProvider>,
    home: PathBuf,
) -> Install {
    Box::new(move |ctx: &Arc<PlanContext>| {
        install_with(ctx, host, guidance, |config| {
            config.home = home;
            config.claude_bin = PathBuf::from("/nonexistent/claude");
            config.final_write_bound = Duration::from_secs(5);
        });
        install_all(ctx);
    })
}

/// Wait until the bridge's start-up recovery is over, so a start reaches its guidance step.
fn wait_recovered(server: &RunningServer) {
    let bridge = server.ctx.services().bridge().expect("the chat bridge");
    let (done, recovered) = mpsc::channel();
    bridge.on_recovered(Box::new(move |_| done.send(()).unwrap_or_default()));
    recovered.recv_timeout(WAIT).expect("the bridge recovers");
}

fn send_json(socket: &mut Socket, message: &Value) {
    socket
        .send(Message::text(message.to_string()))
        .expect("send a command");
}

fn chat_start(client_id: &str, feature: Option<&str>) -> Value {
    json!({ "type": "chat", "command": "start", "client_id": client_id, "offer": null,
            "feature": feature, "text": "hello", "attachments": [] })
}

fn room_opening(client_id: &str, feature: &str) -> Value {
    json!({
        "type": "chat", "command": "post", "chat": null, "feature": feature,
        "plan": null, "offer": null, "client_id": client_id,
        "text": "@claude hello", "attachments": []
    })
}

/// Every text frame (parsed) read until `done` accepts one or `window` passes, and whether one
/// was accepted. A socket close ends the read.
fn read_frames(
    socket: &mut Socket,
    window: Duration,
    mut done: impl FnMut(&Value) -> bool,
) -> (Vec<Value>, bool) {
    let short = Some(Duration::from_millis(100));
    socket
        .get_mut()
        .set_read_timeout(short)
        .expect("short read timeout");
    let deadline = Instant::now() + window;
    let mut frames = Vec::new();
    while Instant::now() < deadline {
        match socket.read() {
            Ok(Message::Text(text)) => {
                let frame: Value = serde_json::from_str(text.as_str()).expect("a JSON frame");
                let accepted = done(&frame);
                frames.push(frame);
                if accepted {
                    return (frames, true);
                }
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
    }
    (frames, false)
}

/// The frames up to and including the first one `done` accepts; a panic when none comes.
fn frames_until(socket: &mut Socket, what: &str, done: impl FnMut(&Value) -> bool) -> Vec<Value> {
    let (frames, found) = read_frames(socket, WAIT, done);
    assert!(found, "no {what} arrived: {frames:?}");
    frames
}

fn chat_result(socket: &mut Socket, client_id: &str) -> Value {
    let frames = frames_until(socket, "chat result", |frame| {
        frame["frame"] == "result" && frame["client_id"] == client_id
    });
    frames.last().cloned().expect("the result frame")
}

#[test]
fn chat_commands_checked() {
    if skip("chat_commands_checked") {
        return;
    }
    let dir = fixture();
    let (host, guidance) = (
        Arc::new(QuietHost::default()),
        Arc::new(FailingGuidance::default()),
    );
    let install = chat_install(host.clone(), guidance.clone(), dir.path().join("home"));
    let server = launch_hosted(hosted_config(&dir, "ada"), Vec::new(), install);
    grant_all(&server, "ada", &[("cy", FeatureRole::Editor)]);
    assert_eq!(status(&get_as(&server, "bo", "/api/server")), 200);
    wait_recovered(&server);

    let mut bo = connect_ws_as(&server, "bo");
    send_json(&mut bo, &chat_start("bo-start", Some("alpha")));
    let refused = chat_result(&mut bo, "bo-start");
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(refused["error"], ROLE_TOO_LOW, "{refused}");
    assert_eq!(
        guidance.calls.load(Ordering::SeqCst),
        0,
        "a start ran for a person with no role"
    );

    let mut cy = connect_ws_as(&server, "cy");
    send_json(&mut cy, &room_opening("cy-start", "alpha"));
    let failed = chat_result(&mut cy, "cy-start");
    assert_eq!(failed["ok"], false, "{failed}");
    let reason = failed["error"].as_str().expect("an error text");
    assert!(reason.contains("scripted guidance failure"), "{failed}");
    assert_ne!(reason, ROLE_TOO_LOW, "the editor was refused for her role");
    assert_ne!(reason, CLAUDE_GONE, "the editor was refused for Claude");
    assert_eq!(
        guidance.calls.load(Ordering::SeqCst),
        1,
        "the editor's start never ran"
    );
    assert_eq!(
        host.spawns.load(Ordering::SeqCst),
        0,
        "a session was launched"
    );
    server.stop().expect("stop the server");
}

#[test]
fn claude_absent_keeps_saves() {
    if skip("claude_absent_keeps_saves") {
        return;
    }
    let dir = fixture();
    let problem = MissingPrereq {
        what: PrereqKind::Tmux,
        message: "tmux is missing".into(),
        fix: "install tmux".into(),
    };
    let config = hosted_config(&dir, "ada");
    let server = launch_hosted(config, vec![problem], Box::new(install_all));
    grant_all(&server, "ada", &[("cy", FeatureRole::Editor)]);
    raise_to_owner(&server, "ada", "cy");

    let mut cy = connect_ws_as(&server, "cy");
    let send_text = json!({ "type": "chat", "command": "send", "client_id": "cy-send",
                            "session": "gone", "text": "hello", "attachments": [] });
    send_json(&mut cy, &send_text);
    let refused = chat_result(&mut cy, "cy-send");
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(refused["error"], CLAUDE_GONE, "{refused}");

    let edited = "# Alpha saved while Claude is away\n";
    let saved = save(&server, dir.path(), ("cy", &[]), ALPHA_DOC, edited);
    assert_eq!(
        status(&saved),
        200,
        "the editor's save without Claude: {saved}"
    );
    assert_eq!(on_disk(dir.path(), ALPHA_DOC), edited);
    server.stop().expect("stop the server");
}

#[test]
fn group_role_applies_to_members() {
    if skip("group_role_applies_to_members") {
        return;
    }
    let (server, dir) = serve_roles("ada", &[]);
    let root = dir.path();
    let group = |role: &str| {
        let body = json!({ "feature": "alpha", "group": "design", "role": role }).to_string();
        post_as(&server, "ada", "/api/roles/set", JSON, &body)
    };
    let granted = group("editor");
    assert_eq!(status(&granted), 200, "a group editor grant: {granted}");
    let owner = group("owner");
    assert_eq!(status(&owner), 400, "a group owner grant: {owner}");
    assert_eq!(json_body(&owner)["error"], "bad_role", "{owner}");

    let design = ("bo", &["design"][..]);
    let first = "# Alpha saved by a design member\n";
    let saved = save(&server, root, design, ALPHA_DOC, first);
    assert_eq!(status(&saved), 200, "a design member's save: {saved}");
    let refused = save(
        &server,
        root,
        ("cy", &["ops"]),
        ALPHA_DOC,
        "# Alpha by an ops member\n",
    );
    expect_refused(&refused, 403, "forbidden_role", ROLE_TOO_LOW);
    assert_eq!(
        on_disk(root, ALPHA_DOC),
        first,
        "an ops member's save reached the disk"
    );

    let own = json!({ "feature": "alpha", "who": "bo", "role": "commenter" }).to_string();
    let lowered = post_as(&server, "ada", "/api/roles/set", JSON, &own);
    assert_eq!(status(&lowered), 200, "bo's own commenter grant: {lowered}");
    let again = "# Alpha saved again by the design member\n";
    let saved = save(&server, root, design, ALPHA_DOC, again);
    assert_eq!(
        status(&saved),
        200,
        "the group's role beats bo's own grant: {saved}"
    );
    assert_eq!(on_disk(root, ALPHA_DOC), again);
    server.stop().expect("stop the server");
}

fn is_frame(frame: &Value, kind: &str, key: &str, value: &str) -> bool {
    frame["type"] == kind && frame[key] == value
}

#[test]
fn doc_change_reaches_viewers() {
    if skip("doc_change_reaches_viewers") {
        return;
    }
    let (server, dir) = serve_roles("ada", &[]);
    let mut sockets = [
        connect_ws_as(&server, "ada"),
        connect_ws_as(&server, "carol"),
    ];
    // The hub registers each socket before sending `hello`.
    for socket in &mut sockets {
        frames_until(socket, "hello", |frame| frame["type"] == "hello");
    }
    // A note, not the vision: an edit to it changes no trace, so no `trace_changed` for alpha
    // follows it while alpha still exists.
    let note = format!("doc/{ALPHA_NOTE}");
    put(dir.path(), &note, "# Alpha notes\n\nSecond thoughts.\n");
    for (socket, who) in sockets.iter_mut().zip(["ada", "carol"]) {
        let what = format!("doc_changed for {who}");
        frames_until(socket, &what, |frame| {
            is_frame(frame, "doc_changed", "path", &note)
        });
    }

    remove_alpha(&server, dir.path());
    let trace = |feature: &str| PlanMessage::TraceChanged {
        feature: feature.to_owned(),
    };
    server.ctx.hub().broadcast(&trace("alpha"));
    server.ctx.hub().broadcast(&trace("beta"));
    for (socket, who) in sockets.iter_mut().zip(["ada", "carol"]) {
        let what = format!("trace_changed for beta for {who}");
        let seen = frames_until(socket, &what, |frame| {
            is_frame(frame, "trace_changed", "feature", "beta")
        });
        let leaked = seen
            .iter()
            .any(|frame| is_frame(frame, "trace_changed", "feature", "alpha"));
        assert!(
            !leaked,
            "{who} got a trace_changed for missing alpha: {seen:?}"
        );
    }
    server.stop().expect("stop the server");
}

/// Bo starts a chat with no feature and no plan over his own socket, then goes; the session
/// id of that chat.
fn bo_starts_a_kickoff(server: &RunningServer) -> String {
    let mut bo = connect_ws_as(server, "bo");
    send_json(&mut bo, &chat_start("bo-kickoff", None));
    let started = chat_result(&mut bo, "bo-kickoff");
    assert_eq!(started["ok"], true, "bo's chat did not start: {started}");
    let bridge = server.ctx.services().bridge().expect("the chat bridge");
    let sessions = bridge.sessions();
    assert_eq!(sessions.len(), 1, "bo's chat session");
    sessions[0].0.clone()
}

fn holds_snapshot_of(frames: &[Value], session: &str) -> bool {
    frames.iter().any(|frame| {
        frame["type"] == "chat"
            && frame["frame"] == "session_snapshot"
            && frame["session_id"] == session
            && frame["snapshot"]["session"]["id"] == session
    })
}

fn mentions(frames: &[Value], text: &str) -> bool {
    frames.iter().any(|frame| frame.to_string().contains(text))
}

const PEOPLE: [&str; 3] = ["ada", "bo", "carol"];

/// The opening frames of fresh sockets for ada, bo and carol, in that order.
fn open_sockets(server: &RunningServer) -> (Vec<Socket>, Vec<Vec<Value>>) {
    let mut sockets: Vec<Socket> = PEOPLE
        .iter()
        .map(|person| connect_ws_as(server, person))
        .collect();
    let opened = sockets
        .iter_mut()
        .map(|socket| read_frames(socket, Duration::from_secs(2), |_| false).0)
        .collect();
    (sockets, opened)
}

/// An item delta of a chat, then a frame every person receives to end each read.
/// The hub sends the delta as `chat::publish::delta` does for an item: to the recipients the
/// chat's scope names.
fn publish_item_then_barrier(server: &RunningServer, session: &str) {
    let item = Item::Text {
        id: "item-1".into(),
        markdown: KICKOFF_LINE.into(),
    };
    let delta = ChatDelta::ItemAdded {
        turn_id: "turn-1".into(),
        item,
    };
    let hub = server.ctx.hub();
    hub.broadcast(&PlanMessage::Chat(Box::new(ChatFrame::Session {
        session_id: session.into(),
        delta,
    })));
    hub.broadcast(&PlanMessage::TraceChanged {
        feature: "beta".into(),
    });
}

#[test]
fn kickoff_chat_reaches_starter_only() {
    if skip("kickoff_chat_reaches_starter_only") {
        return;
    }
    let dir = fixture();
    let host = Arc::new(QuietHost::default());
    let install = chat_install(host, Arc::new(FixedGuidance), dir.path().join("home"));
    let server = launch_hosted(hosted_config(&dir, "ada"), Vec::new(), install);
    grant_all(&server, "ada", &[]);
    raise_to_owner(&server, "ada", "bo");
    wait_recovered(&server);
    let session = bo_starts_a_kickoff(&server);

    let (mut sockets, opened) = open_sockets(&server);
    assert!(
        holds_snapshot_of(&opened[1], &session),
        "bo's opening frames: {:?}",
        opened[1]
    );
    for index in [0, 2] {
        let who = PEOPLE[index];
        let held = mentions(&opened[index], &session);
        assert!(!held, "{who}'s opening frames hold the chat");
    }
    publish_item_then_barrier(&server, &session);
    for (socket, who) in sockets.iter_mut().zip(PEOPLE) {
        let what = format!("the barrier frame for {who}");
        let ends = |frame: &Value| is_frame(frame, "trace_changed", "feature", "beta");
        let seen = frames_until(socket, &what, ends);
        let got = mentions(&seen, KICKOFF_LINE);
        assert_eq!(got, who == "bo", "{who}'s later frames: {seen:?}");
    }
    server.stop().expect("stop the server");
}

#[test]
fn server_stopping_reaches_everyone() {
    if skip("server_stopping_reaches_everyone") {
        return;
    }
    let (server, _dir) = serve_roles("ada", &[]);
    let mut carol = connect_ws_as(&server, "carol");
    frames_until(&mut carol, "hello", |frame| frame["type"] == "hello");
    let drains = begin_shutdown(&server.ctx);
    let seen = frames_until(&mut carol, "server_stopping", |frame| {
        frame["type"] == "server_stopping"
    });
    assert!(!seen.is_empty());
    server.stop_when_drained(drains).expect("stop the server");
}

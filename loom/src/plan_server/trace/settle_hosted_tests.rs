use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::Message;

use crate::plan_server::hosted::access::FeatureRole::Commenter;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{DocWriter, Peer, WriteOutcome, WriteReason};
use crate::plan_server::tests::support::{
    connect_ws_as, dial, get_as, json_body, origin, post_as, read_until, request,
    serve_hosted_with, skip, status, Socket,
};
use crate::plan_server::RunningServer;
use crate::planning::{project::Project, sections::normalized_hash};
use crate::test_git::{git, git_with_env};

use super::route_tests::put;
use super::settle_commit_tests::{init_configured, pre_commit};

const DOC: &str = "product/alpha/section_01.md";
const OTHER: &str = "product/alpha/section_02.md";
const TEXT: &str = "# Scope\n\nThe proposed scope.\n";
const PLAN: &str = "plans/alpha/PLAN-first.md";
const PLAN_TEXT: &str = "# First\n\nImplements: section_01\n\nBody.\n";
const BRIEF: &str = "plans/alpha/briefs/first/common.md";
const OWNER: &str = "owner";
const REVIEWER: &str = "reviewer";

struct TestServer(Option<RunningServer>);

impl Deref for TestServer {
    type Target = RunningServer;

    fn deref(&self) -> &RunningServer {
        self.0.as_ref().unwrap()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Some(server) = self.0.take() {
            let _ = server.stop();
        }
    }
}

impl TestServer {
    fn stop(mut self) {
        self.0.take().unwrap().stop().unwrap();
    }
}

fn server() -> TestServer {
    let server = serve_hosted_with(OWNER, &[(REVIEWER, Commenter)]);
    let root = server.ctx.root();
    fs::write(root.join("doc/product/alpha/index.md"),
        "# Alpha\n\n## Specification sections\n\n| # | Section |\n| --- | --- |\n| 01 | Scope |\n| 02 | Other |\n",
    ).unwrap();
    for path in [DOC, OTHER] {
        fs::write(root.join("doc").join(path), TEXT).unwrap();
    }
    put(
        root,
        "doc/plans/alpha/index.md",
        "# Engineering\n\n## 1. First (`PLAN-first.md`)\n\nCovers: section_01\n",
    );
    put(root, &format!("doc/{PLAN}"), PLAN_TEXT);
    put(root, &format!("doc/{BRIEF}"), "# Brief\n");
    init_configured(root);
    git(root, &["add", "--", "doc"]);
    git_with_env(
        root,
        &["commit", "-m", "Seed fixture"],
        &[
            ("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z"),
            ("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z"),
        ],
    );
    *server.ctx.project_mut() = Project::load(root).unwrap();
    TestServer(Some(server))
}

fn ok(response: &str) -> Value {
    assert_eq!(status(response), 200, "{response}");
    json_body(response)
}

fn settle_url() -> String {
    format!(
        "/api/settle?path={DOC}&hash={}&confirm=1",
        normalized_hash(TEXT)
    )
}

fn preview_url() -> String {
    format!("/api/reviews/settle-preview?feature=alpha&doc=doc/{DOC}")
}

fn version_url(path: &str) -> String {
    format!("/api/history?path={path}&kind=settle")
}

fn snapshot_url(history: &Value) -> String {
    let versions = history["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 1, "{history}");
    let id = versions[0]["id"].as_str().unwrap();
    format!("/api/reviews/snapshot?version={id}")
}

fn approve(server: &RunningServer) {
    let live = server.ctx.services().live().unwrap();
    let version = live
        .versions
        .get()
        .unwrap()
        .pin_current(Path::new(DOC), Author::Person(PersonId(REVIEWER.into())))
        .unwrap();
    ok(&post_as(
        server,
        REVIEWER,
        "/api/reviews/answer",
        "application/json",
        &json!({
            "doc_path": format!("doc/{DOC}"), "verdict": "approve", "version": version.0,
            "client_id": "initial-approval",
        })
        .to_string(),
    ));
}

/// Bound the entire preview, edit and snapshot exchange, even when one route deadlocks.
fn before(server: &RunningServer, deadline: Instant, method: &str, path: &str) -> Value {
    let raw = request(
        method,
        server,
        path,
        "",
        &[
            &origin(server),
            "X-Forwarded-User: owner",
            "X-Forwarded-Email: owner@example.com",
        ],
        "",
    );
    let mut stream = TcpStream::connect_timeout(&dial(server.local), time_left(deadline)).unwrap();
    stream.set_write_timeout(Some(time_left(deadline))).unwrap();
    stream.write_all(raw.as_bytes()).unwrap();
    let mut bytes = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        stream.set_read_timeout(Some(time_left(deadline))).unwrap();
        let count = stream
            .read(&mut chunk)
            .expect("route must finish within ten seconds");
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    ok(std::str::from_utf8(&bytes).unwrap())
}

fn time_left(deadline: Instant) -> Duration {
    let time = deadline.saturating_duration_since(Instant::now());
    assert!(!time.is_zero(), "the settle journey exceeded ten seconds");
    time
}

fn socket(server: &RunningServer) -> Socket {
    let mut socket = connect_ws_as(server, OWNER);
    read_until(&mut socket, "hello");
    socket
}

fn outcome(socket: &mut Socket, job: &Value, deadline: Instant) -> Value {
    loop {
        socket
            .get_ref()
            .set_read_timeout(Some(time_left(deadline)))
            .unwrap();
        if let Message::Text(frame) = socket.read().unwrap() {
            let frame: Value = serde_json::from_str(frame.as_str()).unwrap();
            if frame["type"] == "settle_commit" && frame["job"] == *job {
                return frame;
            }
        }
    }
}

#[test]
#[serial_test::serial]
fn test_settle_preview_and_snapshot_survive_commit_refusal() {
    if skip("test_settle_preview_and_snapshot_survive_commit_refusal") {
        return;
    }
    let server = server();
    let root = server.ctx.root();
    pre_commit(root, "touch hook-ran\nexit 1\n");
    let mut socket = socket(&server);
    approve(&server);
    let deadline = Instant::now() + Duration::from_secs(10);
    let preview = before(&server, deadline, "GET", &preview_url());
    assert_eq!(preview["reviewers"][0]["state"], "approved");
    let saved = before(&server, deadline, "POST", &settle_url());
    assert_eq!(saved["result"], "saved", "{saved}");
    let frame = outcome(&mut socket, &saved["commit"]["job"], deadline);
    assert_eq!(frame["state"], "not_committed", "{frame}");
    assert!(root.join("hook-ran").is_file(), "{frame}");
    let history = before(&server, deadline, "GET", &version_url(DOC));
    let snapshot = before(&server, deadline, "GET", &snapshot_url(&history));
    assert_eq!(snapshot["reviewers"], preview["reviewers"]);
    assert_eq!(snapshot["settled_by"]["id"], OWNER);
    assert_eq!(snapshot["open_threads"], preview["open_threads"]);
    server.stop();
}

#[test]
#[serial_test::serial]
fn test_settle_keeps_snapshot_when_a_review_arrives_during_commit() {
    if skip("test_settle_keeps_snapshot_when_a_review_arrives_during_commit") {
        return;
    }
    let server = server();
    let root = server.ctx.root();
    pre_commit(root, "touch hook-ran\nfor i in 1 2 3 4 5 6 7 8 9 10; do\n  test ! -f release-hook || exit 0\n  sleep 1\ndone\nexit 1\n");
    let mut socket = socket(&server);
    approve(&server);
    let deadline = Instant::now() + Duration::from_secs(10);
    let saved = before(&server, deadline, "POST", &settle_url());
    while !root.join("hook-ran").is_file() {
        thread::sleep(time_left(deadline).min(Duration::from_millis(20)));
    }
    let panel = ok(&post_as(
        &server,
        REVIEWER,
        "/api/reviews/answer",
        "application/json",
        &json!({
            "doc_path": format!("doc/{DOC}"), "verdict": "changes", "client_id": "late-answer",
            "body": "Please revise the scope.",
        })
        .to_string(),
    ));
    assert_eq!(panel["reviewers"][0]["state"], "changes_requested");
    fs::write(root.join("release-hook"), "").unwrap();
    let frame = outcome(&mut socket, &saved["commit"]["job"], deadline);
    assert_eq!(frame["state"], "committed", "{frame}");
    let history = before(&server, deadline, "GET", &version_url(DOC));
    let snapshot = before(&server, deadline, "GET", &snapshot_url(&history));
    assert_eq!(snapshot["reviewers"][0]["state"], "approved");
    assert_eq!(
        snapshot["reviewers"][0]["history"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(snapshot["open_threads"], 0);
    assert_eq!(
        git(root, &["show", "-s", "--format=%ae %ce", "HEAD"]).trim(),
        "owner@example.com test@example.com"
    );
    server.stop();
}

#[test]
#[serial_test::serial]
fn test_settle_preserves_a_keystroke_after_preview() {
    if skip("test_settle_preserves_a_keystroke_after_preview") {
        return;
    }
    let server = server();
    let live = server.ctx.services().live().unwrap();
    let reviewer = PersonId(REVIEWER.into());
    let peer = Peer {
        conn: ConnId(42),
        person: reviewer.clone(),
    };
    let opened = live.docs.open(&peer, DOC).unwrap();
    ok(&get_as(&server, OWNER, &preview_url()));
    let edit = live
        .docs
        .replace_as(
            Path::new(DOC),
            Author::Person(reviewer),
            2..2,
            "",
            "Updated ",
        )
        .unwrap();
    assert!(edit.is_some());
    ok(&post_as(
        &server,
        OWNER,
        &settle_url(),
        "application/json",
        "",
    ));
    let written = fs::read_to_string(server.ctx.root().join("doc").join(DOC)).unwrap();
    assert!(written.contains("\nSettled: "), "{written}");
    assert!(written.starts_with("# Updated Scope\n"), "{written}");
    assert_eq!(
        live.docs.text(Path::new(DOC)).as_deref(),
        Some(written.as_str())
    );
    live.docs.close(&peer, opened.channel);
    server.stop();
}

#[test]
#[serial_test::serial]
fn test_settle_all_records_a_snapshot_for_each_document() {
    if skip("test_settle_all_records_a_snapshot_for_each_document") {
        return;
    }
    let server = server();
    let saved = ok(&post_as(
        &server,
        OWNER,
        "/api/settle-all?feature=alpha&role=section&confirm=1",
        "application/json",
        "",
    ));
    assert_eq!(
        saved["settled"],
        json!([format!("doc/{DOC}"), format!("doc/{OTHER}")])
    );
    assert_eq!(saved["skipped"], json!([]));
    for path in [DOC, OTHER] {
        let history = ok(&get_as(&server, OWNER, &version_url(path)));
        let snapshot = ok(&get_as(&server, OWNER, &snapshot_url(&history)));
        assert_eq!(snapshot["settled_by"]["id"], OWNER);
        assert_eq!(snapshot["reviewers"], json!([]));
    }
    server.stop();
}

struct RefusingWriter(mpsc::Sender<(PathBuf, WriteReason)>);

impl DocWriter for RefusingWriter {
    fn edited(&self, _: &Path) {}

    fn write_now(&self, path: &Path, reason: WriteReason) -> WriteOutcome {
        self.0.send((path.to_owned(), reason)).unwrap();
        WriteOutcome::Failed {
            reason: "fixture write refusal".into(),
        }
    }

    fn last_close(&self, _: &Path) -> bool {
        false
    }
}

#[test]
#[serial_test::serial]
fn test_settle_refuses_when_a_live_brief_cannot_be_written() {
    if skip("test_settle_refuses_when_a_live_brief_cannot_be_written") {
        return;
    }
    let server = server();
    let root = server.ctx.root();
    let head = git(root, &["rev-parse", "HEAD"]);
    let live = server.ctx.services().live().unwrap();
    let person = PersonId(OWNER.into());
    let peer = Peer {
        conn: ConnId(42),
        person: person.clone(),
    };
    let opened = live.docs.open(&peer, BRIEF).unwrap();
    let brief = Path::new(BRIEF);
    let (writes, observed) = mpsc::channel();
    live.docs.set_writer(Arc::new(RefusingWriter(writes)));
    live.docs
        .apply_as(brief, Author::Person(person), "# Brief\n\nNew body.\n")
        .unwrap();
    let route = format!(
        "/api/settle?path={PLAN}&hash={}&confirm=1",
        normalized_hash(PLAN_TEXT)
    );
    let response = post_as(&server, OWNER, &route, "application/json", "");
    assert_eq!(status(&response), 500, "{response}");
    assert_eq!(
        observed.try_recv().unwrap(),
        (brief.to_owned(), WriteReason::BeforeSettle)
    );
    let history = ok(&get_as(&server, OWNER, &version_url(PLAN)));
    assert_eq!(history["versions"], json!([]));
    assert_eq!(plan_snapshots(&server.ctx), 0);
    assert_eq!(
        fs::read_to_string(root.join("doc").join(PLAN)).unwrap(),
        PLAN_TEXT
    );
    assert_eq!(git(root, &["rev-parse", "HEAD"]), head);
    live.docs.close(&peer, opened.channel);
    server.stop();
}

fn plan_snapshots(ctx: &crate::plan_server::context::PlanContext) -> u32 {
    crate::plan_server::records::Records::of(ctx)
        .unwrap()
        .read(|conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM settle_snapshots WHERE doc_path = ?1",
                [format!("doc/{PLAN}")],
                |row| row.get(0),
            )
        })
        .unwrap()
}

fn refuse_snapshot_inserts(ctx: &crate::plan_server::context::PlanContext) {
    crate::plan_server::records::Records::of(ctx)
        .unwrap()
        .write(|tx| {
            tx.execute_batch(
                "CREATE TRIGGER refuse BEFORE INSERT ON settle_snapshots
             BEGIN SELECT RAISE(ABORT, 'snapshot refused'); END;",
            )
        })
        .unwrap();
}

fn local_settle_context(root: &Path) -> Arc<crate::plan_server::context::PlanContext> {
    use crate::plan_server::context::PlanContext;
    use crate::plan_server::context_hosted::Hosted;
    use crate::plan_server::hosted::{config::HostedConfig, identity::IdentityGate};
    use crate::plan_server::records::{schema, Records};

    let ctx = PlanContext::for_test(root);
    let config = HostedConfig::for_tests(root.to_owned());
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(Records::open(root, &schema::all_parts()).unwrap()),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    crate::plan_server::files::install(&ctx);
    crate::plan_server::live::install(&ctx);
    ctx
}

fn settle_locally(
    ctx: &Arc<crate::plan_server::context::PlanContext>,
    path: &str,
    text: &str,
) -> u16 {
    use crate::plan_server::hosted::identity::open::nickname_person;
    use crate::plan_server::ids::{BrowserId, PublicId};
    use crate::plan_server::request::{ApiRequest, QueryParams};
    use crate::web_server::http::parse_head;

    let query = format!("path={path}&hash={}&confirm=1", normalized_hash(text));
    let person = nickname_person(&PersonId(OWNER.into()), "Owner").unwrap();
    let request = ApiRequest {
        ctx,
        head: &parse_head(b"POST /api/settle HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap()
            .unwrap(),
        person: Some(Arc::new(person)),
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        sign_out_url: None,
        query: QueryParams::parse(Some(&query)).unwrap(),
        body: Vec::new(),
    };
    super::settle_route::settle_route(&request).status
}

#[test]
fn test_snapshot_failure_reverses_only_an_intact_settle_mark() {
    use super::route_tests::{demo, SECTION_01};
    use std::sync::atomic::{AtomicBool, Ordering};

    for edit_mark in [false, true] {
        let dir = demo(&[]);
        let ctx = local_settle_context(dir.path());
        let file = dir.path().join(SECTION_01);
        let before = fs::read_to_string(&file).unwrap();
        refuse_snapshot_inserts(&ctx);
        let observed = Arc::new(AtomicBool::new(false));
        let applied = observed.clone();
        let edited = file.clone();
        ctx.services()
            .live()
            .unwrap()
            .docs
            .subscribe_edits(Box::new(move |_| {
                if applied.swap(true, Ordering::SeqCst) {
                    return;
                }
                let marked = fs::read_to_string(&edited).unwrap();
                assert!(marked.contains("Settled:"));
                let text = if edit_mark {
                    marked.replace("Settled:", "Edited:")
                } else {
                    format!("{marked}A concurrent edit.\n")
                };
                fs::write(&edited, text).unwrap();
            }));
        assert_eq!(
            settle_locally(&ctx, super::route_tests::SECTION_REL, &before),
            500
        );
        assert!(observed.load(Ordering::SeqCst));
        let after = fs::read_to_string(file).unwrap();
        if edit_mark {
            assert!(after.contains("Edited:"));
        } else {
            assert_eq!(after, format!("{before}A concurrent edit.\n"));
        }
        ctx.stop_workers().unwrap();
    }
}

/// A line inserted above the mark before the undo shifts it; the undo follows the shift and
/// never edits the bytes left at the mark's old offsets.
#[test]
fn test_undo_after_shift_never_edits_other_span() {
    use super::route_tests::{demo, SECTION_01};
    use std::sync::atomic::{AtomicBool, Ordering};

    let dir = demo(&[]);
    let ctx = local_settle_context(dir.path());
    let file = dir.path().join(SECTION_01);
    let before = fs::read_to_string(&file).unwrap();
    refuse_snapshot_inserts(&ctx);
    let observed = Arc::new(AtomicBool::new(false));
    let applied = observed.clone();
    let edited = file.clone();
    ctx.services()
        .live()
        .unwrap()
        .docs
        .subscribe_edits(Box::new(move |_| {
            if applied.swap(true, Ordering::SeqCst) {
                return;
            }
            let marked = fs::read_to_string(&edited).unwrap();
            fs::write(&edited, format!("A concurrent line.\n{marked}")).unwrap();
        }));
    assert_eq!(
        settle_locally(&ctx, super::route_tests::SECTION_REL, &before),
        500
    );
    assert!(observed.load(Ordering::SeqCst));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        format!("A concurrent line.\n{before}")
    );
    ctx.stop_workers().unwrap();
}

#[test]
fn test_failed_brief_flush_restores_the_plan_on_disk() {
    use super::route_tests::demo;
    let plan = "plans/demo/PLAN-first.md";
    let brief = "plans/demo/briefs/first/common.md";
    let dir = demo(&[(&format!("doc/{brief}"), "# Brief\n")]);
    let ctx = local_settle_context(dir.path());
    let live = ctx.services().live().unwrap();
    let peer = Peer {
        conn: ConnId(42),
        person: PersonId(OWNER.into()),
    };
    let opened = live.docs.open(&peer, brief).unwrap();
    let (writer, writes) = mpsc::channel();
    live.docs.set_writer(Arc::new(RefusingWriter(writer)));
    live.docs
        .apply_as(
            Path::new(brief),
            Author::Person(peer.person.clone()),
            "# New brief\n",
        )
        .unwrap();
    let file = dir.path().join("doc").join(plan);
    let before = fs::read_to_string(&file).unwrap();
    assert_eq!(settle_locally(&ctx, plan, &before), 500);
    assert_eq!(
        writes.try_recv().unwrap(),
        (brief.into(), WriteReason::BeforeSettle)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    live.docs.close(&peer, opened.channel);
    ctx.stop_workers().unwrap();
}

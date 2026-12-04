//! Contracts for the history routes in a running hosted planner: plan 1's role check on restore,
//! the missing-feature answer and the viewer's read, the lock on a running plan, version-id
//! ownership, and the version store `live::install` subscribes to the live events.
//!
//! The fixture is `serve_hosted_with`'s project (features `alpha` and `beta`) made a git
//! repository after the server starts. Versions are recorded with
//! `Versions::for_tests(server.ctx.root(), Records::of(&server.ctx))`, so the server reads the
//! same rows. Wire paths are doc-relative.

use std::fs;
use std::io;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::Message;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{ClientID, Doc, OffsetKind, Options, ReadTxn, Text, Transact, Update};

use super::{EditCause, VersionId, VersionKind, Versions};
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::records::Records;
use crate::plan_server::tests::support::{
    body, connect_ws_as, get_as, json_body, post_as, serve_hosted_with, skip, status, Socket,
};
use crate::plan_server::RunningServer;
use crate::test_git::{git, git_unchecked, RepoBuilder};

const ALPHA: &str = "product/alpha/index.md";
const BETA: &str = "product/beta/index.md";
const ROLE_TOO_LOW: &str = "Your role in this feature does not allow this.";
const NO_FEATURE: &str = "No feature here.";
const NO_VERSION: &str = "No such version.";

/// Make the server's project a repository whose first commit holds `paths` (under the root);
/// the server's runtime directory stays out of `git status`.
fn init_repo(server: &RunningServer, paths: &[&str]) -> String {
    let root = server.ctx.root();
    RepoBuilder::default().no_seed().init_in(root);
    fs::write(root.join(".git/info/exclude"), "runtime/\n").expect("exclude the runtime dir");
    let mut add = vec!["add", "--"];
    add.extend_from_slice(paths);
    git(root, &add);
    git(root, &["commit", "-q", "-m", "fixture"]);
    git(root, &["rev-parse", "HEAD"])
}

fn versions(server: &RunningServer) -> Versions {
    let records = Records::of(&server.ctx).expect("hosted records");
    Versions::for_tests(server.ctx.root(), records)
}

fn write_doc(server: &RunningServer, rel: &str, text: &str) {
    let file = server.ctx.root().join("doc").join(rel);
    fs::create_dir_all(file.parent().expect("parent")).expect("create doc dirs");
    fs::write(file, text).expect("write the document");
}

fn read_doc(server: &RunningServer, rel: &str) -> String {
    fs::read_to_string(server.ctx.root().join("doc").join(rel)).expect("read the document")
}

/// Write `text`, then version it.
fn version(server: &RunningServer, rel: &str, text: &str) -> VersionId {
    write_doc(server, rel, text);
    let kind = VersionKind::Edit {
        cause: EditCause::Pause,
    };
    versions(server)
        .make(Path::new(rel), kind)
        .expect("make")
        .expect("a new version")
}

fn restore_as(server: &RunningServer, who: &str, rel: &str, version: &VersionId) -> String {
    let body = json!({ "path": rel, "version": version.0, "with_errors": true });
    post_as(
        server,
        who,
        "/api/history/restore",
        "application/json",
        &body.to_string(),
    )
}

fn expect_refused(response: &str, status_code: u16, code: &str, message: &str) {
    assert_eq!(status(response), status_code, "{response}");
    let body = json_body(response);
    assert_eq!(body["error"], code, "{response}");
    assert_eq!(body["message"], message, "{response}");
}

fn eventually<T>(what: &str, limit: Duration, probe: impl Fn() -> Option<T>) -> T {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(Instant::now() < deadline, "within {limit:?}: {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn commenter_cannot_restore() {
    if skip("commenter_cannot_restore") {
        return;
    }
    let server = serve_hosted_with("ada", &[("cora", FeatureRole::Commenter)]);
    init_repo(&server, &["doc"]);
    let old = version(&server, ALPHA, "# alpha\n\nold text\n");
    write_doc(&server, ALPHA, "# alpha\n\ncurrent text\n");

    let refused = restore_as(&server, "cora", ALPHA, &old);
    expect_refused(&refused, 403, "forbidden_role", ROLE_TOO_LOW);
    assert_eq!(read_doc(&server, ALPHA), "# alpha\n\ncurrent text\n");
    let listed = get_as(&server, "cora", &format!("/api/history?path={ALPHA}"));
    assert_eq!(status(&listed), 200, "{listed}");
    let _ = server.stop();
}

fn missing_feature_routes(beta_version: &VersionId) -> Vec<String> {
    let nope = "product/nope/index.md";
    vec![
        format!("/api/history?path={BETA}"),
        "/api/history/feature?feature=beta".to_owned(),
        format!("/api/history/compare?path={BETA}&from={}", beta_version.0),
        format!("/api/history?path={nope}"),
        "/api/history/feature?feature=nope".to_owned(),
        format!("/api/history/compare?path={nope}&from={}", beta_version.0),
    ]
}

#[test]
fn missing_feature_gets_not_found_for_history() {
    if skip("missing_feature_gets_not_found_for_history") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    init_repo(&server, &["doc"]);
    let alpha = version(&server, ALPHA, "# alpha\n\nalpha words\n");
    let beta = version(&server, BETA, "# beta\n\nBETA-ONLY-TEXT\n");
    fs::remove_dir_all(server.ctx.root().join("doc/product/beta")).expect("remove beta");
    let first = format!("/api/history?path={BETA}");
    eventually("beta's history is gone", Duration::from_secs(5), || {
        (status(&get_as(&server, "ada", &first)) == 404).then_some(())
    });

    for route in missing_feature_routes(&beta) {
        let response = get_as(&server, "ada", &route);
        expect_refused(&response, 404, "not_found", NO_FEATURE);
        assert!(!response.contains("BETA-ONLY-TEXT"), "{route}: {response}");
    }
    assert_eq!(status(&get_as(&server, "vic", "/api/server")), 200);
    let listed = get_as(&server, "vic", &format!("/api/history?path={ALPHA}"));
    assert_eq!(status(&listed), 200, "a viewer reads history: {listed}");
    assert!(body(&listed).contains(&alpha.0), "{listed}");
    let _ = server.stop();
}

#[test]
fn locked_plan_cannot_be_restored() {
    if skip("locked_plan_cannot_be_restored") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    write_doc(&server, "plans/PLAN-x.md", "draft\n");
    init_repo(&server, &["doc"]);
    let draft = version(&server, "plans/PLAN-x.md", "draft\n");
    let plans = server.ctx.root().join("doc/plans");
    fs::rename(plans.join("PLAN-x.md"), plans.join("IN_PROGRESS-PLAN-x.md")).expect("rename");
    write_doc(&server, "plans/IN_PROGRESS-PLAN-x.md", "running\n");

    let refused = restore_as(&server, "ada", "plans/IN_PROGRESS-PLAN-x.md", &draft);
    assert_eq!(status(&refused), 409, "{refused}");
    assert!(body(&refused).to_lowercase().contains("lock"), "{refused}");
    assert_eq!(
        read_doc(&server, "plans/IN_PROGRESS-PLAN-x.md"),
        "running\n"
    );
    let _ = server.stop();
}

/// One tab with `ALPHA` open: its socket, channel and UTF-16 copy of the document.
struct Tab {
    socket: Socket,
    channel: u16,
    doc: Doc,
}

impl Tab {
    fn open(server: &RunningServer, who: &str) -> Tab {
        let mut socket = connect_ws_as(server, who);
        socket
            .get_mut()
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("read timeout");
        let open = json!({"type": "live", "command": "open", "path": ALPHA});
        socket
            .send(Message::text(open.to_string()))
            .expect("send open");
        let channel = next_frame(&mut socket, "the opened reply", |message| {
            let Message::Text(text) = message else {
                return None;
            };
            let value: Value = serde_json::from_str(text.as_str()).ok()?;
            (value["type"] == "live" && value["event"] == "opened")
                .then(|| value["channel"].as_u64().expect("channel") as u16)
        });
        let step2 = next_frame(&mut socket, "the sync step 2", |message| {
            sync_payload(message, channel)
        });
        let doc = Doc::with_options(Options {
            client_id: ClientID::new(7101),
            offset_kind: OffsetKind::Utf16,
            ..Default::default()
        });
        let update = Update::decode_v1(&step2).expect("decode step 2");
        doc.transact_mut()
            .apply_update(update)
            .expect("apply step 2");
        Tab {
            socket,
            channel,
            doc,
        }
    }

    fn insert(&mut self, at: u32, chunk: &str) {
        let before = self.doc.transact().state_vector();
        let text = self.doc.get_or_insert_text("text");
        text.insert(&mut self.doc.transact_mut(), at, chunk);
        let update = self.doc.transact().encode_diff_v1(&before);
        let sync = SyncMessage::Update(update).encode_v1();
        let bytes = frame::encode(Kind::Sync, self.channel, &sync);
        self.socket
            .send(Message::binary(bytes))
            .expect("send the update");
    }
}

fn sync_payload(message: Message, channel: u16) -> Option<Vec<u8>> {
    let Message::Binary(bytes) = message else {
        return None;
    };
    let (Kind::Sync, on, payload) = frame::decode(&bytes)? else {
        return None;
    };
    match SyncMessage::decode_v1(payload).ok()? {
        SyncMessage::SyncStep2(update) | SyncMessage::Update(update) if on == channel => {
            Some(update)
        }
        _ => None,
    }
}

fn next_frame<T>(socket: &mut Socket, what: &str, mut pick: impl FnMut(Message) -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match socket.read() {
            Ok(message) => {
                if let Some(value) = pick(message) {
                    return value;
                }
            }
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(other) => panic!("socket failed while waiting for {what}: {other}"),
        }
    }
    panic!("within 5 s: {what}");
}

/// The id of a listed version whose kind is `edit`.
fn listed_edit(server: &RunningServer, who: &str) -> Option<String> {
    let response = get_as(server, who, &format!("/api/history?path={ALPHA}"));
    if status(&response) != 200 {
        return None;
    }
    let page = json_body(&response);
    page["versions"]
        .as_array()?
        .iter()
        .find(|view| view["kind"] == "edit")
        .and_then(|view| view["id"].as_str().map(str::to_owned))
}

#[test]
fn pause_version_appears_in_a_running_server() {
    if skip("pause_version_appears_in_a_running_server") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let root = server.ctx.root().to_path_buf();
    init_repo(&server, &["doc/product/index.md"]);
    let head = git(&root, &["rev-parse", "HEAD"]);
    let porcelain = git(&root, &["status", "--porcelain"]);
    let mut tab = Tab::open(&server, "ada");
    tab.insert(0, "v2 ");

    let id = eventually("a pause version is listed", Duration::from_secs(8), || {
        listed_edit(&server, "ada")
    });
    let compare = get_as(
        &server,
        "ada",
        &format!("/api/history/compare?path={ALPHA}&from={id}&to=current"),
    );
    assert_eq!(status(&compare), 200, "{compare}");
    let passages = json_body(&compare)["passages"].clone();
    assert_eq!(passages, json!([]), "the version is the current text");
    let hidden = ["show-ref", "--verify", "refs/loom/versions/features/alpha"];
    assert!(
        git_unchecked(&root, &hidden).status.success(),
        "the hidden ref"
    );
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&root, &["status", "--porcelain"]), porcelain);
    drop(tab);
    let _ = server.stop();
}

/// A commit on branch `side` that changes alpha's document; `main` is checked out again.
fn side_commit(server: &RunningServer) -> String {
    let root = server.ctx.root();
    git(root, &["checkout", "-q", "-b", "side"]);
    write_doc(server, ALPHA, "# alpha\n\nSIDE-BRANCH-TEXT\n");
    git(root, &["add", "--", &format!("doc/{ALPHA}")]);
    git(root, &["commit", "-q", "-m", "side change"]);
    let id = git(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "-q", "main"]);
    id
}

fn assert_no_version(response: &str, secrets: &[&str]) {
    expect_refused(response, 404, "not_found", NO_VERSION);
    for secret in secrets {
        assert!(!response.contains(secret), "{response}");
    }
}

#[test]
fn foreign_version_id_is_not_found() {
    if skip("foreign_version_id_is_not_found") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let initial = init_repo(&server, &["doc"]);
    let alpha_text = read_doc(&server, ALPHA);
    let beta = version(&server, BETA, "# beta\n\nBETA-ONLY-TEXT\n");
    let side = side_commit(&server);
    let secrets = ["BETA-ONLY-TEXT", "SIDE-BRANCH-TEXT"];
    let compare = |from: &str| format!("/api/history/compare?path={ALPHA}&from={from}");

    for route in [
        compare(&beta.0),
        compare(&side),
        format!(
            "/api/history/restore-preview?path={ALPHA}&version={}",
            beta.0
        ),
    ] {
        assert_no_version(&get_as(&server, "ada", &route), &secrets);
    }
    assert_no_version(&restore_as(&server, "ada", ALPHA, &beta), &secrets);
    assert_eq!(read_doc(&server, ALPHA), alpha_text, "alpha is unchanged");
    let own = get_as(&server, "ada", &compare(&initial));
    assert_eq!(
        status(&own),
        200,
        "a commit on the branch at this path: {own}"
    );
    let _ = server.stop();
}

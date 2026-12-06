//! Contracts of file attachments in room posts: a person attaches a file they uploaded
//! themselves, and another person's upload id is answered exactly as an id nobody uploaded.

use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tempfile::TempDir;

use super::records::{self, NewChat};
use super::test_host::{until, Host};
use crate::plan_server::chat::{self, guidance::FixedGuidance};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
use crate::plan_server::ids::{BrowserId, ConnCtx, PublicId};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{schema, Records};
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::plan_server::tests::support::project;
use crate::plan_server::uploads;
use crate::plan_server::wire::message::ClientMessage;
use crate::plan_server::ws::dispatch::dispatch;
use crate::plan_session::bridge::Bridge;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};
use crate::web_server::http::parse_head;

const ROOM: &str = "room";
/// Well formed, and nobody uploaded it.
const NOBODY: &str = "0123456789abcdef";

struct Fixture {
    ctx: Arc<PlanContext>,
    bridge: Arc<Bridge>,
    store: Arc<Records>,
    _config: crate::user_config::UserConfigRedirect,
    _tmp: TempDir,
}

fn hosted_context(root: &std::path::Path) -> Arc<PlanContext> {
    let runtime = runtime_paths_under(&root.join("runtime"), root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let config = HostedConfig::for_tests(root.to_owned());
    let bind = BindInfo::hosted(config.listen, &config);
    let ctx =
        PlanContext::unloaded(root.into(), runtime.clone(), bind, Default::default()).unwrap();
    ctx.load_project(ReadOnly::from_problems(Vec::new()))
        .unwrap();
    let records = Records::open(&runtime.dir, &schema::all_parts()).unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(records),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    Arc::new(ctx)
}

/// A hosted planner with feature alpha, one room on it, and A and B editors there.
fn fixture() -> Fixture {
    let tmp = project();
    std::fs::create_dir_all(tmp.path().join("doc/product/alpha")).unwrap();
    std::fs::write(tmp.path().join("doc/product/alpha/index.md"), "# Alpha\n").unwrap();
    let config = crate::user_config::redirect_user_config(tmp.path().join("config.toml"));
    let ctx = hosted_context(tmp.path());
    crate::plan_server::hosted::access::FrameFilter::install_if_hosted(&ctx);
    ctx.services().set_text_store(Default::default());
    let home = tmp.path().to_owned();
    let installed = chat::install_with(
        &ctx,
        Arc::new(Host::default()),
        Arc::new(FixedGuidance),
        |c| {
            c.home = home;
            c.claude_bin = "/nonexistent/claude".into();
            c.tick = Duration::from_millis(10);
        },
    );
    assert!(installed);
    let bridge = ctx.services().bridge().unwrap();
    let (done, ready) = mpsc::channel();
    bridge.on_recovered(Box::new(move |_| {
        let _ = done.send(());
    }));
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    let store = Records::of(&ctx).unwrap();
    let fixture = Fixture {
        ctx,
        bridge,
        store,
        _config: config,
        _tmp: tmp,
    };
    fixture.seed();
    fixture
}

impl Fixture {
    fn seed(&self) {
        self.store
            .write(|tx| {
                for who in ["a", "b"] {
                    tx.execute(
                        "INSERT INTO role_grants VALUES ('alpha',?1,'editor','admin','now')",
                        [who],
                    )?;
                }
                let chat = NewChat {
                    id: ROOM.into(),
                    name: ROOM.into(),
                    feature: "alpha".into(),
                    plan: None,
                    offer: None,
                    started_by: PersonId("a".into()),
                    start_client_id: None,
                    started_at: chrono::Utc::now().to_rfc3339(),
                };
                records::insert_chat(tx, &chat).map(|_| ())
            })
            .unwrap();
    }

    fn messages(&self) -> Vec<records::MessageRow> {
        self.store.read(|db| records::messages(db, ROOM)).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.bridge.abort();
        self.ctx.stop_workers().unwrap();
    }
}

fn person(who: &str) -> Person {
    Person {
        id: PersonId(who.into()),
        display_name: who.into(),
        avatar: None,
        email: None,
        groups: Vec::new(),
    }
}

/// Store `body` through `POST /api/attachments` as `who` and answer the upload id.
fn upload(ctx: &Arc<PlanContext>, who: &str, name: &str, body: &str) -> String {
    let route = uploads::routes().into_iter().next().unwrap();
    let raw = format!(
        "POST /api/attachments?name={name} HTTP/1.1\r\nHost: localhost\r\n\
         Content-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let head = parse_head(raw.as_bytes()).unwrap().unwrap();
    let Ok(query) = QueryParams::parse(Some(&format!("name={name}"))) else {
        panic!("the query does not parse");
    };
    let response = (route.handler)(&ApiRequest {
        ctx,
        person: Some(Arc::new(person(who))),
        sign_out_url: None,
        head: &head,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        query,
        body: body.as_bytes().to_vec(),
    });
    let answer: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(
        response.status, 200,
        "{who} could not upload {name}: {answer}"
    );
    answer["id"].as_str().unwrap().to_owned()
}

struct Tab {
    conn: ConnCtx,
    frames: mpsc::Receiver<Arc<String>>,
}

impl Tab {
    fn new(ctx: &PlanContext, who: &str) -> Self {
        let mut conn = ctx.conn_ctx(BrowserId::mint().unwrap());
        conn.person = Some(Arc::new(person(who)));
        Self {
            frames: ctx.hub().register(&conn),
            conn,
        }
    }

    /// Post `hello` to Claude in the room with one file attachment.
    fn post_file(&self, ctx: &Arc<PlanContext>, client: &str, id: &str, name: &str) {
        let command = json!({"command":"post", "chat":ROOM, "feature":"alpha",
            "client_id":client, "text":"hello", "to_claude":true,
            "attachments":[{"kind":"file", "id":id, "name":name}]});
        dispatch(
            ctx,
            &self.conn,
            ClientMessage::Chat(serde_json::from_value(command).unwrap()),
        );
    }

    /// The next refusing `result` frame, as sent. An accepted post's frame is skipped, so a
    /// post that should be refused and is accepted times out here.
    fn result(&self) -> String {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let frame = self
                .frames
                .recv_timeout(end.saturating_duration_since(Instant::now()))
                .expect("a result frame for the post");
            let value: Value = serde_json::from_str(&frame).unwrap();
            if value["frame"] == "result" && value["ok"] != true {
                return frame.to_string();
            }
        }
    }
}

#[test]
#[serial_test::serial]
fn test_room_post_carries_own_upload() {
    let f = fixture();
    let id = upload(&f.ctx, "a", "notes.txt", "meeting notes\n");
    let tab = Tab::new(&f.ctx, "a");
    tab.post_file(&f.ctx, "with-file", &id, "notes.txt");
    until(|| f.messages().iter().any(|row| row.client_id == "with-file"));
    let rows = f.messages();
    let row = rows
        .iter()
        .find(|row| row.client_id == "with-file")
        .unwrap();
    assert!(
        row.attachments_json.contains("notes.txt"),
        "the message's attachment block does not name notes.txt: {}",
        row.attachments_json
    );
}

#[test]
#[serial_test::serial]
fn test_room_refuses_foreign_upload() {
    let f = fixture();
    let own = upload(&f.ctx, "a", "notes.txt", "meeting notes\n");
    let foreign = upload(&f.ctx, "b", "secret.txt", "the secret\n");
    assert_ne!(own, foreign);
    let tab = Tab::new(&f.ctx, "a");
    // The control: A's own upload is accepted, so a refusal below is about ownership.
    tab.post_file(&f.ctx, "own", &own, "notes.txt");
    until(|| f.messages().iter().any(|row| row.client_id == "own"));
    let before = f.messages().len();
    tab.post_file(&f.ctx, "attempt", &foreign, "secret.txt");
    let foreign_answer = tab.result().replace(&foreign, "<id>");
    tab.post_file(&f.ctx, "attempt", NOBODY, "secret.txt");
    let missing_answer = tab.result().replace(NOBODY, "<id>");
    let refused: Value = serde_json::from_str(&foreign_answer).unwrap();
    assert_eq!(
        refused["ok"], false,
        "a foreign upload was accepted: {foreign_answer}"
    );
    assert_eq!(foreign_answer, missing_answer);
    let rows = f.messages();
    assert_eq!(rows.len(), before, "a refused post was stored");
    assert!(rows
        .iter()
        .all(|row| !row.attachments_json.contains("secret")));
}

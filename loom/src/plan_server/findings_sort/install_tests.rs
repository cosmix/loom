//! The service through its routes and hooks, over a spawner that records its starts.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::install::{install_with, session_ended};
use super::spawner::{start_error, submitted, RealSortSpawner};
use super::{Requested, SortFinish, SortMode, SortSpawner, Trigger};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::open::nickname_person;
use crate::plan_server::hosted::identity::{IdentityGate, PersonId};
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{schema, Records};
use crate::plan_server::request::{ApiRequest, ApiResponse, QueryParams};
use crate::plan_server::routes::{all_routes, find, Lookup};
use crate::plan_server::wire::server::{MissingPrereq, PrereqKind};
use crate::plan_session::bridge::BridgeError;
use crate::plan_session::kind::SessionKind;
use crate::planning::findings::apply::SubmittedBatch;
use crate::planning::guidance::sort::result_path;
use crate::planning::runtime::runtime_paths_under;
use crate::planning::watch::{Batch, OwnWrites};
use crate::user_config::redirect_user_config;
use crate::web_server::http::parse_head;

const LEDGER: &str = "# Findings\n\n## F-1 Flag\n\nStatus: open\n\nRename the flag.\n";
const LEDGER_REL: &str = "doc/plans/alpha/findings.md";
const PLAN: &str = "doc/plans/alpha/PLAN-one.md";
const SORT_PATH: &str = "/api/findings/sort";

#[derive(Default)]
struct Recorder {
    starts: Mutex<Vec<(String, Vec<String>, SortMode)>>,
    finished: Mutex<Vec<String>>,
    busy: Mutex<bool>,
}

impl SortSpawner for Recorder {
    fn start_sort(&self, feature: &str, ids: &[String], mode: SortMode) -> anyhow::Result<String> {
        if *self.busy.lock().unwrap() {
            return Err(start_error(BridgeError::Busy("a background session")));
        }
        let mut starts = self.starts.lock().unwrap();
        starts.push((feature.to_owned(), ids.to_vec(), mode));
        Ok(format!("sort-{}", starts.len()))
    }

    fn stop(&self, _session: &str) {}

    fn finish(&self, session: &str) -> SortFinish {
        self.finished.lock().unwrap().push(session.to_owned());
        SortFinish::NoResult
    }

    fn changed(&self, _feature: &str) {}
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn project() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    write(temp.path(), "doc/product/alpha/index.md", "# Alpha\n");
    write(temp.path(), LEDGER_REL, LEDGER);
    write(temp.path(), PLAN, "# One\n\nImplements: none\n");
    temp
}

fn installed(ctx: &Arc<PlanContext>) -> Arc<Recorder> {
    let recorder = Arc::new(Recorder::default());
    install_with(ctx, recorder.clone());
    recorder
}

fn starts(recorder: &Recorder) -> Vec<(String, Vec<String>, SortMode)> {
    recorder.starts.lock().unwrap().clone()
}

fn call(
    ctx: &Arc<PlanContext>,
    method: &str,
    path: &str,
    person: Option<&str>,
    body: &str,
) -> ApiResponse {
    let routes = all_routes();
    let Lookup::Found(route) = find(&routes, method, path) else {
        panic!("no route {method} {path}");
    };
    let head = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
    let person = person.map(|id| Arc::new(nickname_person(&PersonId(id.into()), id).unwrap()));
    (route.handler)(&ApiRequest {
        ctx,
        head: &parse_head(head.as_bytes()).unwrap().unwrap(),
        person,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        sign_out_url: None,
        query: QueryParams::parse(None).unwrap(),
        body: body.as_bytes().to_vec(),
    })
}

fn load_trace(ctx: &Arc<PlanContext>, person: Option<&str>) -> Value {
    let response = call(ctx, "GET", "/api/trace/alpha", person, "");
    assert_eq!(response.status, 200);
    serde_json::from_slice(&response.body).unwrap()
}

fn sort_now(ctx: &Arc<PlanContext>, person: Option<&str>) -> (u16, Value) {
    let body = json!({ "feature": "alpha" }).to_string();
    let response = call(ctx, "POST", SORT_PATH, person, &body);
    let value = serde_json::from_slice(&response.body).unwrap();
    (response.status, value)
}

/// A hosted context where `bo` edits `alpha` and everyone else reads it.
fn hosted(root: &Path) -> Arc<PlanContext> {
    let ctx = PlanContext::for_test(root);
    let mut config = HostedConfig::for_tests(root.to_owned());
    // Without a configured superowner the first visitor is raised to one.
    config.superowners = vec!["ada".to_owned()];
    let records = Arc::new(Records::open(root, &schema::all_parts()).unwrap());
    records
        .write(|tx| {
            tx.execute(
                "INSERT INTO role_grants VALUES ('alpha', 'bo', 'editor', 'ada', 'today')",
                [],
            )
        })
        .unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records,
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    ctx
}

#[test]
fn a_load_by_an_editor_starts_one_sort_and_shows_it_running() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    let ctx = hosted(temp.path());
    let recorder = installed(&ctx);

    let view = load_trace(&ctx, Some("bo"));
    load_trace(&ctx, Some("bo"));

    let one = (
        "alpha".to_owned(),
        vec!["F-1".to_owned()],
        SortMode::Unsorted,
    );
    assert_eq!(starts(&recorder), [one]);
    assert_eq!(view["findings_sort"]["state"], "running");
    assert_eq!(view["findings_sort"]["unsorted"], 1);
}

#[test]
fn a_viewer_neither_starts_a_sort_nor_may_ask_for_one() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    let ctx = hosted(temp.path());
    let recorder = installed(&ctx);

    let view = load_trace(&ctx, Some("carol"));
    let (status, body) = sort_now(&ctx, Some("carol"));

    assert_eq!(starts(&recorder), []);
    assert_eq!(view["findings_sort"]["state"], "idle");
    assert_eq!((status, &body["error"]), (403, &json!("forbidden_role")));
}

#[test]
fn sort_now_starts_when_asked_in_manual_mode_and_a_load_does_not() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    write(
        temp.path(),
        ".loom/work/config.toml",
        "[planning]\nfindings_sort = \"manual\"\n",
    );
    let ctx = PlanContext::for_test(temp.path());
    let recorder = installed(&ctx);

    assert_eq!(load_trace(&ctx, None)["findings_sort"]["state"], "manual");
    assert_eq!(starts(&recorder), []);

    assert_eq!(sort_now(&ctx, None), (200, json!({ "result": "started" })));
    assert_eq!(starts(&recorder).len(), 1);
}

#[test]
fn sort_now_is_a_conflict_while_sorting_is_off() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    write(
        temp.path(),
        "user.toml",
        "[plan]\nfindings_sort = \"off\"\n",
    );
    let ctx = PlanContext::for_test(temp.path());
    let recorder = installed(&ctx);

    let (status, body) = sort_now(&ctx, None);

    assert_eq!((status, &body["error"]), (409, &json!("refused")));
    assert!(body["message"].as_str().unwrap().contains("is off"));
    assert_eq!(starts(&recorder), []);
}

#[test]
fn an_unreadable_setting_sorts_nothing() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    write(
        temp.path(),
        "user.toml",
        "[plan]\nfindings_sort = \"never\"\n",
    );
    let ctx = PlanContext::for_test(temp.path());
    let recorder = installed(&ctx);

    assert_eq!(load_trace(&ctx, None)["findings_sort"]["state"], "off");
    assert_eq!(sort_now(&ctx, None).0, 409);
    assert_eq!(starts(&recorder), []);
}

#[test]
fn a_read_only_server_sorts_nothing() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    let missing = MissingPrereq {
        what: PrereqKind::Claude,
        message: "claude is missing".to_owned(),
        fix: String::new(),
    };
    let ctx = PlanContext::new(
        temp.path().to_path_buf(),
        ReadOnly::from_problems(vec![missing]),
        BindInfo::new("127.0.0.1:0".parse().unwrap(), "t"),
        OwnWrites::default(),
    );
    let ctx = Arc::new(ctx.unwrap());
    let recorder = installed(&ctx);

    load_trace(&ctx, None);
    let (status, body) = sort_now(&ctx, None);

    assert_eq!((status, &body["error"]), (403, &json!("read_only")));
    assert_eq!(starts(&recorder), []);
}

fn run_batch(ctx: &Arc<PlanContext>) {
    let batch = Batch::default();
    ctx.project_mut().refresh(&batch).unwrap();
    for hook in ctx.batch_hooks() {
        hook(ctx, &batch);
    }
}

#[test]
fn a_plan_that_finishes_starts_one_recheck() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    let ctx = PlanContext::for_test(temp.path());
    let recorder = installed(&ctx);

    run_batch(&ctx);
    assert_eq!(starts(&recorder), []);

    let done = temp.path().join("doc/plans/alpha/DONE-PLAN-one.md");
    std::fs::rename(temp.path().join(PLAN), done).unwrap();
    run_batch(&ctx);
    run_batch(&ctx);

    let one = (
        "alpha".to_owned(),
        vec!["F-1".to_owned()],
        SortMode::Recheck,
    );
    assert_eq!(starts(&recorder), [one]);
}

#[test]
fn a_busy_slot_queues_the_sort_until_a_background_session_ends() {
    let temp = project();
    let _user = redirect_user_config(temp.path().join("user.toml"));
    let ctx = PlanContext::for_test(temp.path());
    let recorder = installed(&ctx);
    let queue = ctx.services().sort_queue().unwrap();

    *recorder.busy.lock().unwrap() = true;
    assert_eq!(queue.request("alpha", Trigger::SortNow), Requested::Queued);
    *recorder.busy.lock().unwrap() = false;
    session_ended(&queue, "chat", &SessionKind::Authoring);
    assert_eq!(starts(&recorder), []);
    session_ended(&queue, "summary", &SessionKind::Summary);
    assert_eq!(starts(&recorder).len(), 1);
    assert!(recorder.finished.lock().unwrap().is_empty());

    session_ended(&queue, "sort-1", &SessionKind::FindingsSort);
    assert_eq!(*recorder.finished.lock().unwrap(), ["sort-1"]);
}

fn with_runtime(root: &Path) -> Arc<PlanContext> {
    let runtime = runtime_paths_under(&root.join("runtime"), root).unwrap();
    let ctx = PlanContext::new(
        root.to_path_buf(),
        ReadOnly::from_problems(Vec::new()),
        BindInfo::new("127.0.0.1:0".parse().unwrap(), "t"),
        OwnWrites::default(),
    );
    Arc::new(ctx.unwrap().with_runtime(runtime))
}

#[test]
fn a_result_file_is_applied_once() {
    let temp = project();
    let ctx = with_runtime(temp.path());
    let spawner = RealSortSpawner::new(&ctx);
    let result = result_path(ctx.runtime(), "s1");
    let decision = json!({"entries": [{"id": "F-1", "importance": "high"}], "groups": []});
    std::fs::create_dir_all(result.parent().unwrap()).unwrap();
    std::fs::write(&result, decision.to_string()).unwrap();
    let batch = SubmittedBatch::of(LEDGER, &["F-1".to_owned()]);

    assert_eq!(spawner.finish("unknown"), SortFinish::NoResult);
    spawner.remember("s1", "alpha", batch);
    let applied = SortFinish::Applied {
        applied: 1,
        refused: 0,
    };

    assert_eq!(spawner.finish("s1"), applied);
    assert_eq!(spawner.finish("s1"), SortFinish::NoResult);
    let ledger = std::fs::read_to_string(temp.path().join(LEDGER_REL)).unwrap();
    assert!(ledger.contains("Sorted: "), "{ledger}");
    assert!(!result.exists());
}

#[test]
fn an_unreadable_result_is_reported_and_leaves_the_ledger() {
    let temp = project();
    let ctx = with_runtime(temp.path());
    let spawner = RealSortSpawner::new(&ctx);
    let result = result_path(ctx.runtime(), "s2");
    std::fs::create_dir_all(result.parent().unwrap()).unwrap();
    std::fs::write(&result, "not json").unwrap();
    spawner.remember("s2", "alpha", SubmittedBatch::default());

    let finished = spawner.finish("s2");

    assert!(matches!(finished, SortFinish::Malformed(_)), "{finished:?}");
    let ledger = std::fs::read_to_string(temp.path().join(LEDGER_REL)).unwrap();
    assert_eq!(ledger, LEDGER);
}

#[test]
fn a_recheck_leaves_a_never_sorted_entry_it_keeps_open_for_the_next_sort() {
    let temp = project();
    let ctx = with_runtime(temp.path());
    let spawner = RealSortSpawner::new(&ctx);
    let result = result_path(ctx.runtime(), "s3");
    let decision = json!({"entries": [{"id": "F-1", "importance": "high"}], "groups": []});
    std::fs::create_dir_all(result.parent().unwrap()).unwrap();
    std::fs::write(&result, decision.to_string()).unwrap();
    let ids = ["F-1".to_owned()];
    let batch = submitted(&ctx, "alpha", &ids, SortMode::Recheck).unwrap();
    spawner.remember("s3", "alpha", batch);

    let finished = spawner.finish("s3");

    let accepted = SortFinish::Applied {
        applied: 1,
        refused: 0,
    };
    assert_eq!(finished, accepted, "the recheck must not read as empty");
    let ledger = std::fs::read_to_string(temp.path().join(LEDGER_REL)).unwrap();
    assert_eq!(ledger, LEDGER);
}

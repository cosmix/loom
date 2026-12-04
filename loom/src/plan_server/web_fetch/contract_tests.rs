//! Contract `solo-fetch-policy-in-config`: a solo planner keeps its web fetch policy in loom's
//! configuration (`plan.web_fetch_mode`, `plan.web_fetch_hosts`), never in `web-fetch.json`.
//!
//! The routes run on the test thread through `web_fetch::routes()`'s handlers, the way the
//! router calls them after its gate: `user_config::redirect_user_config` is per thread, so a
//! loopback request served on a worker thread could never see the redirected user file.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::routes;
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::request::{ApiRequest, ApiResponse, QueryParams};
use crate::plan_server::routes::Method;
use crate::test_git::TestRepo;
use crate::user_config::redirect_user_config;
use crate::web_server::http::parse_head;

const PATH: &str = "/api/web-fetch";

/// One web fetch route answered on this thread, as the router calls it once its gate admits
/// the holder.
fn call(ctx: &Arc<PlanContext>, method: Method, body: Option<Value>) -> ApiResponse {
    let route = routes()
        .into_iter()
        .find(|route| route.path == PATH && route.method == method)
        .expect("web_fetch::routes() holds the route");
    let (verb, extra) = match &body {
        Some(_) => ("POST", "Content-Type: application/json\r\n"),
        None => ("GET", ""),
    };
    let raw = format!("{verb} {PATH} HTTP/1.1\r\nHost: localhost\r\n{extra}\r\n");
    let head = parse_head(raw.as_bytes()).unwrap().unwrap();
    let browser = BrowserId::parse(&"ab".repeat(16)).unwrap();
    let public_id = PublicId::mint();
    let request = ApiRequest {
        ctx,
        head: &head,
        browser: &browser,
        public_id: &public_id,
        person: None,
        sign_out_url: None,
        query: QueryParams::parse(head.query.as_deref()).unwrap(),
        body: body
            .map(|value| value.to_string().into_bytes())
            .unwrap_or_default(),
    };
    (route.handler)(&request)
}

fn json_of(response: &ApiResponse) -> Value {
    serde_json::from_slice(&response.body).expect("a JSON body")
}

fn read(ctx: &Arc<PlanContext>) -> Value {
    let response = call(ctx, Method::Get, None);
    assert_eq!(response.status, 200, "{}", json_of(&response));
    json_of(&response)
}

/// Save `mode` and `domains` on the revision the planner answers now.
fn save(ctx: &Arc<PlanContext>, mode: &str, domains: &[&str]) -> ApiResponse {
    let revision = read(ctx)["revision"].clone();
    let body = json!({"mode": mode, "domains": domains, "revision": revision});
    call(ctx, Method::Post, Some(body))
}

/// A git repository holding one product document; `.loom/work/config.toml` when `project_file`.
fn repository(project_file: bool) -> TempDir {
    let dir = tempfile::tempdir().expect("a temp repository");
    TestRepo::builder().no_seed().init_in(dir.path());
    fs::create_dir_all(dir.path().join("doc/product")).unwrap();
    fs::write(dir.path().join("doc/product/index.md"), "# Demo\n").unwrap();
    if project_file {
        fs::create_dir_all(dir.path().join(".loom/work")).unwrap();
        fs::write(project_config(dir.path()), "").unwrap();
    }
    dir
}

fn project_config(root: &Path) -> PathBuf {
    root.join(".loom/work/config.toml")
}

fn toml_at(path: &Path) -> toml::Value {
    toml::from_str(&fs::read_to_string(path).unwrap_or_default()).expect("a TOML file")
}

fn assert_policy_in(path: &Path, table: &str, mode: &str, hosts: &str) {
    let doc = toml_at(path);
    let section = doc.get(table);
    let field = |name: &str| section.and_then(|t| t.get(name)).and_then(|v| v.as_str());
    let shown = format!("{}: {doc}", path.display());
    assert_eq!(field("web_fetch_mode"), Some(mode), "{shown}");
    assert_eq!(field("web_fetch_hosts"), Some(hosts), "{shown}");
}

fn assert_no_runtime_file(ctx: &PlanContext) {
    let file = ctx.runtime().dir.join("web-fetch.json");
    assert!(!file.exists(), "{} was written", file.display());
}

/// No `.loom/work`: the user file holds both keys in `[plan]` and the GET answers them.
fn saves_to_the_user_file(home: &TempDir) {
    let user = home.path().join("user-a.toml");
    let _redirect = redirect_user_config(user.clone());
    let repo = repository(false);
    let ctx = PlanContext::for_test(repo.path());
    let response = save(&ctx, "listed", &["example.com"]);
    assert_eq!(response.status, 200, "{}", json_of(&response));
    assert_policy_in(&user, "plan", "listed", "example.com");
    let after = read(&ctx);
    assert_eq!(after["mode"], "listed", "{after}");
    assert_eq!(after["domains"], json!(["example.com"]), "{after}");
    assert!(
        !project_config(repo.path()).exists(),
        "a project file appeared"
    );
    assert_no_runtime_file(&ctx);
}

/// `.loom/work/config.toml` exists and the user file holds `never`: both keys go to the
/// project file's `[planning]` table; then a read-only project file refuses the next save.
fn saves_to_the_project_file(home: &TempDir) {
    let user = home.path().join("user-b.toml");
    let user_text = "[plan]\nweb_fetch_mode = \"never\"\n";
    fs::write(&user, user_text).unwrap();
    let _redirect = redirect_user_config(user.clone());
    let repo = repository(true);
    let ctx = PlanContext::for_test(repo.path());
    let response = save(&ctx, "listed", &["example.com"]);
    assert_eq!(response.status, 200, "{}", json_of(&response));
    let project = project_config(repo.path());
    assert_policy_in(&project, "planning", "listed", "example.com");
    assert_eq!(
        fs::read_to_string(&user).unwrap(),
        user_text,
        "the user file changed"
    );
    assert_eq!(read(&ctx)["mode"], "listed");
    assert_no_runtime_file(&ctx);

    refused_save_changes_nothing(&ctx, &project, &user);
}

fn refused_save_changes_nothing(ctx: &Arc<PlanContext>, project: &Path, user: &Path) {
    let before = (fs::read(project).unwrap(), fs::read(user).unwrap());
    let policy = {
        let view = read(ctx);
        json!([view["mode"], view["domains"]])
    };
    let mut permissions = fs::metadata(project).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(project, permissions).unwrap();
    let response = save(ctx, "always", &["docs.rs"]);
    assert!(
        response.status >= 400,
        "a failed write answered {}",
        response.status
    );
    let after = (fs::read(project).unwrap(), fs::read(user).unwrap());
    assert!(
        before == after,
        "a failed save changed a configuration file"
    );
    let view = read(ctx);
    assert_eq!(
        json!([view["mode"], view["domains"]]),
        policy,
        "applied after a failed write"
    );
    assert_no_runtime_file(ctx);
}

#[test]
fn solo_fetch_policy_in_config() {
    let home = tempfile::tempdir().expect("a user directory");
    saves_to_the_user_file(&home);
    saves_to_the_project_file(&home);
}

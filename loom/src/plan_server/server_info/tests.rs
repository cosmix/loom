use serde_json::json;

use crate::plan_server::gate::{access_cookie_name, browser_cookie_name};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::ids::BrowserId;
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::tests::support::{
    bootstrap, cookie_header, cookie_pair, get, get_as, json_body, options, post_as, post_json,
    project, serve, serve_hosted, serve_with, skip, status,
};
use crate::plan_server::wire::server::{MissingPrereq, PrereqKind};
use crate::plan_server::RunningServer;
use crate::planning::runtime::project_key;
use crate::user_config::redirect_user_config;

const NICKNAME: &str = "/api/nickname";

fn stop_hosted(server: RunningServer) {
    let drains = server.ctx.shutdown().begin(|_| {});
    server.stop_when_drained(drains).expect("stop");
}

#[test]
fn server_reports_project_prerequisites_and_caller() {
    if skip("server_reports_project_prerequisites_and_caller") {
        return;
    }
    let project = project();
    let config = tempfile::tempdir().unwrap();
    let _config = redirect_user_config(config.path().join("config.toml"));
    let mut opts = options(&project);
    opts.read_only = ReadOnly::from_problems(vec![MissingPrereq {
        what: PrereqKind::Tmux,
        message: "tmux missing".into(),
        fix: "Install tmux".into(),
    }]);
    let server = serve_with(opts);
    let cookies = bootstrap(&server);
    let pair = cookie_pair(&cookies, &browser_cookie_name(server.local.port())).unwrap();
    let browser = BrowserId::parse(pair.split_once('=').unwrap().1).unwrap();

    let response = get(&server, "/api/server", &cookies);

    assert_eq!(status(&response), 200, "{response}");
    assert_eq!(
        json_body(&response),
        json!({
            "project": project.path().file_name().unwrap().to_string_lossy(),
            "project_key": project_key(project.path()).unwrap(),
            "port": server.local.port(),
            "remote": false,
            "read_only": [{"what": "tmux", "message": "tmux missing", "fix": "Install tmux"}],
            "stopping": false,
            "docs_root": "doc",
            "summaries_auto": true,
            "you": {
                "public_id": server.ctx.presence().public_id(&browser),
                "name": server.ctx.presence().name_of(&browser),
            },
        })
    );
    server.stop().expect("stop");
}

/// A project holding `<root>/product/index.md` and a knowledge tree under each root.
fn project_with_trees(roots: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for root in roots {
        let knowledge = dir.path().join(root).join("loom/knowledge");
        std::fs::create_dir_all(&knowledge).unwrap();
        std::fs::write(knowledge.join("INDEX.md"), "# Index\n").unwrap();
        std::fs::create_dir_all(dir.path().join(root).join("product")).unwrap();
        std::fs::write(dir.path().join(root).join("product/index.md"), "# Demo\n").unwrap();
    }
    dir
}

fn reported_docs_root(project: &tempfile::TempDir) -> String {
    let config = tempfile::tempdir().unwrap();
    let _config = redirect_user_config(config.path().join("config.toml"));
    let server = serve(project);
    let cookies = bootstrap(&server);
    let response = get(&server, "/api/server", &cookies);
    assert_eq!(status(&response), 200, "{response}");
    let name = json_body(&response)["docs_root"]
        .as_str()
        .unwrap()
        .to_owned();
    server.stop().expect("stop");
    name
}

#[test]
fn server_info_reports_the_resolved_docs_root() {
    if skip("server_info_reports_the_resolved_docs_root") {
        return;
    }
    assert_eq!(reported_docs_root(&project_with_trees(&["docs"])), "docs");
}

#[test]
fn server_info_reports_the_default_root_for_two_trees() {
    // Two trees are a conflict, so no server starts on them: the name the context reports
    // is the warning fallback.
    let project = project_with_trees(&["doc", "docs"]);
    let config = tempfile::tempdir().unwrap();
    let _config = redirect_user_config(config.path().join("config.toml"));
    let resolved = crate::fs::docs_root::docs_root_for(project.path());
    assert!(resolved.is_err());
    assert_eq!(
        crate::plan_server::context_docs::docs_root_name(resolved),
        "doc"
    );
}

#[test]
fn server_without_a_browser_cookie_records_no_presence() {
    if skip("server_without_a_browser_cookie_records_no_presence") {
        return;
    }
    let project = project();
    let server = serve(&project);
    let port = server.local.port();
    let cookies = bootstrap(&server);
    let access = cookie_pair(&cookies, &access_cookie_name(port)).expect("access cookie");
    for _ in 0..3 {
        let response = get(&server, "/api/server", access);
        assert_eq!(status(&response), 200, "{response}");
        let minted = cookie_header(&response);
        let pair = cookie_pair(&minted, &browser_cookie_name(port)).expect("a minted cookie");
        let browser = BrowserId::parse(pair.split_once('=').unwrap().1).unwrap();
        assert_eq!(json_body(&response)["you"]["name"], "", "{response}");
        assert_eq!(server.ctx.presence().name_of(&browser), "", "recorded");
    }
    // No Viewer number went to the minted ids: the first browser that sends its cookie is 1.
    let info = json_body(&get(&server, "/api/server", &cookies));
    assert_eq!(info["you"]["name"], "Viewer 1", "{info}");
    server.stop().expect("stop");
}

#[test]
fn test_me_returns_the_solo_browser() {
    if skip("test_me_returns_the_solo_browser") {
        return;
    }
    let project = project();
    let server = serve(&project);
    let cookies = bootstrap(&server);

    let info = get(&server, "/api/server", &cookies);
    let response = get(&server, "/api/me", &cookies);
    server.stop().expect("stop");
    assert_eq!(status(&info), 200, "{info}");
    assert_eq!(status(&response), 200, "{response}");
    assert_eq!(json_body(&response), json_body(&info)["you"]);
    assert!(json_body(&response).get("person").is_none());
}

#[test]
fn test_server_and_me_report_provider_identity() {
    if skip("test_server_and_me_report_provider_identity") {
        return;
    }
    let project = project();
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    let sign_out_url = "https://login.example.test/sign-out";
    config.sign_out_url = Some(sign_out_url.into());
    config.summaries_auto = false;
    let server = serve_hosted(config);
    let response = get_as(&server, "ada", "/api/server");
    let me = get_as(&server, "ada", "/api/me");
    stop_hosted(server);

    assert_eq!(status(&response), 200, "{response}");
    assert_eq!(status(&me), 200, "{me}");
    let info = json_body(&response);
    assert_eq!(info["remote"], false);
    assert_eq!(info["summaries_auto"], false);
    assert_eq!(info["read_only"], json!([]));
    assert_eq!(
        info["hosted"],
        json!({
            "open": false,
            "sign_out_url": sign_out_url,
            "may_create": true,
            "needs_nickname": false,
            "level": "superowner",
            "email_identifies": true,
        })
    );
    assert_eq!(info["you"]["person"]["id"], "ada");
    assert_eq!(info["you"]["person"]["email"], "ada@example.com");
    assert_eq!(json_body(&me)["person"], info["you"]["person"]);
}

#[test]
fn test_nickname_creates_and_updates_the_open_planner_person() {
    if skip("test_nickname_creates_and_updates_the_open_planner_person") {
        return;
    }
    let project = project();
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.provider = None;
    let server = serve_hosted(config);
    let initial = get(&server, "/api/server", "");
    let cookies = cookie_header(&initial);
    let chosen = post_json(&server, NICKNAME, &cookies, r#"{"nickname":"  Ada  "}"#);
    let renamed = post_json(&server, NICKNAME, &cookies, r#"{"nickname":"Alex"}"#);
    let persisted = get(&server, "/api/server", &cookies);
    stop_hosted(server);

    for response in [&initial, &chosen, &renamed, &persisted] {
        assert_eq!(status(response), 200, "{response}");
    }
    let initial = json_body(&initial);
    assert_eq!(initial["hosted"]["open"], true);
    assert_eq!(initial["hosted"]["needs_nickname"], true);
    let chosen = json_body(&chosen);
    let renamed = json_body(&renamed);
    assert_eq!(chosen["person"]["display_name"], "Ada");
    assert_eq!(renamed["person"]["display_name"], "Alex");
    assert_eq!(chosen["person"]["id"], initial["you"]["person"]["id"]);
    assert_eq!(renamed["person"]["id"], chosen["person"]["id"]);
    let persisted = json_body(&persisted);
    assert_eq!(persisted["hosted"]["needs_nickname"], false);
    assert_eq!(persisted["you"], renamed);
}

#[test]
fn test_nickname_rejects_empty_name_and_preserves_identity() {
    if skip("test_nickname_rejects_empty_name_and_preserves_identity") {
        return;
    }
    let project = project();
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.provider = None;
    let server = serve_hosted(config);
    let cookies = cookie_header(&get(&server, "/api/server", ""));
    let chosen = post_json(&server, NICKNAME, &cookies, r#"{"nickname":"Ada"}"#);
    let rejected = post_json(&server, NICKNAME, &cookies, r#"{"nickname":"  "}"#);
    let me = get(&server, "/api/me", &cookies);
    stop_hosted(server);

    assert_eq!(status(&chosen), 200, "{chosen}");
    assert_eq!(status(&rejected), 400, "{rejected}");
    let error = json_body(&rejected);
    assert_eq!(error["error"], "bad_nickname");
    assert!(error["message"].as_str().is_some_and(|s| !s.is_empty()));
    assert_eq!(status(&me), 200, "{me}");
    assert_eq!(json_body(&me), json_body(&chosen));
}

#[test]
fn test_nickname_is_missing_outside_the_open_planner() {
    if skip("test_nickname_is_missing_outside_the_open_planner") {
        return;
    }
    let project = project();
    let body = r#"{"nickname":"Ada"}"#;
    let server = serve(&project);
    let cookies = bootstrap(&server);
    let solo = post_json(&server, NICKNAME, &cookies, body);
    server.stop().expect("stop");

    let server = serve_hosted(HostedConfig::for_tests(project.path().to_path_buf()));
    let hosted = post_as(&server, "ada", NICKNAME, "application/json", body);
    stop_hosted(server);

    for response in [solo, hosted] {
        assert_eq!(status(&response), 404, "{response}");
        assert_eq!(json_body(&response)["error"], "not_found");
    }
}

fn serve_open() -> RunningServer {
    let project = project();
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.provider = None;
    let server = serve_hosted(config);
    server.ctx.services().keep(std::sync::Arc::new(project));
    server
}

fn new_visitor(server: &RunningServer) -> String {
    cookie_header(&get(server, "/api/server", ""))
}

/// The display name a nickname save stores and answers with.
fn saved(server: &RunningServer, cookies: &str, nickname: &str) -> String {
    let body = json!({ "nickname": nickname }).to_string();
    let response = post_json(server, NICKNAME, cookies, &body);
    assert_eq!(status(&response), 200, "{response}");
    json_body(&response)["person"]["display_name"]
        .as_str()
        .expect("a stored name")
        .to_owned()
}

#[test]
fn test_a_nickname_someone_else_holds_is_saved_and_answered_numbered() {
    if skip("test_a_nickname_someone_else_holds_is_saved_and_answered_numbered") {
        return;
    }
    let server = serve_open();
    let (ada, bo, cy) = (
        new_visitor(&server),
        new_visitor(&server),
        new_visitor(&server),
    );
    let named = [
        saved(&server, &ada, "Ada"),
        saved(&server, &bo, "  ADA "),
        saved(&server, &cy, "Ada 2"),
        saved(&server, &ada, "Ada"),
    ];
    let me = json_body(&get(&server, "/api/me", &bo));
    stop_hosted(server);

    assert_eq!(named, ["Ada", "ADA 2", "Ada 3", "Ada"]);
    assert_eq!(me["person"]["display_name"], "ADA 2", "{me}");
}

#[test]
fn test_the_nickname_check_answers_the_name_a_save_would_store() {
    if skip("test_the_nickname_check_answers_the_name_a_save_would_store") {
        return;
    }
    let server = serve_open();
    let (ada, bo) = (new_visitor(&server), new_visitor(&server));
    saved(&server, &ada, "Ada");
    let check =
        |cookies: &str, name: &str| get(&server, &format!("{NICKNAME}?name={name}"), cookies);
    let held = check(&bo, "Ada");
    let own = check(&ada, "ada");
    let free = check(&bo, "Bo");
    let bad = check(&bo, "%20");
    let unchanged = json_body(&get(&server, "/api/me", &bo));
    stop_hosted(server);

    assert_eq!(status(&held), 200, "{held}");
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../web/src/plan/api/fixtures/nickname-check.json"
    ))
    .unwrap();
    assert_eq!(json_body(&held), fixture);
    assert_eq!(json_body(&own), json!({ "name": "ada" }));
    assert_eq!(json_body(&free), json!({ "name": "Bo" }));
    assert_eq!(status(&bad), 400, "{bad}");
    assert_eq!(json_body(&bad)["error"], "bad_nickname");
    assert_eq!(
        unchanged["person"]["display_name"], "",
        "a check saves nothing"
    );
}

#[test]
fn test_the_nickname_check_is_missing_outside_the_open_planner() {
    if skip("test_the_nickname_check_is_missing_outside_the_open_planner") {
        return;
    }
    let project = project();
    let server = serve_hosted(HostedConfig::for_tests(project.path().to_path_buf()));
    let response = get_as(&server, "ada", &format!("{NICKNAME}?name=Ada"));
    stop_hosted(server);
    assert_eq!(status(&response), 404, "{response}");
}

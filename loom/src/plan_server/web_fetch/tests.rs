//! Web fetch settings through the planning server's loopback HTTP helpers: who may change
//! them, what is refused, what is saved and what the bridge's cell then holds.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::{read_configured, routes, settings, ReplaceError, WebFetchSettings};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::lifecycle::safe;
use crate::plan_server::tests::support::{
    bootstrap, get, get_as, json_body, options, post_as, post_json, project, serve_hosted, skip,
    status, test_routes,
};
use crate::plan_server::{start_with_routes, RunningServer};
use crate::plan_session::web_fetch::{FetchMode, FetchPolicy};
use crate::user_config::redirect_user_config;

const PATH: &str = "/api/web-fetch";

fn serve(project: &tempfile::TempDir) -> RunningServer {
    // Loopback workers cannot see the test thread's user config redirect.
    project_config(project.path(), "");
    let mut table = routes();
    table.extend(test_routes());
    start_with_routes(options(project), table).expect("start the planning server")
}

fn project_config(root: &Path, contents: &str) -> PathBuf {
    let work = root.join(".loom/work");
    fs::create_dir_all(&work).unwrap();
    let path = work.join("config.toml");
    fs::write(&path, contents).unwrap();
    path
}

fn take(server: &RunningServer, cookies: &str) {
    let response = post_json(server, "/api/test/take", cookies, "");
    assert_eq!(status(&response), 200, "{}", safe(&response));
}

fn read(server: &RunningServer, cookies: &str) -> Value {
    let response = get(server, PATH, cookies);
    assert_eq!(status(&response), 200, "{}", safe(&response));
    json_body(&response)
}

fn refused(response: &str, expected: u16, code: &str) {
    assert_eq!(status(response), expected, "{}", safe(response));
    assert_eq!(json_body(response)["error"], code, "{}", safe(response));
}

#[test]
fn only_the_holder_changes_the_policy_and_every_browser_reads_it() {
    if skip("only_the_holder_changes_the_policy_and_every_browser_reads_it") {
        return;
    }
    let dir = project();
    let server = serve(&dir);
    let holder = bootstrap(&server);
    let observer = bootstrap(&server);
    assert_eq!(
        read(&server, &observer),
        json!({"mode": "ask", "domains": [], "revision": 0})
    );
    let body = json!({"mode": "always", "domains": [], "revision": 0}).to_string();
    refused(&post_json(&server, PATH, &holder, &body), 403, "no_holder");
    take(&server, &holder);
    refused(
        &post_json(&server, PATH, &observer, &body),
        403,
        "not_holder",
    );
    assert_eq!(settings(&server.ctx).current(), FetchPolicy::default());
    let body = json!({
        "mode": "listed", "domains": ["Docs.RS", "bücher.de", "docs.rs"], "revision": 0
    });
    let response = post_json(&server, PATH, &holder, &body.to_string());
    assert_eq!(status(&response), 200, "{}", safe(&response));
    let expected =
        json!({"mode": "listed", "domains": ["docs.rs", "xn--bcher-kva.de"], "revision": 1});
    assert_eq!(json_body(&response), expected);
    assert_eq!(read(&server, &observer), expected);
    let cell = super::policy(&server.ctx).get();
    assert_eq!(
        cell.mode,
        FetchMode::Listed,
        "the bridge's cell missed the change"
    );
    server.stop().unwrap();
}

#[test]
fn an_invalid_entry_or_field_changes_nothing() {
    if skip("an_invalid_entry_or_field_changes_nothing") {
        return;
    }
    let dir = project();
    let server = serve(&dir);
    let holder = bootstrap(&server);
    take(&server, &holder);
    let saved = json!({"mode": "listed", "domains": ["docs.rs"], "revision": 0}).to_string();
    assert_eq!(status(&post_json(&server, PATH, &holder, &saved)), 200);
    for entry in [
        "https://evil.example",
        "*.example.com",
        "10.0.0.1",
        "example.com:8080",
    ] {
        let body =
            json!({"mode": "always", "domains": ["docs.rs", entry], "revision": 1}).to_string();
        let response = post_json(&server, PATH, &holder, &body);
        refused(&response, 400, "invalid_domain");
        let message = json_body(&response)["message"].as_str().unwrap().to_owned();
        assert!(message.contains(entry), "{message}");
    }
    let unknown =
        json!({"mode": "always", "domains": [], "revision": 1, "grant": true}).to_string();
    refused(
        &post_json(&server, PATH, &holder, &unknown),
        400,
        "bad_request",
    );
    let mode = json!({"mode": "sometimes", "domains": [], "revision": 1}).to_string();
    refused(
        &post_json(&server, PATH, &holder, &mode),
        400,
        "bad_request",
    );
    assert_eq!(
        read(&server, &holder),
        json!({"mode": "listed", "domains": ["docs.rs"], "revision": 1})
    );
    server.stop().unwrap();
}

#[test]
fn test_read_configured_after_save_and_with_invalid_values() {
    let dir = project();
    let user = dir.path().join("config.toml");
    let _redirect = redirect_user_config(user.clone());
    let saved = WebFetchSettings::load(dir.path(), read_configured(dir.path()).unwrap());
    let policy = FetchPolicy::validated(FetchMode::Never, &["docs.rs".to_owned()]).unwrap();
    saved.replace(policy.clone(), 0).unwrap();
    assert_eq!(read_configured(dir.path()).unwrap(), policy);
    saved.allow_host("api.example.com").unwrap();
    let grown = read_configured(dir.path()).unwrap();
    assert_eq!(grown.mode, FetchMode::Never, "listing a host changed Never");
    assert_eq!(grown.domains, ["docs.rs", "api.example.com"]);
    fs::write(&user, "[plan]\nweb_fetch_mode = \"only\"\n").unwrap();
    assert_eq!(read_configured(dir.path()).unwrap().mode, FetchMode::Only);
    let only = FetchPolicy::validated(FetchMode::Only, &["docs.rs".to_owned()]).unwrap();
    let fresh = WebFetchSettings::load(dir.path(), read_configured(dir.path()).unwrap());
    fresh.replace(only.clone(), 0).unwrap();
    assert_eq!(read_configured(dir.path()).unwrap(), only);
    for (field, invalid) in [
        ("web_fetch_mode", "nevr"),
        ("web_fetch_hosts", "*.example.com"),
    ] {
        fs::write(&user, format!("[plan]\n{field} = \"{invalid}\"\n")).unwrap();
        let error = read_configured(dir.path()).unwrap_err().to_string();
        assert!(error.contains(field) && error.contains(invalid), "{error}");
    }
}

#[test]
fn a_change_built_on_an_older_read_is_refused_with_409() {
    if skip("a_change_built_on_an_older_read_is_refused_with_409") {
        return;
    }
    let dir = project();
    let server = serve(&dir);
    let holder = bootstrap(&server);
    take(&server, &holder);
    let first = json!({"mode": "listed", "domains": ["docs.rs"], "revision": 0}).to_string();
    assert_eq!(status(&post_json(&server, PATH, &holder, &first)), 200);
    // A second tab still holds revision 0, and "Always allow" moves the policy on as well.
    settings(&server.ctx).allow_host("api.example.com").unwrap();
    let stale = json!({"mode": "never", "domains": [], "revision": 1}).to_string();
    refused(
        &post_json(&server, PATH, &holder, &stale),
        409,
        "stale_policy",
    );
    let now = read(&server, &holder);
    assert_eq!(now["domains"], json!(["docs.rs", "api.example.com"]));
    assert_eq!(now["revision"], 2);
    let fresh = json!({"mode": "never", "domains": [], "revision": 2}).to_string();
    assert_eq!(status(&post_json(&server, PATH, &holder, &fresh)), 200);
    assert_eq!(settings(&server.ctx).current().mode, FetchMode::Never);
    server.stop().unwrap();
}

#[test]
fn the_largest_valid_policy_still_fits_the_post_body_cap() {
    if skip("the_largest_valid_policy_still_fits_the_post_body_cap") {
        return;
    }
    let dir = project();
    let server = serve(&dir);
    let holder = bootstrap(&server);
    take(&server, &holder);
    let long = |n: usize| format!("{n:03}{}.example.com", "a".repeat(55));
    let mut domains: Vec<String> = Vec::new();
    while FetchPolicy::validated(
        FetchMode::Never,
        &[domains.clone(), vec![long(domains.len())]].concat(),
    )
    .is_ok()
    {
        domains.push(long(domains.len()));
    }
    assert!(domains.len() > 30, "{} entries fit", domains.len());
    let body = json!({"mode": "never", "domains": domains, "revision": 0}).to_string();
    assert!(body.len() < crate::web_server::http::MAX_BODY_BYTES);
    let response = post_json(&server, PATH, &holder, &body);
    assert_eq!(status(&response), 200, "{}", safe(&response));
    server.stop().unwrap();
}

#[test]
fn test_replace_when_ownership_becomes_mixed() {
    let dir = project();
    let user = dir.path().join("config.toml");
    let _redirect = redirect_user_config(user.clone());
    let user_text = "[plan]\nweb_fetch_mode = \"never\"\nweb_fetch_hosts = \"user.example\"\n";
    fs::write(&user, user_text).unwrap();
    let settings = WebFetchSettings::load(dir.path(), read_configured(dir.path()).unwrap());
    let project = project_config(
        dir.path(),
        "[planning]\nweb_fetch_hosts = \"Docs.RS, example.com\"\n",
    );
    let mixed = read_configured(dir.path()).unwrap();
    assert_eq!(mixed.mode, FetchMode::Never);
    assert_eq!(mixed.domains, ["docs.rs", "example.com"]);
    assert_eq!(settings.current().domains, ["user.example"]);

    let policy = FetchPolicy::validated(FetchMode::Listed, &["new.example".to_owned()]).unwrap();
    settings.replace(policy.clone(), 0).unwrap();
    let config: toml::Value = toml::from_str(&fs::read_to_string(project).unwrap()).unwrap();
    assert_eq!(
        config["planning"]["web_fetch_mode"].as_str(),
        Some("listed")
    );
    assert_eq!(
        config["planning"]["web_fetch_hosts"].as_str(),
        Some("new.example")
    );
    assert_eq!(fs::read_to_string(&user).unwrap(), user_text);
    assert_eq!(read_configured(dir.path()).unwrap(), policy);

    let empty = FetchPolicy::validated(FetchMode::Listed, &[]).unwrap();
    settings.replace(empty.clone(), 1).unwrap();
    assert_eq!(read_configured(dir.path()).unwrap(), empty);
    assert_eq!(fs::read_to_string(&user).unwrap(), user_text);
}

#[test]
fn test_save_to_read_only_config_changes_nothing() {
    let dir = project();
    let user = dir.path().join("config.toml");
    let _redirect = redirect_user_config(user.clone());
    let user_text = "[plan]\nweb_fetch_mode = \"ask\"\n";
    fs::write(&user, user_text).unwrap();
    let project_text = "[planning]\nweb_fetch_hosts = \"docs.rs\"\n";
    let project = project_config(dir.path(), project_text);
    let settings = WebFetchSettings::load(dir.path(), read_configured(dir.path()).unwrap());
    let before = serde_json::to_value(settings.view()).unwrap();
    let mut permissions = fs::metadata(&project).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&project, permissions).unwrap();

    let policy = FetchPolicy::validated(FetchMode::Always, &["new.example".to_owned()]).unwrap();
    assert!(matches!(
        settings.replace(policy, 0),
        Err(ReplaceError::Save(_))
    ));
    assert_eq!(serde_json::to_value(settings.view()).unwrap(), before);
    assert!(settings.allow_host("new.example").is_err());
    assert_eq!(serde_json::to_value(settings.view()).unwrap(), before);
    assert_eq!(fs::read_to_string(&project).unwrap(), project_text);
    assert_eq!(fs::read_to_string(&user).unwrap(), user_text);
}

#[test]
fn test_read_operator_policy_when_hosted() {
    if skip("test_read_operator_policy_when_hosted") {
        return;
    }
    let dir = project();
    project_config(dir.path(), "[planning]\nweb_fetch_mode = \"always\"\n");
    let mut config = HostedConfig::for_tests(dir.path().to_path_buf());
    config.web_fetch = FetchPolicy::validated(FetchMode::Never, &["docs.rs".to_owned()]).unwrap();
    let server = serve_hosted(config);
    let response = get_as(&server, "ada", PATH);
    assert_eq!(status(&response), 200, "{}", safe(&response));
    let expected = json!({"mode": "never", "domains": ["docs.rs"], "revision": 0});
    assert_eq!(json_body(&response), expected);

    let update = json!({"mode": "always", "domains": [], "revision": 0}).to_string();
    let response = post_as(&server, "ada", PATH, "application/json", &update);
    refused(&response, 403, "hosted");
    assert_eq!(json_body(&get_as(&server, "ada", PATH)), expected);
    server.stop().unwrap();
}

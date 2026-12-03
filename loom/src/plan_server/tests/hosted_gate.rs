use std::net::Ipv4Addr;

use serde_json::Value;
use tungstenite::Message;

use super::support::{
    body, connect_ws_as, get, get_as, json_body, project, read_until, request, send, serve,
    serve_hosted, skip, status,
};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::RunningServer;

fn stop(server: RunningServer) {
    let drains = server.ctx.shutdown().begin(|_| {});
    server
        .stop_when_drained(drains)
        .expect("stop hosted planner");
}

#[test]
fn test_cookie_head_limit_depends_on_server_mode() {
    if skip("test_cookie_head_limit_depends_on_server_mode") {
        return;
    }
    let project = project();
    let cookie = format!("session={}", "x".repeat(40 * 1024));
    let hosted = serve_hosted(HostedConfig::for_tests(project.path().to_owned()));
    let raw = request(
        "GET",
        &hosted,
        "/api/server",
        &cookie,
        &["X-Forwarded-User: ada"],
        "",
    );
    assert_eq!(status(&send(hosted.local, raw.as_bytes())), 200);
    stop(hosted);

    let solo = serve(&project);
    assert_eq!(status(&get(&solo, "/api/server", &cookie)), 431);
    solo.stop().expect("stop solo planner");
}

fn image_policy(response: &str) -> &str {
    response
        .split("\r\n\r\n")
        .next()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Content-Security-Policy: "))
        .expect("CSP header")
        .split(';')
        .map(str::trim)
        .find(|directive| directive.starts_with("img-src "))
        .expect("img-src directive")
}

#[test]
fn test_page_image_policy_depends_on_server_mode() {
    if skip("test_page_image_policy_depends_on_server_mode") {
        return;
    }
    let project = project();
    let hosted = serve_hosted(HostedConfig::for_tests(project.path().to_owned()));
    let page = get_as(&hosted, "ada", "/");
    assert_eq!(status(&page), 200);
    assert_eq!(image_policy(&page), "img-src 'self' data: blob: https:");
    stop(hosted);

    let solo = serve(&project);
    let page = get(&solo, "/", "");
    assert_eq!(status(&page), 200);
    assert_eq!(image_policy(&page), "img-src 'self' data: blob:");
    solo.stop().expect("stop solo planner");
}

#[test]
fn test_serve_asset_without_hosted_identity() {
    if skip("test_serve_asset_without_hosted_identity") {
        return;
    }
    let project = project();
    let server = serve_hosted(HostedConfig::for_tests(project.path().to_owned()));
    assert_eq!(status(&get(&server, "/", "")), 401);
    let favicon = get(&server, "/favicon-plan.svg", "");
    assert_eq!(status(&favicon), 200);
    assert!(body(&favicon).contains("<svg"));
    stop(server);
}

#[test]
fn test_server_reports_hosted_wildcard_bind_as_local() {
    if skip("test_server_reports_hosted_wildcard_bind_as_local") {
        return;
    }
    let project = project();
    let mut config = HostedConfig::for_tests(project.path().to_owned());
    config.listen.set_ip(Ipv4Addr::UNSPECIFIED.into());
    let server = serve_hosted(config);
    let response = get_as(&server, "ada", "/api/server");
    assert_eq!(status(&response), 200, "{response}");
    assert_eq!(json_body(&response)["remote"], false);
    stop(server);
}

#[test]
fn test_presence_keeps_identity_after_hosted_set_name() {
    if skip("test_presence_keeps_identity_after_hosted_set_name") {
        return;
    }
    let project = project();
    let server = serve_hosted(HostedConfig::for_tests(project.path().to_owned()));
    let mut ws = connect_ws_as(&server, "ada");
    read_until(&mut ws, "hello");
    ws.send(Message::text(r#"{"type":"set_name","name":"Bo"}"#))
        .unwrap();
    // The reading update's broadcast observes all preceding frames on this socket.
    ws.send(Message::text(
        r#"{"type":"reading","path":"doc/product/index.md"}"#,
    ))
    .unwrap();
    loop {
        let frame: Value = serde_json::from_str(&read_until(&mut ws, "presence")).unwrap();
        let entry = &frame["entries"][0];
        if entry["reading"] == "doc/product/index.md" {
            assert_eq!(entry["name"], "ada@example.com");
            break;
        }
    }
    drop(ws);
    stop(server);
}

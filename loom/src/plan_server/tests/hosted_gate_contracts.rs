//! Contracts for the hosted gate over real loopback sockets: `hosted-never-uses-token-gate`,
//! `solo-gate-unchanged`, `solo-only-route-refused-when-hosted`,
//! `stale-lease-closes-connections`, `hosted-installs-no-run-strip`,
//! `hosted-summaries-auto-from-config`, `solo-summaries-auto-in-config`,
//! `large-head-admitted-when-hosted` and `hosted-csp-allows-avatars`.

use std::net::TcpStream;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;
use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::Message;

use super::support::{
    bootstrap, connect_ws, cookie_header, dial, get, host, json_body, post_as, post_json, project,
    read_until, request, send, serve, serve_hosted, skip, status, Socket, WAIT,
};
use crate::fs::work_dir::WorkDir;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::hosted::push::close_stale;
use crate::plan_server::ids::BrowserId;
use crate::plan_server::RunningServer;
use crate::test_git::TestRepo;
use crate::user_config::redirect_user_config;

const SOLO_CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; \
    img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; base-uri 'none'; \
    form-action 'none'; frame-ancestors 'none'";

fn stop(server: RunningServer) {
    let drains = server.ctx.shutdown().begin(|_| {});
    server.stop_when_drained(drains).expect("stop the server");
}

fn hosted(project: &TempDir) -> RunningServer {
    serve_hosted(HostedConfig::for_tests(project.path().to_path_buf()))
}

fn origin_value(server: &RunningServer) -> String {
    format!("http://{}", host(server))
}

/// A raw request as `person` (oauth2-proxy headers, the matching Origin) with `cookie`.
fn send_as(
    server: &RunningServer,
    method: &str,
    person: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> String {
    let user = format!("X-Forwarded-User: {person}");
    let email = format!("X-Forwarded-Email: {person}@example.com");
    let origin = format!("Origin: {}", origin_value(server));
    let mut extra = vec![user.as_str(), email.as_str(), origin.as_str()];
    if !body.is_empty() {
        extra.push("Content-Type: application/json");
    }
    let raw = request(method, server, path, cookie, &extra, body);
    send(server.local, raw.as_bytes())
}

/// A new browser for `person`: its cookie header and its id.
fn new_browser(server: &RunningServer, person: &str) -> (String, BrowserId) {
    let response = send_as(server, "GET", person, "/api/server", "", "");
    assert_eq!(status(&response), 200, "{response}");
    let cookie = cookie_header(&response);
    let name = format!("loom_plan_browser_{}=", server.local.port());
    let value = cookie
        .split("; ")
        .find_map(|pair| pair.strip_prefix(name.as_str()))
        .unwrap_or_else(|| panic!("no browser cookie in {response}"));
    let browser = BrowserId::parse(value).expect("a browser id");
    (cookie, browser)
}

/// Open `/ws` as `person` from the browser holding `cookie`.
fn ws_as(server: &RunningServer, person: &str, cookie: &str) -> Socket {
    let stream = TcpStream::connect(dial(server.local)).expect("connect");
    stream.set_read_timeout(Some(WAIT)).expect("read timeout");
    let mut req = format!("ws://{}/ws", host(server))
        .into_client_request()
        .expect("client request");
    let headers = req.headers_mut();
    let value = |text: String| HeaderValue::from_str(&text).expect("header value");
    headers.insert("Origin", value(origin_value(server)));
    headers.insert("Cookie", value(cookie.to_owned()));
    headers.insert("X-Forwarded-User", value(person.to_owned()));
    headers.insert("X-Forwarded-Email", value(format!("{person}@example.com")));
    match tungstenite::client::client(req, stream) {
        Ok((socket, _)) => socket,
        Err(error) => panic!("WebSocket as {person} refused: {error}"),
    }
}

/// Every text frame within `window` (as JSON) and whether the socket closed meanwhile;
/// returns as soon as it closes.
fn frames_within(socket: &mut Socket, window: Duration) -> (Vec<Value>, bool) {
    socket
        .get_mut()
        .set_read_timeout(Some(Duration::from_millis(100)))
        .expect("short read timeout");
    let deadline = Instant::now() + window;
    let mut frames = Vec::new();
    while Instant::now() < deadline {
        match socket.read() {
            Ok(Message::Text(text)) => {
                frames.push(serde_json::from_str(text.as_str()).expect("JSON frame"));
            }
            Ok(Message::Close(_)) => return (frames, true),
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return (frames, true),
        }
    }
    (frames, false)
}

fn has_type(frames: &[Value], kind: &str) -> bool {
    frames.iter().any(|frame| frame["type"] == kind)
}

fn assert_signed_out_and_closed(socket: &mut Socket, who: &str) {
    let (frames, closed) = frames_within(socket, Duration::from_secs(5));
    assert!(
        has_type(&frames, "signed_out"),
        "{who} got no signed_out: {frames:?}"
    );
    assert!(closed, "{who} stayed open after signed_out");
}

fn assert_still_open(socket: &mut Socket, who: &str) {
    let (frames, closed) = frames_within(socket, Duration::from_secs(1));
    assert!(
        !has_type(&frames, "signed_out"),
        "{who} got signed_out: {frames:?}"
    );
    assert!(!closed, "{who} was closed");
}

fn error_of(response: &str) -> Value {
    json_body(response)["error"].clone()
}

#[test]
fn hosted_never_uses_token_gate() {
    if skip("hosted_never_uses_token_gate") {
        return;
    }
    let project = project();
    let server = hosted(&project);
    let cookie = format!("loom_plan_{}=x", server.local.port());

    let response = get(&server, "/api/server?token=x", &cookie);
    assert_eq!(status(&response), 401, "{response}");
    assert_eq!(error_of(&response), "not_signed_in", "{response}");
    stop(server);
}

#[test]
fn solo_gate_unchanged() {
    if skip("solo_gate_unchanged") {
        return;
    }
    let project = project();
    let server = serve(&project);

    let raw = request(
        "GET",
        &server,
        "/api/server",
        "",
        &["X-Forwarded-User: ada"],
        "",
    );
    let response = send(server.local, raw.as_bytes());
    assert_eq!(
        status(&response),
        401,
        "identity headers admit nobody in solo: {response}"
    );

    let cookie = bootstrap(&server);
    let response = get(&server, "/api/server", &cookie);
    assert_eq!(status(&response), 200, "{response}");
    stop(server);
}

#[test]
fn solo_only_route_refused_when_hosted() {
    if skip("solo_only_route_refused_when_hosted") {
        return;
    }
    let project = project();
    let server = hosted(&project);

    let response = post_as(&server, "ada", "/api/run/start", "application/json", "{}");
    assert_eq!(status(&response), 403, "{response}");
    assert_eq!(error_of(&response), "hosted", "{response}");
    stop(server);
}

/// The sockets of `stale-lease-closes-connections`: ada in A and B, bo then cy in C.
struct Tabs {
    ada_a: Socket,
    ada_b: Socket,
    bo_c: Socket,
    cy_c: Socket,
}

/// Renewals after t0, by request through the gate and on the lease clock at the scenario's
/// instants (the gate stamps its own touches with the real clock, all earlier than these).
fn renew(
    server: &RunningServer,
    t0: Instant,
    b: (&str, &BrowserId),
    c: (&str, &BrowserId),
) -> Socket {
    let leases = &server.ctx.hosted().expect("a hosted context").leases;
    let ada = PersonId("ada".into());
    let bo = PersonId("bo".into());
    let cy = PersonId("cy".into());
    send_as(server, "GET", "ada", "/api/server", b.0, "");
    send_as(server, "GET", "bo", "/api/server", c.0, "");
    leases.touch(&ada, b.1, t0 + Duration::from_secs(200));
    leases.touch(&bo, c.1, t0 + Duration::from_secs(200));

    let switched = send_as(server, "GET", "cy", "/api/server", c.0, "");
    assert_eq!(status(&switched), 200, "{switched}");
    let cy_c = ws_as(server, "cy", c.0);
    leases.touch(&cy, c.1, t0 + Duration::from_secs(250));
    cy_c
}

fn open_tabs(server: &RunningServer) -> (Tabs, Instant) {
    let (cookie_a, _) = new_browser(server, "ada");
    let ada_a = ws_as(server, "ada", &cookie_a);
    let (cookie_b, browser_b) = new_browser(server, "ada");
    let ada_b = ws_as(server, "ada", &cookie_b);
    let (cookie_c, browser_c) = new_browser(server, "bo");
    let bo_c = ws_as(server, "bo", &cookie_c);
    let t0 = Instant::now();
    let cy_c = renew(server, t0, (&cookie_b, &browser_b), (&cookie_c, &browser_c));
    (
        Tabs {
            ada_a,
            ada_b,
            bo_c,
            cy_c,
        },
        t0,
    )
}

#[test]
fn stale_lease_closes_connections() {
    if skip("stale_lease_closes_connections") {
        return;
    }
    let project = project();
    let server = hosted(&project);
    let (mut tabs, t0) = open_tabs(&server);

    close_stale(&server.ctx, t0 + Duration::from_secs(301));
    assert_signed_out_and_closed(&mut tabs.ada_a, "ada in A at t0 + 301 s");
    assert_still_open(&mut tabs.ada_b, "ada in B at t0 + 301 s");
    assert_still_open(&mut tabs.bo_c, "bo in C at t0 + 301 s");
    assert_still_open(&mut tabs.cy_c, "cy in C at t0 + 301 s");

    close_stale(&server.ctx, t0 + Duration::from_secs(501));
    assert_signed_out_and_closed(&mut tabs.ada_b, "ada in B at t0 + 501 s");
    assert_signed_out_and_closed(&mut tabs.bo_c, "bo in C at t0 + 501 s");
    assert_still_open(&mut tabs.cy_c, "cy in C at t0 + 501 s");
    stop(server);
}

#[test]
fn hosted_installs_no_run_strip() {
    if skip("hosted_installs_no_run_strip") {
        return;
    }
    let project = project();
    WorkDir::new(project.path())
        .expect("work directory")
        .initialize()
        .expect("initialize the workspace");

    let solo = serve(&project);
    let cookie = bootstrap(&solo);
    let origin = origin_value(&solo);
    let mut socket = connect_ws(&solo, &cookie, Some(origin.as_str())).expect("solo socket");
    read_until(&mut socket, "run_strip");
    drop(socket);
    stop(solo);

    let server = hosted(&project);
    let (cookie, _) = new_browser(&server, "ada");
    let mut socket = ws_as(&server, "ada", &cookie);
    let (frames, closed) = frames_within(&mut socket, Duration::from_secs(2));
    assert!(!closed, "the hosted socket closed");
    assert!(
        !frames.is_empty(),
        "the hosted socket sent no opening frames"
    );
    assert!(
        !has_type(&frames, "run_strip"),
        "a hosted run strip: {frames:?}"
    );
    stop(server);
}

fn auto_enabled(server: &RunningServer) -> bool {
    server
        .ctx
        .services()
        .rebuilds()
        .expect("summaries installed")
        .auto_enabled()
}

#[test]
fn hosted_summaries_auto_from_config() {
    if skip("hosted_summaries_auto_from_config") {
        return;
    }
    let project = project();
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.summaries_auto = false;
    let server = serve_hosted(config);

    assert!(
        !auto_enabled(&server),
        "plan.summaries_auto false reaches the scheduler"
    );
    let info = json_body(&send_as(&server, "GET", "ada", "/api/server", "", ""));
    assert_eq!(info["summaries_auto"], false, "{info}");
    let body = r#"{"enabled":true}"#;
    let response = post_as(
        &server,
        "ada",
        "/api/summaries/auto",
        "application/json",
        body,
    );
    assert_eq!(status(&response), 403, "{response}");
    assert_eq!(error_of(&response), "hosted", "{response}");
    assert!(
        !auto_enabled(&server),
        "a browser changed the operator's setting"
    );
    stop(server);

    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.summaries_auto = true;
    let server = serve_hosted(config);
    assert!(
        auto_enabled(&server),
        "plan.summaries_auto true reaches the scheduler"
    );
    stop(server);
}

fn planning_summaries_auto(root: &Path) -> Option<bool> {
    let text = std::fs::read_to_string(root.join(".loom/work/config.toml")).expect("project file");
    let table: toml::Table = toml::from_str(&text).expect("project file is TOML");
    table.get("planning")?.get("summaries_auto")?.as_bool()
}

/// A project file that turns automatic summary rebuilds off.
fn write_summaries_auto_off(root: &Path) {
    std::fs::create_dir_all(root.join(".loom/work")).expect("create .loom/work");
    std::fs::write(
        root.join(".loom/work/config.toml"),
        "[planning]\nsummaries_auto = false\n",
    )
    .expect("write the project file");
}

#[test]
fn solo_summaries_auto_in_config() {
    if skip("solo_summaries_auto_in_config") {
        return;
    }
    let home = tempfile::tempdir().expect("user directory");
    let user_path = home.path().join("config.toml");
    std::fs::write(&user_path, "").expect("write the empty user file");
    let _redirect = redirect_user_config(user_path.clone());
    let project = project();
    TestRepo::builder().no_seed().init_in(project.path());
    write_summaries_auto_off(project.path());
    let server = serve(&project);

    assert!(
        !auto_enabled(&server),
        "[planning] summaries_auto false reaches the scheduler"
    );
    let cookie = bootstrap(&server);
    let info = json_body(&get(&server, "/api/server", &cookie));
    assert_eq!(info["summaries_auto"], false, "{info}");
    let taken = post_json(&server, "/api/test/take", &cookie, "");
    assert_eq!(status(&taken), 200, "{taken}");

    let response = post_json(
        &server,
        "/api/summaries/auto",
        &cookie,
        r#"{"enabled":true}"#,
    );
    assert_eq!(status(&response), 200, "{response}");
    assert_eq!(
        planning_summaries_auto(project.path()),
        Some(true),
        "saved in [planning]"
    );
    assert_eq!(
        std::fs::read_to_string(&user_path).unwrap(),
        "",
        "the user file is untouched"
    );
    assert!(
        auto_enabled(&server),
        "the scheduler follows the saved value"
    );
    stop(server);
}

fn padded_cookie(prefix: &str) -> String {
    let pad = "a".repeat(40 * 1024);
    if prefix.is_empty() {
        format!("pad={pad}")
    } else {
        format!("{prefix}; pad={pad}")
    }
}

#[test]
fn large_head_admitted_when_hosted() {
    if skip("large_head_admitted_when_hosted") {
        return;
    }
    let project = project();
    let server = hosted(&project);
    let response = send_as(&server, "GET", "ada", "/api/server", &padded_cookie(""), "");
    assert_eq!(status(&response), 200, "a 40 KiB head on a hosted planner");
    stop(server);

    let solo = serve(&project);
    let cookie = bootstrap(&solo);
    let response = get(&solo, "/api/server", &padded_cookie(&cookie));
    assert_eq!(
        status(&response),
        431,
        "solo keeps its head limit: {response}"
    );
    stop(solo);
}

fn csp(response: &str) -> String {
    response
        .lines()
        .find_map(|line| line.strip_prefix("Content-Security-Policy: "))
        .unwrap_or_else(|| panic!("no Content-Security-Policy in {response}"))
        .trim()
        .to_owned()
}

#[test]
fn hosted_csp_allows_avatars() {
    if skip("hosted_csp_allows_avatars") {
        return;
    }
    let project = project();
    let server = hosted(&project);
    let response = send_as(&server, "GET", "ada", "/", "", "");
    assert_eq!(status(&response), 200, "the hosted page");
    let policy = csp(&response);
    assert!(
        policy.contains("img-src 'self' data: blob: https:"),
        "hosted img-src: {policy}"
    );
    stop(server);

    let solo = serve(&project);
    let cookie = bootstrap(&solo);
    let response = get(&solo, "/", &cookie);
    assert_eq!(status(&response), 200, "the solo page");
    assert_eq!(csp(&response), SOLO_CSP, "solo's policy is unchanged");
    stop(solo);
}

//! Contracts `readyz-follows-load-and-stop` and `always-allow-refused-when-hosted`, over real
//! loopback sockets to a hosted planner.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use serde_json::{json, Value};
use tempfile::TempDir;
use tungstenite::Message;

use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::launch::start_hosted;
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::shutdown::{ShutdownHook, ShutdownStep};
use crate::plan_server::tests::support::{
    body, connect_ws_as, get, project, read_until, serve_hosted, skip, status, Socket, WAIT,
};
use crate::plan_server::web_fetch::settings;
use crate::plan_server::{begin_shutdown, RunningServer};
use crate::planning::runtime::{create_runtime_dir, server_runtime_paths};

/// A hosted configuration over `project` where ada is a superowner, so no role check stands
/// between her and a chat command.
fn config(project: &TempDir) -> HostedConfig {
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.superowners = vec!["ada".to_owned()];
    config
}

/// `GET path` with a Host header and nothing else: no cookie, no identity headers.
fn probe(server: &RunningServer, path: &str) -> (u16, String) {
    let response = get(server, path, "");
    (status(&response), body(&response).trim().to_owned())
}

/// The chat `result` frame answering `client_id`.
fn chat_result(socket: &mut Socket, client_id: &str) -> Value {
    loop {
        let frame: Value = serde_json::from_str(&read_until(socket, "chat")).expect("JSON");
        if frame["frame"] == "result" && frame["client_id"] == client_id {
            return frame;
        }
    }
}

/// A hosted planner whose read-only check blocks until the returned sender releases it.
fn start_held(project: &TempDir) -> (RunningServer, Sender<()>) {
    let config = config(project);
    let (runtime, _) = server_runtime_paths(&config.repository).expect("runtime paths");
    create_runtime_dir(&runtime).expect("create the runtime directory");
    let (release, held): (Sender<()>, Receiver<()>) = mpsc::channel();
    let check = Box::new(move || {
        let _ = held.recv_timeout(WAIT);
        ReadOnly::from_problems(Vec::new())
    });
    let server = start_hosted(Arc::new(config), runtime, Arc::default(), check)
        .expect("start the hosted planner");
    (server, release)
}

/// A WritePendingText hook that holds the stop until the returned sender releases it.
fn hold_pending_text(server: &RunningServer) -> Sender<()> {
    let (release, held) = mpsc::channel::<()>();
    server.ctx.shutdown().register_step(
        ShutdownStep::WritePendingText,
        ShutdownHook {
            name: "contract pending text",
            drain: Box::new(move || {
                let _ = held.recv_timeout(WAIT);
            }),
            abort: Box::new(|| {}),
        },
    );
    release
}

#[test]
fn readyz_follows_load_and_stop() {
    if skip("readyz_follows_load_and_stop") {
        return;
    }
    let project = project();
    std::fs::create_dir_all(project.path().join("doc/product/alpha")).unwrap();
    std::fs::write(
        project.path().join("doc/product/alpha/index.md"),
        "# Alpha\n",
    )
    .unwrap();
    let (server, release_load) = start_held(&project);
    assert_eq!(probe(&server, "/readyz").0, 503, "ready while loading");
    assert_eq!(probe(&server, "/healthz"), (200, "ok".to_owned()));

    release_load.send(()).expect("release the check");
    let server = server.loaded().expect("the hosted planner loads");
    assert_eq!(probe(&server, "/readyz"), (200, "ready".to_owned()));
    assert_eq!(probe(&server, "/healthz"), (200, "ok".to_owned()));

    let mut socket = connect_ws_as(&server, "ada");
    read_until(&mut socket, "hello");
    let release_stop = hold_pending_text(&server);
    let drains = begin_shutdown(&server.ctx);
    assert_eq!(probe(&server, "/readyz").0, 503, "ready while stopping");
    assert_eq!(probe(&server, "/healthz"), (200, "ok".to_owned()));

    let start = json!({"type": "chat", "command": "start", "client_id": "c1", "offer": null,
        "feature": "alpha", "text": null, "attachments": []});
    socket.send(Message::text(start.to_string())).unwrap();
    let result = chat_result(&mut socket, "c1");
    assert_eq!(result["ok"], false, "{result}");
    assert_eq!(result["error"], "The planner is restarting", "{result}");

    drop(socket);
    release_stop.send(()).expect("release the held step");
    server
        .stop_when_drained(drains)
        .expect("stop the hosted planner");
}

#[test]
fn always_allow_refused_when_hosted() {
    if skip("always_allow_refused_when_hosted") {
        return;
    }
    let project = project();
    let server = serve_hosted(config(&project));
    let before = settings(&server.ctx).current();

    let mut socket = connect_ws_as(&server, "ada");
    read_until(&mut socket, "hello");
    // No session asked to fetch example.com: the refusal must come before any lookup of the
    // request, so the operator's policy is the reason given.
    let allow = json!({"type": "chat", "command": "allow_fetch_host", "client_id": "c1",
        "request_id": "fetch-example.com"});
    socket.send(Message::text(allow.to_string())).unwrap();
    let result = chat_result(&mut socket, "c1");
    assert_eq!(result["ok"], false, "{result}");
    assert_eq!(
        result["error"], "Chosen by whoever runs this planner.",
        "{result}"
    );
    assert_eq!(
        settings(&server.ctx).current(),
        before,
        "the stored policy changed"
    );

    drop(socket);
    let drains = server.ctx.shutdown().begin(|_| {});
    server
        .stop_when_drained(drains)
        .expect("stop the hosted planner");
}

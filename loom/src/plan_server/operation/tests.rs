use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use serde_json::{json, to_value};

use super::deadline;
use super::stop::{abort_within, arm_hosted_deadline, begin_shutdown, drain_event};
use super::stop::{serve_until_stopped, SignalStop};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::IdentityGate;
use crate::plan_server::hosted::oplog::OpEvent;
use crate::plan_server::loading::LoadState;
use crate::plan_server::records::Records;
use crate::plan_server::request::ApiResponse;
use crate::plan_server::shutdown::{Shutdown, ShutdownHook};
use crate::plan_server::tests::support::{project, serve_hosted, skip, WAIT};
use crate::plan_server::PlanContext;

#[test]
fn test_arm_hosted_deadline_skips_solo() {
    let project = project();
    let _config = crate::user_config::redirect_user_config(project.path().join("config.toml"));
    let solo = PlanContext::for_test(project.path());
    assert!(arm_hosted_deadline(&solo, Arc::default()).is_none());
}

#[test]
fn test_hosted_deadline_and_refusal_on_stop() {
    if skip("test_hosted_deadline_and_refusal_on_stop") {
        return;
    }
    let project = project();
    let _config = crate::user_config::redirect_user_config(project.path().join("config.toml"));
    let server = serve_hosted(HostedConfig::for_tests(project.path().to_owned()));
    // Disarm before exercising the real mode selection in the test process.
    let finished = Arc::new(AtomicBool::new(true));
    arm_hosted_deadline(&server.ctx, finished)
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(server.ctx.refuse_if_stopping(), Ok(()));
    let drains = begin_shutdown(&server.ctx);
    assert_eq!(
        server.ctx.refuse_if_stopping(),
        Err("The planner is restarting")
    );
    server.stop_when_drained(drains).unwrap();
}

#[test]
fn test_hosted_deadline_covers_pending_worker_cleanup() {
    if skip("test_hosted_deadline_covers_pending_worker_cleanup") {
        return;
    }
    let project = project();
    let _config = crate::user_config::redirect_user_config(project.path().join("config.toml"));
    let server = serve_hosted(HostedConfig::for_tests(project.path().to_owned()));
    let (release, wait) = mpsc::channel::<()>();
    let worker_stop = Arc::new(AtomicBool::new(false));
    server.ctx.own_worker(
        "blocked disposal",
        thread::spawn(move || {
            let _ = wait.recv();
        }),
        Some(Arc::clone(&worker_stop)),
    );
    let (exit, code) = mpsc::channel();
    let finished = Arc::new(AtomicBool::new(false));
    // Longer than Workers::stop's three-second wait, so the server returns ShutdownPending.
    let timer = deadline::arm(
        Duration::from_secs(5),
        Arc::clone(&finished),
        Box::new(move |code| {
            let _ = exit.send(code);
        }),
    );
    let (send, receive) = mpsc::channel();
    send.send(SignalStop {
        drains: begin_shutdown(&server.ctx),
        finished: Arc::clone(&finished),
        timer: Some(timer),
    })
    .unwrap();
    let serving = thread::spawn(move || serve_until_stopped(server, receive));
    assert_eq!(code.recv_timeout(WAIT), Ok(0));
    assert!(worker_stop.load(Ordering::Acquire));
    assert!(!finished.load(Ordering::Acquire));
    release.send(()).unwrap();
    serving.join().unwrap().unwrap();
    assert!(finished.load(Ordering::Acquire));
}

#[test]
fn test_abort_wait_ends_while_hook_is_blocked() {
    let shutdown = Arc::new(Shutdown::new());
    let (release, wait) = mpsc::channel::<()>();
    let (done, completion) = mpsc::channel();
    shutdown.register(ShutdownHook {
        name: "blocked abort",
        drain: Box::new(|| {}),
        abort: Box::new(move || {
            wait.recv_timeout(WAIT).unwrap();
            done.send(()).unwrap();
        }),
    });
    assert!(!abort_within(shutdown, Duration::from_millis(20)));
    release.send(()).unwrap();
    completion.recv_timeout(WAIT).unwrap();
}

#[test]
fn test_hosted_stop_events_preserve_hook_and_step_names() {
    assert_eq!(to_value(OpEvent::Ready).unwrap(), json!({"event": "ready"}));
    assert_eq!(
        to_value(OpEvent::Stopping).unwrap(),
        json!({"event": "stopping"})
    );
    assert_eq!(
        to_value(OpEvent::Stopped).unwrap(),
        json!({"event": "stopped"})
    );
    assert_eq!(
        to_value(drain_event("waiting on: chat sessions")).unwrap(),
        json!({"event": "note", "message": "waiting on chat sessions"})
    );
    assert_eq!(
        to_value(drain_event("abandoned: typing (WritePendingText)")).unwrap(),
        json!({"event": "warning", "message": "abandoned typing (WritePendingText)"})
    );
}

fn probe(ctx: &PlanContext, method: &str, path: &str) -> Option<ApiResponse> {
    let request = format!("{method} {path} HTTP/1.1\r\n\r\n");
    let head = crate::web_server::http::parse_head(request.as_bytes())
        .unwrap()
        .unwrap();
    super::health::answer(ctx, &head)
}

fn assert_probes(ctx: &PlanContext, status: u16, readiness: &str) {
    assert_eq!(
        probe(ctx, "GET", "/healthz"),
        Some(ApiResponse::text(200, "text/plain", "ok"))
    );
    assert_eq!(
        probe(ctx, "GET", "/readyz"),
        Some(ApiResponse::text(status, "text/plain", readiness))
    );
}

#[test]
fn test_health_probes_without_headers_across_load_and_stop() {
    let project = project();
    let _config = crate::user_config::redirect_user_config(project.path().join("config.toml"));
    let ctx = PlanContext::for_test(project.path());
    assert!(probe(&ctx, "GET", "/healthz").is_none());
    assert!(probe(&ctx, "GET", "/readyz").is_none());

    let config = HostedConfig::for_tests(project.path().to_owned());
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        leases: Default::default(),
        records: Arc::new(Records::open(project.path(), &[]).unwrap()),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    assert!(probe(&ctx, "POST", "/readyz").is_none());
    ctx.loading().finish(LoadState::Loading);
    assert_probes(&ctx, 503, "not ready");
    ctx.loading()
        .finish(LoadState::Failed("private failure".into()));
    assert_probes(&ctx, 503, "not ready");
    ctx.loading().finish(LoadState::Ready);
    assert_probes(&ctx, 200, "ready");
    begin_shutdown(&ctx).join().unwrap();
    assert_probes(&ctx, 503, "stopping");
}

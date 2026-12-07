//! Hosted session reads, privacy of retained turns and attachment access.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use serde_json::json;

use super::support::{
    cookie_header, get_as, json_body, origin, post_as_in, project, request, send,
    serve_hosted_with, skip, status, WAIT,
};
use crate::plan_server::chat;
use crate::plan_server::files::texts::TurnId;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::launch::{start_owned, Launch, Mode};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::{guidance, routes, watch, RunningServer};
use crate::plan_session::bridge::host::{LaunchSpec, SessionHost, Spawned};
use crate::plan_session::bridge::StartRequest;
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::ChatDelta;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};
use crate::planning::watch::Batch;
use crate::process::{IdentityStatus, ProcessIdentity};

const ALPHA: &str = "doc/product/alpha/index.md";
const BETA: &str = "doc/product/beta/index.md";
const SESSION: &str = "11111111-1111-4111-8111-111111111111";
const UNKNOWN: &str = "22222222-2222-4222-8222-222222222222";

fn get_with_cookie(server: &RunningServer, person: &str, cookie: &str, path: &str) -> String {
    let user = format!("X-Forwarded-User: {person}");
    let email = format!("X-Forwarded-Email: {person}@example.com");
    let origin = origin(server);
    let raw = request("GET", server, path, cookie, &[&origin, &user, &email], "");
    send(server.local, raw.as_bytes())
}

fn browser_cookie(server: &RunningServer, person: &str) -> String {
    let reply = get_as(server, person, "/api/server");
    assert_eq!(status(&reply), 200, "{reply}");
    let cookie = cookie_header(&reply);
    assert!(!cookie.is_empty(), "{reply}");
    cookie
}

fn assert_same_not_found(missing: &str, unknown: &str) {
    assert_eq!(status(unknown), 404, "{unknown}");
    assert_eq!(missing.as_bytes(), unknown.as_bytes());
}

fn record_turn(server: &RunningServer, session: &str) {
    let ctx = &server.ctx;
    let store = ctx.services().text_store().unwrap();
    let turn = TurnId(format!("{session}/turn"));
    store.begin_turn(&turn);
    for path in [ALPHA, BETA] {
        fs::write(ctx.root().join(path), "# The turn changed this.\n").unwrap();
    }
    let changed = store.end_turn(&turn, ctx.root(), &ctx.project());
    assert_eq!(changed.len(), 2);
}

fn turn_urls(session: &str) -> [String; 2] {
    [
        format!("/api/turn-sections?session={session}&turn=turn"),
        // Keep the requested file visible so the gate reaches the turn visibility check.
        format!("/api/diff/turn?turn={session}/turn&path=product/beta/index.md"),
    ]
}

fn remove_alpha(server: &RunningServer) {
    fs::remove_dir_all(server.ctx.root().join("doc/product/alpha")).unwrap();
    watch::apply_batch(
        &server.ctx,
        &Batch {
            removed: vec![ALPHA.into()],
            ..Batch::default()
        },
    );
    assert!(!server.ctx.project().tree.feature_names().contains("alpha"));
}

#[test]
fn test_turn_reads_hide_retained_paths_when_feature_is_missing() {
    if skip("test_turn_reads_hide_retained_paths_when_feature_is_missing") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[]);
    let cookie = browser_cookie(&server, "carol");
    let get = |path: &str| get_with_cookie(&server, "carol", &cookie, path);
    record_turn(&server, SESSION);
    for path in turn_urls(SESSION) {
        let reply = get(&path);
        assert_eq!(status(&reply), 200, "{path}: {reply}");
        assert!(reply.contains(BETA), "{reply}");
    }

    remove_alpha(&server);
    for (missing, unknown) in turn_urls(SESSION).into_iter().zip(turn_urls(UNKNOWN)) {
        assert_same_not_found(&get(&missing), &get(&unknown));
    }
    for path in [
        "/api/built?section=product/{feature}/section_01.md",
        "/api/at-commit?commit=0000000000000000000000000000000000000000&path=doc/product/{feature}/index.md",
    ] {
        let missing = get(&path.replace("{feature}", "alpha"));
        let unknown = get(&path.replace("{feature}", "nosuch"));
        assert_same_not_found(&missing, &unknown);
        assert_eq!(json_body(&missing)["message"], "No feature here.");
    }
    server.stop().unwrap();
}

fn record_kickoff(server: &RunningServer) {
    let ctx = &server.ctx;
    let at = chrono::Utc::now().to_rfc3339();
    let draft = json!({
        "session": SESSION, "starter": "bo", "size": "plan", "live": false,
        "started_at": at, "updated_at": at, "messages": ["private kickoff"]
    });
    let drafts = ctx.runtime().dir.join("kickoffs");
    fs::create_dir_all(&drafts).unwrap();
    fs::write(drafts.join(format!("{SESSION}.json")), draft.to_string()).unwrap();

    let path = ctx.runtime().dir.join("rendered").join(SESSION);
    fs::create_dir_all(&path).unwrap();
    ctx.services()
        .guidance()
        .unwrap()
        .authoring_in_feature(
            ctx,
            &SessionDir::new(path),
            None,
            Some("private kickoff"),
            None,
        )
        .unwrap();
}

#[test]
fn test_kickoff_reads_require_the_starter_even_for_superowners() {
    if skip("test_kickoff_reads_require_the_starter_even_for_superowners") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[]);
    let cookie = browser_cookie(&server, "ada");
    record_kickoff(&server);
    for route in [
        "/api/kickoffs/",
        "/api/session/brief?session=",
        "/api/session/commands?session=",
    ] {
        let path = format!("{route}{SESSION}");
        let own = get_as(&server, "bo", &path);
        assert_eq!(status(&own), 200, "{path}: {own}");
        let other = get_with_cookie(&server, "ada", &cookie, &path);
        let unknown = get_with_cookie(&server, "ada", &cookie, &format!("{route}{UNKNOWN}"));
        assert_same_not_found(&other, &unknown);
    }
    record_turn(&server, SESSION);
    for (own, unknown) in turn_urls(SESSION).into_iter().zip(turn_urls(UNKNOWN)) {
        let reply = get_as(&server, "bo", &own);
        assert_eq!(status(&reply), 200, "{reply}");
        assert_same_not_found(
            &get_with_cookie(&server, "ada", &cookie, &own),
            &get_with_cookie(&server, "ada", &cookie, &unknown),
        );
    }
    server.stop().unwrap();
}

struct QuietHost;

impl SessionHost for QuietHost {
    fn spawn(&self, _spec: &LaunchSpec) -> anyhow::Result<Spawned> {
        Ok(Spawned {
            identity: ProcessIdentity {
                pid: 3_900_000,
                start_time: Some(42),
            },
        })
    }

    fn deliver(&self, _socket: &str, _target: &str, _text: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn interrupt(&self, _socket: &str, _target: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn teardown(&self, _socket: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn identity(&self, _identity: ProcessIdentity) -> IdentityStatus {
        IdentityStatus::VerifiedAlive
    }
}

fn serve_with_chat(root: &Path) -> RunningServer {
    fs::create_dir_all(root.join("doc/product/alpha")).unwrap();
    fs::write(root.join(ALPHA), "# Alpha\n").unwrap();
    let mut config = HostedConfig::for_tests(root.to_owned());
    config.superowners = vec!["ada".to_owned()];
    let runtime = runtime_paths_under(&root.join("runtime"), root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let home = root.to_owned();
    start_owned(Launch {
        root: root.to_owned(),
        host: config.listen.ip(),
        port: Some(0),
        mode: Mode::Hosted(Arc::new(config)),
        runtime,
        read_only: Box::new(|| ReadOnly::from_problems(Vec::new())),
        install: Box::new(move |ctx| {
            chat::install_with(
                ctx,
                Arc::new(QuietHost),
                guidance::provider(ctx),
                |config| {
                    config.home = home;
                    config.claude_bin = PathBuf::from("/nonexistent/claude");
                },
            );
            routes::install_all(ctx);
        }),
        routes: routes::all_routes(),
        ownership: Arc::default(),
    })
    .and_then(RunningServer::loaded)
    .unwrap()
}

fn start_alpha_chat(server: &RunningServer) -> String {
    let bridge = server.ctx.services().bridge().unwrap();
    let (done, recovered) = mpsc::channel();
    bridge.on_recovered(Box::new(move |_| done.send(()).unwrap_or_default()));
    recovered.recv_timeout(WAIT).unwrap();
    let (published, session_view) = mpsc::channel();
    bridge.subscribe_chat_sessions(Box::new(move |_, delta| {
        if let ChatDelta::Session { session } = delta {
            let _ = published.send(session.id.clone());
        }
    }));
    let ctx = Arc::clone(&server.ctx);
    let guide = ctx.services().guidance().unwrap();
    let session = bridge
        .start_session(StartRequest {
            kind: SessionKind::Authoring,
            guidance: Box::new(move |dir| {
                guide.authoring_in_feature(&ctx, dir, None, Some("hello"), Some("alpha"))
            }),
            opening_origin: None,
            offer: None,
            feature: Some("alpha".to_owned()),
            plan: None,
            extra_env: vec![],
        })
        .unwrap();
    assert_eq!(session_view.recv_timeout(WAIT).unwrap(), session);
    session
}

#[test]
fn test_attachments_require_address_claude_for_a_feature_chat() {
    if skip("test_attachments_require_address_claude_for_a_feature_chat") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let project = project();
    let server = serve_with_chat(project.path());
    let upload =
        |person, body| post_as_in(&server, person, &[], "/api/attachments", "text/plain", body);
    // With no chat running, only someone who could start one may fill the store.
    let before = upload("carol", "before chat");
    assert_eq!(status(&before), 403, "{before}");
    let starter = upload("ada", "before chat");
    assert_eq!(status(&starter), 200, "{starter}");
    let session = start_alpha_chat(&server);
    let cookie = browser_cookie(&server, "carol");
    let session_read = |route: &str, id: &str| {
        get_with_cookie(&server, "carol", &cookie, &format!("{route}?session={id}"))
    };
    let session_routes = ["/api/session/brief", "/api/session/commands"];
    for route in session_routes {
        let reply = session_read(route, &session);
        assert_eq!(status(&reply), 200, "{reply}");
    }
    let viewer = upload("carol", "viewer");
    assert_eq!(status(&viewer), 403, "{viewer}");
    assert_eq!(json_body(&viewer)["error"], "forbidden_role");
    let owner = upload("ada", "owner");
    assert_eq!(status(&owner), 200, "{owner}");

    remove_alpha(&server);
    for route in session_routes {
        assert_same_not_found(
            &session_read(route, &session),
            &session_read(route, UNKNOWN),
        );
    }
    // The chat's feature is gone, so no running session grants the upload; the role checks
    // decide, and ada may start a feature. The upload resolves only for her, so it grants nothing
    // a session she cannot address could read.
    let missing = upload("ada", "missing feature");
    assert_eq!(status(&missing), 200, "{missing}");
    server.ctx.services().bridge().unwrap().abort();
    server.stop().unwrap();
}

use std::path::Path;
use std::sync::{mpsc::Receiver, Arc};

use super::*;
use crate::plan_server::hosted::access::{FeatureRole, NOT_FOUND_MESSAGE};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::{BrowserId, ConnId, PublicId};
use crate::plan_server::records::people;
use crate::plan_server::tests::support::{
    json_body, post_as, serve_hosted_with, skip, status, WAIT,
};
use crate::plan_server::wire::{
    live::LiveMessage,
    message::{ClientMessage, PlanMessage},
};
use crate::plan_server::ws::dispatch::dispatch;
use crate::plan_server::RunningServer;
use crate::planning::sections::normalized_hash;

const PATH: &str = "product/alpha/index.md";

fn conn(who: &str, id: u64) -> ConnCtx {
    ConnCtx {
        id: ConnId(id),
        person: Some(Arc::new(Person {
            id: PersonId(who.into()),
            display_name: who.into(),
            email: None,
            avatar: None,
            groups: Vec::new(),
        })),
        browser: BrowserId::mint().unwrap(),
        public_id: PublicId::mint(),
        sign_out_url: None,
    }
}

fn open(ctx: &Arc<PlanContext>, conn: &ConnCtx, path: &str) {
    let frame = serde_json::json!({ "type": "live", "command": "open", "path": path });
    dispatch(ctx, conn, serde_json::from_value(frame).unwrap());
}

fn controls(rx: &Receiver<Arc<String>>) -> Vec<LiveMessage> {
    rx.try_iter()
        .filter_map(|s| match serde_json::from_str(&s).unwrap() {
            PlanMessage::Live(msg) => Some(msg),
            _ => None,
        })
        .collect()
}

#[test]
fn test_install_skips_solo() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = PlanContext::for_test(dir.path());
    install(&ctx);
    assert!(ctx.services().live().is_none());
}

#[test]
fn test_dispatch_opens_only_readable_documents() {
    if skip("test_dispatch_opens_only_readable_documents") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let viewer = conn("bo", 1);
    let rx = server.ctx.hub().register(&viewer);
    let other = server.ctx.hub().register(&conn("cy", 2));
    let missing = "product/missing/index.md";
    open(&server.ctx, &viewer, missing);
    assert_eq!(
        controls(&rx),
        [LiveMessage::Refused {
            path: missing.into(),
            reason: NOT_FOUND_MESSAGE.into(),
        }]
    );
    open(&server.ctx, &viewer, PATH);
    let replies = controls(&rx);
    let [LiveMessage::Opened {
        channel,
        editable: false,
        ..
    }] = replies.as_slice()
    else {
        panic!("viewer open: {replies:?}")
    };
    dispatch(
        &server.ctx,
        &viewer,
        ClientMessage::Live(LiveCommand::Close { channel: *channel }),
    );
    let docs = &server.ctx.services().live().unwrap().docs;
    assert!(docs.text(Path::new(PATH)).is_none());
    open(&server.ctx, &viewer, PATH);
    assert!(docs.text(Path::new(PATH)).is_some());
    server.ctx.hub().closed(&viewer);
    assert!(docs.text(Path::new(PATH)).is_none());
    assert!(controls(&other).is_empty());
    server.stop().unwrap();
}

fn grant(server: &RunningServer, path: &str, body: serde_json::Value) {
    let resp = post_as(server, "ada", path, "application/json", &body.to_string());
    assert_eq!(status(&resp), 200, "{resp}");
}

fn next_control(rx: &Receiver<Arc<String>>) -> LiveMessage {
    let deadline = std::time::Instant::now() + WAIT;
    loop {
        let msg = rx
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .unwrap();
        if let PlanMessage::Live(live) = serde_json::from_str(&msg).unwrap() {
            return live;
        }
    }
}

fn team_member(server: &RunningServer, who: &str, id: u64) -> ConnCtx {
    let mut conn = conn(who, id);
    let person = Arc::make_mut(conn.person.as_mut().unwrap());
    person.groups = vec!["team".into()];
    let records = &server.ctx.hosted().unwrap().records;
    people::upsert_person(records, person, chrono::Utc::now()).unwrap();
    conn
}

#[test]
fn test_role_drop_preserves_effective_editor() {
    if skip("test_role_drop_preserves_effective_editor") {
        return;
    }
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let bo = team_member(&server, "bo", 1);
    let cy = team_member(&server, "cy", 2);
    let group =
        |role: &str| serde_json::json!({ "feature": "alpha", "group": "team", "role": role });
    grant(&server, "/api/roles/set", group("editor"));
    let kept = server.ctx.hub().register(&bo);
    let lowered = server.ctx.hub().register(&cy);
    open(&server.ctx, &bo, PATH);
    open(&server.ctx, &cy, PATH);
    for rx in [&kept, &lowered] {
        assert!(matches!(
            next_control(rx),
            LiveMessage::Opened { editable: true, .. }
        ));
    }
    grant(&server, "/api/roles/set", group("commenter"));
    assert_eq!(
        next_control(&lowered),
        LiveMessage::RoleChanged {
            feature: "alpha".into(),
            role: FeatureRole::Commenter,
        }
    );
    assert!(controls(&kept).is_empty());
    server.stop().unwrap();
}

#[test]
fn test_save_uses_live_hash_and_request_identity() {
    if skip("test_save_uses_live_hash_and_request_identity") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let docs = &server.ctx.services().live().unwrap().docs;
    let ada = conn("ada", 1);
    docs.open(&peer(&ada).unwrap(), PATH).unwrap();
    docs.apply_as(Path::new(PATH), author::Author::Repository, "draft")
        .unwrap();
    let save = |base: &str| {
        let path = format!("/api/save?path={PATH}&hash={}", normalized_hash(base));
        post_as(&server, "ada", &path, "text/plain; charset=utf-8", "saved")
    };
    let conflict = save("# alpha\n");
    assert_eq!(status(&conflict), 409, "{conflict}");
    assert_eq!(json_body(&conflict)["current_text"], "draft");
    let saved = save("draft");
    assert_eq!(status(&saved), 200, "{saved}");
    assert_eq!(docs.text(Path::new(PATH)).as_deref(), Some("saved"));
    assert!(docs
        .spans(Path::new(PATH))
        .unwrap()
        .iter()
        .any(|span| span.len > 0 && span.author == author::Author::Person(PersonId("ada".into()))));
    server.stop().unwrap();
}

#[test]
fn test_level_drop_notifies_standalone_subscriber() {
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::tests::support::{get_as, project, serve_hosted};

    if skip("test_level_drop_notifies_standalone_subscriber") {
        return;
    }
    let dir = project();
    let path = "plans/PLAN-standalone.md";
    std::fs::create_dir(dir.path().join("doc/plans")).unwrap();
    std::fs::write(dir.path().join("doc").join(path), "# Standalone\n").unwrap();
    let mut config = HostedConfig::for_tests(dir.path().to_owned());
    config.runtime_dir = Some(dir.path().join("runtime"));
    config.superowners = vec!["ada".into()];
    let server = serve_hosted(config);
    assert_eq!(status(&get_as(&server, "bo", "/api/server")), 200);
    let level = |level: &str| serde_json::json!({ "person": "bo", "level": level });
    grant(&server, "/api/levels/set", level("owner"));
    let bo = conn("bo", 1);
    let rx = server.ctx.hub().register(&bo);
    open(&server.ctx, &bo, path);
    assert!(matches!(
        controls(&rx).as_slice(),
        [LiveMessage::Opened { editable: true, .. }]
    ));
    grant(&server, "/api/levels/set", level("none"));
    assert_eq!(
        next_control(&rx),
        LiveMessage::RoleChanged {
            feature: String::new(),
            role: FeatureRole::Viewer,
        }
    );
    server.stop().unwrap();
}

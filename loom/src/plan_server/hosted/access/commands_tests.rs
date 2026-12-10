use super::{check_command, FeatureRole};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
use crate::plan_server::ids::{BrowserId, ConnCtx};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{schema, Records};
use crate::plan_server::tests::support::{post_as, project, serve_hosted_with, skip, status};
use crate::plan_server::wire::chat::ChatCommand;
use crate::plan_server::wire::message::ClientMessage;
use crate::planning::runtime::runtime_paths_under;
use std::sync::Arc;

fn connection(ctx: &PlanContext, id: &str) -> ConnCtx {
    let mut conn = ctx.conn_ctx(BrowserId::mint().unwrap());
    conn.person = Some(Arc::new(Person {
        id: PersonId(id.into()),
        display_name: id.into(),
        email: None,
        avatar: None,
        groups: vec![],
    }));
    conn
}

fn start(offer: Option<&str>) -> ClientMessage {
    ClientMessage::Chat(ChatCommand::Start {
        client_id: None,
        offer: offer.map(str::to_owned),
        feature: None,
        plan: None,
        text: None,
        attachments: vec![],
    })
}

#[test]
fn test_unscoped_start_checks_offer_and_planner_level() {
    if skip("test_unscoped_start_checks_offer_and_planner_level") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[]);
    let viewer = connection(&server.ctx, "bo");
    let owner = connection(&server.ctx, "ada");
    let check = |conn, offer| check_command(&server.ctx, conn, &start(offer));
    assert!(check(&viewer, None).is_err());
    assert!(check(&owner, None).is_ok());
    assert!(check(&viewer, Some("kickoff-small")).is_ok());
    assert!(check(&viewer, Some("kickoff")).is_err());
    assert!(check(&owner, Some("kickoff")).is_ok());
    assert!(check(&owner, Some("other")).is_err());
    server.stop().unwrap();
}

#[test]
fn test_hosted_send_checks_the_session_it_names() {
    if skip("test_hosted_send_checks_the_session_it_names") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[]);
    let ctx = &server.ctx;
    let own = saved_draft(ctx, "plan", None);
    ctx.services()
        .chat_state()
        .retain_test_room("room-session", "c1");
    let check = |person, session: Option<&str>| {
        let send = ClientMessage::Chat(ChatCommand::Send {
            client_id: None,
            session: session.map(str::to_owned),
            text: "hello".into(),
            attachments: vec![],
        });
        check_command(ctx, &connection(ctx, person), &send)
    };
    assert_eq!(check("bo", Some(&own)), Ok(()));
    assert_eq!(check("ada", Some(&own)).unwrap_err(), "No feature here.");
    assert_eq!(
        check("bo", Some("unknown")).unwrap_err(),
        "No feature here."
    );
    for person in ["bo", "ada"] {
        assert_eq!(
            check(person, Some("room-session")).unwrap_err(),
            "Use the room's composer."
        );
        // The dispatcher refuses a message that names no session.
        assert_eq!(check(person, None), Ok(()));
    }
    server.stop().unwrap();
}

fn saved_draft(ctx: &PlanContext, size: &str, target: Option<&str>) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let at = chrono::Utc::now().to_rfc3339();
    let mut draft = serde_json::json!({
        "session": id, "starter": "bo", "size": size, "live": false,
        "started_at": at, "updated_at": at
    });
    if let Some(target) = target {
        draft["target"] = serde_json::json!(target);
    }
    let dir = ctx.runtime().dir.join("kickoffs");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{id}.json")), draft.to_string()).unwrap();
    id
}

fn continue_kickoff(session: String) -> ClientMessage {
    ClientMessage::Chat(ChatCommand::ContinueKickoff {
        client_id: None,
        session,
    })
}

#[test]
fn test_continue_targetless_draft_checks_size_and_starter() {
    let project = project();
    let root = project.path();
    let _redirect = crate::user_config::redirect_user_config(root.join("config.toml"));
    let mut config = HostedConfig::for_tests(root.to_owned());
    config.superowners = vec!["ada".into()];
    let runtime = runtime_paths_under(&root.join("runtime"), root).unwrap();
    let records = Records::open(root, &schema::all_parts()).unwrap();
    let bind = BindInfo::hosted(config.listen, &config);
    let ctx = PlanContext::unloaded(root.to_owned(), runtime, bind, Default::default()).unwrap();
    ctx.load_project(ReadOnly::from_problems(vec![])).unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(records),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    let ctx = &ctx;
    let starter = connection(ctx, "bo");
    let plan = continue_kickoff(saved_draft(ctx, "plan", None));
    let feature = continue_kickoff(saved_draft(ctx, "feature", None));
    assert_eq!(check_command(ctx, &starter, &plan), Ok(()));
    assert_eq!(
        check_command(ctx, &starter, &feature).unwrap_err(),
        "Your role in this feature does not allow this."
    );
    assert_eq!(
        check_command(ctx, &connection(ctx, "ada"), &plan).unwrap_err(),
        "No feature here."
    );
}

#[test]
fn test_continue_checks_current_feature_role_of_starter() {
    if skip("test_continue_checks_current_feature_role_of_starter") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let ctx = &server.ctx;
    let msg = continue_kickoff(saved_draft(
        ctx,
        "feature",
        Some("doc/product/alpha/index.md"),
    ));
    let starter = connection(ctx, "bo");
    assert_eq!(check_command(ctx, &starter, &msg), Ok(()));
    assert_eq!(
        check_command(ctx, &connection(ctx, "ada"), &msg).unwrap_err(),
        "No feature here."
    );
    let lowered = post_as(
        &server,
        "ada",
        "/api/roles/set",
        "application/json",
        r#"{"feature":"alpha","who":"bo","role":"viewer"}"#,
    );
    assert_eq!(status(&lowered), 200, "{lowered}");
    assert_eq!(
        check_command(ctx, &starter, &msg).unwrap_err(),
        "Your role in this feature does not allow this."
    );
    server.stop().unwrap();
}

#[test]
fn test_continue_checks_standalone_planner_level_before_and_after_write() {
    if skip("test_continue_checks_standalone_planner_level_before_and_after_write") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let ctx = &server.ctx;
    let path = "doc/plans/PLAN-demo.md";
    let msg = continue_kickoff(saved_draft(ctx, "plan", Some(path)));
    let starter = connection(ctx, "bo");
    for written in [false, true] {
        if written {
            std::fs::create_dir_all(ctx.root().join("doc/plans")).unwrap();
            std::fs::write(ctx.root().join(path), "# Demo\n").unwrap();
        }
        for (level, allowed) in [("owner", true), ("none", false)] {
            let body = serde_json::json!({ "person": "bo", "level": level });
            let changed = post_as(
                &server,
                "ada",
                "/api/levels/set",
                "application/json",
                &body.to_string(),
            );
            assert_eq!(status(&changed), 200, "{changed}");
            assert_eq!(check_command(ctx, &starter, &msg).is_ok(), allowed);
        }
    }
    server.stop().unwrap();
}

#[test]
fn test_discard_checks_persisted_starter_and_feature_before_deleting_files() {
    if skip("test_discard_checks_persisted_starter_and_feature_before_deleting_files") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[]);
    let ctx = &server.ctx;
    let id = saved_draft(ctx, "feature", Some("doc/product/alpha/index.md"));
    let discard = |person, delete_files| {
        let msg = ClientMessage::Chat(ChatCommand::DiscardKickoff {
            client_id: None,
            session: id.clone(),
            delete_files,
        });
        check_command(ctx, &connection(ctx, person), &msg)
    };
    assert!(discard("bo", false).is_ok());
    assert_eq!(
        discard("bo", true).unwrap_err(),
        "Your role in this feature does not allow this."
    );
    assert_eq!(discard("ada", false).unwrap_err(), "No feature here.");
    server.stop().unwrap();
}

#[test]
fn test_reading_checks_repository_paths_for_visible_features() {
    if skip("test_reading_checks_repository_paths_for_visible_features") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[]);
    let viewer = connection(&server.ctx, "bo");
    let reading = |path: Option<&str>| {
        let msg = ClientMessage::Reading {
            path: path.map(str::to_owned),
        };
        check_command(&server.ctx, &viewer, &msg)
    };
    assert!(reading(Some("doc/product/alpha/index.md")).is_ok());
    assert!(reading(Some("doc/product/missing/index.md")).is_err());
    assert!(reading(Some("doc/product/../missing/index.md")).is_err());
    assert!(reading(None).is_ok());
    server.stop().unwrap();
}

fn post(chat: Option<String>) -> ChatCommand {
    ChatCommand::Post {
        chat,
        feature: "alpha".into(),
        plan: None,
        offer: None,
        client_id: "p1".into(),
        text: "hello".into(),
        attachments: vec![],
        threads: Vec::new(),
        mentions: vec![],
        viewed: None,
    }
}

fn store_beta_room(ctx: &PlanContext) {
    use crate::plan_server::collab::rooms::records::{insert_chat, NewChat};

    let chat = NewChat {
        id: "c1".into(),
        feature: "beta".into(),
        plan: None,
        name: "Beta".into(),
        offer: None,
        started_by: PersonId("ada".into()),
        started_at: "2026-12-05T10:00:00Z".into(),
        start_client_id: None,
    };
    Records::of(ctx)
        .unwrap()
        .write(|tx| insert_chat(tx, &chat))
        .unwrap();
}

#[test]
#[serial_test::serial]
fn test_room_commands_use_stored_feature_and_reject_unknown_chat() {
    if skip("test_room_commands_use_stored_feature_and_reject_unknown_chat") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let ctx = &server.ctx;
    let role = r#"{"feature":"beta","who":"bo","role":"viewer"}"#;
    assert_eq!(
        status(&post_as(
            &server,
            "ada",
            "/api/roles/set",
            "application/json",
            role
        )),
        200
    );
    store_beta_room(ctx);
    let bo = connection(ctx, "bo");
    let check = |cmd| check_command(ctx, &bo, &ClientMessage::Chat(cmd));
    assert!(check(ChatCommand::Open { chat: "c1".into() }).is_ok());
    assert_eq!(
        check(ChatCommand::Open {
            chat: "missing".into()
        })
        .unwrap_err(),
        "No feature here."
    );
    assert!(check(post(None)).is_ok());
    assert!(check(post(Some("c1".into()))).is_err());
    assert_eq!(
        check(post(Some("missing".into()))).unwrap_err(),
        "No feature here."
    );
    server.stop().unwrap();
}

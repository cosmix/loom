//! The WebSocket gates of live presence and write-now: `dispatch_presence` and `dispatch_writing`
//! do not check access, so `check_command` is the only thing keeping a viewer from forcing a
//! write or a connection from reading the presence of a feature that is not there. Wire paths are
//! relative to `doc/`.

use std::sync::Arc;

use super::{check_command, denied_text, AccessDenied, FeatureRole};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::{BrowserId, ConnCtx};
use crate::plan_server::tests::support::{serve_hosted_with, skip};
use crate::plan_server::wire::live_presence::{Location, PresenceCommand};
use crate::plan_server::wire::live_writing::WritingCommand;
use crate::plan_server::wire::message::ClientMessage;

const GRANTS: [(&str, FeatureRole); 3] = [
    ("viewer", FeatureRole::Viewer),
    ("commenter", FeatureRole::Commenter),
    ("editor", FeatureRole::Editor),
];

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

fn here(feature: &str) -> ClientMessage {
    ClientMessage::LivePresence(PresenceCommand::Here {
        feature: feature.into(),
        location: Location::document("product/alpha/index.md", false),
        hidden: false,
        input: true,
    })
}

fn write_now(path: &str) -> ClientMessage {
    ClientMessage::LiveWriting(WritingCommand::WriteNow { path: path.into() })
}

#[test]
fn test_presence_here_refuses_a_missing_feature() {
    if skip("test_presence_here_refuses_a_missing_feature") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &GRANTS);
    let ctx = &server.ctx;
    let not_found = denied_text(&AccessDenied::NotFound);

    assert_eq!(
        check_command(ctx, &connection(ctx, "viewer"), &here("ghost")),
        Err(not_found.into()),
        "a feature that does not exist"
    );
    assert_eq!(
        check_command(ctx, &connection(ctx, "viewer"), &here("alpha")),
        Ok(()),
        "a viewer sees presence"
    );
    server.stop().unwrap();
}

#[test]
fn test_write_now_needs_the_editor_role() {
    if skip("test_write_now_needs_the_editor_role") {
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let server = serve_hosted_with("ada", &GRANTS);
    let ctx = &server.ctx;
    let message = write_now("product/alpha/index.md");
    let denied = denied_text(&AccessDenied::RoleTooLow {
        needed: FeatureRole::Editor,
    });

    for refused in ["viewer", "commenter"] {
        assert_eq!(
            check_command(ctx, &connection(ctx, refused), &message),
            Err(denied.into()),
            "{refused} may not force a write"
        );
    }
    assert_eq!(
        check_command(ctx, &connection(ctx, "editor"), &message),
        Ok(())
    );
    assert_eq!(
        check_command(ctx, &connection(ctx, "viewer"), &write_now("../escape.md")),
        Err(denied_text(&AccessDenied::NotFound).into()),
        "a path outside the documents is not found"
    );
    server.stop().unwrap();
}

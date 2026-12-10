//! The one place where rooms differ between a hosted and a solo planner: who acts and may they,
//! which connections are heard, and who a frame for one person reaches. A solo planner has no
//! people: the authoring holder writes in every chat under one fixed author, and every other
//! browser reads.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{ensure, Result};

use super::room;
use crate::plan_server::authoring::Take;
use crate::plan_server::chat::guidance::validate_feature;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::NOT_FOUND_MESSAGE;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::push;
use crate::plan_server::ids::{ConnCtx, ConnId};
use crate::plan_server::wire::chat::{ChatCommand, RoomFrame};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::model::ChatDelta;

/// The one author of a solo planner. Every solo chat and message is stored under this id.
pub(crate) const LOCAL_AUTHOR: &str = "local";

const LOCAL_NAME: &str = "Author";

/// What a command does, which decides what a solo browser needs for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Acts {
    Read,
    Post,
    Control,
}

impl Acts {
    pub(super) fn of(cmd: &ChatCommand) -> Self {
        match cmd {
            ChatCommand::Post { .. } => Self::Post,
            ChatCommand::Open { .. }
            | ChatCommand::Close { .. }
            | ChatCommand::Typing { .. }
            | ChatCommand::List { .. } => Self::Read,
            _ => Self::Control,
        }
    }
}

pub(super) struct Actor {
    pub person: Arc<Person>,
    /// This request took solo authoring, so a refusal after it gives authoring back.
    pub took: bool,
}

/// Who acts. Hosted: the signed-in person, whose role each command checks. Solo: any browser
/// reads, a post takes free authoring, and every other command is the holder's.
pub(super) fn actor(ctx: &PlanContext, conn: &ConnCtx, acts: Acts) -> Result<Actor, String> {
    if ctx.is_hosted() {
        let person = conn.person.clone().ok_or(NOT_FOUND_MESSAGE)?;
        return Ok(Actor {
            person,
            took: false,
        });
    }
    let take = match acts {
        Acts::Read => None,
        Acts::Post => Some(Take::TakeIfFree),
        Acts::Control => Some(Take::HolderOnly),
    };
    let mut took = false;
    if let Some(take) = take {
        let held = ctx.authoring().is_holder(&conn.browser);
        ctx.require_authoring(&conn.browser, take)
            .map_err(|refusal| ctx.refusal_message(&refusal))?;
        took = acts == Acts::Post && !held;
    }
    Ok(Actor {
        person: Arc::new(author()),
        took,
    })
}

fn author() -> Person {
    Person {
        id: PersonId(LOCAL_AUTHOR.to_owned()),
        display_name: LOCAL_NAME.to_owned(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    }
}

/// The name of someone with no people row: the local author never has one.
pub(super) fn unrecorded_name(id: &str, otherwise: &str) -> String {
    let name = if id == LOCAL_AUTHOR {
        LOCAL_NAME
    } else {
        otherwise
    };
    name.to_owned()
}

/// Roles answer `Owner` for every name on a solo planner, so the project tree decides.
pub(super) fn require_feature(ctx: &PlanContext, feature: &str) -> Result<()> {
    if !ctx.is_hosted() {
        let known = validate_feature(&ctx.project(), Some(feature)).is_ok();
        ensure!(known, NOT_FOUND_MESSAGE);
    }
    Ok(())
}

/// The connections that keep a tab in its room: a solo connection is signed in to nothing.
pub(super) fn connections(ctx: &PlanContext) -> HashSet<ConnId> {
    let ids = if ctx.is_hosted() {
        ctx.hub().signed_in_connections()
    } else {
        ctx.hub().connections()
    };
    ids.into_iter().collect()
}

/// "Who is here" as rooms show it: a solo planner shows nobody.
pub(super) fn shown_people(ctx: &PlanContext, chat: &str) -> Vec<PersonView> {
    if ctx.is_hosted() {
        room::people(ctx, chat)
    } else {
        Vec::new()
    }
}

/// A solo tab that opens a room hears its session's view at once. The snapshot carries none, and
/// what only the view holds (the standing fetch grant) would otherwise wait for the next change.
pub(super) fn send_session_view(ctx: &PlanContext, conn: ConnId, chat: &str, session: &str) {
    if ctx.is_hosted() {
        return;
    }
    let live = ctx
        .services()
        .bridge()
        .and_then(|bridge| bridge.chat_snapshot_of(session));
    let Some(session) = live.and_then(|live| live.session) else {
        return;
    };
    let delta = ChatDelta::Session { session };
    let chat = chat.to_owned();
    room::direct(ctx, conn, RoomFrame::Turn { chat, delta });
}

/// A frame addressed to one person. Solo's one author is the holder, and nobody else.
pub(super) fn send_to_author(ctx: &PlanContext, author: &PersonId, msg: &PlanMessage) {
    if ctx.is_hosted() {
        push::to_person(ctx, author, msg);
    } else {
        let holder = ctx.authoring().holder_browser();
        ctx.hub().send_to_holder(holder.as_ref(), msg);
    }
}

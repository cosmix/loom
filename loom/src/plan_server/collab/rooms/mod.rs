pub mod address;
pub mod compose;
mod opening;
mod oplog;
pub mod prompts;
pub mod records;
pub mod restart;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod file_attach_contract_tests;
#[cfg(test)]
mod last_message_tests;
#[cfg(test)]
mod turn_tests;

mod deliver;
mod excerpt;
mod finish;
mod list;
pub(crate) mod local;
mod local_delivery;
pub mod post;
mod presence;
pub mod queue;
mod queue_head;
mod refusal;
pub(crate) mod room;
mod room_commands;
mod thread_lines;
mod viewed;
mod views;
mod worker;

pub(crate) use worker::{flush, install, room_for_session, turn_context, RoomStart};

use std::sync::Arc;

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::wire::chat::ChatCommand;

/// A newly queued addressed post returns its room ID for the serial delivery worker.
pub fn handle(
    ctx: &PlanContext,
    conn: &ConnCtx,
    cmd: ChatCommand,
) -> Result<Option<String>, String> {
    match cmd {
        ChatCommand::Post {
            chat,
            feature,
            plan,
            offer,
            client_id,
            text,
            attachments,
            threads,
            mentions,
            viewed,
        } => post_command(
            ctx,
            conn,
            post::Post {
                chat,
                feature,
                plan,
                offer,
                client_id,
                text,
                attachments,
                threads,
                mentions,
                viewed,
            },
        ),
        command => {
            let actor = local::actor(ctx, conn, local::Acts::of(&command))?;
            room_command(ctx, conn, actor.person, command)
                .map(|()| None)
                .map_err(|error| refusal::client_text(&error))
        }
    }
}

fn room_command(
    ctx: &PlanContext,
    conn: &ConnCtx,
    person: Arc<Person>,
    cmd: ChatCommand,
) -> anyhow::Result<()> {
    match cmd {
        ChatCommand::Open { chat } => room::open(ctx, conn, &person, &chat),
        ChatCommand::Close { chat } => room::close(ctx, conn.id, &person, &chat),
        ChatCommand::Typing { chat } => room::typing(ctx, conn.id, &person, &chat),
        ChatCommand::List { feature } => list::list(ctx, conn.id, &person, &feature),
        command => worker::command(ctx, conn, person, command),
    }
}

/// A solo post takes free authoring before it stores anything and gives it back when it is
/// refused or its launch fails. No other start's take lands in between (`chat::give_back`).
fn post_command(
    ctx: &PlanContext,
    conn: &ConnCtx,
    post: post::Post,
) -> Result<Option<String>, String> {
    let _starting = (!ctx.is_hosted()).then(|| ctx.services().chat_state().starting());
    let actor = local::actor(ctx, conn, local::Acts::Post)?;
    let result = post_and_hand_off(ctx, conn, &actor.person, post);
    if actor.took && !matches!(result, Ok(Some(_))) {
        if let Some(bridge) = ctx.services().bridge() {
            crate::plan_server::chat::give_back(ctx, conn, &bridge, true);
        }
    }
    result.map_err(|error| refusal::client_text(&error))
}

fn post_and_hand_off(
    ctx: &PlanContext,
    conn: &ConnCtx,
    person: &Person,
    post: post::Post,
) -> anyhow::Result<Option<String>> {
    let chat = post::post(ctx, conn, person, post)?;
    if let Some(id) = &chat {
        worker::handoff(ctx, id.clone())?;
    }
    Ok(chat)
}

#[cfg(test)]
pub(super) mod test_host;

#[cfg(test)]
mod test_upload;

#[cfg(test)]
mod tests;

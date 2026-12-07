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

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::NOT_FOUND_MESSAGE;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::wire::chat::ChatCommand;

/// A newly queued addressed post returns its room ID for the serial delivery worker.
pub fn handle(
    ctx: &PlanContext,
    conn: &ConnCtx,
    cmd: ChatCommand,
) -> Result<Option<String>, String> {
    if !ctx.is_hosted() {
        return Err("Chat rooms require a hosted planner.".into());
    }
    let person = conn.person.as_deref().ok_or(NOT_FOUND_MESSAGE)?;
    let result = match cmd {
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
        } => post_and_hand_off(
            ctx,
            conn,
            person,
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
        ChatCommand::Open { chat } => room::open(ctx, conn, person, &chat).map(|()| None),
        ChatCommand::Close { chat } => room::close(ctx, conn.id, person, &chat).map(|()| None),
        ChatCommand::Typing { chat } => room::typing(ctx, conn.id, person, &chat).map(|()| None),
        ChatCommand::List { feature } => list::list(ctx, conn.id, person, &feature).map(|()| None),
        command => worker::command(ctx, conn, command).map(|()| None),
    };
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

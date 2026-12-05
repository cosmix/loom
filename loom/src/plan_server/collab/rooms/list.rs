use super::{
    post::Post,
    records,
    room::{broadcast, conversation, direct, frame, join, people, require},
    views,
};
use crate::plan_server::collab::events::{CollabEvent, CollabEvents, CollabKind};
use crate::plan_server::{
    context::PlanContext,
    hosted::{access::Action, identity::Person, push},
    ids::{ConnCtx, ConnId},
    records::Records,
    wire::chat::{MessageView, RoomFrame},
};
use anyhow::{Context, Result};

pub(super) fn list(ctx: &PlanContext, conn: ConnId, person: &Person, feature: &str) -> Result<()> {
    require(ctx, person, feature, Action::JoinChat)?;
    direct(ctx, conn, list_frame(ctx, feature)?);
    Ok(())
}

pub(super) fn refresh_list(ctx: &PlanContext, feature: &str) -> Result<()> {
    push::to_members(ctx, feature, &frame(list_frame(ctx, feature)?));
    Ok(())
}

fn list_frame(ctx: &PlanContext, feature: &str) -> Result<RoomFrame> {
    let store = Records::of(ctx).context("Room lists require a hosted planner.")?;
    let mut chats = store.read(|db| {
        records::chats_of(db, feature)?
            .into_iter()
            .map(|row| views::chat(db, row))
            .collect::<Result<Vec<_>>>()
    })?;
    for chat in &mut chats {
        chat.people = people(ctx, &chat.id);
    }
    Ok(RoomFrame::List {
        feature: feature.into(),
        chats,
    })
}

pub(super) fn install(ctx: &PlanContext) {
    CollabEvents::of(ctx).subscribe(Box::new(|ctx, event| {
        if matches!(event.kind, CollabKind::RoomChanged { .. }) {
            if let Err(error) = refresh_list(ctx, &event.feature) {
                tracing::warn!(%error, "could not publish updated room list");
            }
        }
    }));
}

pub(super) fn publish_queue(ctx: &PlanContext, chat: &str) {
    let Some(store) = Records::of(ctx) else {
        return;
    };
    match store.read(|db| views::queue(db, chat)) {
        Ok(queue) => broadcast(
            ctx,
            chat,
            RoomFrame::Queue {
                chat: chat.into(),
                queue,
            },
        ),
        Err(error) => tracing::warn!(%error, "could not publish updated room queue"),
    }
}

pub(super) fn publish(
    ctx: &PlanContext,
    conn: &ConnCtx,
    post: Post,
    message: MessageView,
    person: &Person,
) -> Option<String> {
    let chat = message.chat.clone();
    let id = message.id.clone();
    let handoff = message.to_claude.then(|| chat.clone());
    if post.chat.is_none() {
        join(ctx, conn.id, &chat, person);
    }
    conversation(ctx, &chat, RoomFrame::Message(message));
    super::post::acknowledge(ctx, conn, chat.clone(), id.clone(), post.client_id);
    if handoff.is_some() {
        publish_queue(ctx, &chat);
    }
    let events = CollabEvents::of(ctx);
    for kind in [
        CollabKind::ChatMessage {
            chat: chat.clone(),
            message: id,
        },
        CollabKind::RoomChanged { chat },
    ] {
        events.emit(
            ctx,
            CollabEvent {
                feature: post.feature.clone(),
                actor: Some(person.id.clone()),
                kind,
            },
        );
    }
    handoff
}

pub(super) fn changed(ctx: &PlanContext, chat: &str) -> Result<()> {
    let feature =
        crate::plan_server::chat::scope::room_feature(ctx, chat).context("No feature here.")?;
    CollabEvents::of(ctx).emit(
        ctx,
        CollabEvent {
            feature,
            actor: None,
            kind: CollabKind::RoomChanged { chat: chat.into() },
        },
    );
    Ok(())
}

pub(super) fn message_state(
    ctx: &PlanContext,
    chat: &str,
    message: &str,
    state: records::MessageState,
) {
    broadcast(
        ctx,
        chat,
        RoomFrame::MessageState {
            chat: chat.into(),
            id: message.into(),
            state,
        },
    );
    publish_queue(ctx, chat);
}

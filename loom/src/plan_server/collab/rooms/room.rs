//! Connection membership is local to this planner. Snapshot contents come from its records.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};

use super::list::refresh_list;
pub(super) use super::list::{changed, message_state, publish, publish_queue};
use super::{records, views};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{denied_text, Action};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::ids::{ConnCtx, ConnId};
use crate::plan_server::records::Records;
use crate::plan_server::wire::chat::{ChatFrame, RoomFrame};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_server::wire::message::PlanMessage;

struct Member {
    feature: String,
    chat: String,
    person: PersonView,
    typing_until: Option<Instant>,
    leave_at: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct Membership {
    members: Mutex<HashMap<ConnId, Member>>,
    pub(super) worker: std::sync::OnceLock<super::worker::Client>,
}

fn members(ctx: &PlanContext) -> MutexGuard<'_, HashMap<ConnId, Member>> {
    ctx.services()
        .chat_state()
        .rooms
        .members
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn frame(frame: RoomFrame) -> PlanMessage {
    PlanMessage::Chat(Box::new(ChatFrame::Room(frame)))
}

pub(super) fn direct(ctx: &PlanContext, id: ConnId, value: RoomFrame) {
    ctx.hub().send_to_conn(id, &frame(value));
}

pub(super) fn broadcast(ctx: &PlanContext, chat: &str, value: RoomFrame) {
    let ids: Vec<_> = members(ctx)
        .iter()
        .filter_map(|(id, member)| (member.chat == chat).then_some(*id))
        .collect();
    let message = frame(value);
    for id in ids {
        ctx.hub().send_to_conn(id, &message);
    }
}

/// Live conversation frames reach the tabs following any room of the same feature.
pub(super) fn conversation(ctx: &PlanContext, chat: &str, value: RoomFrame) {
    let Some(feature) = crate::plan_server::chat::scope::room_feature(ctx, chat) else {
        return;
    };
    let ids: Vec<_> = members(ctx)
        .iter()
        .filter(|(_, m)| m.feature == feature)
        .map(|(id, _)| *id)
        .collect();
    let message = frame(value);
    for id in ids {
        ctx.hub().send_to_conn(id, &message);
    }
}

pub(super) fn people(ctx: &PlanContext, chat: &str) -> Vec<PersonView> {
    members(ctx)
        .values()
        .filter(|member| member.chat == chat)
        .map(|m| (m.person.id.clone(), m.person.clone()))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}

fn people_changed(ctx: &PlanContext, chat: &str) {
    broadcast(
        ctx,
        chat,
        RoomFrame::People {
            chat: chat.into(),
            people: people(ctx, chat),
        },
    );
    if let Some(feature) = crate::plan_server::chat::scope::room_feature(ctx, chat) {
        if let Err(error) = refresh_list(ctx, &feature) {
            tracing::warn!(%error, "could not publish room list");
        }
    }
}

pub(super) fn join(ctx: &PlanContext, conn: ConnId, chat: &str, person: &Person) {
    let Some(feature) = crate::plan_server::chat::scope::room_feature(ctx, chat) else {
        return;
    };
    let member = Member {
        feature,
        chat: chat.into(),
        person: person.into(),
        typing_until: None,
        leave_at: None,
    };
    let previous = {
        let mut members = members(ctx);
        members
            .retain(|_, m| !(m.leave_at.is_some() && m.chat == chat && m.person.id == person.id.0));
        members.insert(conn, member)
    };
    if let Some(old) = previous.filter(|m| m.chat != chat) {
        people_changed(ctx, &old.chat);
        typing_changed(ctx, &old.chat);
    }
    people_changed(ctx, chat);
}

pub(super) fn require(
    ctx: &PlanContext,
    person: &Person,
    feature: &str,
    action: Action,
) -> Result<()> {
    ctx.access()
        .require_for_id(person, Some(feature), action, false)
        .map_err(|why| anyhow::anyhow!(denied_text(&why)))
}

fn allow_join(ctx: &PlanContext, person: &Person, chat: &str) -> Result<()> {
    let feature =
        crate::plan_server::chat::scope::room_feature(ctx, chat).context("No feature here.")?;
    require(ctx, person, &feature, Action::JoinChat)
}

pub(super) fn open(ctx: &PlanContext, conn: &ConnCtx, person: &Person, chat: &str) -> Result<()> {
    allow_join(ctx, person, chat)?;
    let store = Records::of(ctx).context("Room snapshots require a hosted planner.")?;
    join(ctx, conn.id, chat, person);
    let (snapshot, session) = store.write(|tx| -> Result<_> {
        let (mut snapshot, session) = views::snapshot(tx, chat)?;
        snapshot.returned = records::take_returned(tx, chat, &person.id)?
            .into_iter()
            .map(Into::into)
            .collect();
        Ok((snapshot, session))
    })?;
    direct(ctx, conn.id, snapshot_frame(ctx, chat, snapshot, session));
    Ok(())
}

pub(super) fn refresh_snapshot(ctx: &PlanContext, chat: &str) -> Result<()> {
    let store = Records::of(ctx).context("Room snapshots require a hosted planner.")?;
    let (snapshot, session) = store.read(|db| views::snapshot(db, chat))?;
    broadcast(ctx, chat, snapshot_frame(ctx, chat, snapshot, session));
    Ok(())
}

fn snapshot_frame(
    ctx: &PlanContext,
    chat: &str,
    mut snapshot: crate::plan_server::wire::chat::RoomSnapshot,
    session: Option<String>,
) -> RoomFrame {
    snapshot.chat.people = people(ctx, chat);
    if let Some((id, live)) = session
        .as_deref()
        .and_then(|id| Some((id, ctx.services().bridge()?.chat_snapshot_of(id)?)))
    {
        for entry in &mut snapshot.turns {
            if let Some(turn) = live
                .turns
                .iter()
                .find(|t| entry.turn_key.as_deref() == Some(&format!("{id}/{}", t.id)))
            {
                entry.turn = turn.clone();
            }
        }
    }
    RoomFrame::Snapshot(Box::new(snapshot))
}

pub(super) fn install_shutdown(ctx: &std::sync::Arc<PlanContext>) {
    use crate::plan_server::shutdown::{ShutdownHook, ShutdownStep};
    let weak = std::sync::Arc::downgrade(ctx);
    ctx.shutdown().register_step(
        ShutdownStep::RefuseNew,
        ShutdownHook {
            name: "open chat rooms",
            drain: Box::new(move || {
                let Some(ctx) = weak.upgrade() else { return };
                let open: HashSet<_> = members(&ctx).values().map(|m| m.chat.clone()).collect();
                for chat in open {
                    if let Err(error) = refresh_snapshot(&ctx, &chat) {
                        tracing::warn!(%error, "could not refresh stopping room");
                    }
                }
            }),
            abort: Box::new(|| {}),
        },
    );
}

pub(super) fn close(ctx: &PlanContext, conn: ConnId, person: &Person, chat: &str) -> Result<()> {
    allow_join(ctx, person, chat)?;
    let removed = {
        let mut members = members(ctx);
        matches!(members.get(&conn), Some(m) if m.chat == chat) && members.remove(&conn).is_some()
    };
    if removed {
        people_changed(ctx, chat);
        typing_changed(ctx, chat);
    }
    Ok(())
}

fn typing_changed(ctx: &PlanContext, chat: &str) {
    let now = Instant::now();
    let (to, typing) = {
        let members = members(ctx);
        let room = members.iter().filter(|(_, m)| m.chat == chat);
        let to: Vec<_> = room
            .clone()
            .map(|(id, m)| (*id, m.person.id.clone()))
            .collect();
        let typing: BTreeMap<_, _> = room
            .filter(|(_, m)| m.typing_until.is_some_and(|until| until > now))
            .map(|(_, m)| (m.person.id.clone(), m.person.display_name.clone()))
            .collect();
        (to, typing)
    };
    for (id, person) in to {
        let mut names = typing
            .iter()
            .filter(|(who, _)| **who != person)
            .map(|(_, name)| name);
        let first = names.by_ref().take(3).cloned().collect();
        direct(
            ctx,
            id,
            RoomFrame::Typing {
                chat: chat.into(),
                several: names.next().is_some(),
                names: first,
            },
        );
    }
}

pub(super) fn typing(ctx: &PlanContext, conn: ConnId, person: &Person, chat: &str) -> Result<()> {
    allow_join(ctx, person, chat)?;
    {
        let mut members = members(ctx);
        let member = members.get_mut(&conn).context("Open the room first.")?;
        ensure!(member.chat == chat, "Open the room first.");
        member.typing_until = Some(Instant::now() + Duration::from_secs(5));
    }
    typing_changed(ctx, chat);
    Ok(())
}

/// Called by the room worker on its one-second tick.
pub fn tick(ctx: &PlanContext, now: Instant) {
    let connected: HashSet<_> = ctx.hub().signed_in_connections().into_iter().collect();
    let mut leaves = HashSet::new();
    let mut expired = HashSet::new();
    members(ctx).retain(|id, member| {
        if member.typing_until.is_some_and(|until| now >= until) {
            member.typing_until = None;
            expired.insert(member.chat.clone());
        }
        if connected.contains(id) {
            member.leave_at = None;
            return true;
        }
        let until = member.leave_at.get_or_insert(now + Duration::from_secs(30));
        if now < *until {
            return true;
        }
        leaves.insert(member.chat.clone());
        false
    });
    for chat in leaves {
        people_changed(ctx, &chat);
    }
    for chat in expired {
        typing_changed(ctx, &chat);
    }
}

pub(super) fn in_room(ctx: &PlanContext, id: ConnId, chat: &str) -> bool {
    members(ctx)
        .get(&id)
        .is_some_and(|m| m.chat == chat && m.leave_at.is_none())
}

pub(super) fn can_answer(
    ctx: &PlanContext,
    conn: ConnId,
    by: &Person,
    row: &records::PromptRow,
    role: crate::plan_server::hosted::access::FeatureRole,
) -> bool {
    let members = members(ctx);
    let joined = members
        .get(&conn)
        .is_some_and(|m| m.chat == row.chat && m.leave_at.is_none());
    let present = members
        .values()
        .any(|m| m.chat == row.chat && m.person.id == row.asker.0);
    super::prompts::answerer(joined, present, by.id == row.asker, role)
        != super::prompts::Answerer::No
}

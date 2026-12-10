//! Connection membership is local to this planner. Snapshot contents come from its records.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};

use super::list::refresh_list;
pub(super) use super::list::{changed, message_state, publish, publish_queue};
use super::{local, records, views};
use crate::plan_server::collab::inbox;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{denied_text, Action};
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::ids::{ConnCtx, ConnId};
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
    /// Chat id to feature. A chat never changes feature, so an entry stays valid until the
    /// feature's records are cleared (see [`install_feature_hook`]).
    features: Mutex<HashMap<String, String>>,
    pub(super) worker: std::sync::OnceLock<super::worker::Client>,
}

impl Membership {
    pub(crate) fn known_feature(&self, chat: &str) -> Option<String> {
        lock(&self.features).get(chat).cloned()
    }

    pub(crate) fn remember_feature(&self, chat: &str, feature: &str) {
        lock(&self.features).insert(chat.into(), feature.into());
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A cleared feature's chats are gone; a new feature of that name must not inherit them.
pub(super) fn install_feature_hook(ctx: &PlanContext) {
    crate::plan_server::records::on_feature_deleted(
        ctx,
        "room chat features",
        Box::new(|ctx, feature| {
            lock(&ctx.services().chat_state().rooms.features).retain(|_, f| f != feature);
        }),
    );
}

fn members(ctx: &PlanContext) -> MutexGuard<'_, HashMap<ConnId, Member>> {
    lock(&ctx.services().chat_state().rooms.members)
}

pub(super) fn frame(frame: RoomFrame) -> PlanMessage {
    PlanMessage::Chat(Box::new(ChatFrame::Room(frame)))
}

pub(super) fn direct(ctx: &PlanContext, id: ConnId, value: RoomFrame) {
    ctx.hub().send_to_conn(id, &frame(value));
}

pub(super) fn broadcast(ctx: &PlanContext, chat: &str, value: RoomFrame) {
    let ids = conns(ctx, |member| member.chat == chat);
    ctx.hub().send_to_conns(&ids, &frame(value));
}

/// Live conversation frames reach the tabs following any room of the same feature.
pub(super) fn conversation(ctx: &PlanContext, chat: &str, value: RoomFrame) {
    let Some(feature) = crate::plan_server::chat::scope::room_feature(ctx, chat) else {
        return;
    };
    let ids = conns(ctx, |member| member.feature == feature);
    ctx.hub().send_to_conns(&ids, &frame(value));
}

fn conns(ctx: &PlanContext, keep: impl Fn(&Member) -> bool) -> HashSet<ConnId> {
    members(ctx)
        .iter()
        .filter_map(|(id, member)| keep(member).then_some(*id))
        .collect()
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

/// The ids of people with the room open now; a member in the leave grace after a dropped
/// socket is listed by [`people`] but is not reading.
pub(super) fn reading(ctx: &PlanContext, chat: &str) -> HashSet<String> {
    members(ctx)
        .values()
        .filter(|member| member.chat == chat && member.leave_at.is_none())
        .map(|member| member.person.id.clone())
        .collect()
}

fn people_changed(ctx: &PlanContext, chat: &str) {
    if !ctx.is_hosted() {
        return;
    }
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

/// Show `person`'s new profile in the rooms they have open. A member keeps the profile its socket
/// had when it joined, so a nickname picked or changed later reaches the room only here.
pub(crate) fn profile_changed(ctx: &PlanContext, person: &Person) {
    let chats: BTreeSet<String> = members(ctx)
        .values_mut()
        .filter(|member| member.person.id == person.id.0)
        .map(|member| {
            member.person = person.into();
            member.chat.clone()
        })
        .collect();
    for chat in chats {
        people_changed(ctx, &chat);
        typing_changed(ctx, &chat);
    }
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
    let store = ctx
        .chat_records()
        .context("Room snapshots require a records store.")?;
    join(ctx, conn.id, chat, person);
    // A solo reader must not take the text returned to the holder.
    let hosted = ctx.is_hosted();
    let takes_returned = ctx.acts_as_holder(&conn.browser);
    let (snapshot, session, cleared) = store.write(|tx| -> Result<_> {
        let (mut snapshot, session) = views::snapshot(tx, chat)?;
        if takes_returned {
            snapshot.returned = records::take_returned(tx, chat, &person.id)?
                .into_iter()
                .map(Into::into)
                .collect();
        }
        // Opening the room is reading what mentioned the person there.
        let feature = &snapshot.chat.feature;
        let cleared = hosted && inbox::read::mark_chat_read(tx, &person.id, feature, chat)?;
        Ok((snapshot, session, cleared))
    })?;
    let frame = snapshot_frame(ctx, chat, snapshot, session.as_deref());
    direct(ctx, conn.id, frame);
    if let Some(session) = session {
        local::send_session_view(ctx, conn.id, chat, &session);
    }
    if let Some(person) = conn.person.clone().filter(|_| cleared) {
        inbox::after_commit(ctx, person, None);
    }
    Ok(())
}

pub(super) fn refresh_snapshot(ctx: &PlanContext, chat: &str) -> Result<()> {
    let store = ctx
        .chat_records()
        .context("Room snapshots require a records store.")?;
    let (snapshot, session) = store.read(|db| views::snapshot(db, chat))?;
    let frame = snapshot_frame(ctx, chat, snapshot, session.as_deref());
    broadcast(ctx, chat, frame);
    Ok(())
}

fn snapshot_frame(
    ctx: &PlanContext,
    chat: &str,
    mut snapshot: crate::plan_server::wire::chat::RoomSnapshot,
    session: Option<&str>,
) -> RoomFrame {
    snapshot.chat.people = local::shown_people(ctx, chat);
    if let Some((id, live)) =
        session.and_then(|id| Some((id, ctx.services().bridge()?.chat_snapshot_of(id)?)))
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
    if !ctx.is_hosted() {
        return;
    }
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
    if !ctx.is_hosted() {
        return Ok(());
    }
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
    let connected = local::connections(ctx);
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

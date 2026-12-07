use crate::fs::docs_root::DocsRoot;
use std::collections::HashMap;
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use super::super::{frame, Live};
use super::deliver::{announce_anchors, send_anchors, send_follow_moves, send_moved, send_pointer};
use super::{entry, Location, PresenceEntry, PresenceRegistry};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, FeatureRole, Target};
use crate::plan_server::hosted::admit::stored_profile;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::{ConnCtx, ConnId};
use crate::plan_server::records::people;
use crate::plan_server::wire::live_presence::{
    LivePresenceMessage, PresenceCommand, PresenceEntryView,
};
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::ws::PlanHub;
use crate::planning::paths::check_relpath_syntax;

pub(super) fn lock_delivery(live: &Live) -> MutexGuard<'_, ()> {
    live.presence_delivery
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The signed-in person of a hosted connection and the live services, when both exist.
fn hosted_live<'a>(ctx: &PlanContext, conn: &'a ConnCtx) -> Option<(&'a Person, Arc<Live>)> {
    let person = conn.person.as_deref().filter(|_| ctx.is_hosted())?;
    Some((person, ctx.services().live()?))
}

/// Access has already been checked on the connection thread.
pub(in crate::plan_server) fn dispatch_presence(
    ctx: &PlanContext,
    conn: &ConnCtx,
    cmd: PresenceCommand,
) {
    let Some((person, live)) = hosted_live(ctx, conn) else {
        return;
    };
    let Some(registry) = live.presence.get() else {
        return;
    };
    let hub = ctx.hub();
    match cmd {
        PresenceCommand::Here {
            feature,
            location,
            hidden,
            input,
        } => {
            let Ok(docs_root) = ctx.docs_root() else {
                return;
            };
            if valid_location(&location, &docs_root) {
                let report = (location, hidden, input);
                here(ctx, &live, registry, conn.id, person, &feature, report);
            }
        }
        PresenceCommand::Leave => {
            let _delivery = lock_delivery(&live);
            send_pointer(hub, registry.leave(conn.id));
        }
        PresenceCommand::Anchor { id, key } => {
            let _delivery = lock_delivery(&live);
            registry.register_anchor(conn.id, id, &key);
        }
        PresenceCommand::SharePointer { on } => {
            let _delivery = lock_delivery(&live);
            send_pointer(hub, registry.set_share_pointer(conn.id, on));
        }
        PresenceCommand::Follow { target } => {
            let _delivery = lock_delivery(&live);
            if let Some(target) = target {
                registry.follow(conn.id, &PersonId(target));
            } else {
                registry.unfollow(conn.id);
            }
        }
    }
}

/// Show `person`'s new profile on every tab of theirs. A tab's `Here` carries the profile its
/// socket was admitted with, so a nickname picked or changed later reaches presence only here;
/// the features it changes are published on the next tick.
pub(in crate::plan_server) fn profile_changed(ctx: &PlanContext, person: &Person) {
    let Some(live) = ctx.services().live() else {
        return;
    };
    let Some(registry) = live.presence.get() else {
        return;
    };
    let _delivery = lock_delivery(&live);
    let tabs: Vec<ConnId> = (registry.lock().connections.iter())
        .filter(|(_, member)| member.person == person.id)
        .map(|(conn, _)| *conn)
        .collect();
    for conn in tabs {
        registry.set_profile(conn, &person.display_name, person.avatar.as_deref());
    }
}

/// Apply a tab's `Here`, then send what it changed: the anchors and presence list of a feature
/// it entered, the pointer it left, the pointers on its new page, and its followers' moves.
fn here(
    ctx: &PlanContext,
    live: &Live,
    registry: &PresenceRegistry,
    conn: ConnId,
    person: &Person,
    feature: &str,
    (location, hidden, input): (Location, bool, bool),
) {
    let delivery = lock_delivery(live);
    // `person` was read before this lock: a nickname saved since has run `profile_changed`
    // already, so the stored profile is read again under the lock the rename takes. Lock order:
    // the delivery lock, then the records mutex for this read; the nickname save drops the
    // records mutex before `profile_changed` takes the delivery lock, so the two never invert.
    let stored = stored_profile(ctx, person);
    let person = stored.as_ref().unwrap_or(person);
    let previous = registry.feature_of(conn);
    let moved = registry.here(conn, &person.id, feature, location, hidden, input);
    let joined = registry.feature_of(conn).as_deref() == Some(feature);
    let entered = joined && previous.as_deref() != Some(feature);
    if joined {
        registry.set_profile(conn, &person.display_name, person.avatar.as_deref());
    }
    if entered {
        let (_, anchors) = registry.anchor_updates(conn);
        ctx.hub().anchors_changed(conn);
        send_anchors(ctx.hub(), conn, feature, anchors);
    }
    let follows = send_moved(ctx.hub(), registry, conn, feature, moved);
    drop(delivery);
    // It resolves access unlocked, then takes the delivery lock again to send.
    send_follow_moves(ctx, follows);
    if entered {
        publish_list(ctx, live, registry, feature, &[conn]);
    }
}

pub(super) fn valid_location(location: &Location, root: &DocsRoot) -> bool {
    entry::bounded(location)
        && match location {
            Location::Document { path, .. } => check_relpath_syntax(path, root).is_ok(),
            Location::Page { .. } | Location::Chat { .. } => true,
        }
}

pub(in crate::plan_server::live) fn on_binary(
    ctx: &PlanContext,
    conn: &ConnCtx,
    kind: frame::Kind,
    payload: &[u8],
) {
    let Some((person, live)) = hosted_live(ctx, conn) else {
        return;
    };
    let Some(registry) = live.presence.get() else {
        return;
    };
    let Some(permit) = registry.check_relay(conn.id, |feature| {
        ctx.access()
            .require(
                person,
                &Target::Feature(feature.into()),
                Action::SeePresence,
                false,
            )
            .is_ok()
    }) else {
        return;
    };
    let _delivery = lock_delivery(&live);
    if registry.permit_current(conn.id, &permit) {
        relay(ctx.hub(), registry, conn.id, &permit.feature, kind, payload);
    }
}

pub(super) fn relay(
    hub: &PlanHub,
    registry: &PresenceRegistry,
    sender: ConnId,
    feature: &str,
    kind: frame::Kind,
    payload: &[u8],
) {
    use frame::Kind;
    let relayed = match kind {
        Kind::Pointer => registry.relay_pointer(sender, payload),
        Kind::View => registry.relay_view(sender, payload),
        Kind::Sync | Kind::DocAwareness => return,
    };
    let Some((recipients, payload)) = relayed else {
        return;
    };
    if kind == Kind::Pointer {
        for &conn in &recipients {
            announce_anchors(hub, registry, conn, feature);
        }
    }
    hub.send_binary_to_conns(&recipients, frame::encode(kind, 0, &payload).into());
}

pub(super) fn publish(ctx: &PlanContext, live: &Live, registry: &PresenceRegistry) {
    let _delivery = lock_delivery(live);
    for person in registry.tick() {
        live.docs.drop_awareness(&person);
    }
    let dirty = registry.take_dirty();
    drop(_delivery);
    for feature in dirty {
        let recipients = registry.connections_in(&feature);
        if !recipients.is_empty() {
            publish_list(ctx, live, registry, &feature, &recipients);
        }
    }
    let _delivery = lock_delivery(live);
    for notice in registry.take_follow_notices() {
        let message = PlanMessage::LivePresence(notice.message);
        for conn in notice.recipients {
            ctx.hub().send_to_conn(conn, &message);
        }
    }
}

fn publish_list(
    ctx: &PlanContext,
    live: &Live,
    registry: &PresenceRegistry,
    feature: &str,
    recipients: &[ConnId],
) {
    let Some(before) = registry.role_revision(feature) else {
        return;
    };
    let roles = presence_roles(ctx, registry, feature);
    let _delivery = lock_delivery(live);
    if !registry
        .role_revision(feature)
        .is_some_and(|after| Arc::ptr_eq(&before, &after))
    {
        // The membership change or new feature already scheduled a fresh list.
        return;
    }
    let now = SystemTime::now();
    let entries = registry
        .list(feature)
        .into_iter()
        .map(|entry| {
            let role = roles.get(&entry.person)?;
            Some(entry_view(entry, *role, now))
        })
        .collect::<Option<Vec<_>>>();
    let Some(entries) = entries else {
        // A person joined during the lookup. The next publish includes their role.
        registry.mark_dirty(feature.to_string());
        return;
    };
    let list = PlanMessage::LivePresence(LivePresenceMessage::PresenceList {
        feature: feature.into(),
        entries,
    });
    for &conn in recipients {
        if registry.feature_of(conn).as_deref() == Some(feature) {
            ctx.hub().send_to_conn(conn, &list);
        }
    }
}

fn presence_roles(
    ctx: &PlanContext,
    registry: &PresenceRegistry,
    feature: &str,
) -> HashMap<PersonId, FeatureRole> {
    let access = ctx.access();
    registry
        .list(feature)
        .into_iter()
        .map(|entry| {
            let role = if entry.claude {
                FeatureRole::Viewer
            } else {
                let person = ctx
                    .hosted()
                    .and_then(|hosted| people::get(&hosted.records, &entry.person).ok().flatten());
                person
                    .as_ref()
                    .map_or_else(
                        || access.role_of_id(&entry.person, feature),
                        |person| access.role_of(person, feature),
                    )
                    .unwrap_or(FeatureRole::Viewer)
            };
            (entry.person, role)
        })
        .collect()
}

fn entry_view(entry: PresenceEntry, role: FeatureRole, now: SystemTime) -> PresenceEntryView {
    let away_since_ms = entry.away_for.map(|away_for| {
        let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        let millis = since_epoch.saturating_sub(away_for).as_millis();
        u64::try_from(millis).unwrap_or(u64::MAX)
    });
    PresenceEntryView {
        person: entry.person.0,
        colour: entry.colour,
        location: entry.location,
        away: entry.away,
        name: entry.name,
        avatar: entry.avatar,
        role,
        slot: entry.slot,
        sharing: entry.sharing,
        away_since_ms,
        claude: entry.claude,
    }
}

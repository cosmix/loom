use crate::fs::docs_root::DocsRoot;
use std::collections::HashMap;
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use super::super::{frame, Live};
use super::{entry, Location, PresenceEntry, PresenceRegistry};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, FeatureRole, Target};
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
    let _delivery = lock_delivery(&live);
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
            if !valid_location(&location, &docs_root) {
                return;
            }
            let previous = registry.feature_of(conn.id);
            registry.here(conn.id, &person.id, &feature, location, hidden, input);
            if registry.feature_of(conn.id).as_deref() != Some(&feature) {
                return;
            }
            registry.set_profile(conn.id, &person.display_name, person.avatar.as_deref());
            if previous.as_deref() != Some(&feature) {
                let (_, anchors) = registry.anchor_updates(conn.id);
                ctx.hub().anchors_changed(conn.id);
                send_anchors(ctx.hub(), conn.id, &feature, anchors);
                drop(_delivery);
                publish_list(ctx, &live, registry, &feature, &[conn.id]);
            }
        }
        PresenceCommand::Leave => registry.leave(conn.id),
        PresenceCommand::Anchor { id, key } => registry.register_anchor(conn.id, id, &key),
        PresenceCommand::SharePointer { on } => registry.set_share_pointer(conn.id, on),
        PresenceCommand::Follow {
            target: Some(target),
        } => {
            registry.follow(conn.id, &PersonId(target));
        }
        PresenceCommand::Follow { target: None } => registry.unfollow(conn.id),
    }
}

fn valid_location(location: &Location, root: &DocsRoot) -> bool {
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

fn relay(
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
            let (replaced, anchors) = registry.anchor_updates(conn);
            if replaced {
                hub.anchors_changed(conn);
            }
            if !anchors.is_empty() {
                send_anchors(hub, conn, feature, anchors);
            }
        }
    }
    hub.send_binary_to_conns(&recipients, frame::encode(kind, 0, &payload).into());
}

fn send_anchors(hub: &PlanHub, conn: ConnId, feature: &str, anchors: Vec<(u16, String)>) {
    let message = LivePresenceMessage::Anchors {
        feature: feature.into(),
        anchors,
    };
    hub.send_to_conn(conn, &PlanMessage::LivePresence(message));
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

#[cfg(test)]
mod tests {
    use super::super::tests::{page, person, registry, FEATURE};
    use super::*;
    use crate::plan_server::ids::{BrowserId, PublicId};

    #[test]
    fn test_relay_pointer_announces_rewritten_anchor_once() {
        let (registry, _) = registry();
        let sender = ConnId(1);
        let reader = ConnId(2);
        let hub = PlanHub::new();
        let text = hub.register(&ConnCtx {
            id: reader,
            person: None,
            sign_out_url: None,
            browser: BrowserId::mint().expect("browser id"),
            public_id: PublicId::mint(),
        });
        let pointers = hub.register_presence(reader).pointers;
        for (conn, name) in [(sender, "ada"), (reader, "bo")] {
            registry.join(conn, &person(name), FEATURE, page());
        }
        registry.register_anchor(sender, 5, "doc:product/alpha/index.md");
        let payload = [0, 5, 0, 7];
        let relay_pointer = || {
            relay(
                &hub,
                &registry,
                sender,
                FEATURE,
                frame::Kind::Pointer,
                &payload,
            )
        };
        relay_pointer();
        let anchors: PlanMessage = serde_json::from_str(&text.try_recv().unwrap()).unwrap();
        assert_eq!(
            anchors,
            PlanMessage::LivePresence(LivePresenceMessage::Anchors {
                feature: FEATURE.into(),
                anchors: vec![(0, "doc:product/alpha/index.md".into())],
            })
        );
        let bytes = pointers.try_recv().unwrap();
        let (kind, channel, stamped) = frame::decode(&bytes.bytes).unwrap();
        assert_eq!(
            (kind, channel, &stamped[2..]),
            (frame::Kind::Pointer, 0, &[0, 0, 0, 7][..])
        );
        relay_pointer();
        assert!(pointers.try_recv().is_ok());
        assert!(text.try_recv().is_err());
    }

    #[test]
    fn test_replacing_announced_id_invalidates_queued_pointer() {
        let (registry, _) = registry();
        let hub = PlanHub::new();
        let sender = ConnId(10);
        let reader = ConnId(2);
        let _text = hub.register(&ConnCtx {
            id: reader,
            person: None,
            sign_out_url: None,
            browser: BrowserId::mint().unwrap(),
            public_id: PublicId::mint(),
        });
        let pointers = hub.register_presence(reader).pointers;
        registry.join(reader, &person("bo"), FEATURE, page());
        for tab in 0..16 {
            let conn = ConnId(10 + tab);
            registry.join(conn, &person("ada"), FEATURE, page());
            for local in 0..256 {
                registry.register_anchor(conn, local, &format!("{tab}/{local}"));
            }
        }
        let send = || {
            relay(
                &hub,
                &registry,
                sender,
                FEATURE,
                frame::Kind::Pointer,
                &[0, 7, 0, 1],
            )
        };
        send();
        registry.register_anchor(sender, 7, "replacement");
        send();
        let first = pointers.try_recv().unwrap();
        let second = pointers.try_recv().unwrap();
        assert_eq!(first.bytes, second.bytes);
        assert!(!first.current());
        assert!(second.current());
    }

    #[test]
    fn test_report_rejects_bad_document_paths_and_oversized_labels() {
        let oversized = "a".repeat(entry::MAX_LABEL_BYTES + 1);
        assert!(!valid_location(
            &Location::document("product/../secret.md", false),
            &DocsRoot::default()
        ));
        assert!(!valid_location(
            &Location::page(&oversized),
            &DocsRoot::default()
        ));
        assert!(!valid_location(
            &Location::chat(&oversized, "Chat"),
            &DocsRoot::default()
        ));
        assert!(!valid_location(
            &Location::chat("id", &oversized),
            &DocsRoot::default()
        ));
        assert!(valid_location(
            &Location::document("product/alpha/index.md", false),
            &DocsRoot::default()
        ));
    }
}

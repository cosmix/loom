//! Recheck committed access changes outside the membership hook and registry locks.

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};

use super::PlanContext;
use crate::plan_server::hosted::access::{Action, FeatureRole, Target};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::hosted::membership::{MembershipChange, RoleSubject};
use crate::plan_server::wire::{live::LiveMessage, message::PlanMessage};

pub(super) enum Change {
    Membership(MembershipChange),
    Level(PersonId),
}

pub(super) fn worker(ctx: &Arc<PlanContext>) -> mpsc::Sender<Change> {
    let ctx = Arc::downgrade(ctx);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for change in rx {
            let Some(ctx) = ctx.upgrade() else { break };
            recheck(&ctx, &change);
        }
    });
    tx
}

impl Change {
    fn affects(&self, person: &PersonId, target: &Target) -> bool {
        match self {
            Self::Membership(change) => {
                matches!(target, Target::Feature(feature) if feature == &change.feature)
                    && match &change.subject {
                        RoleSubject::Person(id) => id == person,
                        RoleSubject::Group(_) => true,
                    }
            }
            Self::Level(id) => id == person && target != &Target::ProjectWide,
        }
    }
}

fn recheck(ctx: &PlanContext, change: &Change) {
    let Some(live) = ctx.services().live() else {
        return;
    };
    let access = ctx.access();
    let mut notified = HashSet::new();
    for (target, peer, permitted) in live.docs.subscriptions() {
        if !change.affects(&peer.person, &target) {
            continue;
        }
        let (feature, role) = match &target {
            Target::Feature(feature) => {
                let Some(role) = access.role_of_id(&peer.person, feature) else {
                    continue;
                };
                (feature.as_str(), role)
            }
            Target::Standalone => {
                let can_edit = access
                    .require_id(&peer.person, &target, Action::EditDocuments, false)
                    .is_ok();
                (
                    "",
                    if can_edit {
                        FeatureRole::Editor
                    } else {
                        FeatureRole::Viewer
                    },
                )
            }
            Target::ProjectWide => continue,
        };
        let can_edit = role >= FeatureRole::Editor;
        let could_edit = permitted.swap(can_edit, Ordering::Relaxed);
        if could_edit && !can_edit && notified.insert((peer.conn, feature.to_owned())) {
            let msg = LiveMessage::RoleChanged {
                feature: feature.into(),
                role,
            };
            ctx.hub().send_to_conn(peer.conn, &PlanMessage::Live(msg));
        }
    }
}

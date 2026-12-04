use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{registry::State, PresenceRegistry};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;

const TTL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct RelayAccess {
    // Replaced on access changes and on leave/rejoin, even to the same feature.
    generation: Arc<()>,
    decision: Option<(Instant, bool)>,
}

pub(super) struct Permit {
    pub feature: String,
    generation: Arc<()>,
    expires: Instant,
}

impl PresenceRegistry {
    pub(super) fn check_relay(
        &self,
        conn: ConnId,
        check: impl FnOnce(&str) -> bool,
    ) -> Option<Permit> {
        let (state, now) = self.timed_state();
        let member = state.connections.get(&conn)?;
        let mut permit = Permit {
            feature: member.feature.clone(),
            generation: member.access.generation.clone(),
            expires: now + TTL,
        };
        if let Some((expires, allowed)) =
            member.access.decision.filter(|(expires, _)| now < *expires)
        {
            permit.expires = expires;
            return allowed.then_some(permit);
        }
        drop(state);
        let allowed = check(&permit.feature);
        let mut state = self.lock();
        let member = state.connections.get_mut(&conn)?;
        if !Arc::ptr_eq(&member.access.generation, &permit.generation) {
            return None;
        }
        member.access.decision = Some((permit.expires, allowed));
        allowed.then_some(permit)
    }

    pub(super) fn permit_current(&self, conn: ConnId, permit: &Permit) -> bool {
        let (state, now) = self.timed_state();
        now < permit.expires
            && state.connections.get(&conn).is_some_and(|member| {
                member.feature == permit.feature
                    && Arc::ptr_eq(&member.access.generation, &permit.generation)
            })
    }

    pub(super) fn role_revision(&self, feature: &str) -> Option<Arc<()>> {
        self.lock()
            .features
            .get(feature)
            .map(|feature| feature.role_revision.clone())
    }

    pub(super) fn membership_changed(&self, feature: &str) {
        self.lock().membership_changed(feature);
    }

    pub(super) fn level_changed(&self, person: &PersonId) {
        let mut state = self.lock();
        // A disconnected tab's card is still visible during reconnect grace.
        let features: Vec<_> = state
            .features
            .iter()
            .filter(|(_, feature)| feature.person(person).is_some())
            .map(|(name, _)| name.clone())
            .collect();
        for feature in features {
            state.membership_changed(&feature);
        }
    }
}

impl State {
    fn membership_changed(&mut self, feature: &str) {
        for member in self
            .connections
            .values_mut()
            .filter(|m| m.feature == feature)
        {
            member.access = RelayAccess::default();
        }
        if let Some(current) = self.features.get_mut(feature) {
            current.role_revision = Arc::default();
            self.dirty.insert(feature.to_owned());
        }
    }
}

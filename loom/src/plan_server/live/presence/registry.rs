use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use super::claude::Turn;
use super::colours::{self, assign, hue_of};
use super::entry::{self, Report, Visit, MAX_LABEL_BYTES, MAX_PATH_BYTES};
use super::follow::{FollowState, FollowTarget};
use super::moves::Moved;
use super::pointer::{AnchorTable, TabAnchors};
use super::recolour::held_colours;
use super::replay::Relay;
use super::{Colour, Location, PresenceEntry};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;

// The hosted WebSocket limit is 200. Grace visits can accumulate as tabs switch features.
pub(super) const MAX_CONNECTIONS: usize = 256;
const MAX_VISITS: usize = 4096;
// Reserve a dirty mark for each tracked feature, including its eventual empty list.
const MAX_PENDING_FEATURES: usize = 8192;

pub struct PresenceRegistry {
    clock: Arc<dyn Fn() -> Instant + Send + Sync>,
    state: Mutex<State>,
}

#[derive(Default)]
pub(super) struct State {
    pub features: HashMap<String, Feature>,
    pub connections: HashMap<ConnId, Membership>,
    pub follows: FollowState,
    pub dirty: HashSet<String>,
    /// Counts follows, so a person's followers are listed in the order they began.
    pub follow_seq: u64,
    next_slot: u16,
    last_time: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Feature {
    pub visits: Vec<Visit>,
    pub turns: Vec<Turn>,
    pub anchors: AnchorTable,
    pub role_revision: Arc<()>,
}

pub(super) struct Membership {
    pub feature: String,
    pub person: PersonId,
    pub anchors: TabAnchors,
    pub access: super::access::RelayAccess,
    pub following: FollowTarget,
    pub follow_reply: bool,
    /// `State::follow_seq` when this tab began following `following`.
    pub followed_at: u64,
}

impl PresenceRegistry {
    pub fn new(clock: Arc<dyn Fn() -> Instant + Send + Sync>) -> Self {
        Self {
            clock,
            state: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub fn join(&self, conn: ConnId, person: &PersonId, feature: &str, location: Location) {
        self.here(conn, person, feature, location, false, true);
    }

    /// Apply a tab's location and activity together, moving it to the supplied visit if needed.
    /// Returns what the move means for pointers and followers, for the caller to send.
    pub fn here(
        &self,
        conn: ConnId,
        person: &PersonId,
        feature: &str,
        location: Location,
        hidden: bool,
        input: bool,
    ) -> Moved {
        if feature.is_empty()
            || feature.len() > MAX_LABEL_BYTES
            || person.0.is_empty()
            || person.0.len() > MAX_LABEL_BYTES
            || !entry::bounded(&location)
        {
            return Moved::default();
        }
        let (mut state, now) = self.timed_state();
        let before = state.before_here(conn);
        state.here(
            conn,
            person,
            feature,
            Report {
                location,
                hidden,
                input,
            },
            now,
        );
        state.after_here(conn, before)
    }

    /// Returns the frame hiding the leaving tab's shared pointer from its viewers.
    pub fn leave(&self, conn: ConnId) -> Option<Relay> {
        let (mut state, now) = self.timed_state();
        let before = state.before_here(conn);
        state.leave(conn, now);
        let before = before?;
        state.forget_shared(&before.feature, &before.person, conn)
    }

    #[cfg(test)]
    pub fn touch(&self, conn: ConnId, location: Location) {
        if !entry::bounded(&location) {
            return;
        }
        let (mut state, now) = self.timed_state();
        state.update_visit(conn, |visit| {
            visit.report(
                conn,
                Report {
                    location,
                    hidden: false,
                    input: true,
                },
                now,
            )
        });
    }

    /// Record the tab's display name and avatar. A new name takes a new colour.
    pub fn set_profile(&self, conn: ConnId, name: &str, avatar: Option<&str>) {
        if name.len() > MAX_LABEL_BYTES {
            return;
        }
        let mut state = self.lock();
        state.update_visit(conn, |visit| {
            let avatar = avatar
                .filter(|url| url.len() <= MAX_PATH_BYTES)
                .map(str::to_owned);
            visit.set_profile(conn, name.to_owned(), avatar)
        });
        state.recolour(conn);
    }

    pub fn list(&self, feature: &str) -> Vec<PresenceEntry> {
        let (state, now) = self.timed_state();
        state
            .features
            .get(feature)
            .into_iter()
            .flat_map(|feature| feature.visits.iter().map(|visit| visit.snapshot(now)))
            .collect()
    }

    /// Return zero when the person has no visit in this feature.
    #[cfg(test)]
    pub fn slot_of(&self, feature: &str, person: &PersonId) -> u16 {
        self.lock()
            .visit(feature, person)
            .map_or(0, |visit| visit.entry.slot)
    }

    pub fn colour_of(&self, feature: &str, person: &PersonId) -> Colour {
        self.lock().visit(feature, person).map_or_else(
            || Colour::at_default(hue_of(&person.0)),
            |visit| visit.entry.colour,
        )
    }

    pub fn take_dirty(&self) -> Vec<String> {
        let mut dirty: Vec<_> = self.lock().dirty.drain().collect();
        dirty.sort_unstable();
        dirty
    }

    pub(super) fn mark_dirty(&self, feature: String) {
        let mut state = self.lock();
        if state.features.contains_key(&feature) {
            state.dirty.insert(feature);
        }
    }

    pub fn connections_in(&self, feature: &str) -> Vec<ConnId> {
        let mut connections: Vec<_> = self
            .lock()
            .features
            .get(feature)
            .into_iter()
            .flat_map(|feature| feature.visits.iter().flat_map(Visit::connections))
            .collect();
        connections.sort_unstable_by_key(|conn| conn.0);
        connections
    }

    pub fn feature_of(&self, conn: ConnId) -> Option<String> {
        self.lock()
            .connections
            .get(&conn)
            .map(|member| member.feature.clone())
    }

    /// Return people whose final visit expired on this tick.
    pub fn tick(&self) -> Vec<PersonId> {
        let (mut state, now) = self.timed_state();
        state.tick(now)
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub(super) fn timed_state(&self) -> (MutexGuard<'_, State>, Instant) {
        // Read the injected clock before locking, then account for callers acquiring out of order.
        let now = (self.clock)();
        let mut state = self.lock();
        let now = state.last_time.map_or(now, |previous| now.max(previous));
        state.last_time = Some(now);
        (state, now)
    }
}

impl State {
    fn here(
        &mut self,
        conn: ConnId,
        person: &PersonId,
        feature: &str,
        report: Report,
        now: Instant,
    ) {
        let same_visit = self
            .connections
            .get(&conn)
            .is_some_and(|member| member.feature == feature && member.person == *person);
        if !same_visit {
            self.leave(conn, now);
            if !self.can_join(feature, person) {
                return;
            }
            self.connections.insert(
                conn,
                Membership {
                    feature: feature.to_owned(),
                    person: person.clone(),
                    anchors: TabAnchors::default(),
                    access: Default::default(),
                    following: None,
                    follow_reply: false,
                    followed_at: 0,
                },
            );
        }
        let visit = match self.visit_mut(feature, person) {
            Some(visit) => visit,
            None => self.arrive(feature, person, report.location.clone(), now),
        };
        if visit.report(conn, report, now) {
            self.dirty.insert(feature.to_owned());
        }
    }

    fn can_join(&self, feature: &str, person: &PersonId) -> bool {
        if self.connections.len() >= MAX_CONNECTIONS {
            return false;
        }
        self.visit(feature, person).is_some()
            || (self.can_add_feature(feature)
                && self
                    .features
                    .values()
                    .map(|feature| feature.visits.len())
                    .sum::<usize>()
                    < MAX_VISITS)
    }

    pub fn can_add_feature(&self, feature: &str) -> bool {
        self.features.contains_key(feature)
            || self.dirty.contains(feature)
            || self.features.len() + self.dirty.len() < MAX_PENDING_FEATURES
    }

    pub fn arrive(
        &mut self,
        feature: &str,
        person: &PersonId,
        location: Location,
        now: Instant,
    ) -> &mut Visit {
        self.dirty.insert(feature.to_owned());
        let visits = &mut self.features.entry(feature.to_owned()).or_default().visits;
        let colour = if person.0.is_empty() {
            colours::CLAUDE
        } else {
            assign(&held_colours(visits, None), &person.0)
        };
        let slot = next_slot(&mut self.next_slot, visits);
        let index = visits.len();
        visits.push(Visit::new(person, colour, slot, location, now));
        &mut visits[index]
    }

    fn leave(&mut self, conn: ConnId, now: Instant) {
        let Some(member) = self.connections.remove(&conn) else {
            return;
        };
        self.follows.left(conn, &member);
        if self
            .visit_mut(&member.feature, &member.person)
            .is_some_and(|visit| visit.leave(conn, now))
        {
            self.dirty.insert(member.feature.clone());
        }
        // The shown name may now be another tab's.
        self.recolour_person(&member.feature, &member.person);
    }

    pub(super) fn update_visit(&mut self, conn: ConnId, update: impl FnOnce(&mut Visit) -> bool) {
        let Some(member) = self.connections.get(&conn) else {
            return;
        };
        if self
            .features
            .get_mut(&member.feature)
            .and_then(|feature| feature.person_mut(&member.person))
            .is_some_and(update)
        {
            self.dirty.insert(member.feature.clone());
        }
    }

    pub(super) fn visit(&self, feature: &str, person: &PersonId) -> Option<&Visit> {
        self.features.get(feature)?.person(person)
    }

    fn visit_mut(&mut self, feature: &str, person: &PersonId) -> Option<&mut Visit> {
        self.features.get_mut(feature)?.person_mut(person)
    }

    fn tick(&mut self, now: Instant) -> Vec<PersonId> {
        let mut gone = BTreeSet::new();
        self.features.retain(|name, feature| {
            feature.visits.retain_mut(|visit| {
                if visit.expired(now) {
                    gone.insert(visit.entry.person.clone());
                    self.dirty.insert(name.clone());
                    return false;
                }
                if visit.refresh_away(now) {
                    self.dirty.insert(name.clone());
                }
                true
            });
            !feature.visits.is_empty()
        });
        if !gone.is_empty() {
            self.clear_expired_follows();
            for visit in self.features.values().flat_map(|feature| &feature.visits) {
                gone.remove(&visit.entry.person);
            }
        }
        gone.into_iter().collect()
    }
}

impl Feature {
    pub fn person(&self, person: &PersonId) -> Option<&Visit> {
        self.visits
            .iter()
            .find(|visit| visit.entry.person == *person)
    }

    pub fn person_mut(&mut self, person: &PersonId) -> Option<&mut Visit> {
        self.visits
            .iter_mut()
            .find(|visit| visit.entry.person == *person)
    }
}

// Slot zero means absent. Keep the counter when the final feature is removed.
fn next_slot(counter: &mut u16, visits: &[Visit]) -> u16 {
    loop {
        *counter = counter.wrapping_add(1).max(1);
        if visits.iter().all(|visit| visit.entry.slot != *counter) {
            return *counter;
        }
    }
}

use super::entry::{MAX_LABEL_BYTES, MAX_PATH_BYTES};
use super::registry::{Feature, State};
use super::{Location, PresenceRegistry};
use crate::plan_server::hosted::identity::PersonId;

const MAX_TURNS: usize = 1024;

pub(super) struct Turn {
    key: String,
    location: Location,
}

impl PresenceRegistry {
    pub fn claude_turn_started(&self, turn: &str, chat_id: &str, chat_name: &str, feature: &str) {
        if turn.is_empty()
            || turn.len() > MAX_PATH_BYTES
            || chat_id.len() > MAX_LABEL_BYTES
            || chat_name.len() > MAX_LABEL_BYTES
            || feature.is_empty()
            || feature.len() > MAX_LABEL_BYTES
        {
            return;
        }
        let (mut state, now) = self.timed_state();
        if state.feature_of_turn(turn).is_some()
            || !state.can_add_feature(feature)
            || state
                .features
                .values()
                .map(|feature| feature.turns.len())
                .sum::<usize>()
                >= MAX_TURNS
        {
            return;
        }
        let location = Location::chat(chat_id, chat_name);
        let claude_present = state
            .features
            .get(feature)
            .is_some_and(|feature| !feature.turns.is_empty());
        if !claude_present {
            state.arrive(feature, &PersonId(String::new()), location.clone(), now);
        }
        if let Some(current) = state.features.get_mut(feature) {
            current.turns.push(Turn {
                key: turn.to_owned(),
                location,
            });
            if current.refresh_claude() {
                state.dirty.insert(feature.to_owned());
            }
        }
    }

    pub fn claude_edited(&self, turn: &str, doc_path: &str) {
        if doc_path.len() > MAX_PATH_BYTES {
            return;
        }
        let mut state = self.lock();
        let Some((name, feature)) = state.feature_for_turn_mut(turn) else {
            return;
        };
        if let Some(running) = feature.turns.iter_mut().find(|running| running.key == turn) {
            running.location = Location::document(doc_path, true);
        }
        if feature.refresh_claude() {
            state.dirty.insert(name);
        }
    }

    pub fn claude_turn_ended(&self, turn: &str) {
        let mut state = self.lock();
        let Some((name, feature)) = state.feature_for_turn_mut(turn) else {
            return;
        };
        feature.turns.retain(|running| running.key != turn);
        let changed = if feature.turns.is_empty() {
            feature.visits.retain(|visit| !visit.entry.claude);
            true
        } else {
            feature.refresh_claude()
        };
        if feature.visits.is_empty() {
            state.features.remove(&name);
        }
        if changed {
            state.dirty.insert(name);
        }
    }
}

impl State {
    fn feature_of_turn(&self, turn: &str) -> Option<&str> {
        self.features.iter().find_map(|(name, feature)| {
            feature
                .turns
                .iter()
                .any(|running| running.key == turn)
                .then_some(name.as_str())
        })
    }

    fn feature_for_turn_mut(&mut self, turn: &str) -> Option<(String, &mut Feature)> {
        let name = self.feature_of_turn(turn)?.to_owned();
        let feature = self.features.get_mut(&name)?;
        Some((name, feature))
    }
}

impl Feature {
    fn refresh_claude(&mut self) -> bool {
        let Some(latest) = self.turns.last() else {
            return false;
        };
        let Some(claude) = self.visits.iter_mut().find(|visit| visit.entry.claude) else {
            return false;
        };
        if claude.entry.location == latest.location {
            return false;
        }
        claude.entry.location.clone_from(&latest.location);
        true
    }
}

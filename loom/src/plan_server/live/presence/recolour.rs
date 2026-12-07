use super::colours::assign;
use super::entry::Visit;
use super::registry::State;
use super::Colour;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;

impl State {
    /// Take the colour of the tab's person from their current display name, if it changed since
    /// the colour was chosen. Everyone else keeps theirs, so nobody else's colour moves.
    pub(super) fn recolour(&mut self, conn: ConnId) {
        let Some(member) = self.connections.get(&conn) else {
            return;
        };
        let (feature, person) = (member.feature.clone(), member.person.clone());
        self.recolour_person(&feature, &person);
    }

    /// `recolour` for a person already known by feature, for a tab that has just gone: the name
    /// shown may then be another tab's, with a different colour.
    pub(super) fn recolour_person(&mut self, feature: &str, person: &PersonId) {
        let Some(visits) = self.features.get_mut(feature).map(|f| &mut f.visits) else {
            return;
        };
        let Some(at) = visits
            .iter()
            .position(|visit| visit.entry.person == *person)
        else {
            return;
        };
        if visits[at].entry.claude || !visits[at].colour_is_stale() {
            return;
        }
        let colour = assign(&held_colours(visits, Some(at)), &visits[at].entry.name);
        visits[at].set_colour(colour);
        self.dirty.insert(feature.to_owned());
    }
}

/// The colours held by the other people on a feature, leaving out the visit at `except`.
pub(super) fn held_colours(visits: &[Visit], except: Option<usize>) -> Vec<Colour> {
    visits
        .iter()
        .enumerate()
        .filter(|(at, visit)| Some(*at) != except && !visit.entry.claude)
        .map(|(_, visit)| visit.entry.colour)
        .collect()
}

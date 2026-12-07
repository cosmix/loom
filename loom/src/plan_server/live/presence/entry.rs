use std::time::{Duration, Instant};

use super::colours::name_key;
use super::replay::Shared;
use super::{Colour, Location};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;

const GRACE: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(5 * 60);
pub(super) const MAX_LABEL_BYTES: usize = 1024;
pub(super) const MAX_PATH_BYTES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresenceEntry {
    pub person: PersonId,
    pub colour: Colour,
    pub location: Location,
    pub away: bool,
    pub name: String,
    pub avatar: Option<String>,
    pub slot: u16,
    pub sharing: bool,
    /// Time spent continuously away, measured at the snapshot.
    pub away_for: Option<Duration>,
    pub claude: bool,
}

pub(super) struct Report {
    pub location: Location,
    pub hidden: bool,
    pub input: bool,
}

pub(super) fn bounded(location: &Location) -> bool {
    match location {
        Location::Page { label } => label.len() <= MAX_LABEL_BYTES,
        Location::Document { path, chat, .. } => {
            path.len() <= MAX_PATH_BYTES
                && chat.as_ref().is_none_or(|chat| {
                    chat.id.len() <= MAX_LABEL_BYTES && chat.name.len() <= MAX_LABEL_BYTES
                })
        }
        Location::Chat { id, name } => id.len() <= MAX_LABEL_BYTES && name.len() <= MAX_LABEL_BYTES,
    }
}

struct Tab {
    conn: ConnId,
    location: Location,
    hidden: bool,
    input: bool,
    sharing: bool,
    profile: Option<(String, Option<String>)>,
}

pub(super) struct Visit {
    pub entry: PresenceEntry,
    /// The last pointer and selection this person shared, replayed to tabs arriving on the page.
    pub shared: Shared,
    // Joins and input promote a tab even when the clock has not advanced.
    tabs: Vec<Tab>,
    /// The normalised display name `entry.colour` was chosen for.
    coloured_for: String,
    last_input: Instant,
    left_at: Option<Instant>,
    away_since: Option<Instant>,
}

impl Visit {
    pub fn new(
        person: &PersonId,
        colour: Colour,
        slot: u16,
        location: Location,
        now: Instant,
    ) -> Self {
        let claude = person.0.is_empty();
        Self {
            entry: PresenceEntry {
                person: person.clone(),
                colour,
                location,
                away: false,
                // A person's name comes from their tab's profile; the id is never a name.
                name: if claude {
                    "Claude".into()
                } else {
                    String::new()
                },
                avatar: None,
                slot,
                sharing: !claude,
                away_for: None,
                claude,
            },
            shared: Shared::default(),
            // The first colour is by id (`State::arrive`) and holds until a name arrives.
            coloured_for: String::new(),
            tabs: Vec::new(),
            last_input: now,
            left_at: None,
            away_since: None,
        }
    }

    /// Whether the display name has changed since `entry.colour` was chosen.
    pub fn colour_is_stale(&self) -> bool {
        name_key(&self.entry.name) != self.coloured_for
    }

    pub fn set_colour(&mut self, colour: Colour) {
        self.entry.colour = colour;
        self.coloured_for = name_key(&self.entry.name);
    }

    pub fn connections(&self) -> impl DoubleEndedIterator<Item = ConnId> + '_ {
        self.tabs.iter().map(|tab| tab.conn)
    }

    pub fn shared_pointer_location(&self, conn: ConnId) -> Option<&Location> {
        self.tabs
            .iter()
            .find(|tab| tab.conn == conn && tab.sharing)
            .map(|tab| &tab.location)
    }

    pub fn tab_location(&self, conn: ConnId) -> Option<&Location> {
        self.tabs
            .iter()
            .find(|tab| tab.conn == conn)
            .map(|tab| &tab.location)
    }

    fn preferred_tab(&self) -> Option<&Tab> {
        self.tabs
            .iter()
            .rev()
            .find(|tab| !tab.hidden)
            .or_else(|| self.tabs.last())
    }

    pub fn preferred_connection(&self) -> Option<ConnId> {
        self.preferred_tab().map(|tab| tab.conn)
    }

    pub fn set_sharing(&mut self, conn: ConnId, on: bool) -> bool {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.conn == conn) {
            tab.sharing = on;
        }
        self.refresh_display()
    }

    pub fn connections_on<'a>(
        &'a self,
        location: &'a Location,
    ) -> impl Iterator<Item = ConnId> + 'a {
        self.tabs
            .iter()
            .filter(move |tab| tab.location.same_page(location))
            .map(|tab| tab.conn)
    }

    pub fn report(&mut self, conn: ConnId, report: Report, now: Instant) -> bool {
        let index = self.tabs.iter().position(|tab| tab.conn == conn);
        if let Some(index) = index {
            let tab = &mut self.tabs[index];
            tab.location = report.location;
            tab.hidden = report.hidden;
            tab.input = report.input;
            if report.input {
                self.tabs[index..].rotate_left(1);
            }
        } else {
            let tab = Tab {
                conn,
                location: report.location,
                hidden: report.hidden,
                input: report.input,
                sharing: true,
                profile: None,
            };
            // A tab joining without input (a reconnect, or a page the person is not using) must
            // not take the preferred place from the tab in use: it would take the views that
            // followers see. A tab joining with input is the one in use.
            let at = if report.input { self.tabs.len() } else { 0 };
            self.tabs.insert(at, tab);
        }
        if report.input {
            self.last_input = now;
        }
        self.left_at = None;
        self.refresh(now)
    }

    pub fn leave(&mut self, conn: ConnId, now: Instant) -> bool {
        if self.remove_tab(conn).is_none() {
            return false;
        }
        if self.tabs.is_empty() {
            self.left_at = Some(now);
        }
        self.refresh(now)
    }

    pub fn set_profile(&mut self, conn: ConnId, name: String, avatar: Option<String>) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.conn == conn) else {
            return false;
        };
        tab.profile = Some((name, avatar));
        self.refresh_display()
    }

    fn remove_tab(&mut self, conn: ConnId) -> Option<Tab> {
        let index = self.tabs.iter().position(|tab| tab.conn == conn)?;
        Some(self.tabs.remove(index))
    }

    fn refresh(&mut self, now: Instant) -> bool {
        let display_changed = self.refresh_display();
        self.refresh_away(now) || display_changed
    }

    fn refresh_display(&mut self) -> bool {
        let sharing = self.tabs.iter().any(|tab| tab.sharing);
        let mut changed = std::mem::replace(&mut self.entry.sharing, sharing) != sharing;
        if let Some(location) = self
            .preferred_tab()
            .map(|tab| &tab.location)
            .filter(|location| **location != self.entry.location)
        {
            self.entry.location = location.clone();
            changed = true;
        }
        if let Some((name, avatar)) = self.tabs.iter().rev().find_map(|tab| tab.profile.as_ref()) {
            if self.entry.name != *name || self.entry.avatar != *avatar {
                self.entry.name.clone_from(name);
                self.entry.avatar.clone_from(avatar);
                changed = true;
            }
        }
        changed
    }

    pub fn expired(&self, now: Instant) -> bool {
        self.left_at
            .is_some_and(|left| now.saturating_duration_since(left) >= GRACE)
    }

    pub fn refresh_away(&mut self, now: Instant) -> bool {
        let since = self.away_at(now);
        let changed = self.away_since != since;
        self.away_since = since;
        self.entry.away = since.is_some();
        changed
    }

    fn away_at(&self, now: Instant) -> Option<Instant> {
        if self.entry.claude {
            return None;
        }
        let idle_since = (now.saturating_duration_since(self.last_input) >= IDLE)
            .then(|| self.last_input + IDLE);
        let unavailable_since = self
            .tabs
            .iter()
            .all(|tab| tab.hidden && !tab.input)
            .then(|| self.left_at.unwrap_or(now));
        let since = idle_since.into_iter().chain(unavailable_since).min()?;
        Some(
            self.away_since
                .map_or(since, |previous| previous.min(since)),
        )
    }

    pub fn snapshot(&self, now: Instant) -> PresenceEntry {
        let mut entry = self.entry.clone();
        entry.away_for = self
            .away_at(now)
            .map(|since| now.saturating_duration_since(since));
        entry.away = entry.away_for.is_some();
        entry
    }
}

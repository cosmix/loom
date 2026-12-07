//! The last pointer and selection each person shared, kept so a tab arriving on the page sees
//! them, and the "gone" frames that hide them when they stop applying.

use std::sync::Arc;

use super::registry::{Feature, State};
use super::Location;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::frame::POINTER_GONE;

/// Recipients and the stamped payload (`[slot u16 LE] ++ payload`) to send them.
pub(super) type Relay = (Vec<ConnId>, Vec<u8>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sample {
    Mouse,
    Selection {
        empty: bool,
    },
    /// The mouse left the document; the selection stays.
    Left,
    Gone,
}

/// A feature-wide anchor id and the key it named when the sample was relayed.
pub(super) type WideAnchor = (u16, Arc<str>);

struct Kept {
    conn: ConnId,
    location: Location,
    selection: bool,
    anchors: Vec<WideAnchor>,
    stamped: Vec<u8>,
}

/// What a person's viewers show, page by page: the client holds one mouse position and one selection
/// per person, so each page keeps the last mouse position and the last selection relayed to it from any
/// of the person's tabs. A left frame forgets the mouse position, and a gone frame both, on the page
/// it reaches, so whatever hides a pointer from a page's viewers forgets what was kept of it there.
#[derive(Default)]
pub(super) struct Shared {
    kept: Vec<Kept>,
}

impl Shared {
    /// Keep a relayed sample, replacing the one of its class kept for the same page.
    pub fn record(
        &mut self,
        conn: ConnId,
        sample: Sample,
        location: Location,
        anchors: Vec<WideAnchor>,
        stamped: &[u8],
    ) {
        let selection = match sample {
            Sample::Gone => return self.forget_page(&location),
            Sample::Mouse | Sample::Left => false,
            Sample::Selection { .. } => true,
        };
        self.kept
            .retain(|kept| kept.selection != selection || !kept.location.same_page(&location));
        // A left sample and an empty selection only clear the kept one.
        if matches!(sample, Sample::Left | Sample::Selection { empty: true }) || anchors.is_empty()
        {
            return;
        }
        self.kept.push(Kept {
            conn,
            location,
            selection,
            anchors,
            stamped: stamped.to_vec(),
        });
    }

    /// Forget the page `conn` shared on, returning it when anything of `conn` was kept there.
    fn forget(&mut self, conn: ConnId) -> Option<Location> {
        let page = self
            .kept
            .iter()
            .find(|kept| kept.conn == conn)?
            .location
            .clone();
        self.forget_page(&page);
        Some(page)
    }

    fn forget_page(&mut self, page: &Location) {
        self.kept.retain(|kept| !kept.location.same_page(page));
    }

    fn kept(&self) -> impl Iterator<Item = &Kept> {
        self.kept.iter()
    }
}

/// Tabs of everyone but `sender` that show `location`, in connection order.
pub(super) fn viewers(feature: &Feature, sender: &PersonId, location: &Location) -> Vec<ConnId> {
    let mut recipients: Vec<_> = feature
        .visits
        .iter()
        .filter(|visit| visit.entry.person != *sender)
        .flat_map(|visit| visit.connections_on(location))
        .collect();
    recipients.sort_unstable_by_key(|conn| conn.0);
    recipients
}

impl State {
    /// Hide what `conn` shared as `person` in `feature` from its page's viewers, forgetting
    /// everything kept of the person for that page.
    pub(super) fn forget_shared(
        &mut self,
        feature: &str,
        person: &PersonId,
        conn: ConnId,
    ) -> Option<Relay> {
        let feature = self.features.get_mut(feature)?;
        let visit = feature.person_mut(person)?;
        let page = visit.shared.forget(conn)?;
        let [lo, hi] = visit.entry.slot.to_le_bytes();
        let gone = vec![lo, hi, POINTER_GONE];
        let recipients = viewers(feature, person, &page);
        (!recipients.is_empty()).then_some((recipients, gone))
    }

    /// The stamped samples other people still share on the page `conn` shows.
    pub(super) fn replay_for(&self, conn: ConnId) -> Vec<Vec<u8>> {
        let Some(member) = self.connections.get(&conn) else {
            return Vec::new();
        };
        let Some(feature) = self.features.get(&member.feature) else {
            return Vec::new();
        };
        let Some(page) = feature
            .person(&member.person)
            .and_then(|visit| visit.tab_location(conn))
        else {
            return Vec::new();
        };
        let mut frames = Vec::new();
        for visit in feature
            .visits
            .iter()
            .filter(|visit| visit.entry.person != member.person)
        {
            for kept in visit.shared.kept() {
                // The tab must still share from the page, and each anchor still mean its key.
                let sharing = visit
                    .shared_pointer_location(kept.conn)
                    .is_some_and(|location| location.same_page(&kept.location));
                let named =
                    (kept.anchors.iter()).all(|(wide, key)| feature.anchors.names(*wide, key));
                if sharing && kept.location.same_page(page) && named {
                    frames.push(kept.stamped.clone());
                }
            }
        }
        frames
    }
}

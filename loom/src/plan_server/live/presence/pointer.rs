use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use super::replay::{viewers, Relay, Sample, WideAnchor};
use super::{Location, PresenceRegistry};
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::frame::{
    POINTER_GONE, POINTER_LEFT, POINTER_MOUSE_TAGS, POINTER_SELECTION_TAGS,
};

const MAX_KEY_BYTES: usize = 512;
const MAX_LOCAL_ANCHORS: usize = 256;
const MAX_FEATURE_ANCHORS: usize = 4096;
const MAX_POINTER_BYTES: usize = 24;
/// The mouse's x and y beside the anchored character, i16 LE hundredths of its line height each;
/// the relay passes them on.
const LINE_POINT_BYTES: usize = 4;
const MAX_VIEW_BYTES: usize = 8 * 1024;

#[derive(Default)]
pub(super) struct AnchorTable {
    ids: HashMap<Arc<str>, u16>,
    keys: Vec<Arc<str>>,
}

#[derive(Default)]
pub(super) struct TabAnchors {
    ids: HashMap<u16, u16>,
    seen: usize,
    replaced: BTreeSet<u16>,
}

impl AnchorTable {
    /// Whether the feature-wide id still names `key`; a full table reclaims ids.
    pub fn names(&self, wide: u16, key: &str) -> bool {
        self.keys
            .get(usize::from(wide))
            .is_some_and(|named| &**named == key)
    }

    fn reclaim(
        &mut self,
        key: &str,
        feature: &str,
        connections: &mut HashMap<ConnId, super::registry::Membership>,
    ) -> Option<u16> {
        let mut used = [false; MAX_FEATURE_ANCHORS];
        for member in connections
            .values()
            .filter(|member| member.feature == feature)
        {
            for id in member.anchors.ids.values() {
                used[usize::from(*id)] = true;
            }
        }
        let wide = used.iter().position(|used| !used)? as u16;
        let key: Arc<str> = Arc::from(key);
        let old = std::mem::replace(&mut self.keys[usize::from(wide)], key.clone());
        self.ids.remove(&old);
        self.ids.insert(key, wide);
        for member in connections
            .values_mut()
            .filter(|member| member.feature == feature)
        {
            if usize::from(wide) < member.anchors.seen {
                member.anchors.replaced.insert(wide);
            }
        }
        Some(wide)
    }
}

impl PresenceRegistry {
    pub fn register_anchor(&self, conn: ConnId, id: u16, key: &str) {
        let mut state = self.lock();
        let state = &mut *state;
        let Some(member) = state.connections.get_mut(&conn) else {
            return;
        };
        // A rebind withdraws the old key even when the new key cannot be registered.
        member.anchors.ids.remove(&id);
        if key.len() > MAX_KEY_BYTES || member.anchors.ids.len() >= MAX_LOCAL_ANCHORS {
            return;
        }
        let feature = member.feature.clone();
        let Some(table) = state.features.get_mut(&feature).map(|f| &mut f.anchors) else {
            return;
        };
        let wide = if let Some(&wide) = table.ids.get(key) {
            wide
        } else if table.keys.len() < MAX_FEATURE_ANCHORS {
            let wide = table.keys.len() as u16;
            let key: Arc<str> = Arc::from(key);
            table.ids.insert(key.clone(), wide);
            table.keys.push(key);
            wide
        } else {
            let Some(wide) = table.reclaim(key, &feature, &mut state.connections) else {
                return;
            };
            wide
        };
        if let Some(member) = state.connections.get_mut(&conn) {
            member.anchors.ids.insert(id, wide);
        }
    }

    #[cfg(test)]
    pub fn take_unseen_anchors(&self, conn: ConnId) -> Vec<(u16, String)> {
        self.anchor_updates(conn).1
    }

    pub(super) fn anchor_updates(&self, conn: ConnId) -> (bool, Vec<(u16, String)>) {
        let mut state = self.lock();
        let state = &mut *state;
        let Some(member) = state.connections.get_mut(&conn) else {
            return (false, Vec::new());
        };
        let Some(feature) = state.features.get(&member.feature) else {
            return (false, Vec::new());
        };
        let keys = &feature.anchors.keys;
        let seen = std::mem::replace(&mut member.anchors.seen, keys.len());
        let replaced = !member.anchors.replaced.is_empty();
        let updates = std::mem::take(&mut member.anchors.replaced)
            .into_iter()
            .map(usize::from)
            .chain(seen..keys.len())
            .map(|index| (index as u16, keys[index].to_string()))
            .collect();
        (replaced, updates)
    }

    /// Stamp and rewrite a pointer sample, keep it for late arrivals, and name its viewers.
    pub fn relay_pointer(&self, conn: ConnId, payload: &[u8]) -> Option<Relay> {
        let Parsed { sample, locals } = pointer_sample(payload)?;
        let mut state = self.lock();
        let state = &mut *state;
        let member = state.connections.get(&conn)?;
        let feature = state.features.get_mut(&member.feature)?;
        let mut anchors: Vec<WideAnchor> = Vec::with_capacity(locals.len());
        for (_, local) in &locals {
            let wide = *member.anchors.ids.get(local)?;
            anchors.push((wide, feature.anchors.keys.get(usize::from(wide))?.clone()));
        }
        let sender = feature.person_mut(&member.person)?;
        let location = sender.shared_pointer_location(conn)?.clone();
        if anchors.iter().any(|(_, key)| !anchored_on(key, &location)) {
            // Sent before the tab's last `Here` moved it to another document.
            return None;
        }
        let mut relayed = stamp(sender.entry.slot, payload);
        for ((at, _), (wide, _)) in locals.iter().zip(&anchors) {
            // The stamp puts the slot's two bytes before the payload.
            relayed[at + 2..at + 4].copy_from_slice(&wide.to_le_bytes());
        }
        sender
            .shared
            .record(conn, sample, location.clone(), anchors, &relayed);
        let recipients = viewers(feature, &member.person, &location);
        (!recipients.is_empty()).then_some((recipients, relayed))
    }

    /// Turning sharing off hides the pointer the tab showed and forgets what was kept of the
    /// person for that page.
    pub fn set_share_pointer(&self, conn: ConnId, on: bool) -> Option<Relay> {
        let mut state = self.lock();
        state.update_visit(conn, |visit| visit.set_sharing(conn, on));
        if on {
            return None;
        }
        let member = state.connections.get(&conn)?;
        let (feature, person) = (member.feature.clone(), member.person.clone());
        state.forget_shared(&feature, &person, conn)
    }

    pub fn relay_view(&self, conn: ConnId, payload: &[u8]) -> Option<(Vec<ConnId>, Vec<u8>)> {
        if payload.len() > MAX_VIEW_BYTES {
            return None;
        }
        let state = self.lock();
        let member = state.connections.get(&conn)?;
        let sender = state.visit(&member.feature, &member.person)?;
        if sender.preferred_connection()? != conn {
            return None;
        }
        let mut recipients: Vec<_> = state
            .followers_of(&member.feature, &member.person)
            .collect();
        if recipients.is_empty() {
            return None;
        }
        recipients.sort_unstable_by_key(|conn| conn.0);
        Some((recipients, stamp(sender.entry.slot, payload)))
    }
}

/// Whether an anchor key can belong to the page a tab shows. A document or diff key names its
/// document, which must be the one the tab's document location shows, in either mode and with
/// or without the chat beside it; a page or chat location shows no document, so it takes none.
/// Other key kinds are not checked.
fn anchored_on(key: &str, location: &Location) -> bool {
    let named = key.strip_prefix("doc:").or_else(|| {
        key.strip_prefix("diff:")
            .and_then(|rest| rest.rsplit_once(':'))
            .map(|(path, _side)| path)
    });
    let Some(named) = named else {
        return true;
    };
    matches!(location, Location::Document { path, .. } if path == named)
}

pub(super) fn stamp(slot: u16, payload: &[u8]) -> Vec<u8> {
    let mut relayed = Vec::with_capacity(2 + payload.len());
    relayed.extend_from_slice(&slot.to_le_bytes());
    relayed.extend_from_slice(payload);
    relayed
}

/// A parsed pointer payload: its class and each local anchor id it names, with the index of
/// that id's two bytes in the payload.
struct Parsed {
    sample: Sample,
    locals: Vec<(usize, u16)>,
}

/// Parse a pointer payload. `[kind 0..=2, anchor u16 LE, offset, x i16 LE, y i16 LE]` is the
/// mouse beside the character at the offset; `[SELECTION | kind, start anchor, start offset, end
/// anchor, end offset]` a selection from one text position to another, under the same anchor or
/// two (equal ends clear it); `[POINTER_LEFT]` says the mouse left the document, keeping the
/// selection; and `[POINTER_GONE]` hides both. Offsets are canonical uvarints, so equal bytes mean
/// equal positions.
fn pointer_sample(payload: &[u8]) -> Option<Parsed> {
    let bare = |sample| {
        Some(Parsed {
            sample,
            locals: Vec::new(),
        })
    };
    match payload {
        [POINTER_GONE] => return bare(Sample::Gone),
        [POINTER_LEFT] => return bare(Sample::Left),
        _ if payload.len() > MAX_POINTER_BYTES => return None,
        _ => {}
    }
    let [tag, positions @ ..] = payload else {
        return None;
    };
    let (start, rest) = text_position(positions)?;
    if POINTER_MOUSE_TAGS.contains(tag) {
        return (rest.len() == LINE_POINT_BYTES).then(|| Parsed {
            sample: Sample::Mouse,
            locals: vec![(1, start)],
        });
    }
    if !POINTER_SELECTION_TAGS.contains(tag) {
        return None;
    }
    let (end, tail) = text_position(rest)?;
    if !tail.is_empty() {
        return None;
    }
    let split = payload.len() - rest.len();
    Some(Parsed {
        sample: Sample::Selection {
            empty: payload[1..split] == *rest,
        },
        locals: vec![(1, start), (split, end)],
    })
}

/// `[anchor u16 LE, offset uvarint]`: the local anchor id and the bytes after the offset.
fn text_position(bytes: &[u8]) -> Option<(u16, &[u8])> {
    let [lo, hi, offset @ ..] = bytes else {
        return None;
    };
    Some((u16::from_le_bytes([*lo, *hi]), skip_uvarint(offset)?))
}

fn skip_uvarint(bytes: &[u8]) -> Option<&[u8]> {
    for (index, &byte) in bytes.iter().take(8).enumerate() {
        if byte < 0x80 {
            if index > 0 && byte == 0 {
                return None;
            }
            return Some(&bytes[index + 1..]);
        }
    }
    None
}

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use super::PresenceRegistry;
use crate::plan_server::ids::ConnId;

const MAX_KEY_BYTES: usize = 512;
const MAX_LOCAL_ANCHORS: usize = 256;
const MAX_FEATURE_ANCHORS: usize = 4096;
const MAX_POINTER_BYTES: usize = 24;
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

    pub fn relay_pointer(&self, conn: ConnId, payload: &[u8]) -> Option<(Vec<ConnId>, Vec<u8>)> {
        let local = pointer_anchor(payload)?;
        let state = self.lock();
        let member = state.connections.get(&conn)?;
        let wide = member.anchors.ids.get(&local)?;
        let feature = state.features.get(&member.feature)?;
        let sender = feature.person(&member.person)?;
        let location = sender.shared_pointer_location(conn)?;
        let mut recipients: Vec<_> = feature
            .visits
            .iter()
            .filter(|visit| visit.entry.person != member.person)
            .flat_map(|visit| visit.connections_on(location))
            .collect();
        if recipients.is_empty() {
            return None;
        }
        recipients.sort_unstable_by_key(|conn| conn.0);
        let mut relayed = stamp(sender.entry.slot, payload);
        relayed[3..5].copy_from_slice(&wide.to_le_bytes());
        Some((recipients, relayed))
    }

    pub fn set_share_pointer(&self, conn: ConnId, on: bool) {
        self.lock()
            .update_visit(conn, |visit| visit.set_sharing(conn, on));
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

fn stamp(slot: u16, payload: &[u8]) -> Vec<u8> {
    let mut relayed = Vec::with_capacity(2 + payload.len());
    relayed.extend_from_slice(&slot.to_le_bytes());
    relayed.extend_from_slice(payload);
    relayed
}

fn pointer_anchor(payload: &[u8]) -> Option<u16> {
    if payload.len() > MAX_POINTER_BYTES {
        return None;
    }
    let [0..=2, lo, hi, offsets @ ..] = payload else {
        return None;
    };
    let rest = skip_uvarint(offsets)?;
    if !rest.is_empty() && !skip_uvarint(rest)?.is_empty() {
        return None;
    }
    Some(u16::from_le_bytes([*lo, *hi]))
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

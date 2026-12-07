use super::*;
use crate::plan_server::live::frame::Kind;
use crate::plan_server::records::people;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use yrs::encoding::read::{Cursor, Read};
use yrs::sync::awareness::AwarenessUpdateEntry;
use yrs::sync::AwarenessUpdate;
use yrs::updates::{decoder::Decode, encoder::Encode};
use yrs::{ClientID, StickyIndex};

pub(super) type ColourSource = Arc<dyn Fn(&str, &PersonId) -> u16 + Send + Sync>;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    anchor: StickyIndex,
    head: StickyIndex,
}

impl LiveDocs {
    pub fn set_colour_source(&self, source: ColourSource) {
        *lock(&self.colours) = source;
    }

    /// The hue of this peer's cursor, in degrees on the OKLCH wheel.
    pub(super) fn colour(&self, path: &Path, peer: &Peer) -> u16 {
        let target = self.target_of(path);
        let feature = match &target {
            Target::Feature(name) => name.as_str(),
            _ => "",
        };
        let source = lock(&self.colours).clone();
        source(feature, &peer.person)
    }

    pub(super) fn display_name(&self, peer: &Peer) -> String {
        match &self.outbound {
            Outbound::Hub(ctx) => ctx
                .upgrade()
                .and_then(|ctx| {
                    people::get(&ctx.hosted()?.records, &peer.person)
                        .ok()
                        .flatten()
                })
                .map(|p| p.display_name),
            Outbound::Tapped(_) => None,
        }
        .unwrap_or_else(|| peer.person.0.clone())
    }

    pub fn drop_awareness(&self, person: &PersonId) {
        let paths: Vec<_> = lock(&self.awareness).keys().cloned().collect();
        for path in paths {
            self.remove_cursors(&path, |owner| owner.peer.person == *person);
        }
    }

    pub(super) fn close_awareness(&self, path: &Path, conn: ConnId, channel: Option<u16>) {
        if let Some(channel) = channel {
            self.remove_cursors(path, |owner| {
                owner.peer.conn == conn && owner.channel == channel
            });
        } else if let Some(owners) = lock(&self.awareness).get_mut(path) {
            for owner in owners.values_mut().filter(|o| o.peer.conn == conn) {
                owner.away = true;
            }
        }
    }

    fn remove_cursors(&self, path: &Path, matches: impl Fn(&CursorOwner) -> bool) {
        let clients = {
            let mut paths = lock(&self.awareness);
            let Some(owners) = paths.get_mut(path) else {
                return;
            };
            let mut clients = HashMap::new();
            owners.retain(|id, owner| {
                if !matches(owner) {
                    return true;
                }
                if owner.present {
                    clients.insert(
                        ClientID::new(*id),
                        AwarenessUpdateEntry {
                            clock: owner.clock,
                            json: "null".into(),
                        },
                    );
                }
                false
            });
            if owners.is_empty() {
                paths.remove(path);
            }
            clients
        };
        if !clients.is_empty() {
            if let Some(entry) = self.entry(path) {
                let recipients = lock(&entry).recipients();
                self.outbound.fanout(
                    &recipients,
                    Kind::DocAwareness,
                    &AwarenessUpdate { clients }.encode_v1(),
                );
            }
        }
    }
}

// A sticky index deserializes its IDs through yrs's 53-bit ClientID.
fn narrow_numbers(value: &Value) -> bool {
    match value {
        Value::Number(n) => n.as_u64().is_none_or(|n| n < 1 << 53),
        Value::Array(items) => items.iter().all(narrow_numbers),
        Value::Object(fields) => fields.values().all(narrow_numbers),
        _ => true,
    }
}

fn sanitize(raw: &str, user: Value) -> Option<Arc<str>> {
    if raw.len() > 2048 {
        return None;
    }
    let input: Value = serde_json::from_str(raw).ok()?;
    if input.is_null() {
        return Some("null".into());
    }
    let mut state = json!({ "user": user });
    if let Some(cursor) = input.as_object()?.get("cursor").filter(|c| !c.is_null()) {
        if !narrow_numbers(cursor) {
            return None;
        }
        let cursor: Selection = serde_json::from_value(cursor.clone()).ok()?;
        state["cursor"] = serde_json::to_value(cursor).ok()?;
    }
    let json = state.to_string();
    (json.len() <= 2048).then(|| json.into())
}

fn announcement(bytes: &[u8], sub: &mut Subscriber) -> Option<(u64, AwarenessUpdateEntry)> {
    // Bind in wire order, before AwarenessUpdate collects the entries into a HashMap.
    let mut reader = Cursor::new(bytes);
    let count: usize = reader.read_var().ok()?;
    if count == 0 || count > bytes.len() / 3 {
        return None;
    }
    // Refuse every wide client ID before yrs decodes the entries.
    let mut first = None;
    for _ in 0..count {
        let id = sync_update::client_id(&mut reader).ok()?.get();
        first.get_or_insert(id);
        reader.read_var::<u32>().ok()?;
        reader.read_string().ok()?;
    }
    let first = first?;
    let mut update = AwarenessUpdate::decode_v1(bytes).ok()?;
    let id = *sub.client.get_or_insert(first);
    Some((id, update.clients.remove(&ClientID::new(id))?))
}

impl LiveDocs {
    pub(super) fn apply_awareness(
        &self,
        path: &Path,
        entry: &mut Entry,
        peer: &Peer,
        channel: u16,
        bytes: &[u8],
        hue: u16,
    ) -> Option<Vec<u8>> {
        let sub = entry
            .subscribers
            .iter_mut()
            .find(|s| s.peer == *peer && s.channel == channel)?;
        let (id, mut announced) = announcement(bytes, sub)?;
        let user = json!({
            "id": peer.person.0, "name": sub.display_name, "colourHue": hue,
            "color": format!("oklch(var(--live-l) var(--live-c) {hue})"),
            "colorLight": format!("color-mix(in oklch, oklch(var(--live-l) var(--live-c) {hue}) 25%, transparent)")
        });
        announced.json = sanitize(&announced.json, user)?;
        let present = announced.json.as_ref() != "null";
        let mut paths = lock(&self.awareness);
        let owners = paths.entry(path.into()).or_default();
        if let Some(owner) = owners.get(&id) {
            let same_channel = owner.peer == *peer && owner.channel == channel;
            if !(same_channel || owner.away && owner.peer.person == peer.person)
                || announced.clock < owner.clock
                || announced.clock == owner.clock && (present || !owner.present)
            {
                return None;
            }
        }
        owners.insert(
            id,
            CursorOwner {
                peer: peer.clone(),
                channel,
                away: false,
                clock: announced.clock,
                present,
            },
        );
        let clients = HashMap::from([(ClientID::new(id), announced)]);
        Some(AwarenessUpdate { clients }.encode_v1())
    }
}

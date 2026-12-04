//! Contracts for the presence registry: one entry per person per feature, a 30 s grace after the
//! last connection, colours pushed apart for people present together, pointer identity stamped
//! by the server, hidden pointers kept on the server, follow chains resolved to their front, and
//! pointer anchors rewritten to feature-wide ids.
//!
//! A pointer payload from a client is `anchor_kind u8`, `anchor_id u16` little-endian (the id the
//! sender registered with `register_anchor`), `offset varint`. The relayed payload is the
//! sender's `slot_of(feature, person)` as u16 little-endian followed by that payload, with the
//! anchor id rewritten to the feature-wide id. Offsets below 128 keep the varint one byte.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::colours::{self, MIN_COLOUR_DISTANCE, PALETTE_HSB};
use super::{Colour, FollowTarget, Location, PresenceRegistry};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;

const F: &str = "f";
const PAGE: &str = "product/f/a.md";
const KEY: &str = "doc:product/f/a.md";

/// The injected clock; `advance` moves it forward.
struct Clock(Arc<Mutex<Instant>>);

impl Clock {
    fn advance(&self, by: Duration) {
        let mut now = self.0.lock().expect("clock lock");
        *now += by;
    }
}

fn registry() -> (PresenceRegistry, Clock) {
    let now = Arc::new(Mutex::new(Instant::now()));
    let read = now.clone();
    let clock: Arc<dyn Fn() -> Instant + Send + Sync> =
        Arc::new(move || *read.lock().expect("clock lock"));
    (PresenceRegistry::new(clock), Clock(now))
}

fn person(id: &str) -> PersonId {
    PersonId(id.to_owned())
}

fn doc(path: &str) -> Location {
    Location::document(path, false)
}

/// A pointer at `offset` (below 128) in the document the sender's anchor `anchor` names.
fn pointer(anchor: u16, offset: u8) -> Vec<u8> {
    let [lo, hi] = anchor.to_le_bytes();
    vec![0, lo, hi, offset]
}

/// The anchor id a relayed pointer payload carries, after the two slot bytes and the kind.
fn relayed_anchor(relayed: &[u8]) -> u16 {
    u16::from_le_bytes([relayed[3], relayed[4]])
}

fn listed(registry: &PresenceRegistry, who: &PersonId) -> bool {
    registry.list(F).iter().any(|entry| entry.person == *who)
}

#[test]
fn presence_is_per_person_not_per_tab() {
    let (registry, _clock) = registry();
    let p = person("p");
    registry.join(ConnId(1), &p, F, doc("product/f/section_01.md"));
    registry.join(ConnId(2), &p, F, doc("product/f/section_02.md"));
    registry.touch(ConnId(1), doc("product/f/index.md"));

    let list = registry.list(F);
    assert_eq!(list.len(), 1, "one entry for the person, not one per tab");
    assert_eq!(list[0].person, p);
    assert_eq!(
        list[0].location,
        doc("product/f/index.md"),
        "the location is the most recently touched tab's"
    );
}

#[test]
fn presence_survives_a_reload_within_grace() {
    let (registry, clock) = registry();
    let p = person("p");
    registry.join(ConnId(1), &p, F, doc(PAGE));
    registry.leave(ConnId(1));
    clock.advance(Duration::from_secs(20));
    registry.tick();
    assert!(
        listed(&registry, &p),
        "a person whose last tab closed 20 s ago is still present"
    );

    registry.join(ConnId(2), &p, F, doc(PAGE));
    registry.leave(ConnId(2));
    clock.advance(Duration::from_secs(31));
    registry.tick();
    assert!(
        !listed(&registry, &p),
        "a person whose last tab closed 31 s ago is gone"
    );
}

/// FNV-1a 32-bit, the hash both the server and the web palette use for a person's colour.
fn fnv1a32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

/// The hashed palette index: 1 + fnv1a32(id) % (len - 1); index 0 is Claude's.
fn hashed(id: &str) -> u8 {
    let persons = PALETTE_HSB.len() as u32 - 1;
    u8::try_from(1 + fnv1a32(id.as_bytes()) % persons).expect("a palette index")
}

fn too_close(a: u8, b: u8) -> bool {
    a == b || colours::distance(Colour { index: a }, Colour { index: b }) < MIN_COLOUR_DISTANCE
}

#[test]
fn close_colours_are_pushed_apart() {
    let ids: Vec<String> = (0..1000).map(|i| format!("p{i}")).collect();
    let (first, second) = ids
        .iter()
        .enumerate()
        .find_map(|(i, a)| {
            ids[i + 1..]
                .iter()
                .find(|b| too_close(hashed(a), hashed(b)))
                .map(|b| (a, b))
        })
        .expect("two ids among p0..p999 whose hashed colours are too close");

    let present = [(
        person(first),
        Colour {
            index: hashed(first),
        },
    )];
    let given = colours::assign(&present, &person(second));
    assert!(
        colours::distance(
            Colour {
                index: hashed(first)
            },
            given
        ) >= MIN_COLOUR_DISTANCE,
        "{second} was given a colour too close to {first}'s"
    );
    let alone = colours::assign(&[], &person(second));
    assert_eq!(
        alone.index,
        hashed(second),
        "with nobody present a person gets their hashed colour"
    );
}

#[test]
fn pointer_identity_is_stamped_by_the_server() {
    let (registry, _clock) = registry();
    let (p, q) = (person("p"), person("q"));
    registry.join(ConnId(1), &p, F, doc(PAGE));
    registry.join(ConnId(2), &q, F, doc(PAGE));
    registry.register_anchor(ConnId(1), 5, KEY);
    let (p_slot, q_slot) = (registry.slot_of(F, &p), registry.slot_of(F, &q));
    assert_ne!(p_slot, q_slot, "two people present share a slot");

    let sent = pointer(5, 7);
    let (to, relayed) = registry
        .relay_pointer(ConnId(1), &sent)
        .expect("a pointer on a shared page is relayed");
    assert_eq!(
        to,
        vec![ConnId(2)],
        "the pointer goes to the other tab only"
    );
    assert_eq!(
        relayed[..2],
        p_slot.to_le_bytes(),
        "the sender's slot leads"
    );
    assert_ne!(relayed[..2], q_slot.to_le_bytes());
    assert_eq!(
        relayed.len(),
        sent.len() + 2,
        "the slot is prepended to the payload"
    );
    assert_eq!(relayed[2], sent[0], "the anchor kind is kept");
    assert_eq!(
        relayed[5..],
        sent[3..],
        "the offset is relayed uninterpreted"
    );
}

#[test]
fn hidden_pointer_is_not_relayed() {
    let (registry, _clock) = registry();
    let (p, q, r) = (person("p"), person("q"), person("r"));
    registry.join(ConnId(1), &p, F, doc(PAGE));
    registry.join(ConnId(2), &q, F, doc(PAGE));
    registry.join(ConnId(3), &r, F, doc("product/f/b.md"));
    registry.register_anchor(ConnId(1), 5, KEY);
    registry.follow(ConnId(3), &p);
    registry.set_share_pointer(ConnId(1), false);

    assert!(
        registry.relay_pointer(ConnId(1), &pointer(5, 7)).is_none(),
        "a pointer with sharing off leaves the server"
    );
    let entry = registry
        .list(F)
        .into_iter()
        .find(|entry| entry.person == p)
        .expect("p stays present with sharing off");
    assert_eq!(entry.location, doc(PAGE));

    let (to, _) = registry
        .relay_view(ConnId(1), &pointer(5, 40))
        .expect("p's view still reaches p's follower");
    assert_eq!(to, vec![ConnId(3)], "a view goes to p's followers only");
}

#[test]
fn follow_leads_to_the_front_of_the_chain() {
    let (registry, clock) = registry();
    let [a, b, c, d] = ["a", "b", "c", "d"].map(person);
    for (conn, who) in [&a, &b, &c, &d].into_iter().enumerate() {
        registry.join(ConnId(conn as u64 + 1), who, F, doc(PAGE));
    }
    registry.follow(ConnId(3), &b);
    registry.follow(ConnId(2), &a);
    let _target: FollowTarget = registry.follow(ConnId(4), &b);
    assert_eq!(
        registry.following(ConnId(4)),
        Some(a.clone()),
        "following b, who follows a, leads to a"
    );

    registry.leave(ConnId(1));
    clock.advance(Duration::from_secs(20));
    registry.tick();
    assert_eq!(
        registry.following(ConnId(4)),
        Some(a.clone()),
        "a is within the grace"
    );
    clock.advance(Duration::from_secs(11));
    registry.tick();
    assert_eq!(registry.following(ConnId(2)), None, "b's follow of a ended");
    assert_eq!(registry.following(ConnId(4)), None, "d's follow of a ended");
}

#[test]
fn pointer_anchors_resolve_at_every_receiver() {
    let (registry, _clock) = registry();
    let [p, q, r] = ["p", "q", "r"].map(person);
    registry.join(ConnId(1), &p, F, doc(PAGE));
    registry.join(ConnId(2), &q, F, doc(PAGE));
    registry.register_anchor(ConnId(1), 5, KEY);
    registry.register_anchor(ConnId(2), 9, KEY);

    let (_, from_p) = registry
        .relay_pointer(ConnId(1), &pointer(5, 7))
        .expect("p's pointer is relayed");
    let wide = relayed_anchor(&from_p);
    let (_, from_q) = registry
        .relay_pointer(ConnId(2), &pointer(9, 3))
        .expect("q's pointer is relayed");
    assert_eq!(
        relayed_anchor(&from_q),
        wide,
        "one key has one feature-wide id"
    );
    assert!(
        registry
            .take_unseen_anchors(ConnId(2))
            .contains(&(wide, KEY.to_owned())),
        "q learns the id p's pointer names"
    );

    registry.join(ConnId(3), &r, F, doc(PAGE));
    assert_eq!(
        registry.take_unseen_anchors(ConnId(3)),
        vec![(wide, KEY.to_owned())],
        "a late joiner gets the whole table"
    );
    assert!(
        registry.relay_pointer(ConnId(1), &pointer(77, 1)).is_none(),
        "a pointer naming an unregistered anchor is dropped"
    );
}

fn web_palette_hsb() -> Vec<(f32, f32, f32)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/src/plan/live/palette.json");
    let text = std::fs::read_to_string(&path).expect("read web/src/plan/live/palette.json");
    let entries: Vec<serde_json::Value> = serde_json::from_str(&text).expect("a JSON array");
    entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            assert_eq!(entry["index"], i, "palette.json entries in index order");
            let hsb = |n: usize| entry["hsb"][n].as_f64().expect("an hsb number") as f32;
            (hsb(0), hsb(1), hsb(2))
        })
        .collect()
}

#[test]
fn twenty_people_get_distinct_colours() {
    let mut present: Vec<(PersonId, Colour)> = Vec::new();
    for i in 0..20 {
        let newcomer = person(&format!("p{i}"));
        let colour = colours::assign(&present, &newcomer);
        present.push((newcomer, colour));
    }
    let indices: Vec<u8> = present.iter().map(|(_, colour)| colour.index).collect();
    for (i, a) in indices.iter().enumerate() {
        for b in &indices[i + 1..] {
            assert_ne!(a, b, "two of twenty people share a colour: {indices:?}");
            let gap = colours::distance(Colour { index: *a }, Colour { index: *b });
            assert!(gap >= MIN_COLOUR_DISTANCE, "{a} and {b} are {gap} apart");
        }
    }
    assert_eq!(PALETTE_HSB.len(), 24, "the palette has 24 entries");
    assert_eq!(
        PALETTE_HSB.to_vec(),
        web_palette_hsb(),
        "the Rust palette drifted from web/src/plan/live/palette.json"
    );
}

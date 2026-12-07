//! Binary frames on the planning WebSocket share a three-byte multiplexing header.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Sync = 0,
    DocAwareness = 1,
    Pointer = 2,
    View = 3,
}

/// The whole pointer payload of a "gone" sample: the sender's pointer and selection stop showing.
pub const POINTER_GONE: u8 = 3;
/// The whole pointer payload of a "left" sample: the sender's mouse left the document; the
/// selection stays.
pub const POINTER_LEFT: u8 = 4;
/// The first byte of a pointer payload: the bare anchor kind (`0..=2`) tags the mouse position,
/// the selection bit `0x10` over the kind tags a selection.
pub const POINTER_MOUSE_TAGS: std::ops::RangeInclusive<u8> = 0..=2;
pub const POINTER_SELECTION_TAGS: std::ops::RangeInclusive<u8> = 0x10..=0x12;

pub fn encode(kind: Kind, channel: u16, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(3 + payload.len());
    bytes.push(kind as u8);
    bytes.extend_from_slice(&channel.to_le_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

pub fn decode(bytes: &[u8]) -> Option<(Kind, u16, &[u8])> {
    let [tag, low, high, payload @ ..] = bytes else {
        return None;
    };
    let kind = match tag {
        0 => Kind::Sync,
        1 => Kind::DocAwareness,
        2 => Kind::Pointer,
        3 => Kind::View,
        _ => return None,
    };
    Some((kind, u16::from_le_bytes([*low, *high]), payload))
}

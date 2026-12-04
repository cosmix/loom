use super::frame::{decode, encode, Kind};

#[test]
fn test_frame_codec_wire_layout() {
    for (tag, kind) in [
        (0, Kind::Sync),
        (1, Kind::DocAwareness),
        (2, Kind::Pointer),
        (3, Kind::View),
    ] {
        let wire = [tag, 0x34, 0x12, 0xff, 0];
        assert_eq!(encode(kind, 0x1234, &[0xff, 0]), wire);
        assert_eq!(decode(&wire), Some((kind, 0x1234, &wire[3..])));
    }
}

#[test]
fn test_decode_empty_payload() {
    assert_eq!(decode(&[0, 0, 0]), Some((Kind::Sync, 0, &[][..])));
}

#[test]
fn test_decode_invalid_header() {
    for header in [&[][..], &[0], &[0, 1], &[4, 0, 0]] {
        assert_eq!(decode(header), None);
    }
}

use super::*;

#[test]
fn test_awareness_survives_last_disconnect_until_person_drops() -> Result<()> {
    use crate::plan_server::live::frame::{encode, Kind};
    use yrs::sync::{awareness::AwarenessUpdateEntry, AwarenessUpdate};
    use yrs::updates::encoder::Encode;

    let (_dir, docs, _, peer) = fixture("text")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let clients = HashMap::from([(
        yrs::ClientID::new(73),
        AwarenessUpdateEntry {
            clock: 1,
            json: r#"{"user":{"name":"forged"}}"#.into(),
        },
    )]);
    let frame = encode(
        Kind::DocAwareness,
        opened.channel,
        &AwarenessUpdate { clients }.encode_v1(),
    );
    assert_eq!(docs.frame(&peer, &frame), FrameOutcome::Applied);
    docs.connection_gone(peer.conn);
    let path = Path::new(PATH);
    assert!(docs.text(path).is_none());
    assert_eq!(docs.awareness(path), [(73, peer.person.clone())]);
    docs.drop_awareness(&peer.person);
    assert!(docs.awareness(path).is_empty());
    Ok(())
}

#[test]
fn test_awareness_fanout_uses_authenticated_profile_and_relative_cursor() -> Result<()> {
    use crate::plan_server::live::frame::{encode, Kind};
    use yrs::sync::{awareness::AwarenessUpdateEntry, AwarenessUpdate};
    use yrs::updates::encoder::Encode;

    let (_dir, docs, taps, peer) = fixture("text")?;
    let observer = Peer {
        conn: ConnId(2),
        person: PersonId("observer".into()),
    };
    let channel = docs.open(&peer, PATH).expect("open sender").channel;
    let receive = docs.open(&observer, PATH).expect("open observer").channel;
    docs.set_colour_source(Arc::new(|feature, person| {
        assert_eq!((feature, person.0.as_str()), ("f", "writer"));
        Colour::at_default(207)
    }));
    let pos = serde_json::json!({ "tname": "text", "assoc": 0 });
    let cursor = serde_json::json!({ "anchor": pos, "head": pos });
    let state = serde_json::json!({ "cursor": cursor, "user": {"id":"forged"}, "private": true });
    let client = yrs::ClientID::new(73);
    let clients = HashMap::from([(
        client,
        AwarenessUpdateEntry {
            clock: 1,
            json: state.to_string().into(),
        },
    )]);
    let frame = encode(
        Kind::DocAwareness,
        channel,
        &AwarenessUpdate { clients }.encode_v1(),
    );
    assert_eq!(docs.frame(&peer, &frame), FrameOutcome::Applied);
    let stamped = last_awareness(&taps, observer.conn, receive, client)?;
    assert_eq!(
        stamped,
        serde_json::json!({
            "cursor": cursor, "user": {"id":"writer", "name":"Unnamed", "colour":{"hue":207},
                "color":"oklch(var(--live-l-1) var(--live-c-1) 207)",
                "colorLight":"color-mix(in oklch, oklch(var(--live-l-1) var(--live-c-1) 207) 25%, transparent)"}
        })
    );
    Ok(())
}

fn last_awareness(
    taps: &Taps,
    conn: ConnId,
    receive: u16,
    client: yrs::ClientID,
) -> Result<serde_json::Value> {
    use crate::plan_server::live::frame::{decode, Kind};
    use yrs::sync::AwarenessUpdate;
    use yrs::updates::decoder::Decode;
    let sent = taps.sent(conn);
    let Some(Sent::Binary(bytes)) = sent.last() else {
        panic!("missing awareness frame")
    };
    let (kind, channel, payload) = decode(bytes).expect("wire frame");
    assert_eq!((kind, channel), (Kind::DocAwareness, receive));
    let update = AwarenessUpdate::decode_v1(payload)?;
    Ok(serde_json::from_str(&update.clients[&client].json)?)
}

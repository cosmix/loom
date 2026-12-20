//! Contracts for the planning WebSocket transport: lane capacities chosen per server, and a
//! queued binary frame leaving an idle connection promptly.
//!
//! The connection is driven as `ws/tests.rs` drives it: `accept_admitted` for the handshake, then
//! `serve_socket(socket, conn, hub, max_inbound_text, running, callbacks)`, the loop the router runs for every planning tab.

use std::net::{TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tungstenite::client::IntoClientRequest;
use tungstenite::{Message, WebSocket};

use super::conn::{accept_admitted, serve_socket, SocketCallbacks};
use super::{PlanHub, MAX_INBOUND_BYTES};
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId, PublicId};
use crate::plan_server::tests::support::skip;
use crate::plan_server::wire::message::{ClientMessage, PlanMessage};
use crate::plan_server::wire::server::Refused;
use crate::web_server::limits::{Capacities, Lane, Limits, Slot};
use crate::web_server::ws::PLAN_POLL;

const CONN: u64 = 7;

fn fill(limits: &Arc<Limits>, count: usize) -> Vec<Slot> {
    (1..=count)
        .map(|n| {
            Slot::acquire(limits, Lane::WebSocket)
                .unwrap_or_else(|| panic!("WebSocket slot {n} of {count} was refused"))
        })
        .collect()
}

#[test]
fn hosted_planner_lifts_websocket_cap() {
    let hosted = Limits::with_capacities(MAX_INBOUND_BYTES, Capacities::HOSTED_PLANNER);
    let held = fill(&hosted, 200);
    assert!(
        Slot::acquire(&hosted, Lane::WebSocket).is_none(),
        "the hosted planner accepted a 201st WebSocket"
    );
    drop(held);

    for dashboard in [
        Limits::new(MAX_INBOUND_BYTES),
        Limits::with_capacities(MAX_INBOUND_BYTES, Capacities::DASHBOARD),
    ] {
        let held = fill(&dashboard, 48);
        assert!(
            Slot::acquire(&dashboard, Lane::WebSocket).is_none(),
            "the dashboard accepted a 49th WebSocket"
        );
        drop(held);
    }
}

fn conn() -> ConnCtx {
    ConnCtx {
        person: None,
        sign_out_url: None,
        id: ConnId(CONN),
        browser: BrowserId::mint().expect("mint a browser id"),
        public_id: PublicId::mint(),
    }
}

/// Serve one connection on a loopback listener and return the connected, idle client.
fn serve(hub: &Arc<PlanHub>) -> WebSocket<TcpStream> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .expect("this contract needs a loopback TCP listener; binding 127.0.0.1 failed");
    let port = listener.local_addr().expect("listener address").port();
    let hub = Arc::clone(hub);
    thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept the client");
        let running = AtomicBool::new(true);
        let socket = accept_admitted(stream, MAX_INBOUND_BYTES, &[]).expect("handshake");
        serve_socket(
            socket,
            conn(),
            &hub,
            MAX_INBOUND_BYTES,
            &running,
            SocketCallbacks {
                on_message: &|_: &ConnCtx, _: ClientMessage| {},
                on_binary: &|_: &ConnCtx, _: &[u8]| {},
                on_bad_frame: &|_: &ConnCtx, _: &str| {},
            },
        );
    });
    let stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("client read timeout");
    let request = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .expect("client request");
    let (client, _) = tungstenite::client(request, stream).expect("WebSocket handshake");
    client
}

fn next_binary(client: &mut WebSocket<TcpStream>) -> Vec<u8> {
    loop {
        match client.read().expect("read a frame") {
            Message::Binary(bytes) => return bytes.to_vec(),
            Message::Ping(_) | Message::Pong(_) | Message::Text(_) => {}
            other => panic!("unexpected frame: {other:?}"),
        }
    }
}

#[test]
fn queued_frame_leaves_within_a_few_poll_periods() {
    if skip("queued_frame_leaves_within_a_few_poll_periods") {
        return;
    }
    let hub = Arc::new(PlanHub::new());
    hub.on_open(Box::new(|_| {
        vec![PlanMessage::Refused(Refused {
            command: "ready".to_owned(),
            reason: "the connection is registered".to_owned(),
        })]
    }));
    let mut client = serve(&hub);
    match client.read().expect("the open frame") {
        Message::Text(_) => {}
        other => panic!("expected the open frame, got {other:?}"),
    }
    thread::sleep(Duration::from_millis(100));

    let mut waits = Vec::new();
    for n in 0..10u8 {
        let frame: Arc<[u8]> = Arc::from(vec![0, 1, 0, n]);
        let queued = Instant::now();
        hub.send_binary_to_conns(&[ConnId(CONN)], Arc::clone(&frame));
        assert_eq!(next_binary(&mut client), frame.to_vec(), "frame {n}");
        waits.push(queued.elapsed());
        thread::sleep(Duration::from_millis(300));
    }
    waits.sort();
    let median = (waits[4] + waits[5]) / 2;
    // The writer drains its queues once per read timeout (PLAN_POLL), so the wait is uniform over
    // one period plus thread and socket hops: a median of one period is expected. A writer that
    // only flushed on the keepalive or a slow tick would sit far above five periods.
    let bound = PLAN_POLL * 5;
    assert!(
        median < bound,
        "median wait {median:?} over {bound:?}: {waits:?}"
    );
}

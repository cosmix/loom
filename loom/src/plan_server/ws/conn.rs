//! The loop that serves one admitted planning WebSocket connection.

use std::io;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc::Receiver, Arc};
use std::time::{Duration, Instant};

use tungstenite::http::header::{HeaderValue, SET_COOKIE};
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::protocol::CloseFrame;
use tungstenite::{Bytes, Error, Message, Utf8Bytes, WebSocket};

use super::hub::PlanHub;
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::wire::message::{ClientMessage, PlanMessage};
use crate::web_server::ws::{accept_with_headers, send_pending};

/// Outbound silence after which a protocol ping is sent, so an idle
/// connection through a proxy or NAT is not reaped.
const KEEPALIVE: Duration = Duration::from_secs(10);

type Socket = WebSocket<TcpStream>;

/// Include each newly issued cookie on the switching-protocols response.
pub(crate) fn accept_admitted(
    stream: TcpStream,
    max_inbound: usize,
    cookies: &[String],
) -> io::Result<Socket> {
    let headers = cookies
        .iter()
        .map(|cookie| HeaderValue::from_str(cookie).map(|value| (SET_COOKIE, value)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| io::Error::other("invalid planning cookie header"))?;
    accept_with_headers(
        stream,
        max_inbound,
        crate::web_server::ws::PLAN_POLL,
        headers,
    )
}

/// Serve an admitted socket until the client leaves or the server closes it.
/// Registration runs the close hooks on every exit path.
#[allow(clippy::too_many_arguments)] // The router supplies each protocol callback.
pub(crate) fn serve_socket(
    mut socket: Socket,
    conn: ConnCtx,
    hub: &PlanHub,
    max_inbound_text: usize,
    running: &AtomicBool,
    on_message: &dyn Fn(&ConnCtx, ClientMessage),
    on_binary: &dyn Fn(&ConnCtx, &[u8]),
    on_bad_frame: &dyn Fn(&ConnCtx, &str),
) {
    let (rx, signed_out_on_drain) = hub.register_socket(&conn);
    let binary = hub.register_binary(conn.id);
    let registration = Registration { hub, conn };
    let conn = &registration.conn;
    let mut last_write = Instant::now();
    for frame in hub.open_frames(conn) {
        if write(&mut socket, &frame, &mut last_write).is_err() {
            return;
        }
    }
    let read = |socket: &mut Socket| {
        match read_one(socket, max_inbound_text) {
            Inbound::Idle => {}
            Inbound::Text(text) => match serde_json::from_str::<ClientMessage>(text.as_str()) {
                Ok(msg) => on_message(conn, msg),
                Err(error) => on_bad_frame(conn, &error.to_string()),
            },
            Inbound::Binary(bytes) => on_binary(conn, &bytes),
            Inbound::Closed => return false,
        }
        true
    };
    connection_loop(&mut socket, running, &rx, &binary, &mut last_write, read);
    if signed_out_on_drain.load(Ordering::Acquire) {
        let _ = socket.send(Message::text(PlanMessage::SignedOut.to_frame()));
    }
    let _ = socket.close(None);
    let _ = socket.flush();
}

fn connection_loop(
    socket: &mut Socket,
    running: &AtomicBool,
    text: &Receiver<Arc<String>>,
    binary: &Receiver<Arc<[u8]>>,
    last_write: &mut Instant,
    read: impl Fn(&mut Socket) -> bool,
) {
    loop {
        // Drain even on shutdown so the final server_stopping frame is written.
        let stopping = !running.load(Ordering::SeqCst);
        let Some(sent) = drain_pending(socket, text, binary) else {
            break;
        };
        if stopping {
            break;
        }
        if sent > 0 {
            *last_write = Instant::now();
        }
        if !keep_alive(socket, last_write) || !read(socket) {
            break;
        }
    }
}

fn drain_pending(
    socket: &mut Socket,
    text: &Receiver<Arc<String>>,
    binary: &Receiver<Arc<[u8]>>,
) -> Option<usize> {
    let mut sent = send_pending(socket, text)?;
    for bytes in binary.try_iter() {
        // An opened reply and sync frame may have arrived after the first drain.
        sent += send_pending(socket, text)?;
        socket
            .send(Message::Binary(Bytes::from_owner(bytes)))
            .ok()?;
        sent += 1;
    }
    Some(sent)
}

/// Unregisters the connection and runs the `on_close` hooks when dropped.
struct Registration<'a> {
    hub: &'a PlanHub,
    conn: ConnCtx,
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        self.hub.unregister(self.conn.id);
        self.hub.closed(&self.conn);
    }
}

fn write(socket: &mut Socket, frame: &str, last_write: &mut Instant) -> tungstenite::Result<()> {
    socket.send(Message::text(frame))?;
    *last_write = Instant::now();
    Ok(())
}

fn keep_alive(socket: &mut Socket, last_write: &mut Instant) -> bool {
    if last_write.elapsed() < KEEPALIVE {
        return true;
    }
    *last_write = Instant::now();
    socket.send(Message::Ping(Default::default())).is_ok()
}

enum Inbound {
    Idle,
    Text(Utf8Bytes),
    Binary(Bytes),
    Closed,
}

fn read_one(socket: &mut Socket, max_inbound_text: usize) -> Inbound {
    match socket.read() {
        Ok(Message::Text(text)) if text.len() > max_inbound_text => close_oversized(socket),
        Ok(Message::Text(text)) => Inbound::Text(text),
        Ok(Message::Binary(bytes)) => Inbound::Binary(bytes),
        Ok(Message::Close(_)) => Inbound::Closed,
        Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_)) => Inbound::Idle,
        Err(Error::Io(error))
            if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            Inbound::Idle
        }
        Err(Error::Capacity(error)) => {
            tracing::debug!("planning WebSocket message over the inbound limit: {error}");
            close_oversized(socket)
        }
        Err(Error::ConnectionClosed | Error::AlreadyClosed) => Inbound::Closed,
        Err(error) => {
            tracing::debug!("planning WebSocket read failed: {error}");
            Inbound::Closed
        }
    }
}

fn close_oversized(socket: &mut Socket) -> Inbound {
    let frame = CloseFrame {
        code: CloseCode::Size,
        reason: "message too large".into(),
    };
    let _ = socket.close(Some(frame));
    let _ = socket.flush();
    Inbound::Closed
}

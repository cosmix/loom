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

use super::hub::{PlanHub, PresenceInbox};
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

/// The protocol callbacks the router supplies for one socket.
pub(crate) struct SocketCallbacks<'a> {
    pub(crate) on_message: &'a dyn Fn(&ConnCtx, ClientMessage),
    pub(crate) on_binary: &'a dyn Fn(&ConnCtx, &[u8]),
    pub(crate) on_bad_frame: &'a dyn Fn(&ConnCtx, &str),
}

/// Serve an admitted socket until the client leaves or the server closes it.
/// Registration runs the close hooks on every exit path.
pub(crate) fn serve_socket(
    mut socket: Socket,
    conn: ConnCtx,
    hub: &PlanHub,
    max_inbound_text: usize,
    running: &AtomicBool,
    callbacks: SocketCallbacks<'_>,
) {
    let (rx, signed_out_on_drain) = hub.register_socket(&conn);
    let binary = hub.register_binary(conn.id);
    let presence = hub.register_presence(conn.id);
    let registration = Registration { hub, conn };
    let conn = &registration.conn;
    let mut last_write = Instant::now();
    for frame in hub.open_frames(conn) {
        if write(&mut socket, &frame, &mut last_write).is_err() {
            return;
        }
    }
    hub.opened(conn);
    let read = |socket: &mut Socket| {
        match read_one(socket, max_inbound_text) {
            Inbound::Idle => {}
            Inbound::Text(text) => match serde_json::from_str::<ClientMessage>(text.as_str()) {
                Ok(msg) => (callbacks.on_message)(conn, msg),
                Err(error) => (callbacks.on_bad_frame)(conn, &error.to_string()),
            },
            Inbound::Binary(bytes) => (callbacks.on_binary)(conn, &bytes),
            Inbound::Closed => return false,
        }
        true
    };
    connection_loop(
        &mut socket,
        running,
        |socket| send_pending(socket, &rx),
        &binary,
        &presence,
        &mut last_write,
        read,
    );
    if signed_out_on_drain.load(Ordering::Acquire) {
        let _ = socket.send(Message::text(PlanMessage::SignedOut.to_frame()));
    }
    let _ = socket.close(None);
    let _ = socket.flush();
}

fn connection_loop<S: io::Read + io::Write>(
    socket: &mut WebSocket<S>,
    running: &AtomicBool,
    mut flush_text: impl FnMut(&mut WebSocket<S>) -> Option<usize>,
    binary: &Receiver<Arc<[u8]>>,
    presence: &PresenceInbox,
    last_write: &mut Instant,
    read: impl Fn(&mut WebSocket<S>) -> bool,
) {
    loop {
        // Drain even on shutdown so the final server_stopping frame is written.
        let stopping = !running.load(Ordering::SeqCst);
        let Some(sent) = drain_pending(socket, &mut flush_text, binary, presence, stopping) else {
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

fn drain_pending<S: io::Read + io::Write>(
    socket: &mut WebSocket<S>,
    mut flush_text: impl FnMut(&mut WebSocket<S>) -> Option<usize>,
    binary: &Receiver<Arc<[u8]>>,
    presence: &PresenceInbox,
    stopping: bool,
) -> Option<usize> {
    let mut sent = flush_text(socket)?;
    // Leave time for inbound reads while running. Shutdown has no next drain.
    const BATCH: usize = 32;
    let docs = binary
        .try_iter()
        .take(if stopping { usize::MAX } else { BATCH });
    let mut reliable = presence.take_view().into_iter().chain(docs);
    let mut pointers = presence.pointers.try_iter().take(BATCH);
    loop {
        let next = reliable.next();
        let pointer = pointers.next();
        if next.is_none() && pointer.is_none() {
            break;
        }
        if let Some(bytes) = next {
            sent += flush_text(socket)?;
            socket
                .send(Message::Binary(Bytes::from_owner(bytes)))
                .ok()?;
            sent += 1;
        }
        if let Some(frame) = pointer {
            sent += flush_text(socket)?;
            if frame.current() {
                socket
                    .send(Message::Binary(Bytes::from_owner(frame.bytes)))
                    .ok()?;
                sent += 1;
            }
        }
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

fn keep_alive(socket: &mut WebSocket<impl io::Read + io::Write>, last_write: &mut Instant) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::ids::{BrowserId, ConnId, PublicId};
    use crate::plan_server::live::frame::{self, Kind};
    use std::io::Cursor;
    use tungstenite::protocol::Role;

    fn written_frames(running: bool, enqueue: impl FnOnce(&PlanHub, ConnId)) -> Vec<Message> {
        let hub = PlanHub::new();
        let conn = ConnCtx {
            browser: BrowserId::mint().unwrap(),
            id: ConnId(1),
            public_id: PublicId::mint(),
            person: None,
            sign_out_url: None,
        };
        let text = hub.register(&conn);
        let docs = hub.register_binary(conn.id);
        let presence = hub.register_presence(conn.id);
        enqueue(&hub, conn.id);
        let mut writer = WebSocket::from_raw_socket(Cursor::new(Vec::new()), Role::Server, None);
        let flush_text = |socket: &mut WebSocket<_>| {
            let mut count = 0;
            for frame in text.try_iter() {
                socket.send(Message::text(frame.as_str())).unwrap();
                count += 1;
            }
            Some(count)
        };
        connection_loop(
            &mut writer,
            &AtomicBool::new(running),
            flush_text,
            &docs,
            &presence,
            &mut Instant::now(),
            |_| false,
        );
        writer.close(None).unwrap();
        let mut bytes = writer.into_inner();
        bytes.set_position(0);
        let mut reader = WebSocket::from_raw_socket(bytes, Role::Client, None);
        let mut messages = Vec::new();
        loop {
            let frame = reader.read().unwrap();
            if frame.is_close() {
                return messages;
            }
            messages.push(frame);
        }
    }

    #[test]
    fn test_latest_view_survives_pointer_backlog_after_text() {
        let frames = written_frames(true, |hub, id| {
            let pointer = Arc::from(frame::encode(Kind::Pointer, 0, &[1]));
            for _ in 0..64 {
                hub.send_binary_to_conns(&[id], Arc::clone(&pointer));
            }
            for page in [1, 2] {
                hub.send_binary_to_conns(&[id], frame::encode(Kind::View, 0, &[page]).into());
            }
            hub.send_to_conn(id, &PlanMessage::SignedOut);
        });
        assert_eq!(
            frames.first(),
            Some(&Message::text(PlanMessage::SignedOut.to_frame()))
        );
        let views: Vec<_> = frames
            .iter()
            .filter_map(|msg| match msg {
                Message::Binary(bytes) => frame::decode(bytes),
                _ => None,
            })
            .filter(|(kind, _, _)| *kind == Kind::View)
            .collect();
        assert_eq!(views, [(Kind::View, 0, &[2][..])]);
    }

    #[test]
    fn test_shutdown_writes_documents_beyond_one_batch() {
        let docs: Vec<_> = (0..64)
            .map(|i| frame::encode(Kind::Sync, 1, &[i]))
            .collect();
        let frames = written_frames(false, |hub, id| {
            for doc in &docs {
                hub.send_binary_to_conns(&[id], doc.clone().into());
            }
        });
        assert_eq!(
            frames,
            docs.into_iter().map(Message::binary).collect::<Vec<_>>()
        );
    }
}

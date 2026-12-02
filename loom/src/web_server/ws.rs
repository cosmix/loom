//! WebSocket delivery of text frames from a [`super::hub::Hub`] subscription.

use std::io;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message, WebSocket};

use super::limits::Limits;

/// How long a blocked send or an idle read may hold the connection thread.
const SOCKET_TIMEOUT: Duration = Duration::from_millis(250);

/// Complete the handshake with bounded inbound frames and socket I/O.
pub(crate) fn accept(stream: TcpStream, max_inbound: usize) -> io::Result<WebSocket<TcpStream>> {
    let config = WebSocketConfig::default()
        .max_message_size(Some(max_inbound))
        .max_frame_size(Some(max_inbound));
    let mut socket = tungstenite::accept_with_config(stream, Some(config))
        .map_err(|error| io::Error::other(format!("WebSocket handshake failed: {error}")))?;
    // A write timeout keeps a peer that stops reading from parking the worker.
    let peer = socket.get_mut();
    peer.set_read_timeout(Some(SOCKET_TIMEOUT))?;
    peer.set_write_timeout(Some(SOCKET_TIMEOUT))?;
    Ok(socket)
}

/// Complete a peek-preserved handshake, then stream text frames until the
/// client leaves or `running` clears. Inbound messages and frames are capped
/// at [`Limits::max_inbound_bytes`].
///
/// This sends only what the subscription yields. Liveness is the producer's
/// job: the dashboard publishes a `tick` message on every collect, which is how
/// a client tells a quiet tree from a half-open connection (browser JS cannot
/// observe protocol pings). The client's watchdog (web/src/api/ws.ts) must stay
/// well above the producer's collect interval.
pub(crate) fn handle(
    stream: TcpStream,
    rx: Receiver<Arc<String>>,
    running: &AtomicBool,
    limits: &Limits,
) {
    let mut socket = match accept(stream, limits.max_inbound_bytes()) {
        Ok(socket) => socket,
        Err(error) => {
            tracing::warn!("{error}");
            return;
        }
    };
    while running.load(Ordering::SeqCst) {
        if send_pending(&mut socket, &rx).is_none() {
            return;
        }
        match socket.read() {
            Ok(Message::Close(_)) | Err(Error::ConnectionClosed | Error::AlreadyClosed) => return,
            Ok(_) => {}
            Err(Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return,
        }
    }
}

/// Count the frames written, or return `None` if the socket or subscription closed.
pub(crate) fn send_pending(
    socket: &mut WebSocket<TcpStream>,
    rx: &Receiver<Arc<String>>,
) -> Option<usize> {
    let mut sent = 0;
    loop {
        match rx.try_recv() {
            Ok(frame) => {
                socket.send(Message::text(frame.as_str())).ok()?;
                sent += 1;
            }
            Err(mpsc::TryRecvError::Empty) => return Some(sent),
            Err(mpsc::TryRecvError::Disconnected) => return None,
        }
    }
}

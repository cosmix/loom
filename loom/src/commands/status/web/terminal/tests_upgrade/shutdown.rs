//! Shutdown behaviour: a stopped server closes a new upgrade with 1001, and a
//! shutdown already in flight still drains the terminal it was holding before
//! it finishes.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::commands::status::web::tests::{skip_without_loopback, workspace};
use crate::commands::status::web::{self, ServeOptions, TerminalLane, MAX_INBOUND_BYTES};
use crate::web_server::access::AccessPolicy;
use crate::web_server::limits::{acquire_terminal_slot, Limits};
use tungstenite::client::IntoClientRequest;

use super::super::bridge;
use super::super::protocol::{Mode, WindowSize};
use super::super::pty::PtyChild;
use super::{cookie, terminal_options, terminal_request};

/// Poll-and-assert join, so a shutdown regression that leaves the bridge
/// thread running fails fast with a clear message instead of hanging on the
/// benign child's own lifetime.
fn join_within(handle: thread::JoinHandle<()>, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while !handle.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(handle.is_finished(), "bridge thread did not stop in time");
    handle.join().expect("bridge thread");
}

/// Drives one upgrade through `handle_upgrade` with the server already
/// stopped, returning everything the client read until the server closed.
fn upgrade_on_a_stopped_server(base: &Path) -> Vec<u8> {
    let token = "a".repeat(64);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let (server, peer) = listener.accept().unwrap();
    let request = terminal_request(
        port,
        Some(&cookie(port, &token)),
        Some(&format!("http://127.0.0.1:{port}")),
    );
    let head = crate::web_server::http::parse_head(request.as_bytes())
        .unwrap()
        .unwrap();
    client.write_all(request.as_bytes()).unwrap();
    let lane = TerminalLane {
        token: token.clone(),
        cookie_name: web::cookie_name_for_port(port),
    };
    let limits = Limits::new(MAX_INBOUND_BYTES);
    let running = AtomicBool::new(false);
    let local = server.local_addr().unwrap();
    let policy = AccessPolicy::resolve(
        local,
        &ServeOptions {
            terminal_token: Some(token),
            ..Default::default()
        },
    )
    .unwrap();
    web::terminal::handle_upgrade(
        server,
        &head,
        base,
        Some(&lane),
        &crate::web_server::ConnInfo {
            local,
            peer,
            policy: &policy,
            limits: &limits,
            running: &running,
        },
    );
    let mut response = Vec::new();
    client.read_to_end(&mut response).unwrap();
    response
}

#[test]
fn terminal_upgrade_after_stop_closes_1001() {
    if skip_without_loopback("terminal_upgrade_after_stop_closes_1001") {
        return;
    }
    let (_temp, base) = workspace();
    let response = upgrade_on_a_stopped_server(&base);
    // The handshake completes (101), then one unmasked server close frame:
    // FIN + close opcode, the payload length, status 1001, the reason.
    assert!(response.starts_with(b"HTTP/1.1 101"), "{response:?}");
    let header_end = response
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .expect("end of the handshake response")
        + 4;
    let reason = b"server stopping";
    let mut frame = vec![0x88, 2 + reason.len() as u8, 0x03, 0xE9];
    frame.extend_from_slice(reason);
    assert_eq!(&response[header_end..], frame.as_slice());
}

/// Everything [`a_late_upgrade_after_shutdown_spawns_no_child`] needs to drive
/// a shutdown and check the terminal slot came back: the port to reconnect
/// to, the shutdown flag and slot accounting shared with the terminal
/// [`attach_live_terminal`] gives it, and the server thread's result.
struct RunningServer {
    port: u16,
    running: Arc<AtomicBool>,
    limits: Arc<Limits>,
    result: std::sync::mpsc::Receiver<anyhow::Result<()>>,
}

/// Starts a `serve_with` server on a fresh loopback listener.
fn start_server(base: PathBuf) -> RunningServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let running = Arc::new(AtomicBool::new(true));
    let limits = Limits::new(MAX_INBOUND_BYTES);
    let server_running = running.clone();
    let server_limits = limits.clone();
    let (done, result) = std::sync::mpsc::sync_channel(1);
    thread::spawn(move || {
        let _ = done.send(web::serve_with(
            listener,
            base,
            server_running,
            terminal_options(),
            server_limits,
        ));
    });
    RunningServer {
        port,
        running,
        limits,
        result,
    }
}

struct LiveTerminal {
    client: tungstenite::WebSocket<TcpStream>,
    thread: thread::JoinHandle<()>,
}

/// Keep the client and bridge alive while shutdown drains the terminal slot.
fn attach_live_terminal(server: &RunningServer) -> LiveTerminal {
    let bridge_listener = TcpListener::bind("127.0.0.1:0").expect("bind bridge listener");
    let bridge_port = bridge_listener.local_addr().unwrap().port();
    let bridge_running = server.running.clone();
    let bridge_limits = server.limits.clone();
    let bridge_thread = thread::spawn(move || {
        let _slot = acquire_terminal_slot(&bridge_limits).expect("acquire terminal slot");
        let (stream, _) = bridge_listener.accept().expect("accept bridge client");
        let socket = tungstenite::accept(stream).expect("accept bridge websocket");
        let mut command = Command::new("sleep");
        command.arg("30");
        let child = PtyChild::spawn(&mut command, WindowSize { cols: 80, rows: 24 })
            .expect("spawn benign PTY child");
        bridge::run(socket, child, Mode::View, bridge_running.as_ref());
    });
    let bridge_request = format!("ws://127.0.0.1:{bridge_port}/")
        .into_client_request()
        .expect("build bridge client request");
    let bridge_stream =
        TcpStream::connect(("127.0.0.1", bridge_port)).expect("connect bridge client");
    let (client, _) =
        tungstenite::client(bridge_request, bridge_stream).expect("bridge client handshake");

    let deadline = Instant::now() + Duration::from_secs(3);
    while server.limits.terminal_count() == 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        server.limits.terminal_count(),
        1,
        "the live terminal should be counted before shutdown"
    );
    LiveTerminal {
        client,
        thread: bridge_thread,
    }
}

/// Flips `running` false, waits for the server and the bridge thread to both
/// stop, then sends a terminal upgrade on a connection that was already open
/// before shutdown completed - and asserts it spawns no child: an empty or
/// 503 or 101 (handshake, then a 1001 close) response, and the terminal slot
/// back at zero.
fn shut_down_and_assert_slot_freed(server: RunningServer, terminal: LiveTerminal) {
    let RunningServer {
        port,
        running,
        limits,
        result,
    } = server;

    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    thread::sleep(Duration::from_millis(200));
    assert_eq!(
        limits.terminal_count(),
        1,
        "terminal must still be held at shutdown"
    );
    assert!(
        !terminal.thread.is_finished(),
        "bridge must still be running at shutdown"
    );
    running.store(false, Ordering::SeqCst);
    assert!(result
        .recv_timeout(Duration::from_secs(4))
        .expect("server returned")
        .is_ok());
    join_within(terminal.thread, Duration::from_secs(3));
    drop(terminal.client);

    let _ = client.write_all(
        terminal_request(
            port,
            Some(&cookie(port, &"a".repeat(64))),
            Some(&format!("http://127.0.0.1:{port}")),
        )
        .as_bytes(),
    );
    // Read as bytes: a completed handshake is followed by a binary close frame,
    // which is not UTF-8.
    let mut response = Vec::new();
    let _ = client.read_to_end(&mut response);
    assert!(
        response.is_empty()
            || response.starts_with(b"HTTP/1.1 503")
            || response.starts_with(b"HTTP/1.1 101"),
        "{response:?}"
    );
    assert_eq!(limits.terminal_count(), 0);
}

#[test]
fn a_late_upgrade_after_shutdown_spawns_no_child() {
    if skip_without_loopback("a_late_upgrade_after_shutdown_spawns_no_child") {
        return;
    }
    let (_temp, base) = workspace();
    let server = start_server(base);
    let terminal = attach_live_terminal(&server);
    shut_down_and_assert_slot_freed(server, terminal);
}

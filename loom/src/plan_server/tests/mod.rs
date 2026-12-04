//! The planning server through `start` on real loopback sockets: binding, the gate
//! ([`socket`]) and WebSockets ([`ws`]). [`support`] holds the shared fixtures, which route
//! modules' own tests use too.

use std::net::{IpAddr, Ipv4Addr, TcpListener};

use serial_test::serial;

use super::{start, DEFAULT_PORT};
use support::{bootstrap, get, json_body, options, project, serve, serve_with, skip, status};

mod baseline;
#[cfg(test)]
mod drafts_contract;
#[cfg(test)]
mod drafts_routes;
mod embedded;
#[cfg(test)]
mod hosted_access_contracts;
mod hosted_gate;
#[cfg(test)]
mod hosted_gate_contracts;
#[path = "hosted_reads.rs"]
mod hosted_reads;
mod loading;
mod shutdown_pending;
mod socket;
#[path = "solo_binary.rs"]
mod solo_binary;
pub(crate) mod support;
#[cfg(test)]
mod uploads_authoring;
#[cfg(test)]
mod uploads_contract;
mod ws;

#[test]
fn loopback_bind_is_not_remote() {
    if skip("loopback_bind_is_not_remote") {
        return;
    }
    let project = project();
    let server = serve(&project);
    let port = server.local.port();
    let cookies = bootstrap(&server);
    let response = get(&server, "/api/server", &cookies);
    assert_eq!(status(&response), 200, "{response}");
    let info = json_body(&response);
    assert_eq!(info["remote"], false);
    assert_eq!(info["port"], port);
    server.stop().expect("stop");
}

#[test]
fn a_wildcard_bind_is_remote() {
    if skip("a_wildcard_bind_is_remote") {
        return;
    }
    let project = project();
    let mut opts = options(&project);
    opts.host = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    let Ok(server) = super::start_with_routes(opts, super::routes::all_routes()) else {
        eprintln!("a_wildcard_bind_is_remote: wildcard bind unavailable");
        return;
    };
    assert!(server.ctx.bind().remote);
    let cookies = bootstrap(&server);
    let info = json_body(&get(&server, "/api/server", &cookies));
    assert_eq!(info["remote"], true, "{info}");
    assert_eq!(info["port"], server.local.port());
    server.stop().expect("stop");
}

#[test]
fn port_zero_binds_an_os_port() {
    if skip("port_zero_binds_an_os_port") {
        return;
    }
    let project = project();
    let server = serve(&project);
    assert_ne!(server.local.port(), 0);
    assert_eq!(server.ctx.bind().local, server.local);
    server.stop().expect("stop");
}

#[test]
fn an_explicit_busy_port_is_an_error_naming_the_address() {
    if skip("an_explicit_busy_port_is_an_error_naming_the_address") {
        return;
    }
    let project = project();
    let held = TcpListener::bind("127.0.0.1:0").expect("hold a port");
    let port = held.local_addr().expect("held address").port();
    let mut opts = options(&project);
    opts.port = Some(port);
    let Err(error) = start(opts) else {
        panic!("a busy explicit port must fail without falling back");
    };
    assert!(
        format!("{error:#}").contains(&format!("127.0.0.1:{port}")),
        "{error:#}"
    );
}

#[test]
#[serial]
fn an_omitted_port_walks_past_a_busy_default() {
    if skip("an_omitted_port_walks_past_a_busy_default") {
        return;
    }
    let Ok(held) = TcpListener::bind(("127.0.0.1", DEFAULT_PORT)) else {
        eprintln!("an_omitted_port_walks_past_a_busy_default: {DEFAULT_PORT} is in use elsewhere");
        return;
    };
    let project = project();
    // The probe of the next port and the server's bind are two moments: another process, or
    // a child forked meanwhile (it holds a released descriptor until exec, the last attempt's
    // server's included), can take or free the port between them. An attempt whose outcome
    // contradicts its probe repeats; a walk that skips a free port fails every attempt.
    let next = DEFAULT_PORT + 1;
    let mut outcomes = Vec::new();
    for _ in 0..3 {
        let (next_free, port) = walk_past_the_default(&project);
        if next_free == (port == next) && port > DEFAULT_PORT {
            drop(held);
            return;
        }
        outcomes.push((next_free, port));
    }
    panic!("the walk from {DEFAULT_PORT} contradicted the probe of {next}: {outcomes:?}");
}

/// Whether the port after the default bound just before the server started without a port,
/// and the port the server took.
fn walk_past_the_default(project: &tempfile::TempDir) -> (bool, u16) {
    let next_free = TcpListener::bind(("127.0.0.1", DEFAULT_PORT + 1)).is_ok();
    let mut opts = options(project);
    opts.port = None;
    let server = serve_with(opts);
    let port = server.local.port();
    server.stop().expect("stop");
    (next_free, port)
}

//! `GET /api/statistics` and `GET /api/statistics/plans/<plan_id>`.
//!
//! These span every project on the machine, so unlike the status routes they are not
//! served to an unauthenticated remote reader: a remote bind requires the dashboard
//! cookie. No body or warning names a path.

use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::global_stats::{collect_global_stats, plan_record};
use crate::web_server::access::{AccessPolicy, OriginRequirement};
use crate::web_server::connection::respond;
use crate::web_server::http::RequestHead;

/// The path prefix of the one-plan route.
pub(super) const PLAN_PREFIX: &str = "/api/statistics/plans/";

const JSON: &str = "application/json; charset=utf-8";
const UNAVAILABLE: &str = "statistics unavailable";

/// A refusal: the status and the message of its JSON error body.
type Rejection = (u16, &'static str);

/// Serve the dataset read from `stats_home`, or from the loom user directory.
pub(super) fn serve(
    stream: &mut TcpStream,
    head: &RequestHead,
    stats_home: Option<&Path>,
    policy: &AccessPolicy,
    local: SocketAddr,
) {
    let home = gate(head, policy, local).and_then(|()| resolve(stats_home));
    match home {
        Ok(home) => respond_json(stream, head, &collect_global_stats(&home)),
        Err(rejection) => reject(stream, head, rejection),
    }
}

/// Serve the archived record the path names.
pub(super) fn serve_plan(
    stream: &mut TcpStream,
    head: &RequestHead,
    stats_home: Option<&Path>,
    policy: &AccessPolicy,
    local: SocketAddr,
) {
    let record = gate(head, policy, local)
        .and_then(|()| resolve(stats_home))
        .and_then(|home| {
            head.path
                .strip_prefix(PLAN_PREFIX)
                .and_then(|id| plan_record(&home, id))
                .ok_or((404, "no such plan"))
        });
    match record {
        Ok(record) => respond_json(stream, head, &record),
        Err(rejection) => reject(stream, head, rejection),
    }
}

/// A same-origin (or originless) request that, on a remote bind, carries the cookie.
fn gate(head: &RequestHead, policy: &AccessPolicy, local: SocketAddr) -> Result<(), Rejection> {
    if !policy.origin_allowed(local, head, OriginRequirement::Optional) {
        return Err((403, "origin not allowed"));
    }
    if !policy.authenticated(head.cookie.as_deref()) {
        return Err((
            401,
            "dashboard cookie required: open the tokenized URL printed when the dashboard started",
        ));
    }
    Ok(())
}

fn resolve(stats_home: Option<&Path>) -> Result<PathBuf, Rejection> {
    if let Some(home) = stats_home {
        return Ok(home.to_path_buf());
    }
    crate::user_config::loom_user_dir().map_err(|error| {
        tracing::warn!("dashboard could not resolve the statistics directory: {error:#}");
        (500, UNAVAILABLE)
    })
}

fn respond_json(stream: &mut TcpStream, head: &RequestHead, value: &impl Serialize) {
    match serde_json::to_vec(value) {
        Ok(body) => respond(stream, head, 200, JSON, &body),
        Err(error) => {
            tracing::warn!("dashboard could not encode statistics: {error}");
            reject(stream, head, (500, UNAVAILABLE));
        }
    }
}

fn reject(stream: &mut TcpStream, head: &RequestHead, (status, message): Rejection) {
    let body = serde_json::json!({ "error": message }).to_string();
    respond(stream, head, status, JSON, body.as_bytes());
}

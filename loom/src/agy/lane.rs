//! Native agy worker availability: the lane verdict a stage's licence is checked against.

use super::{find_agy_path, AGY_CLI_MISSING, AGY_NOT_SIGNED_IN};
use crate::agy::home::{login_home, signed_in};
use crate::native_worker::boundary::host_boundary_qualified;

/// Available launch lane for a stage that licenses agy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgyLane {
    Unavailable(String),
    Native,
}

impl Default for AgyLane {
    fn default() -> Self {
        Self::Unavailable(String::new())
    }
}

/// Verdict from the three checks, in order: the CLI, the host boundary, the login.
pub(super) fn lane_from(cli_found: bool, host: Result<(), String>, signed_in: bool) -> AgyLane {
    if !cli_found {
        return AgyLane::Unavailable(AGY_CLI_MISSING.into());
    }
    if let Err(reason) = host {
        return AgyLane::Unavailable(reason);
    }
    if !signed_in {
        return AgyLane::Unavailable(AGY_NOT_SIGNED_IN.into());
    }
    AgyLane::Native
}

/// The agy lane verdict. Starts no agy process; the host qualification is cached
/// by the boundary and the sign-in check is a static file check.
pub fn agy_lane() -> AgyLane {
    let cli_found = find_agy_path().is_ok();
    if !cli_found {
        return lane_from(false, Ok(()), false);
    }
    let host = host_boundary_qualified();
    if host.is_err() {
        return lane_from(true, host, false);
    }
    let signed = login_home().is_ok_and(|home| signed_in(&home));
    lane_from(true, Ok(()), signed)
}

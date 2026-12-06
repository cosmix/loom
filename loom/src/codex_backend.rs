//! Native Codex worker availability.

use super::{find_codex_path, CODEX_CLI_MISSING};

/// Available launch lane for a stage that licenses Codex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodexLane {
    Unavailable(String),
    Native,
}

impl Default for CodexLane {
    fn default() -> Self {
        Self::Unavailable(String::new())
    }
}

pub(super) fn lane_from(cli_found: bool, qualified: bool) -> CodexLane {
    if !cli_found {
        CodexLane::Unavailable(CODEX_CLI_MISSING.into())
    } else if qualified {
        CodexLane::Native
    } else {
        CodexLane::Unavailable("native worker boundary is unqualified".into())
    }
}

/// Check the native worker boundary only when the Codex CLI is installed.
pub fn codex_lane() -> CodexLane {
    let cli_found = find_codex_path().is_ok();
    let qualification = cli_found.then(crate::native_worker::boundary::native_backend_qualified);
    match qualification {
        Some(Err(reason)) => CodexLane::Unavailable(reason),
        other => lane_from(cli_found, other.is_some()),
    }
}

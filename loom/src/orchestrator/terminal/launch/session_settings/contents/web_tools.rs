//! The plan's web tool opt-ins, turned into capsule permission rules.
//!
//! `WebFetch` and `WebSearch` run in the Claude Code process, outside the Bash
//! sandbox, so a capsule denies both unless the stage's network section opts
//! in (`NetworkConfig::web_tools`).

use crate::plan::schema::NetworkConfig;

/// The capsule permission rules a stage's `web_tools` opt-ins grant.
///
/// When `fetch_rules` is non-empty the capsule carries no bare `WebFetch`
/// deny: permission rules are evaluated deny first, so that deny would shadow
/// every domain allow. The residual is that a `WebFetch` to an unlisted host
/// has no allow rule and falls to the stage's permission mode; no hook guards
/// `WebFetch`.
pub(super) struct WebOptIns {
    /// One `WebFetch(domain:<host>)` allow rule per valid opt-in host that
    /// the same section's domain grant covers.
    pub fetch_rules: Vec<String>,
    /// Whether the stage opted in to `WebSearch`.
    pub search: bool,
}

/// The opt-ins of `network`. A malformed or uncovered entry yields nothing
/// here; `NetworkConfig::web_tool_errors` reports it at plan validation.
pub(super) fn web_opt_ins(network: &NetworkConfig) -> WebOptIns {
    WebOptIns {
        fetch_rules: network
            .web_fetch_hosts()
            .into_iter()
            .map(|host| format!("WebFetch(domain:{host})"))
            .collect(),
        search: network.web_search_enabled(),
    }
}

//! Provider observations and session discovery shared by live and offline consumers.
pub(crate) mod claude;
#[cfg(test)]
mod claude_contract_tests;
pub(crate) mod claude_sidecar;
#[cfg(test)]
mod claude_sidecar_tests;
pub(crate) mod codex_discovery;
pub(crate) mod ledger;
pub mod resolve;
pub mod sessions;
pub(crate) const SYNTHETIC_MODEL: &str = "<synthetic>";

/// Only a strictly later observation replaces the selected one.
pub(crate) fn supersedes<T: Ord>(current: T, incoming: T) -> bool {
    incoming > current
}

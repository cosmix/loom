//! Subagent sessions of an agy worker (NS5, NS7, NS8, NS9).
use super::Action;
use serde_json::Value;

#[derive(Debug, Default)]
pub(super) struct Children {}

impl Children {
    /// Actions for one notification. `parent`: the worker's session id, empty
    /// before `session/new` answered; `turn`: the oldest outstanding prompt's turn id, and
    /// whether usage snapshots of that turn are journaled already (the worker's own
    /// per-call rows of the turn then count nothing);
    /// `lane`: the worker's (model, effort), written on its per-call `Usage` events.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn on_notification(
        &mut self,
        parent: &str,
        turn: Option<(&str, bool)>,
        lane: (&str, &str),
        method: &str,
        params: &Value,
        classify: fn(Option<&str>, &str) -> bool,
    ) -> Vec<Action> {
        let _ = (parent, turn, lane, method, params, classify);
        Vec::new()
    }
    /// Per-call usage of the worker's own session was persisted for `turn`: its usage
    /// snapshots (`acp/prompts.rs`) and its answer's figure (`acp/answers.rs`) count nothing.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn own_calls_counted(&self, turn: &str) -> bool {
        let _ = turn;
        false
    }
    /// Live children whose `subagent_update` advertised `capabilities.cancel`.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn cancellable_live(&self) -> Vec<String> {
        Vec::new()
    }
}

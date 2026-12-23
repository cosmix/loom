//! Subagent threads of a Codex worker (NS5, NS8, NS9).
use super::Action;
use serde_json::Value;

pub const MAX_CHILD_ID_BYTES: usize = 128;
pub const MAX_CHILD_TITLE_BYTES: usize = 120;

/// `raw` when it can name a child: 1 to 128 bytes of ASCII letters, digits
/// and `-_.:`. Never cut: a cut id names another thread. Real.
pub fn child_id(raw: &str) -> Option<String> {
    let valid = !raw.is_empty()
        && raw.len() <= MAX_CHILD_ID_BYTES
        && raw
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte));
    valid.then(|| raw.to_owned())
}

/// `raw` without control characters, trimmed, cut to 120 bytes at a char
/// boundary; `None` when empty. Real.
pub fn child_title(raw: &str) -> Option<String> {
    let clean: String = raw.chars().filter(|ch| !ch.is_control()).collect();
    let mut title = clean.trim().to_owned();
    title.truncate(title.floor_char_boundary(MAX_CHILD_TITLE_BYTES));
    let title = title.trim_end().to_owned();
    (!title.is_empty()).then_some(title)
}

#[derive(Debug, Default)]
pub(super) struct Children {}

impl Children {
    /// Actions for a notification naming a thread other than `parent`;
    /// `None` hands it to the reducer's own arms.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn on_notification(
        &mut self,
        parent: Option<&str>,
        method: &str,
        params: &Value,
        classify: fn(Option<&str>, &str) -> bool,
    ) -> Option<Vec<Action>> {
        let _ = (parent, method, params, classify);
        None
    }
    /// (thread id, turn id) of every child turn running now.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn live_turns(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

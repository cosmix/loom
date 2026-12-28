//! The built-in guards by name.

use super::verdict::GuardFn;
use super::{discipline, files, finish, git, isolation, relay, tools};

pub(crate) mod interest;

/// What a guard does with a payload it cannot read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnBadPayload {
    Block,
    Allow,
}

/// One built-in guard.
pub(crate) struct Guard {
    pub name: &'static str,
    pub check: GuardFn,
    pub on_bad_payload: OnBadPayload,
    /// Variables that must all be set non-empty for the guard to run at all;
    /// without them it allows before reading the payload.
    pub requires_env: &'static [&'static str],
}

static GROUPS: [&[Guard]; 7] = [
    git::GUARDS,
    isolation::GUARDS,
    relay::GUARDS,
    finish::GUARDS,
    discipline::GUARDS,
    tools::GUARDS,
    files::GUARDS,
];

/// Guards that read tools besides Bash, by name; every other guard sees
/// Bash calls only and allows the rest unread.
static TOOL_SCOPES: &[(&str, &[&str])] = &[
    (tools::graph_answer::NAME, tools::graph_answer::TOOLS),
    (files::sensitive::NAME, files::sensitive::TOOLS),
];

impl Guard {
    /// Whether the guard judges calls of `tool`.
    pub(crate) fn handles(&self, tool: &str) -> bool {
        TOOL_SCOPES
            .iter()
            .find(|(name, _)| *name == self.name)
            .map_or(&["Bash"][..], |(_, tools)| tools)
            .contains(&tool)
    }
}

/// The guard named `name`.
pub(crate) fn find(name: &str) -> Option<&'static Guard> {
    GROUPS
        .iter()
        .flat_map(|group| group.iter())
        .find(|guard| guard.name == name)
}

/// Every registered guard name.
#[cfg(test)]
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    GROUPS
        .iter()
        .flat_map(|group| group.iter())
        .map(|guard| guard.name)
}

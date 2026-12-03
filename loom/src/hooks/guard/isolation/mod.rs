//! Guards that keep a session inside its worktree.

pub(crate) mod worktree_isolation;

use super::registry::{Guard, OnBadPayload};

pub(crate) const GUARDS: &[Guard] = &[Guard {
    name: "worktree-isolation",
    check: worktree_isolation::check,
    on_bad_payload: OnBadPayload::Block,
    requires_env: &[],
}];

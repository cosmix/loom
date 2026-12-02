//! Guards over loom commands that relay to the daemon.

use super::registry::{Guard, OnBadPayload};

pub(crate) mod control_subagents;
pub(crate) mod relay_guard;

pub(crate) const GUARDS: &[Guard] = &[
    Guard {
        name: "loom-relay-guard",
        check: relay_guard::check,
        on_bad_payload: OnBadPayload::Block,
        requires_env: &["LOOM_SESSION_ID", "LOOM_SCRATCH_DIR"],
    },
    Guard {
        name: "loom-control-subagents",
        check: control_subagents::check,
        on_bad_payload: OnBadPayload::Block,
        requires_env: &["LOOM_STAGE_ID", "LOOM_SESSION_ID"],
    },
];

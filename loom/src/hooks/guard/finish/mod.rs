//! Guards over how a session finishes its stage.

use super::registry::{Guard, OnBadPayload};

pub(crate) mod control_complete;
pub(crate) mod heartbeat;

pub(crate) const GUARDS: &[Guard] = &[Guard {
    name: "loom-control-complete",
    check: control_complete::check,
    on_bad_payload: OnBadPayload::Block,
    requires_env: &["LOOM_STAGE_ID", "LOOM_SESSION_ID"],
}];

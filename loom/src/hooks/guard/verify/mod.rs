//! Guards over verification commands.

pub(crate) mod matchers;
pub(crate) mod subagent_verify;

use super::registry::{Guard, OnBadPayload};

pub(crate) const GUARDS: &[Guard] = &[Guard {
    name: "subagent-verify-guard",
    check: subagent_verify::check,
    on_bad_payload: OnBadPayload::Allow,
    requires_env: &[],
}];

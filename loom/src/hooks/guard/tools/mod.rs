//! Guards over tool choice.

use super::registry::{Guard, OnBadPayload};

pub(crate) mod modern_tools;

pub(crate) const GUARDS: &[Guard] = &[Guard {
    name: "prefer-modern-tools",
    check: modern_tools::check,
    on_bad_payload: OnBadPayload::Allow,
    requires_env: &[],
}];

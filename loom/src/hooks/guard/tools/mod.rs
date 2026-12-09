//! Guards over tool choice.

use super::registry::{Guard, OnBadPayload};

pub(crate) mod graph_answer;
pub(crate) mod modern_tools;

pub(crate) const GUARDS: &[Guard] = &[
    Guard {
        name: "prefer-modern-tools",
        check: modern_tools::check,
        on_bad_payload: OnBadPayload::Allow,
        requires_env: &[],
    },
    Guard {
        name: graph_answer::NAME,
        check: graph_answer::check,
        on_bad_payload: OnBadPayload::Allow,
        requires_env: &[],
    },
];

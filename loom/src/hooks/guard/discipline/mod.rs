//! Guards over agent working discipline.

pub(crate) mod poll_guard;
pub(crate) mod progress;
pub(crate) mod read_discipline;

use super::registry::{Guard, OnBadPayload};

pub(crate) const GUARDS: &[Guard] = &[Guard {
    name: "poll-guard",
    check: poll_guard::check,
    on_bad_payload: OnBadPayload::Allow,
    requires_env: &[],
}];

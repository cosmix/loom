//! Guards over which files a tool call opens.

use super::registry::{Guard, OnBadPayload};

mod control;
pub(crate) mod sensitive;

pub(crate) const GUARDS: &[Guard] = &[Guard {
    name: sensitive::NAME,
    check: sensitive::check,
    on_bad_payload: OnBadPayload::Block,
    requires_env: &[],
}];

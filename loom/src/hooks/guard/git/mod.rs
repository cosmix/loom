//! Guards over git commands.

use super::registry::{Guard, OnBadPayload};

pub(crate) mod commit_filter;
pub(crate) mod git_add;
#[cfg(test)]
mod git_add_tests;

#[rustfmt::skip]
pub(crate) const GUARDS: &[Guard] = &[
    Guard { name: "git-add-guard", check: git_add::check, on_bad_payload: OnBadPayload::Block, requires_env: &[] },
    Guard { name: "commit-filter", check: commit_filter::check, on_bad_payload: OnBadPayload::Block, requires_env: &[] },
];

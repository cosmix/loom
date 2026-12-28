//! The built-in PreToolUse guards behind `loom hook run <name>`.
//!
//! Each group directory registers its guards in a `GUARDS` table
//! (`registry`); `entry` reads the payload, runs the named guard and
//! turns its `verdict::Verdict` into an exit code and output.

mod agy;
mod block_ledger;
pub(crate) mod context;
pub(crate) mod control;
mod deadline;
pub(crate) mod entry;
mod identity;
mod payload;
pub(crate) mod registry;
pub(crate) mod session_ledger;
pub(crate) mod stage_file;
pub(crate) mod verdict;

pub(crate) mod discipline;
pub(crate) mod files;
pub(crate) mod finish;
pub(crate) mod git;
pub(crate) mod isolation;
pub(crate) mod paths;
pub(crate) mod relay;
pub(crate) mod tools;

#[cfg(test)]
mod tests;

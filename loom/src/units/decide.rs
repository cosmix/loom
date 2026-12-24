//! The scheduler's decisions as pure functions over a queue (common.md DP1 to DP9).

pub mod checks;
pub mod ends;
pub mod fill;
pub mod ready;
pub mod reviews;

#[cfg(test)]
mod effort_tests;
#[cfg(test)]
mod ladder_contract_tests;

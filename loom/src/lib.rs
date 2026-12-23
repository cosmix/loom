#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

pub mod agent_state;
pub mod agy;
pub mod assets;
pub mod claude;
pub mod cli;
pub mod codex;
pub mod commands;
pub mod completions;
pub mod context;
pub mod daemon;
pub mod fs;
pub mod git;
mod global_stats;
pub mod handoff;
pub mod hooks;
pub mod host_verify;
pub mod language;
pub mod map;
pub mod models;
pub mod native_worker;
pub mod orchestrator;
pub(crate) mod os_confine;
pub mod parser;
pub mod plan;
pub mod plan_check;
pub mod plan_server;
pub mod plan_session;
mod plan_stats;
pub mod planning;
pub mod pressure;
pub mod process;
pub mod provider_data;
pub mod quota;
pub mod relay;
pub mod remote_control;
pub mod sandbox;
pub mod skills;
pub mod stage_cache;
pub mod stage_service;
pub mod stage_state;
pub mod status;
pub mod subagent_lifecycle;
pub mod telemetry;
pub mod testrun;
pub mod tokens;
pub mod unit_claims;
pub mod units;
pub mod update_check;
pub mod user_config;
pub mod utils;
pub mod validation;
pub mod verify;
pub mod version;
pub mod web_server;
pub mod yaml;

#[cfg(test)]
#[path = "../tests/test_support/git_repo.rs"]
pub(crate) mod test_git;

#[cfg(test)]
pub(crate) mod test_cache_env;

#[cfg(test)]
pub(crate) mod test_private_dirs;

#[cfg(test)]
pub(crate) mod test_stand_in;

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "native_worker/testkit/seed.rs"]
pub(crate) mod test_native_seed;

/// ASCII art logo for loom CLI
pub const LOGO: &str = "   ╷
   │  ┌─┐┌─┐┌┬┐
   │  │ ││ ││││
   ┴─┘└─┘└─┘┴ ┴";

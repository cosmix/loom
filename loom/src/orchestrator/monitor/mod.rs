//! Monitor module for the loom orchestrator
//!
//! Polls `.loom/work/` state files to detect stage completion, context exhaustion,
//! and session crashes. Enables event-driven orchestration without tight coupling.
//!
//! ## Heartbeat Protocol
//!
//! Sessions write heartbeat files to `.loom/work/heartbeat/<stage-id>.json` via hooks.
//! The monitor polls these files to detect:
//! - Crashed sessions (PID dead)
//! - Hung sessions (PID alive but no heartbeat update for threshold duration)

mod budget_latch;
mod ceiling;
pub(crate) mod completion_blockers;
mod config;
mod context;
pub mod core;
mod crash_redelivery;
pub(crate) mod detection;
pub mod events;
pub(crate) mod foreground;
mod foreground_progress;
pub(crate) mod handlers;
mod handoff_watch;
pub(crate) use handoff_watch::filed_ceiling_handoff;
pub mod heartbeat;
mod heartbeat_store;
pub(crate) mod hung_latch;
mod input_wait;
mod judge_watchdog;
pub(crate) mod never_worked;
pub(crate) mod parked;
pub(crate) mod progress;
mod review_churn_watch;
mod running_command;
mod session_events;
pub(crate) mod stall_line;

#[cfg(test)]
mod tests;

pub use config::MonitorConfig;
pub use context::{context_health, ContextHealth};
pub use core::Monitor;
pub use events::MonitorEvent;
pub use heartbeat::{
    heartbeat_path, read_heartbeat, remove_heartbeat, stage_context_tokens, write_heartbeat,
    Heartbeat, HeartbeatStatus, HeartbeatWatcher, DEFAULT_HEARTBEAT_POLL_SECS,
    DEFAULT_HUNG_TIMEOUT_SECS,
};

//! `loom subagents` - inspect subagents or wait once for exact owned workers.
//!
//! Claude Code appends every subagent's turn-by-turn transcript to its own
//! JSONL file under `~/.claude/projects/<slug>/<session-uuid>/subagents/`,
//! in real time, with zero cooperation required from the subagent. That
//! matters because subagents routinely finish their work, write their final
//! report, and never deliver a task notification back to the orchestrator --
//! which then waits indefinitely. Reading the transcript directly tells us
//! whether a subagent is generating, waiting on a tool, or already done, and
//! recovers its final report text even when the harness never delivered it.
//!
//! `list` and `harvest` are read-only diagnostics. `watch` writes only its
//! bounded ownership lease under the system scratch directory (`TMPDIR`),
//! never the Loom state directory or a transcript.

mod classify;
mod fix_lane;
mod metrics;
mod native_args;
#[cfg(test)]
mod native_cli_fix_lane_contract_tests;
#[cfg(test)]
mod native_cli_tests;
mod native_control;
mod native_hidden;
#[cfg(test)]
mod native_provider_contract_tests;
mod native_start;
mod native_view;
mod probe;
mod render;
mod summary;
mod table;
mod wait;

// `commands::hook::review_harvest` reads a reviewer's final text with the same
// transcript-entry rules `classify` applies.
pub(crate) use classify::{is_assistant, text_blocks};

use std::path::PathBuf;

use anyhow::Result;
use clap::Subcommand;

/// Arguments for `loom subagents`. Lives here (rather than in the CLI enum)
/// so the command owns its own surface -- the same reasoning `loom map`
/// documents for `MapArgs`.
#[derive(Debug, clap::Args)]
pub struct SubagentsArgs {
    #[command(subcommand)]
    pub command: SubagentsCommand,
}

#[derive(Debug, Subcommand)]
pub enum SubagentsCommand {
    /// List every subagent transcript found, with its liveness state
    List {
        /// Session UUID to inspect (defaults to the most recently active
        /// session under this working directory's project slug)
        #[arg(long)]
        session: Option<String>,

        /// Explicit transcript directory, bypassing session/slug resolution
        #[arg(long)]
        dir: Option<PathBuf>,

        /// Emit machine-readable JSON instead of a table
        #[arg(long)]
        json: bool,

        /// Seconds a text-only, no-tool-use last entry must sit idle before
        /// it is trusted as `done` rather than mid-turn (see the `done`
        /// debounce note in `classify`)
        #[arg(long, default_value_t = classify::DEFAULT_DONE_DEBOUNCE_SECS)]
        debounce: u64,
    },

    /// Print the final report text of every subagent whose turn has ended
    Harvest {
        /// Only harvest this agent ID
        #[arg(long)]
        id: Option<String>,

        /// Session UUID to inspect (defaults to the most recently active
        /// session under this working directory's project slug)
        #[arg(long)]
        session: Option<String>,

        /// Explicit transcript directory, bypassing session/slug resolution
        #[arg(long)]
        dir: Option<PathBuf>,

        /// Seconds a text-only, no-tool-use last entry must sit idle before
        /// it is trusted as `done` rather than mid-turn (see the `done`
        /// debounce note in `classify`)
        #[arg(long, default_value_t = classify::DEFAULT_DONE_DEBOUNCE_SECS)]
        debounce: u64,
    },

    /// Wait once for an explicit set of owned workers to reach terminal state.
    ///
    /// Runs only inside a loom stage: requires `LOOM_STAGE_ID`, `LOOM_SESSION_ID`,
    /// and `LOOM_WORK_DIR`, and exits 5 without them.
    Watch {
        /// Worker to wait on, `claude:<agent-id>`, `codex:<unit-id>` or `agy:<unit-id>`; repeat for each
        #[arg(long = "worker")]
        workers: Vec<String>,

        /// Claude parent session UUID, only to disambiguate; never the Loom session ID
        #[arg(long)]
        session: Option<String>,

        /// Seconds until the wait deadline (exit 2); a deadline is not proof a worker died
        #[arg(long, default_value_t = 300)]
        timeout: u64,

        /// Seconds without progress before a bound worker counts as hung (exit 6);
        /// default: the stage's subagent_timeout_secs, else 600
        #[arg(long = "stall-secs")]
        stall_secs: Option<u64>,

        /// Emit one JSON object per wait event
        #[arg(long)]
        json: bool,

        /// Wait on the stage unit queue.
        #[arg(long, conflicts_with_all = ["workers", "session", "stall_secs", "dir"])]
        queue: bool,

        /// Removed legacy transcript-directory form; retained only for migration errors
        #[arg(long, hide = true)]
        dir: Option<PathBuf>,
    },

    /// Probe whether a native provider reports its subagents.
    Probe {
        /// codex or agy
        #[arg(long, value_parser = ["codex", "agy"])]
        provider: String,
    },

    /// Run one native worker; the daemon starts it, never a session
    #[command(hide = true)]
    Supervise {
        #[arg(long)]
        dir: PathBuf,
    },

    /// Run a program inside the worker boundary behind the loopback proxy bridge
    #[command(hide = true)]
    WorkerExec {
        #[arg(long)]
        proxy_socket: PathBuf,
        /// macOS: the prebound loopback listener the supervisor hands down
        #[arg(long, requires = "control_fd")]
        listener_fd: Option<i32>,
        /// macOS: the bridge's end of the supervisor's control channel
        #[arg(long, requires = "listener_fd")]
        control_fd: Option<i32>,
        #[arg(last = true, required = true)]
        command: Vec<std::ffi::OsString>,
    },
    /// Start a native worker from a stage session: `--provider codex|agy`, then address it as
    /// `codex:<unit-id>` or `agy:<unit-id>`.
    Start(native_args::StartArgs),
    /// Send text to a native worker (`codex:<unit-id>` or `agy:<unit-id>`).
    Message(native_args::MessageArgs),
    /// Request cancellation of a native worker (`codex:<unit-id>` or `agy:<unit-id>`).
    Cancel(native_args::CancelArgs),
    /// Release ownership after a native worker is proven stopped.
    Release(native_args::ReleaseArgs),
    /// Show the recorded state of a native worker (`codex:<unit-id>` or `agy:<unit-id>`).
    Status(native_args::StatusArgs),
    /// Print the stored report of a native worker (`codex:<unit-id>` or `agy:<unit-id>`).
    Result(native_args::ResultArgs),
}

/// Dispatch to the requested diagnostic or bounded wait.
pub fn execute(args: SubagentsArgs) -> Result<()> {
    match args.command {
        SubagentsCommand::List {
            session,
            dir,
            json,
            debounce,
        } => render::list(session, dir, json, debounce),
        SubagentsCommand::Harvest {
            id,
            session,
            dir,
            debounce,
        } => render::harvest(id, session, dir, debounce),
        SubagentsCommand::Watch {
            workers,
            session,
            timeout,
            stall_secs,
            json,
            queue,
            dir,
        } => wait::run(wait::WatchRequest {
            workers,
            session,
            timeout_secs: timeout,
            stall_secs,
            json,
            legacy_dir: dir,
            queue,
        }),
        SubagentsCommand::Probe { provider } => finish(probe::run(&provider)?),
        SubagentsCommand::Supervise { dir } => native_hidden::supervise(dir),
        SubagentsCommand::WorkerExec {
            proxy_socket,
            listener_fd,
            control_fd,
            command,
        } => worker_exec(proxy_socket, listener_fd, control_fd, command),
        SubagentsCommand::Start(args) => finish(native_start::run_start(args)?),
        SubagentsCommand::Message(args) => finish(native_start::run_message(args)?),
        SubagentsCommand::Cancel(args) => finish(native_control::run_cancel(args)?),
        SubagentsCommand::Release(args) => finish(native_control::run_release(args)?),
        SubagentsCommand::Status(args) => finish(native_view::run_status(args)?),
        SubagentsCommand::Result(args) => finish(native_view::run_result(args)?),
    }
}

/// The macOS flags pair up: clap requires `control_fd` with `listener_fd`.
fn worker_exec(
    proxy_socket: PathBuf,
    listener_fd: Option<i32>,
    control_fd: Option<i32>,
    command: Vec<std::ffi::OsString>,
) -> Result<()> {
    let inherited = listener_fd
        .zip(control_fd)
        .map(|(listener, control)| crate::native_worker::bridge::Inherited { listener, control });
    native_hidden::worker_exec(proxy_socket, inherited, command)
}

fn finish(code: i32) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        std::process::exit(code)
    }
}

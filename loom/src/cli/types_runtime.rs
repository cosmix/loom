//! Arguments for `init`, `run`, `status`, `handoff`, `clean`, and `completions`.

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;

use clap::Args;

use crate::cli::types_help::positive_usize;
use crate::validation::clap_id_validator;

#[derive(Args)]
pub struct InitArgs {
    /// Path to the plan file
    pub plan_path: String,

    /// Clean up stale resources before initialization
    /// (removes old .loom/work/, prunes worktrees, kills orphaned sessions)
    #[arg(long)]
    pub clean: bool,

    /// Skip the automatic workspace repair pass
    #[arg(long)]
    pub no_repair: bool,
}

#[derive(Args)]
pub struct HandoffArgs {
    /// Stage ID (auto-detected from LOOM_STAGE_ID env var if not provided)
    #[arg(long, value_parser = clap_id_validator)]
    pub stage: Option<String>,

    /// Session ID (auto-detected from LOOM_SESSION_ID env var if not provided)
    #[arg(long)]
    pub session: Option<String>,

    /// Trigger type (e.g., precompact, session_end, manual)
    #[arg(long, default_value = "manual")]
    pub trigger: String,

    /// Optional message to include in the handoff
    #[arg(long)]
    pub message: Option<String>,
}

#[derive(Args)]
pub struct CleanArgs {
    /// Remove all loom resources
    #[arg(long)]
    pub all: bool,

    /// Remove only worktrees and their branches
    #[arg(long)]
    pub worktrees: bool,

    /// Kill only loom sessions
    #[arg(long)]
    pub sessions: bool,

    /// Remove only .loom/work/ state directory
    #[arg(long)]
    pub state: bool,
}

#[derive(Args)]
pub struct RunArgs {
    /// Enable manual approval for each stage
    #[arg(short, long)]
    pub manual: bool,

    /// Maximum concurrent stage sessions (overrides ceilings.max_parallel, default 6)
    #[arg(short = 'p', long, value_parser = positive_usize)]
    pub max_parallel: Option<usize>,

    /// Run orchestrator in foreground (not recommended)
    #[arg(long)]
    pub foreground: bool,

    /// Watch mode: continuously spawn ready stages until all are terminal
    #[arg(short, long, requires = "foreground")]
    pub watch: bool,

    /// Disable auto-merge of completed stages (merge is enabled by default)
    #[arg(long)]
    pub no_merge: bool,

    /// Start although a stage sets `allow_all_unix_sockets`; required on every such run
    #[arg(long)]
    pub accept_unix_socket_risk: bool,

    /// Internal: serve as the daemon for this absolute state directory
    #[arg(long, hide = true, conflicts_with = "foreground")]
    pub daemon_child: Option<PathBuf>,
}

/// Dashboard-only options of `loom status`.
#[derive(Args)]
pub struct StatusWebArgs {
    /// Serve the live dashboard (omit PORT to find a port from 7373; 0 picks a free port).
    /// Binds 127.0.0.1 unless --host names a different address.
    #[arg(
        long,
        value_name = "PORT",
        num_args = 0..=1,
        conflicts_with_all = ["live", "compact", "verbose"]
    )]
    pub web: Option<Option<u16>>,
    /// Let the dashboard open live stage terminals. Prints a tokenized URL.
    #[arg(long, requires = "web")]
    pub terminals: bool,
    /// Bind the dashboard to this address instead of 127.0.0.1: an IPv4/IPv6
    /// literal, or the exact alias `localhost`. Binding off loopback serves
    /// plain, unencrypted HTTP and requires the printed token cookie on
    /// every route.
    #[arg(long, requires = "web", value_parser = parse_web_host)]
    pub host: Option<IpAddr>,
}

impl StatusWebArgs {
    /// The bind host to serve on: `--host`, or the loopback default.
    pub fn resolved_host(&self) -> IpAddr {
        self.host.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
    }
}

/// Parse `--host`: an IPv4/IPv6 literal, or the exact alias `localhost`.
///
/// Rejects DNS names, whitespace, URLs, and any authority carrying a port -
/// `--web` already owns the port - so a malformed value fails at parse time
/// rather than resolving to something the operator did not ask for.
pub(in crate::cli) fn parse_web_host(raw: &str) -> Result<IpAddr, String> {
    if raw == "localhost" {
        return Ok(IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
    raw.parse::<IpAddr>()
        .map_err(|_| format!("{raw:?} is not an IP literal or \"localhost\""))
}

#[derive(Args)]
pub struct StatusArgs {
    /// Live mode: subscribe to daemon for real-time updates
    #[arg(short, long)]
    pub live: bool,

    /// Compact mode: single-line output for scripting
    #[arg(short, long)]
    pub compact: bool,

    /// Verbose mode: show detailed failure information
    #[arg(short, long)]
    pub verbose: bool,

    #[command(flatten)]
    pub web_args: StatusWebArgs,
}

#[derive(Args)]
pub struct CompletionsArgs {
    /// Shell to generate completions for (bash, zsh, fish).
    /// Auto-detected from $SHELL when using --install without specifying a shell.
    pub shell: Option<String>,

    /// Install completions to the appropriate system location
    #[arg(long)]
    pub install: bool,
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::super::{Cli, Commands};

    #[test]
    fn parsed_run_and_status_keep_their_runtime_fields() {
        let run = Cli::try_parse_from(["loom", "run", "--foreground", "--watch"])
            .unwrap()
            .command;
        let Commands::Run(args) = run else {
            panic!("run routed to another command");
        };
        assert!(args.foreground && args.watch);

        let status = Cli::try_parse_from(["loom", "status", "--compact"])
            .unwrap()
            .command;
        let Commands::Status(args) = status else {
            panic!("status routed to another command");
        };
        assert!(args.compact);
    }
}

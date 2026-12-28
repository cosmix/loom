//! Operational CLI command types: plans, sessions, worktrees, and the
//! deterministic context/hook entry points.
//!
//! Split out of `types.rs` for the same reason as `types_memory.rs` and
//! `types_stage.rs`: the top-level `Commands` enum is large enough on its own,
//! and every new subcommand family that lands beside it costs the file lines it
//! does not have. `types.rs` re-exports everything here, so callers keep naming
//! a single `cli::types` surface.

use std::net::IpAddr;

use super::types::parse_web_host;
use crate::commands::hook::agy::AgyHookEvent;
use crate::validation::clap_id_validator;
use clap::{Args, Subcommand, ValueEnum};

/// Bare `loom plan`: serve the planning app for the project in the current directory.
#[derive(Args, Debug, Clone)]
pub struct PlanServeArgs {
    /// Port to bind (default: 7272, or the next free port after it; 0 picks a free port)
    #[arg(long)]
    pub port: Option<u16>,

    /// Address to bind: an IPv4/IPv6 literal or `localhost`. Binding off loopback serves
    /// plain HTTP and prints a warning
    #[arg(long, value_parser = parse_web_host)]
    pub host: Option<IpAddr>,

    /// Print the URL without opening a browser
    #[arg(long)]
    pub no_open: bool,

    /// Serve a hosted planner
    #[arg(long)]
    pub hosted: bool,

    /// Public URL people use to reach the planner
    #[arg(long, value_name = "URL", requires = "hosted")]
    pub public_url: Option<String>,

    /// Sign-in provider
    #[arg(
        long,
        value_name = "KIND",
        requires = "hosted",
        value_parser = [
            "pomerium",
            "entra-app-proxy",
            "authelia",
            "traefik-forward-auth",
            "oauth2-proxy",
        ],
    )]
    pub provider: Option<String>,

    /// Trust identity headers from this IP address or CIDR range (repeatable)
    #[arg(
        long = "trusted-proxy",
        value_name = "ADDR-OR-RANGE",
        requires = "hosted"
    )]
    pub trusted_proxy: Vec<String>,

    /// URL to open when a person signs out
    #[arg(long, value_name = "URL", requires = "hosted")]
    pub sign_out_url: Option<String>,
}

#[derive(Subcommand)]
pub enum PlanCommands {
    /// The hook entry Claude Code runs for planning sessions; not user-facing.
    #[command(hide = true)]
    Hook {
        event: String,
        #[arg(long)]
        session_dir: std::path::PathBuf,
    },

    /// Verify a plan file without side effects (no .loom/work/, no git repo required)
    Verify {
        /// Path to the plan file to validate
        path: std::path::PathBuf,

        /// Promote warnings to errors
        #[arg(long)]
        strict: bool,

        /// Machine-readable JSON output (suppresses human text)
        #[arg(long)]
        json: bool,

        /// Disable ANSI color codes
        #[arg(long)]
        no_color: bool,

        /// Run every criterion against a checkout of HEAD under the stage's confinement;
        /// environment failures and timeouts are errors, an empty test selection is a note
        #[arg(long)]
        dry_run: bool,
    },

    /// Print the project checklist and every document convention problem under doc/
    Check {
        /// Machine-readable JSON output
        #[arg(long)]
        json: bool,
    },

    /// List the documents that depend on a planning document or one of its headings
    Refs {
        /// Repo-relative path, optionally with #<anchor>
        target: String,
        /// Machine-readable JSON output
        #[arg(long)]
        json: bool,
    },

    /// Seal, brief, report and release plan and spec summaries (no server needed)
    Summary {
        #[command(subcommand)]
        command: SummaryCommands,
    },

    /// Settle and add the entries of a feature's findings ledger
    Findings {
        #[command(subcommand)]
        command: FindingsCommands,
    },
}

/// `loom plan findings <subcommand>`.
#[derive(Subcommand)]
pub enum FindingsCommands {
    /// Reopen, drop or close findings; an unknown id writes nothing
    Set {
        /// The feature whose ledger holds the findings
        #[arg(long)]
        feature: String,

        /// Finding ids, for example F-1,F-2
        #[arg(long, value_delimiter = ',', required = true)]
        ids: Vec<String>,

        /// The new status
        #[arg(long, value_enum)]
        status: FindingStatusArg,

        /// Why; required for closed, optional for dropped
        #[arg(long)]
        reason: Option<String>,
    },

    /// Add an open finding and print its id
    Add {
        /// The feature whose ledger takes the finding
        #[arg(long)]
        feature: String,

        /// What was found
        #[arg(long)]
        text: String,

        /// Where it is: a repository-relative path, with an optional :line
        #[arg(long = "where")]
        where_: Option<String>,

        /// How much it matters
        #[arg(long, value_enum, default_value = "normal")]
        importance: ImportanceArg,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FindingStatusArg {
    Open,
    Dropped,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ImportanceArg {
    High,
    Normal,
    Low,
}

/// `loom plan summary <subcommand>`.
#[derive(Subcommand)]
pub enum SummaryCommands {
    /// Validate the draft of a summary and write it into the store
    Seal {
        /// Summary id, for example `planner-ui/product/section_01`.
        /// Shapes: `overview/<feature>/product`, `<feature>/product/section_NN` or `plans/<slug>`.
        id: String,

        /// Seal a summary another session or a terminal claimed; only applies from a terminal,
        /// never inside a planning session
        #[arg(long)]
        force: bool,
    },

    /// Claim summaries and print the brief for rebuilding them
    Brief {
        /// Summary ids to claim and brief
        #[arg(required = true)]
        ids: Vec<String>,

        /// Note to show beside the sentence it names, or at the top
        #[arg(long)]
        note: Option<String>,
    },

    /// Print the state of every summary
    Status {
        /// Machine-readable JSON output
        #[arg(long)]
        json: bool,
    },

    /// Give up the claims on summaries
    Release {
        /// Summary ids to release
        #[arg(required = true)]
        ids: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum SessionsCommands {
    /// List all active sessions
    List,

    /// Kill one or more sessions
    Kill {
        /// Session IDs to kill (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(num_args = 1.., required_unless_present = "stage", value_parser = clap_id_validator)]
        session_ids: Vec<String>,

        /// Kill all sessions for a stage
        #[arg(long, conflicts_with = "session_ids", value_parser = clap_id_validator)]
        stage: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum WorktreeCommands {
    /// List all worktrees
    List,

    /// Remove a specific worktree and branch after merge conflict resolution
    ///
    /// Use this command after resolving merge conflicts manually or in a resolver session.
    /// It cleans up the worktree and branch WITHOUT attempting another merge.
    Remove {
        /// Stage ID to clean up (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(value_parser = clap_id_validator)]
        stage_id: String,

        /// Allow removal when unmerged work is detected
        #[arg(long)]
        force: bool,

        /// Exact confirmation phrase required with --force
        #[arg(long = "confirm", requires = "force", value_name = "PHRASE")]
        confirmation: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum HookCommands {
    /// Summarize the guard blocks recorded by loom's hooks under
    /// `$LOOM_WORK_DIR/heartbeat/<stage>.blocks.jsonl`.
    Blocks {
        /// Only count blocks recorded in the last N hours
        #[arg(long, default_value_t = 168)]
        since_hours: u64,
        /// Group the blocks by guard and rule instead of listing recent ones
        #[arg(long)]
        by_rule: bool,
    },

    /// UserPromptSubmit entry point: emit a retrieval brief, or nothing
    UserPrompt,

    /// PreToolUse entry point: run one built-in guard on the payload read
    /// from stdin; exit 0 allows, exit 2 blocks.
    Run {
        /// The guard to run, e.g. `git-add-guard`
        name: String,
        /// Read agy's payload and answer in its format, for the guards agy is
        /// registered with; agy reads a refusal from stdout with exit 0
        #[arg(long)]
        agy: bool,
    },

    /// agy SessionStart and PreInvocation entry point: emit context, or nothing
    Agy {
        /// The agy event being answered
        event: AgyHookEvent,
    },

    /// Internal maintenance entry point invoked by the UserPromptSubmit hook
    /// itself as a fire-and-forget nudge when the source graph looks stale.
    /// Not a user-facing command.
    ReconcileGraph {
        /// Stop a running background reconcile instead of starting one
        #[arg(long)]
        cancel: bool,
    },

    /// Internal maintenance entry point invoked by the PreCompact shell hook
    /// and by knowledge-orient.sh on a SessionStart `compact`, to reopen this
    /// session's own delivery suppression once its context window is
    /// compacted away. Not a user-facing command.
    PreCompact,

    /// Print Rust-resolved main/subagent context ceilings for session hooks.
    /// Not a user-facing command.
    #[command(hide = true)]
    ContextCeilings,

    /// Retrieve a scoped brief for a typed worker.
    #[command(hide = true)]
    WorkerBrief,

    /// Spawn-guard helper for a daemon-run stage: compare an Agent call with the
    /// stage's admitted units and claim the one it names. Not a user-facing command.
    #[command(hide = true)]
    UnitClaim,

    /// Print the resolved `loom-code-reviewer` model and effort as
    /// `model=<model> effort=<effort>` for the spawn guard.
    #[command(hide = true)]
    ReviewerModel,

    /// Print the test-integrity brief for a starting `loom-code-reviewer`
    /// (SubagentStart hook helper).
    #[command(hide = true)]
    ReviewerBrief,

    /// Allow exactly a pressure session's completion-marker command (PreToolUse hook)
    #[command(hide = true)]
    PressureMarker { marker: std::path::PathBuf },

    /// Decide whether a stage session's stop is an unattended idle stop (the Stop hook calls this)
    #[command(hide = true)]
    IdleStop,

    /// Discover package-scoped project types for skill recommendations.
    #[command(hide = true)]
    ProjectTypes,

    /// PostToolUse helper behind `loom-relay.sh`: record the requests a
    /// sandboxed loom command left in this session's scratch directory in the
    /// daemon inbox. Not a user-facing command.
    #[command(hide = true)]
    Relay {
        /// Comma-separated request kinds the Bash command may relay, as the
        /// hook derived them from its loom invocations.
        #[arg(long)]
        allowed_kinds: String,
    },

    /// SubagentStop helper behind `subagent-stop.sh`: record a
    /// `loom-code-reviewer`'s final report as a review round. Not a
    /// user-facing command.
    #[command(hide = true)]
    ReviewHarvest,

    /// SubagentStart helper: capture the reviewer's immutable worktree
    /// fingerprint before it begins. Not a user-facing command.
    #[command(hide = true)]
    ReviewStart,

    /// SubagentStart helper: record the rounds of reviewers with a dropped stop.
    #[command(hide = true)]
    ReviewSweep,
}

#[derive(Subcommand)]
pub enum RequestCommands {
    /// Show whether the daemon has applied a request relayed via the CLI
    /// output the relay hook watches for (`loom memory note`, `loom stage
    /// merge --resolved`, ...).
    Status {
        /// The request id printed after the originating command's output.
        id: String,

        /// Session to look the request up under. Defaults to
        /// `LOOM_SESSION_ID`; without either, every session's inbox is
        /// scanned.
        #[arg(long)]
        session: Option<String>,

        /// Wait up to SECS seconds for the request to be applied or refused,
        /// failing on a refusal or when it is still pending at the deadline.
        #[arg(long, value_name = "SECS", value_parser = clap::value_parser!(u64).range(1..=600))]
        wait: Option<u64>,
    },
}

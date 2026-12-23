use std::path::PathBuf;

use crate::validation::clap_id_validator;
use clap::{Parser, Subcommand};

pub use super::types_agy::AgyCommands;
pub use super::types_config::ConfigArgs;
pub use super::types_docs::DocsCommands;
use super::types_help::{help_template, VERSION_STRING};
pub use super::types_memory::{KnowledgeCommands, MemoryCommands};
pub use super::types_ops::{
    HookCommands, PlanCommands, PlanServeArgs, RequestCommands, SessionsCommands, WorktreeCommands,
};
pub use super::types_stage::{OutputCommands, StageCommands};
pub use super::types_stats::StatsCommands;

#[path = "types_runtime.rs"]
mod runtime;
pub(super) use runtime::parse_web_host;
pub use runtime::{CleanArgs, CompletionsArgs, HandoffArgs, InitArgs, RunArgs, StatusArgs};

#[derive(Parser)]
#[command(name = "loom")]
#[command(about = "Agent orchestration CLI", long_about = None)]
#[command(version = VERSION_STRING)]
#[command(disable_version_flag = true)]
#[command(help_template = help_template())]
#[command(subcommand_help_heading = "Commands")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Print version information
    #[arg(short = 'v', long = "version", short_alias = 'V', action = clap::ArgAction::Version)]
    pub version: Option<bool>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Initialize .loom/work/ directory from a plan
    Init(InitArgs),

    /// Run stages from a plan (starts orchestrator in background)
    Run(RunArgs),

    /// Show dashboard with context health
    Status(StatusArgs),

    /// Resume work on a stage
    Resume {
        /// Stage ID to resume (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(value_parser = clap_id_validator)]
        stage_id: String,
    },

    /// Manage active sessions
    Sessions {
        #[command(subcommand)]
        command: SessionsCommands,
    },

    /// Attach to loom sessions
    Attach {
        /// Stage id to attach to directly; omit for a tiled overview
        #[arg(value_parser = clap_id_validator)]
        stage_id: Option<String>,
    },

    /// Manage git worktrees
    Worktree {
        #[command(subcommand)]
        command: WorktreeCommands,
    },

    /// Review a move of the target branch loom did not make
    Target {
        #[command(subcommand)]
        command: TargetCommands,
    },

    /// Show or move the documentation root (plans, knowledge, product docs)
    Docs {
        #[command(subcommand)]
        command: DocsCommands,
    },

    /// Sign agy in for loom and show its status
    Agy {
        #[command(subcommand)]
        command: AgyCommands,
    },

    /// Show the execution graph
    Graph,

    /// Manage individual stages
    Stage {
        #[command(subcommand)]
        command: StageCommands,
    },

    /// Create a handoff file capturing current session state
    Handoff(HandoffArgs),

    /// Manage curated codebase knowledge
    Knowledge {
        #[command(subcommand)]
        command: KnowledgeCommands,
    },

    /// Manage session memory journal (notes, decisions, questions)
    Memory {
        #[command(subcommand)]
        command: MemoryCommands,
    },

    /// Check a request relayed through the sandbox against the daemon's
    /// inbox ledger
    Request {
        #[command(subcommand)]
        command: RequestCommands,
    },

    /// Generate code review documents from stage memories
    Review {
        /// Summarize the plan with a headless Claude Haiku call (`claude -p`).
        /// Off by default; without it the plan's first paragraph is used as the
        /// summary.
        #[arg(long)]
        ai_summary: bool,
    },

    /// Update loom and everything it installs
    Update,

    /// Install loom's agents, skills, commands, hooks and doctrine files into
    /// ~/.claude, ~/.codex and ~/.gemini
    InstallAssets {
        /// Skill layout to apply (default: the layout recorded in loom-install.toml)
        #[arg(long, value_enum)]
        skills: Option<crate::skills::SkillLayout>,
    },

    /// Read or write the user config at ~/.loom/config.toml
    Config(ConfigArgs),

    /// Clean up loom resources (worktrees, sessions, state)
    Clean(CleanArgs),

    /// Repair loom workspace issues (corrupted .loom/work, missing hooks, sandbox settings, etc.)
    ///
    /// By default runs in dry-run mode (reports issues without fixing).
    /// Use --fix to apply repairs.
    Repair {
        /// Apply fixes (default is dry-run)
        #[arg(long)]
        fix: bool,
    },

    /// Answer one question about named files with a one-shot worker that has no tools
    Ask {
        #[command(flatten)]
        args: crate::commands::ask::AskArgs,
    },

    /// Query the derived source graph: file outlines, symbol lookup, impact analysis
    Map {
        #[command(flatten)]
        args: crate::commands::map::MapArgs,
    },

    /// Read-only watchdog over Claude Code's per-subagent transcripts:
    /// list liveness state, harvest final reports, or watch until settled
    Subagents {
        #[command(flatten)]
        args: crate::commands::subagents::SubagentsArgs,
    },

    /// Report what agent sessions actually consume, in tokens
    Usage {
        #[command(flatten)]
        args: crate::commands::usage::UsageArgs,
    },

    /// Run one command as a confined test job in this stage's worktree and wait for its result
    Test {
        /// Seconds the command may run (default 300)
        #[arg(long)]
        timeout_secs: Option<u64>,

        /// The command, after `--`
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },

    /// Statistics of finished plans
    Stats {
        #[command(subcommand)]
        command: StatsCommands,
    },

    /// Pressure-test a plan with Claude, Codex and agy review rounds
    Pressure(crate::cli::types_pressure::PressureArgs),

    /// Stop the running daemon
    Stop,

    /// Serve the planning app for this project, or manage plan files (validate, inspect)
    #[command(args_conflicts_with_subcommands = true)]
    Plan {
        #[command(subcommand)]
        command: Option<PlanCommands>,
        #[command(flatten)]
        serve: PlanServeArgs,
    },

    /// Inspect the checkout: packages, test runners and language skills
    Project {
        #[command(subcommand)]
        command: ProjectCommands,
    },

    /// Run goal-backward verification for a stage
    ///
    /// Validates the stage's acceptance criteria, artifacts, wiring and wiring tests:
    /// - ACCEPTANCE: Each acceptance criterion runs and passes
    /// - ARTIFACTS: Files that exist with real implementation
    /// - WIRING: Critical connections between components
    /// - WIRING TESTS: Tests that pin those connections
    Check {
        /// Stage ID to verify (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(value_parser = clap_id_validator)]
        stage_id: String,

        /// Generate fix suggestions for gaps
        #[arg(long)]
        suggest: bool,

        #[command(flatten)]
        args: crate::commands::verify::CheckArgs,
    },

    /// Build skill keyword index for skill-trigger hook
    SkillIndex,

    /// Generate shell completion script
    Completions(CompletionsArgs),

    /// Deterministic hook entry points invoked by loom's shell hooks
    Hook {
        #[command(subcommand)]
        command: HookCommands,
    },

    /// Internal: Dynamic completion helper (invoked by shell)
    #[command(hide = true)]
    Complete {
        /// Shell type
        shell: String,
        /// Command line arguments being completed
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

/// `loom project` subcommands: facts about the checkout itself.
#[derive(Subcommand)]
pub enum ProjectCommands {
    /// Report each package's language kinds, test runner and language skills
    ///
    /// Scans the checkout that contains PATH and prints its root, whether the
    /// bounded scan was truncated, and one line per package. A package whose
    /// stack has no test-runner adapter reports `runner=unsupported`
    /// (`"runner":null` with --json).
    Detect {
        /// Directory inside the checkout to scan (default: the current directory)
        path: Option<PathBuf>,

        /// Print one line of compact JSON instead of the human-readable report
        #[arg(long)]
        json: bool,
    },
}

/// `loom target` subcommands: review a move of the target branch loom did not
/// make.
#[derive(Subcommand)]
pub enum TargetCommands {
    /// Show the target branch guard: the accepted tip, the current tip, and any hold
    Status,

    /// Accept the current target tip after reviewing a move loom did not make;
    /// --to must name the current tip
    Accept {
        /// The commit to accept; it must be the target's current tip
        #[arg(long)]
        to: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn run_rejects_zero_parallelism() {
        let result = Cli::try_parse_from(["loom", "run", "--max-parallel", "0"]);
        assert!(result.is_err());
    }

    #[test]
    fn watch_requires_foreground_mode() {
        let result = Cli::try_parse_from(["loom", "run", "--watch"]);
        assert!(result.is_err());
        assert!(Cli::try_parse_from(["loom", "run", "--foreground", "--watch"]).is_ok());
    }

    #[test]
    fn admin_proof_daemon_stop_is_an_exclusive_mint_mode() {
        assert!(Cli::try_parse_from(["loom", "stage", "admin-proof", "--daemon-stop"]).is_ok());
        assert!(
            Cli::try_parse_from(["loom", "stage", "admin-proof", "stage-a", "--daemon-stop"])
                .is_err()
        );
        assert!(Cli::try_parse_from([
            "loom",
            "stage",
            "admin-proof",
            "--daemon-stop",
            "--no-verify"
        ])
        .is_err());
    }

    #[test]
    fn internal_context_ceiling_hook_command_is_hidden() {
        let mut command = Cli::command();
        let hook = command
            .find_subcommand_mut("hook")
            .expect("hook command exists");
        let help = hook.render_long_help().to_string();
        assert!(!help.contains("context-ceilings"), "{help}");
    }

    #[test]
    fn test_takes_its_command_after_a_double_dash() {
        let cli = Cli::try_parse_from([
            "loom",
            "test",
            "--timeout-secs",
            "60",
            "--",
            "cargo",
            "test",
            "--lib",
            "x",
        ])
        .expect("loom test parses command after `--`");
        match cli.command {
            Commands::Test {
                timeout_secs,
                command,
            } => {
                assert_eq!(timeout_secs, Some(60));
                assert_eq!(command, vec!["cargo", "test", "--lib", "x"]);
            }
            _ => panic!("expected Commands::Test"),
        }
    }

    #[test]
    fn test_requires_a_command() {
        assert!(Cli::try_parse_from(["loom", "test"]).is_err());
    }

    #[test]
    fn stats_export_requires_out() {
        assert!(Cli::try_parse_from(["loom", "stats", "export"]).is_err());
        let cli = Cli::try_parse_from(["loom", "stats", "export", "--out", "stats.json"])
            .expect("loom stats export parses with --out");
        match cli.command {
            Commands::Stats {
                command: StatsCommands::Export { out },
            } => assert_eq!(out, PathBuf::from("stats.json")),
            _ => panic!("expected Commands::Stats(StatsCommands::Export)"),
        }
    }
}

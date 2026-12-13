//! Parse-level checks that removed `loom hook` surface stays removed.

use crate::cli::Cli;
use clap::Parser;

#[test]
fn removed_hook_flags_and_subcommands_do_not_parse() {
    assert!(Cli::try_parse_from(["loom", "hook", "read-receipt", "--check"]).is_err());
    assert!(
        Cli::try_parse_from(["loom", "hook", "worker-brief", "--bind-agent", "agent-1"]).is_err()
    );
    assert!(Cli::try_parse_from(["loom", "hook", "worker-brief"]).is_ok());
}

#[test]
fn reviewer_brief_takes_no_arguments() {
    assert!(Cli::try_parse_from(["loom", "hook", "reviewer-brief"]).is_ok());
    assert!(Cli::try_parse_from(["loom", "hook", "reviewer-brief", "--x"]).is_err());
}

#[test]
fn review_sweep_takes_no_arguments() {
    assert!(Cli::try_parse_from(["loom", "hook", "review-sweep"]).is_ok());
    assert!(Cli::try_parse_from(["loom", "hook", "review-sweep", "--x"]).is_err());
}

#[test]
fn idle_stop_takes_no_arguments() {
    assert!(Cli::try_parse_from(["loom", "hook", "idle-stop"]).is_ok());
    assert!(Cli::try_parse_from(["loom", "hook", "idle-stop", "--x"]).is_err());
}

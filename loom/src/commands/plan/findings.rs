//! `loom plan findings`: the findings chat's two ledger commands.

use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};

use crate::cli::{FindingStatusArg, FindingsCommands, ImportanceArg};
use crate::context::untrusted::terminal_safe;
use crate::planning::findings::write::{add_entry, set_statuses};
use crate::planning::findings::{FindingStatus, Importance};

#[cfg(test)]
#[path = "findings_tests.rs"]
mod tests;

/// Who the ledger records for a change these commands make.
const DECIDED_BY: &str = "claude (chat)";

fn status_of(status: FindingStatusArg, reason: Option<String>) -> Result<FindingStatus> {
    let status = match status {
        FindingStatusArg::Open => {
            ensure!(reason.is_none(), "--status open takes no --reason");
            FindingStatus::Open
        }
        FindingStatusArg::Dropped => FindingStatus::Dropped(reason.unwrap_or_default()),
        FindingStatusArg::Closed => FindingStatus::Closed(reason.unwrap_or_default()),
    };
    ensure!(status.is_valid(), "--status closed needs a --reason");
    Ok(status)
}

fn importance_of(importance: ImportanceArg) -> Importance {
    match importance {
        ImportanceArg::High => Importance::High,
        ImportanceArg::Normal => Importance::Normal,
        ImportanceArg::Low => Importance::Low,
    }
}

/// Run `command` on the ledgers under `root`, returning what to print.
fn run(command: FindingsCommands, root: &Path) -> Result<String> {
    match command {
        FindingsCommands::Set {
            feature,
            ids,
            status,
            reason,
        } => {
            let status = status_of(status, reason)?;
            set_statuses(root, &feature, &ids, &status, DECIDED_BY)?;
            Ok(format!("Set {}: {}", ids.join(", "), status.render()))
        }
        FindingsCommands::Add {
            feature,
            text,
            where_,
            importance,
        } => {
            let id = add_entry(
                root,
                &feature,
                &text,
                where_.as_deref(),
                importance_of(importance),
                DECIDED_BY,
            )?;
            Ok(format!("Added {id}"))
        }
    }
}

fn root() -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("cannot determine current directory")?;
    crate::git::revision::toplevel(&cwd)
        .with_context(|| format!("{} is not inside a git repository", cwd.display()))
}

/// Execute a `loom plan findings` subcommand: exit 1 with the error, having written nothing.
pub fn execute(command: FindingsCommands) -> Result<()> {
    match root().and_then(|root| run(command, &root)) {
        Ok(message) => println!("{}", terminal_safe(&message)),
        Err(error) => {
            eprintln!(
                "loom plan findings: {}",
                terminal_safe(&format!("{error:#}"))
            );
            std::process::exit(1);
        }
    }
    Ok(())
}

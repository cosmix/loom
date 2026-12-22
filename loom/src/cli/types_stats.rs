//! `loom stats` subcommands: export statistics of finished plans.

use std::path::PathBuf;

use clap::Subcommand;

/// `loom stats` subcommands.
#[derive(Subcommand)]
pub enum StatsCommands {
    /// Write the finished plans' statistics, with no names or paths, to a file
    Export {
        /// The file to write
        #[arg(long)]
        out: PathBuf,
    },
}

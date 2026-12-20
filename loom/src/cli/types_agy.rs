//! `loom agy` subcommands: sign agy in for loom and show its status.

use clap::Subcommand;

/// `loom agy` subcommands.
#[derive(Subcommand)]
pub enum AgyCommands {
    /// Sign agy in for loom: a login of loom's own, apart from your agy login (opens agy login --no-browser)
    Login,

    /// Show the agy binary, whether loom's agy login is signed in, and the lane verdict
    Status {
        /// Also run one confined prompt (gemini-helium, effort low) and print its result
        #[arg(long)]
        live: bool,
    },
}

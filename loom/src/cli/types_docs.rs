//! `loom docs` subcommands: show and move the project's documentation root.

use clap::Subcommand;

/// `loom docs` subcommands.
#[derive(Subcommand)]
pub enum DocsCommands {
    /// Show the docs root in force, the step that chose it and the docs.root preference
    Show,

    /// Move the docs root tree to another top-level directory and stage the move
    ///
    /// Refuses while stage worktrees exist, the daemon or a planner server runs, a plan is in
    /// progress, the old or new root has uncommitted changes, or an entry of the old root
    /// already exists in the target. Rewrites .gitignore, retrieval prose roots, summary front
    /// matter and the target-guard knowledge allowance; never commits.
    Move {
        /// The new root: one path component of ASCII letters, digits, '.', '_' or '-'
        root: String,
    },
}

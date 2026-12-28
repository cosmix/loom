//! Rebuild the skill keyword indexes for the installed clients.

use anyhow::Result;

use crate::skills::keyword_index::{execute_for_agy, execute_in_agent_dir};

/// Refresh each client's keyword index without crossing their skill roots.
pub fn execute() -> Result<()> {
    execute_default(true)
}

pub fn execute_quiet() -> Result<()> {
    execute_default(false)
}

/// The roots come from the installer's resolver (`assets::install::default_paths`),
/// so the index is rebuilt where `install-assets` placed the skills.
fn execute_default(verbose: bool) -> Result<()> {
    let paths = crate::assets::install::default_paths()?;
    execute_in_agent_dir(&paths.claude_dir, verbose)?;
    execute_in_agent_dir(&paths.codex_dir, verbose)?;
    execute_for_agy(&paths.gemini_dir, verbose)
}

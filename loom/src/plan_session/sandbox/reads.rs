//! The read denies of a planning session: `sandbox.filesystem.denyRead` and the runtime grants
//! carved out of it (`allowRead`). The guard recomputes them through [`read_denies`] so layer 1
//! and layer 3 deny the same paths.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::filesystem::text;
use crate::agy::home::resolve_agy_root;
use crate::fs::permissions::state_root::{resolve_state_root, token_deny_paths};
use crate::plan_session::attachments::session_files;
use crate::planning::runtime::DRAFTS_DIR;
use crate::sandbox::settings::policy::mandatory_deny_read;

/// The state root's terminal history directory. `orchestrator/terminal/tmux/history.rs:58`
/// (`HISTORY_DIR`) names it privately, so the name is repeated here once.
const TERMINAL_HISTORY_DIR: &str = "terminal-history";

/// The runtime grants under the runtime directory, as `RuntimePaths` names them
/// (`planning/runtime.rs`, `RuntimePaths::new`): `drafts`, `claims` and `summaries.lock`. The
/// shared upload store is never one: a session reads only the files sent to it, staged under its
/// own directory ([`session_files`]), which it never writes (no write grant names it).
const RUNTIME_GRANTS: [&str; 3] = [DRAFTS_DIR, "claims", "summaries.lock"];

/// The strings a planning session's settings emit for reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadDenies {
    /// `denyRead`: `~/`-prefixed credential entries, then absolute paths (the state-root token
    /// files in the `//abs` form `token_deny_paths` produces).
    pub denied: Vec<String>,
    /// `allowRead`: the runtime grants every kind keeps readable, then the session's files.
    pub carve_outs: Vec<String>,
}

/// The read denies of the session in `session_dir` over `root` whose runtime directory is
/// `runtime_dir`.
///
/// Sessions deny the mandatory credential paths and the canonical parent of
/// `runtime_dir`, following any `LOOM_HOME` redirect. They also deny
/// `<home>/.loom/plan` when it differs, the agy roots (`<home>/.loom/agy` and the one beside the
/// planning root) and the token files and terminal history
/// under the project state root when it resolves.
///
/// A path that is not valid UTF-8 is refused: the planning root, the home root and the state
/// root are resolved through symlinks, so a valid input can still reach a non-UTF-8 name, and a
/// lossy conversion would deny a path that does not exist instead of the real one.
pub fn read_denies(
    home: &Path,
    root: &Path,
    runtime_dir: &Path,
    session_dir: &Path,
) -> Result<ReadDenies> {
    let mut denied: Vec<String> = mandatory_deny_read()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let planning_root = canonical_or_lexical(runtime_dir.parent().unwrap_or(runtime_dir));
    let home_root = canonical_or_lexical(&home.join(".loom").join("plan"));
    denied.push(text(&planning_root)?);
    if home_root != planning_root {
        denied.push(text(&home_root)?);
    }
    // The agy tree (login, run token copies, leases) sits beside the planning root: the default
    // root under the home, and the effective root when `LOOM_HOME` moves the loom user directory.
    let home_agy = resolve_agy_root(&home.join(".loom").join("agy"));
    denied.push(text(&home_agy)?);
    if let Some(user_dir) = planning_root.parent() {
        let agy_root = resolve_agy_root(&user_dir.join("agy"));
        if agy_root != home_agy {
            denied.push(text(&agy_root)?);
        }
    }
    if let Some(state_root) = resolve_state_root(root) {
        denied.extend(token_deny_paths(&text(&state_root)?));
        denied.push(text(&state_root.join(TERMINAL_HISTORY_DIR))?);
    }
    let mut carve_outs = RUNTIME_GRANTS
        .iter()
        .map(|name| text(&runtime_dir.join(name)))
        .collect::<Result<Vec<_>>>()?;
    carve_outs.push(text(&session_files(session_dir))?);
    Ok(ReadDenies { denied, carve_outs })
}

/// `path` canonicalized when it exists, else as given: a runtime root not created yet is still
/// denied by the path it will have.
fn canonical_or_lexical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

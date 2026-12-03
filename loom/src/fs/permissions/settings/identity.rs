//! Scrubbing stale session identity and work directory pins from settings.

use serde_json::Value;
use std::fs;
use std::path::Path;

use crate::fs::locking::locked_write;

/// Per-session identity env vars that must NEVER be persisted in settings files.
///
/// These are set dynamically by the session wrapper script (`export LOOM_...`
/// before `exec claude`) so they always reflect the actual running session.
/// Settings-file `env` blocks override the process environment, so a persisted
/// value from an earlier session silently shadows the wrapper's fresh exports:
/// `loom memory` files entries under the wrong stage, hooks heartbeat the wrong
/// session, and commit-filter misidentifies the main agent.
pub const SESSION_IDENTITY_ENV_KEYS: &[&str] =
    &["LOOM_MAIN_AGENT_PID", "LOOM_STAGE_ID", "LOOM_SESSION_ID"];

/// Remove per-session identity env vars from a settings document.
///
/// Returns `true` if any key was removed. Missing or non-object `env` blocks
/// are left untouched.
pub fn scrub_session_identity_env(settings: &mut Value) -> bool {
    let Some(env) = settings.get_mut("env").and_then(|v| v.as_object_mut()) else {
        return false;
    };
    let mut removed = false;
    for key in SESSION_IDENTITY_ENV_KEYS {
        removed |= env.remove(*key).is_some();
    }
    removed
}

/// Env var name for the pinned `.loom/work` directory path.
const WORK_DIR_ENV_KEY: &str = "LOOM_WORK_DIR";

/// Remove a stale `LOOM_WORK_DIR` pin from a settings document.
///
/// `LOOM_WORK_DIR` is deliberately excluded from `SESSION_IDENTITY_ENV_KEYS`
/// above: it is repo-stable rather than per-session, so a *live* pin (naming
/// a `.loom/work/` that still exists) is worth persisting — it saves every
/// hook and CLI invocation in the repo the upward search `WorkDir::new` would
/// otherwise perform, and callers reading it while a stage is running rely
/// on it being there. But once the directory it names is gone — e.g. `loom
/// repair --fix` deleted a corrupted `.loom/work/` — the pin is strictly worse
/// than having none at all: Claude Code's settings `env` block overrides the
/// process environment, so the stale value shadows `WorkDir::new`'s upward
/// search instead of falling through to it, and hooks/CLI invocations in the
/// repo silently resolve nothing until someone notices and hand-edits the
/// settings file.
///
/// Returns `true` if the key was removed. A missing/non-object `env` block,
/// a missing key, or a key whose path still exists on disk are all left
/// untouched.
pub fn scrub_stale_work_dir_env(settings: &mut Value) -> bool {
    let Some(env) = settings.get_mut("env").and_then(|v| v.as_object_mut()) else {
        return false;
    };
    let Some(work_dir) = env.get(WORK_DIR_ENV_KEY).and_then(|v| v.as_str()) else {
        return false;
    };
    if Path::new(work_dir).exists() {
        return false;
    }
    env.remove(WORK_DIR_ENV_KEY);
    true
}

/// Heal the MAIN repo's settings files of stale per-session identity env and
/// a stale `LOOM_WORK_DIR` pin.
///
/// Claude Code applies the main repository's settings env to sessions running
/// in linked worktrees, so stale identity in either main-repo settings file
/// shadows the wrapper script's fresh exports in EVERY session of this repo —
/// worktree stages included. Scrubbing the worktree-side copies is therefore
/// not enough; the main files must be healed in the run path, not only on
/// `loom init`/`loom repair` (which polluted repos may never re-run). The two
/// heals travel together here — see [`scrub_session_identity_env`] and
/// [`scrub_stale_work_dir_env`] for what each removes and why.
///
/// Best-effort: missing or unparseable files are skipped. Returns the paths
/// that were healed.
pub fn scrub_main_repo_settings_identity(repo_root: &Path) -> Vec<std::path::PathBuf> {
    let mut healed = Vec::new();
    for name in ["settings.json", "settings.local.json"] {
        let path = repo_root.join(".claude").join(name);
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(mut settings) = serde_json::from_str::<Value>(&content) else {
            continue;
        };
        let identity_removed = scrub_session_identity_env(&mut settings);
        let stale_work_dir_removed = scrub_stale_work_dir_env(&mut settings);
        if !identity_removed && !stale_work_dir_removed {
            continue;
        }
        let Ok(updated) = serde_json::to_string_pretty(&settings) else {
            continue;
        };
        if locked_write(&path, &updated).is_ok() {
            healed.push(path);
        }
    }
    healed
}

//! Claude Code and Codex permissions and hook management for Loom.
//!
//! Manages two settings files:
//! - `.claude/settings.json` - team-shared permissions (committed to git)
//! - `.claude/settings.local.json` - user-local hooks and env vars (gitignored)

pub(crate) mod approved;
mod codex_hooks;
pub mod constants;
mod drift;
mod hooks;
pub(crate) mod settings;
pub(crate) mod state_root;
mod sync;
mod trust;
pub(crate) mod write_rules;

#[cfg(test)]
mod foldback_contract_tests;
#[cfg(test)]
pub(crate) mod scratch_home;
#[cfg(test)]
mod tests;

// Re-export public API
pub use codex_hooks::{
    codex_hooks_need_install, codex_hooks_need_install_in, install_codex_hooks,
    install_codex_hooks_to,
};
pub use constants::{LOOM_PERMISSIONS, LOOM_PERMISSIONS_WORKTREE};
pub(crate) use drift::flatten_hook_triples;
pub use drift::{
    hook_drift, hook_drift_for_dir, hook_scripts_needing_install,
    loom_hook_scripts_needing_install, main_repo_settings_identity_drift,
    settings_local_has_agent_teams_env, settings_local_has_worktree_isolation_disabled,
    settings_local_hook_drift, HookDrift,
};
pub use hooks::{
    configure_loom_hooks, install_loom_hooks, install_loom_hooks_to, loom_hooks_config,
};
pub use settings::{
    ensure_loom_hooks_local, ensure_loom_permissions, ensure_loom_permissions_quiet,
    ensure_loom_permissions_to, scrub_main_repo_settings_identity, scrub_session_identity_env,
    scrub_stale_work_dir_env, settings_json_has_hooks, SESSION_IDENTITY_ENV_KEYS,
};
#[cfg(test)]
pub(crate) use sync::extract_permissions;
pub use sync::fold_back_approvals;
pub use trust::{trust_project, trust_worktree, untrust_worktree};

/// Whether a hook command runs a built-in guard, as loom registers it.
pub(crate) use hooks::ownership::is_loom_guard_command;

/// Loom's global guard-hook registrations with every script under `hooks_dir`
/// and every built-in guard run by `loom_bin`, for the session capsule, which
/// renders hooks against its own verified hooks directory and loom binary
/// rather than the defaults [`loom_hooks_config`] uses.
pub(crate) fn guard_hooks_config_with(
    hooks_dir: &str,
    loom_bin: &std::path::Path,
) -> serde_json::Value {
    hooks::config::build_with(hooks_dir, loom_bin)
}

/// [`guard_hooks_config_with`] for the running test binary.
#[cfg(test)]
pub(crate) fn guard_hooks_config(hooks_dir: &str) -> serde_json::Value {
    hooks::loom_hooks_config_for_dir(hooks_dir).expect("the test binary's path resolves")
}

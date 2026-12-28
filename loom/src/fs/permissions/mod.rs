//! Claude Code, Codex and agy permissions and hook management for Loom.
//!
//! Manages two settings files:
//! - `.claude/settings.json` - team-shared permissions (committed to git)
//! - `.claude/settings.local.json` - user-local hooks and env vars (gitignored)

mod agy_hooks;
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
pub use agy_hooks::{
    agy_hooks_dir, agy_hooks_need_install, agy_hooks_need_install_in, install_agy_hooks,
    install_agy_hooks_to, AgyInstall, AGY_HOOK_SUMMARY,
};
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

/// What the guard over loom's own hook files protects.
pub(crate) use agy_hooks::hooks_file as agy_hooks_file;
pub(crate) use hooks::loom_bin::loom_binary;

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

/// The file name of the program a hook command runs, read as the shell reads
/// the command's first word (a quoted path with a space is one word).
pub(crate) fn script_name(command: &str) -> String {
    let program = hooks::ownership::executable(command);
    let name = program.rsplit('/').next().unwrap_or(&program);
    name.to_string()
}

/// The (event, script basename, command) triples the global table registers,
/// the command as `configure_loom_hooks` writes it: what a settings file keeps
/// even when a session event's own script is the same. Only script handlers are
/// listed; they never run the loom binary, so the table is built against a
/// placeholder binary path and no binary lookup can fail.
pub(crate) fn global_hook_registrations() -> Vec<(String, String, String)> {
    global_hook_registrations_for(&crate::assets::install::claude_hooks_dir_text())
}

/// [`global_hook_registrations`] for a hooks directory given as the text
/// `configure_loom_hooks` would write into a command.
pub(crate) fn global_hook_registrations_for(hooks_dir: &str) -> Vec<(String, String, String)> {
    // Absolute, so `is_loom_guard_command` recognises the guard commands and the
    // filter below drops them.
    let table = hooks::config::build_with(hooks_dir, std::path::Path::new("/loom"));
    let events = table.as_object().into_iter().flatten();
    events
        .flat_map(|(event, entries)| {
            let commands = entries
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.get("hooks")?.as_array())
                .flatten()
                .filter_map(|hook| hook.get("command")?.as_str())
                .filter(|command| !is_loom_guard_command(command));
            commands.map(move |command| {
                let script = script_name(command);
                (event.clone(), script, command.to_string())
            })
        })
        .collect()
}

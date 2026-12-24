//! Sandbox configuration and settings generation
//!
//! This module handles merging plan-level and stage-level sandbox configs,
//! and generating Claude Code settings files.

mod config;
pub(crate) mod control_surfaces;
mod grant_create;
mod grant_paths;
mod host_sockets;
mod merge_resolver;
mod package_caches;
pub(crate) mod prerequisites;
pub(crate) mod settings;

pub(crate) use config::{at_or_beneath, preflight};
pub use config::{
    default_mode_for, detect_path_escape, expand_env_vars, expand_paths, expand_tilde,
    knowledge_access, knowledge_write_glob, merge_config, merge_config_for, validate_config,
    KnowledgeAccess, MergedSandboxConfig, PathEscapeAttempt,
};
pub(crate) use grant_create::{
    absent_grant_dirs, create_grant_dirs, spawn_creates_grant, GrantSite,
};
pub use grant_paths::{missing_grant_paths, warn_missing_grants};
pub(crate) use host_sockets::{
    grants_all_unix_sockets, hidden_socket_paths, scan_sockets, SocketHostFacts, HOST_TMP_ROOT,
    TMP_SCAN_DEPTH, TMP_SCAN_MAX_ENTRIES,
};
pub(crate) use merge_resolver::{
    release_worktree_write_denies, stage_sandbox, stage_sandbox_for, worktree_write_denies,
};
pub(crate) use package_caches::ensure_cargo_cache_dirs;
pub use package_caches::PACKAGE_MANAGER_CACHE_WRITE_PATHS;
pub use settings::{apply_default_mode, generate_settings_json};
pub(crate) use settings::{target_is_worktree, validate_emittable, SettingsTarget};

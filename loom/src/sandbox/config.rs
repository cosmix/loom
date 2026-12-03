use crate::models::stage::Implementers;
use crate::plan::schema::{
    CommandConfinement, FilesystemConfig, LinuxConfig, NetworkConfig, PermissionMode,
    SandboxConfig, StageSandboxConfig, StageType,
};
use anyhow::Result;
use std::env;

pub(crate) mod preflight;

/// Glob granting write access to the curated knowledge directory.
///
/// The `loom knowledge update` CLI runs as a Bash subprocess inside this
/// same sandbox with no "excluded command" escape hatch
/// (`validate_emittable` in `sandbox/settings/policy.rs` rejects
/// `excluded_commands` outright), so it needs this OS-level write grant to
/// create `<file>.md.tmp`. See `apply_knowledge_write_grant`.
pub const KNOWLEDGE_WRITE_GLOB: &str = "doc/loom/knowledge/**";

/// Result of classifying an `allow_write` entry for settings emission.
#[derive(Debug, Clone, PartialEq)]
pub enum PathEscapeAttempt {
    /// The entry is not excluded by the traversal spelling filter.
    Safe,
    /// Path attempts to escape via parent directory traversal
    ParentEscape {
        path: String,
        normalized_pattern: String,
    },
    /// Path attempts to access other worktrees
    WorktreeAccess { path: String },
}

/// Merged sandbox configuration for a specific stage
/// This is the final resolved config after merging plan-level defaults with stage overrides
#[derive(Debug, Clone)]
pub struct MergedSandboxConfig {
    pub enabled: bool,
    pub auto_allow: bool,
    pub allow_unsandboxed_escape: bool,
    pub excluded_commands: Vec<String>,
    pub filesystem: FilesystemConfig,
    pub network: NetworkConfig,
    pub linux: LinuxConfig,
    /// Resolved Claude Code permission mode (stage > plan > stage-type default).
    pub permission_mode: PermissionMode,
    /// Agent lanes this stage may spawn implementers from. Drives lane-specific
    /// sandbox grants (the codex lane's domains and state dirs) so a
    /// claude-only stage is not widened for a lane it never uses.
    pub implementers: Implementers,
    /// Resolved confinement level for plan-authored commands.
    pub command_confinement: CommandConfinement,
}

/// Resolve the default `PermissionMode` for a stage type when no explicit
/// override is set at the plan or stage level.
///
/// All stage types default to `Auto`: loom stages run autonomously with no
/// human to answer permission prompts, so the sandbox's filesystem deny/allow
/// rules and the loom hooks are the safety boundary instead of per-action
/// prompts. A plan or stage can still override to a more restrictive mode
/// (e.g. `accept-edits`, `plan`) when tighter control is wanted.
pub fn default_mode_for(stage_type: StageType) -> PermissionMode {
    match stage_type {
        StageType::Knowledge | StageType::KnowledgeDistill => PermissionMode::Auto,
        StageType::Standard | StageType::IntegrationVerify => PermissionMode::Auto,
    }
}

/// Merge plan-level sandbox config with stage-level overrides.
///
/// Precedence for `permission_mode`: stage > plan > [`default_mode_for`].
/// Explicit plan/stage values take precedence and are passed through unchanged.
pub fn merge_config(
    plan_config: &SandboxConfig,
    stage_config: &StageSandboxConfig,
    stage_type: StageType,
    implementers: &Implementers,
) -> MergedSandboxConfig {
    let permission_mode = stage_config
        .permission_mode
        .or(plan_config.permission_mode)
        .unwrap_or_else(|| default_mode_for(stage_type));

    let mut merged = MergedSandboxConfig {
        enabled: stage_config.enabled.unwrap_or(plan_config.enabled),
        auto_allow: stage_config.auto_allow.unwrap_or(plan_config.auto_allow),
        allow_unsandboxed_escape: stage_config
            .allow_unsandboxed_escape
            .unwrap_or(plan_config.allow_unsandboxed_escape),
        excluded_commands: {
            let mut commands = plan_config.excluded_commands.clone();
            commands.extend(stage_config.excluded_commands.clone());
            commands
        },
        filesystem: stage_config
            .filesystem
            .clone()
            .unwrap_or_else(|| plan_config.filesystem.clone()),
        network: stage_config
            .network
            .clone()
            .unwrap_or_else(|| plan_config.network.clone()),
        linux: stage_config
            .linux
            .clone()
            .unwrap_or_else(|| plan_config.linux.clone()),
        permission_mode,
        implementers: implementers.clone(),
        command_confinement: stage_config
            .command_confinement
            .unwrap_or(plan_config.command_confinement),
    };
    apply_knowledge_write_grant(&mut merged);
    merged
}

/// Grant the knowledge directory write access, unconditionally, on every
/// merged config.
///
/// INVARIANT: `doc/loom/knowledge/**` must never appear in both
/// `allow_write` and `deny_write` at once — deny always wins. A prior fix
/// wrongly dropped the ALLOW half instead of the DENY half (see
/// `doc/loom/knowledge/mistakes/sandbox-and-settings.md`): the knowledge CLI
/// runs inside this sandbox (`KNOWLEDGE_WRITE_GLOB`'s doc comment), so it
/// needs the same OS-enforced write grant a plan's own `allow_write` gets.
///
/// A plan or stage may still author this path in its own `deny_write`
/// (older plans do); this strips those entries too, so authored config can
/// never re-introduce the contradiction.
/// `plan/schema/validation/sandbox_rules.rs` warns.
fn apply_knowledge_write_grant(config: &mut MergedSandboxConfig) {
    config
        .filesystem
        .deny_write
        .retain(|path| !path.trim().starts_with("doc/loom/knowledge"));

    let already_granted = config
        .filesystem
        .allow_write
        .iter()
        .any(|path| path.trim().starts_with("doc/loom/knowledge"));
    if !already_granted {
        config
            .filesystem
            .allow_write
            .push(KNOWLEDGE_WRITE_GLOB.to_string());
    }
}

/// Validate that a merged sandbox config is safe for execution.
///
/// Three settings are refused unconditionally: `bypass-permissions` disables
/// every permission prompt, `enabled = false` runs outside the OS sandbox,
/// and `allow_unsandboxed_escape = true` lets the agent leave it. The error
/// is a `preflight::SandboxPreflightRefusal`, recorded as a setup failure.
pub fn validate_config(merged: &MergedSandboxConfig) -> Result<()> {
    let refusal = if merged.permission_mode == PermissionMode::BypassPermissions {
        "permission_mode=bypass-permissions is not permitted: it disables all Claude Code \
         permission prompts and grants unrestricted access to the host filesystem. Choose a \
         different permission_mode (auto, accept-edits, plan, or default)."
    } else if !merged.enabled {
        "sandbox.enabled=false is not permitted: every loom session runs inside the OS \
         sandbox. Remove it from the plan's `sandbox:` block and every stage's override."
    } else if merged.allow_unsandboxed_escape {
        "sandbox.allow_unsandboxed_escape=true is not permitted: it lets an agent run \
         commands outside the OS sandbox. Remove it from the plan's `sandbox:` block and \
         every stage's override."
    } else {
        return Ok(());
    };
    Err(preflight::SandboxPreflightRefusal::new(vec![refusal.to_string()]).into())
}

/// Expand ~ to home directory in paths
pub fn expand_tilde(path: &str) -> String {
    if path.starts_with("~/") {
        if let Ok(home) = env::var("HOME") {
            return path.replacen("~", &home, 1);
        }
    }
    path.to_string()
}

/// Expand ${ENV_VAR} patterns in strings
pub fn expand_env_vars(s: &str) -> String {
    // Use regex to find ${VAR} or $VAR patterns
    let re = regex::Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)")
        .expect("Invalid regex pattern");

    re.replace_all(s, |caps: &regex::Captures| {
        // ${VAR} form - group 1
        if let Some(var_name) = caps.get(1) {
            if let Ok(value) = env::var(var_name.as_str()) {
                return value;
            }
        }
        // $VAR form - group 2
        else if let Some(var_name) = caps.get(2) {
            if let Ok(value) = env::var(var_name.as_str()) {
                return value;
            }
        }
        // If variable not found, keep original
        caps.get(0).unwrap().as_str().to_string()
    })
    .to_string()
}

/// Expand all paths in the config
///
/// Only expands environment variables (`${VAR}`), NOT tildes (`~`): Claude
/// Code itself expands `~/` in sandbox filesystem lists, so expanding it
/// here first would only risk disagreeing with its own resolution.
pub fn expand_paths(config: &mut MergedSandboxConfig) {
    // Only expand env vars — NOT tildes.
    // Claude Code handles ~ in permission patterns, and expanding tildes
    // causes the OS sandbox to create invalid paths like:
    //   /project/root/Users/user/.ssh (instead of /Users/user/.ssh)
    for path in &mut config.filesystem.deny_read {
        *path = expand_env_vars(path);
    }
    for path in &mut config.filesystem.deny_write {
        *path = expand_env_vars(path);
    }
    for path in &mut config.filesystem.allow_write {
        *path = expand_env_vars(path);
    }
}

/// Classify the traversal spelling excluded from emitted `allow_write` grants:
/// any `..` path component. This filters settings emission; it is not filesystem
/// containment, and mandatory denies and OS confinement apply independently.
pub fn detect_path_escape(path: &str) -> PathEscapeAttempt {
    let path_trimmed = path.trim();

    if path_trimmed.split('/').any(|component| component == "..") {
        // Determine the type of escape
        if path_trimmed.contains(".worktrees") {
            return PathEscapeAttempt::WorktreeAccess {
                path: path.to_string(),
            };
        }
        return PathEscapeAttempt::ParentEscape {
            path: path.to_string(),
            normalized_pattern: normalize_parent_escape(path_trimmed),
        };
    }

    PathEscapeAttempt::Safe
}

/// Normalize parent escape patterns for reporting
fn normalize_parent_escape(path: &str) -> String {
    let mut normalized = path.to_string();

    // Count how many levels up the path goes
    let mut levels = 0;
    let mut current = path;
    while current.starts_with("../") || current == ".." {
        levels += 1;
        current = if current.len() > 3 { &current[3..] } else { "" };
    }

    if levels > 0 {
        normalized = format!("{} levels up from worktree", levels);
    }

    normalized
}

#[cfg(test)]
mod tests;

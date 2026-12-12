//! Sandbox configuration of a stage: command confinement and the filesystem,
//! network and Linux overrides a stage may set.

use serde::{Deserialize, Deserializer, Serialize};

use super::PermissionMode;

/// How far loom confines a plan-authored command when it executes it.
///
/// Plan YAML is a trusted artifact, but it is not daemon-authority code:
/// acceptance criteria, setup commands, truth checks, wiring tests and
/// dead-code checks all run as child processes of loom itself.
/// `Confined` (the default) rebuilds a minimal environment for those children
/// instead of handing them the daemon's ambient one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommandConfinement {
    /// Minimal, allowlisted child environment (default).
    #[default]
    Confined,
    /// Inherit loom's own ambient environment. Explicit plan opt-in only.
    Inherit,
}

/// Per-stage sandbox configuration (overrides plan-level defaults)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageSandboxConfig {
    /// Override enabled setting for this stage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Override auto_allow setting for this stage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_allow: Option<bool>,

    /// Override allow_unsandboxed_escape for this stage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_unsandboxed_escape: Option<bool>,

    /// Additional excluded commands for this stage
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_commands: Vec<String>,

    /// Filesystem overrides for this stage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filesystem: Option<FilesystemConfig>,

    /// Network overrides for this stage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkConfig>,

    /// Linux-specific overrides for this stage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linux: Option<LinuxConfig>,

    /// Per-stage Claude Code permission-mode override.
    /// When unset, the plan-level override (or stage type default) applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<PermissionMode>,

    /// Per-stage override for how plan-authored commands are confined.
    /// When unset, the plan-level value applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_confinement: Option<CommandConfinement>,
}

/// Filesystem access configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilesystemConfig {
    /// Paths that agents cannot read (glob patterns)
    /// Default: ~/.ssh/**, ~/.aws/**, ~/.config/gcloud/**, ~/.gnupg/**,
    /// ~/.claude/.credentials.json, the credential files listed in
    /// `state_root::CREDENTIAL_FILE_DENY_READ_PATHS`, and the state-root secrets.
    /// Every stage session also denies reads of `~/.codex/auth.json`.
    #[serde(default = "default_deny_read")]
    pub deny_read: Vec<String>,

    /// Paths that agents cannot write (glob patterns)
    /// Default: ../../**
    #[serde(default = "default_deny_write")]
    pub deny_write: Vec<String>,

    /// Additional paths agents are allowed to write (glob patterns) as exceptions to deny rules
    #[serde(default)]
    pub allow_write: Vec<String>,
}

impl Default for FilesystemConfig {
    fn default() -> Self {
        Self {
            deny_read: default_deny_read(),
            deny_write: default_deny_write(),
            allow_write: vec![],
        }
    }
}

/// Network access configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkConfig {
    /// Allowed network domains (glob patterns); empty means no network access allowed
    #[serde(default)]
    pub allowed_domains: Vec<String>,

    /// Additional domains to allow beyond the defaults
    #[serde(default)]
    pub additional_domains: Vec<String>,

    /// Allow binding to local ports (default: false)
    #[serde(default)]
    pub allow_local_binding: bool,

    /// Allow specific Unix socket paths (glob patterns)
    /// Accepts either a list of paths or `false` (treated as empty list)
    #[serde(default, deserialize_with = "deserialize_bool_or_string_vec")]
    pub allow_unix_sockets: Vec<String>,

    /// Allow all Unix socket connections (default: false)
    #[serde(default)]
    pub allow_all_unix_sockets: bool,

    /// Opt-in entries for the tools that run in Claude Code's own process,
    /// outside the Bash sandbox: `WebSearch` or `WebFetch(domain:<host>)`.
    /// Both tools are denied by default.
    #[serde(default)]
    pub web_tools: Vec<String>,
}

/// Linux-specific sandbox configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinuxConfig {
    /// Enable weaker nested sandboxing for compatibility (default: false)
    /// Use this if running inside containers or VMs with restricted capabilities
    #[serde(default)]
    pub enable_weaker_nested: bool,
}

/// Deserializes a field that can be either a boolean `false` (→ empty vec) or a list of strings.
/// This allows plan authors to write `allow_unix_sockets: false` as shorthand for an empty list.
fn deserialize_bool_or_string_vec<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BoolOrVec {
        Bool(bool),
        Vec(Vec<String>),
    }

    match BoolOrVec::deserialize(deserializer)? {
        BoolOrVec::Bool(false) => Ok(Vec::new()),
        BoolOrVec::Bool(true) => Err(serde::de::Error::custom(
            "allow_unix_sockets: true is ambiguous; use allow_all_unix_sockets: true to allow all sockets, or provide an explicit path list",
        )),
        BoolOrVec::Vec(v) => Ok(v),
    }
}

fn default_deny_read() -> Vec<String> {
    // Credential paths come from `state_root::CREDENTIAL_DENY_READ_PATHS` and
    // `CREDENTIAL_FILE_DENY_READ_PATHS`.
    let mut paths: Vec<String> = crate::fs::permissions::state_root::CREDENTIAL_DENY_READ_PATHS
        .into_iter()
        .chain(crate::fs::permissions::state_root::CREDENTIAL_FILE_DENY_READ_PATHS)
        .map(str::to_string)
        .collect();
    // State-root secrets reach only the OS denyRead list; the native file tools are
    // covered by credential-guard.sh. `sandbox::settings::policy::deny_read_patterns`
    // drops every entry containing `../`, so a parent-relative default would deny
    // nothing; no read default covers sibling worktrees.
    paths.extend(
        crate::fs::permissions::state_root::STATE_ROOT_SECRET_FILES
            .iter()
            .map(|name| format!(".loom/work/{name}")),
    );
    paths
}

fn default_deny_write() -> Vec<String> {
    // Worktree escape prevention - block writes to parent directories.
    //
    // The knowledge directory is not in this static default:
    // `sandbox::config::apply_knowledge_access` decides per session kind, giving
    // knowledge and knowledge-distill stage sessions and merge sessions a write
    // grant and every other session a directory deny. No file guard enforces
    // this; the OS sandbox, the `Edit` deny and the completion check
    // (`verify/completion/knowledge_scope.rs`) do.
    vec!["../../**".to_string()]
}

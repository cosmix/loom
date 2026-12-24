//! The stage cache as the stage's Claude session sees it: the variables its
//! Bash commands get and the sandbox write grant for the root. Seeds, `GOPROXY`
//! and `GOFLAGS` come from [`super::host_env_from_process`], which drops a
//! `GOPROXY` carrying URL userinfo and never reads `MAVEN_OPTS` (proxy
//! passwords).

use super::{Consumer, DeveloperTools, StageCache};
use crate::sandbox::MergedSandboxConfig;
use shell_escape::escape;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

/// What a session's wrapper exports, by who receives it.
///
/// claude starts its hooks, status line and MCP servers outside the sandbox,
/// and they inherit its environment. Many cache variables name a directory from
/// which some program loads code or configuration (`PERL5LIB`,
/// `GRADLE_USER_HOME`, `npm_config_cache`), and the session can write all of
/// them, so none may be in claude's own environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionExports {
    /// For claude itself, as `NAME=value \` continuation lines of the wrapper's
    /// `exec env -i` invocation. They follow the allowlisted ones and win.
    pub claude: String,
    /// For the session's Bash commands, as `export NAME=value` lines of the
    /// script that runs ahead of each one inside its sandbox
    /// (`launch::wrapper::command_env`).
    pub commands: String,
}

impl SessionExports {
    /// Add `lines`, in the form of [`SessionExports::claude`], to claude's own
    /// environment. They may name no directory the session can write.
    pub fn push_str(&mut self, lines: &str) {
        self.claude.push_str(lines);
    }
}

/// The session's exports: every variable of the [`Consumer::Session`]
/// environment for its commands, and for claude the macOS developer tools alone,
/// which are the operator's (`PATH` with them first replaces the allowlist's).
/// A value that is not UTF-8 cannot be written into a script and is left out.
/// `cache` carries the session's scratch directory
/// ([`StageCache::with_socket_dir`]) for its sccache socket.
pub fn wrapper_exports(
    cache: &StageCache,
    worktree_root: &Path,
    host_env: &BTreeMap<String, OsString>,
) -> SessionExports {
    let developer = DeveloperTools::detect()
        .map(|developer| developer.environment(host_env.get("PATH")))
        .unwrap_or_default();
    let commands = cache.environment(Consumer::Session, worktree_root, host_env, None);
    SessionExports {
        claude: utf8(&developer)
            .map(|(name, value)| {
                let assignment = escape(format!("{name}={value}").into());
                format!("    {assignment} \\\n")
            })
            .collect(),
        commands: utf8(&commands)
            .map(|(name, value)| format!("export {name}={}\n", escape(value.into())))
            .collect(),
    }
}

fn utf8(vars: &BTreeMap<String, OsString>) -> impl Iterator<Item = (&str, &str)> {
    vars.iter()
        .filter_map(|(name, value)| Some((name.as_str(), value.to_str()?)))
}

/// Let the session write the stage cache root, where its package-manager
/// caches live; the host package caches are not session-writable. The root
/// must exist when the session starts: Claude Code skips a missing
/// `allowWrite` path ([`StageCache::ensure`]).
pub fn apply_session_grant(cache: &StageCache, config: &mut MergedSandboxConfig) {
    let root = cache.root().display().to_string();
    if !config.filesystem.allow_write.contains(&root) {
        config.filesystem.allow_write.push(root);
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;

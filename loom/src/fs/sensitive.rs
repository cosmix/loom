//! Which project files are too sensitive for an agent to open, judged by name.
//!
//! The rule looks at the basename alone and is shared by every guard, so they
//! cannot disagree. A user may exempt files with `guard.sensitive_files_allow`,
//! read from the user config only: an agent can write a project file.
//!
//! `loom/src/commands/ask/payload.rs` keeps its own broader list on purpose: it
//! refuses to SEND a file to another model, where a false refusal is cheap.

mod walk;

use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path};

use anyhow::{bail, Result};
use glob::{MatchOptions, Pattern};

use crate::user_config::{load_reporting, UserConfig};

pub(crate) use walk::{sensitive_files, sensitive_files_near, LinkReach};

const EXACT_NAMES: &[&str] = &[
    ".env",
    ".envrc",
    ".netrc",
    "_netrc",
    ".pgpass",
    ".git-credentials",
    ".pypirc",
    ".htpasswd",
    ".credentials.json",
    "credentials.json",
    "secrets.yaml",
    "secrets.yml",
    "secrets.json",
    "secrets.toml",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "id_ecdsa_sk",
    "id_ed25519_sk",
];

const KEY_EXTENSIONS: &[&str] = &[".pem", ".key", ".p12", ".pfx", ".jks", ".keystore", ".ppk"];

/// Last dot segments that mark an env file as a committed template.
const TEMPLATE_SUFFIXES: &[&str] = &[
    "example", "sample", "template", "tpl", "dist", "defaults", "schema",
];

/// Whole names of the `<x>.env` form that are committed templates.
const TEMPLATE_ENV_NAMES: &[&str] = &["example.env", "sample.env", "template.env"];

/// Names no sensible allow glob covers; a glob matching one matches everything.
const PROBE_NAMES: &[&str] = &["zq9probe", "zq9.zq7probe", ".zq9probe"];

const GLOB_OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: false,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// File names of the public certificate bundles a system ships.
const CA_BUNDLES: &[&str] = &[
    "cert.pem",
    "cacert.pem",
    "ca-certificates.crt",
    "ca-bundle.crt",
    "ca-bundle.pem",
];

/// Whether a file of this name, owner and mode is one of the system's public
/// files and no secret of the user's: a certificate bundle, or anything root
/// owns that every user may read.
pub(crate) fn is_system_file(name: &str, uid: u32, mode: u32) -> bool {
    CA_BUNDLES.contains(&name) || (uid == 0 && mode & 0o004 != 0)
}

/// [`is_system_file`] of the canonical `target`, for a link that leaves its
/// project: closing the system's bundle would break TLS for the whole session.
pub(crate) fn is_system_target(target: &Path) -> bool {
    let Some(name) = target.file_name() else {
        return false;
    };
    std::fs::metadata(target)
        .is_ok_and(|meta| is_system_file(&name.to_string_lossy(), meta.uid(), meta.mode()))
}

/// Whether a basename is sensitive under the built-in rule, ignoring ASCII case.
pub(crate) fn is_sensitive_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let name = name.as_str();
    EXACT_NAMES.contains(&name)
        || KEY_EXTENSIONS.iter().any(|ext| name.ends_with(ext))
        || is_env_variant(name)
        || is_service_account(name)
}

fn is_env_variant(name: &str) -> bool {
    if !(name.starts_with(".env.") || name.ends_with(".env")) {
        return false;
    }
    let last = name.rsplit('.').next().unwrap_or(name);
    !TEMPLATE_SUFFIXES.contains(&last) && !TEMPLATE_ENV_NAMES.contains(&name)
}

fn is_service_account(name: &str) -> bool {
    (name.starts_with("service-account") || name.starts_with("service_account"))
        && name.ends_with(".json")
}

/// The sensitive-name rule together with the user's compiled allow globs.
pub(crate) struct SensitiveFiles {
    allow: Vec<Pattern>,
}

impl SensitiveFiles {
    /// The policy with the user config's allow list. Never fails.
    pub(crate) fn load() -> Self {
        let config = UserConfig::load();
        Self::with_allow(&split_list(config.sensitive_files_allow()))
    }

    /// [`Self::load`] without a word on stderr, for a hook: its refusal's tag
    /// must be the first line there. A broken config or glob allows nothing.
    pub(crate) fn load_quietly() -> Self {
        let config = load_reporting()
            .map(|loaded| loaded.config)
            .unwrap_or_default();
        let allow = split_list(config.sensitive_files_allow())
            .into_iter()
            .filter_map(|glob| compile(glob).ok())
            .collect();
        Self { allow }
    }

    /// The policy with `globs` as its allow list; an invalid glob is dropped.
    pub(crate) fn with_allow(globs: &[&str]) -> Self {
        let allow = globs
            .iter()
            .filter_map(|glob| match compile(glob) {
                Ok(pattern) => Some(pattern),
                Err(error) => {
                    tracing::warn!("dropping a sensitive-file allow glob: {error}");
                    None
                }
            })
            .collect();
        Self { allow }
    }

    /// Whether `path` has a sensitive basename no allow glob covers. Reads
    /// nothing from the filesystem.
    pub(crate) fn matches(&self, path: &Path) -> bool {
        let Some(name) = path.file_name() else {
            return false;
        };
        is_sensitive_name(&name.to_string_lossy())
            && !self.allow.iter().any(|pattern| covers(pattern, path))
    }
}

/// The entries of a comma-separated allow list.
fn split_list(raw: &str) -> Vec<&str> {
    raw.split(',')
        .map(str::trim)
        .filter(|glob| !glob.is_empty())
        .collect()
}

/// Reject an allow list holding an invalid or match-everything glob.
pub(crate) fn check_allow_list(raw: &str) -> Result<()> {
    split_list(raw)
        .into_iter()
        .try_for_each(|glob| compile(glob).map(drop))
}

fn compile(glob: &str) -> Result<Pattern> {
    // The list is split at commas, which would cut a brace list apart.
    if glob.contains(['{', '}']) {
        bail!("{glob:?} holds braces, which the allow list cannot express; write one glob per name, separated by commas");
    }
    let pattern = match Pattern::new(glob) {
        Ok(pattern) => pattern,
        Err(error) => bail!("{glob:?} is not a valid glob: {error}"),
    };
    let matches_all = PROBE_NAMES.iter().any(|name| {
        let path = format!("/zq9root/zq9dir/{name}");
        covers(&pattern, Path::new(&path))
    });
    if matches_all {
        bail!("{glob:?} matches every file; name the files to allow");
    }
    Ok(pattern)
}

/// A glob without `/` is matched against the basename. One with `/` is matched
/// against the whole path and every trailing run of whole components.
fn covers(pattern: &Pattern, path: &Path) -> bool {
    let matches = |text: &str| pattern.matches_with(text, GLOB_OPTIONS);
    if !pattern.as_str().contains('/') {
        return path
            .file_name()
            .is_some_and(|name| matches(&name.to_string_lossy()));
    }
    // A run holding `..` does not name the directories it spells, so only the
    // components after the last one take part.
    let mut names = Vec::new();
    let mut climbs = false;
    for component in path.components() {
        match component {
            Component::Normal(name) => names.push(name.to_string_lossy()),
            Component::ParentDir => {
                climbs = true;
                names.clear();
            }
            _ => {}
        }
    }
    (!climbs && matches(&path.to_string_lossy()))
        || (0..names.len()).any(|start| matches(&names[start..].join("/")))
}

/// A temp tree of fake files, for the tests of the layers over [`sensitive_files`].
#[cfg(test)]
pub(crate) use walk::tests::tree;

#[cfg(test)]
#[path = "sensitive_tests.rs"]
mod tests;

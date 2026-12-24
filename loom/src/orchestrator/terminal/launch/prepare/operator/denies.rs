//! The denies a foreground session's capsule holds beyond a stage's: the
//! operator's secret files and a moved config directory. The file tools are
//! held to `denyRead` by `credential-guard.sh`, never by a `Read(...)` rule.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::super::super::wrapper::absolute;
use super::Environment;
use crate::claude::CONFIG_DIR_ENV;

/// The provider variables that name a file holding a secret.
const SECRET_FILE_NAMES: [&str; 9] = [
    "GOOGLE_APPLICATION_CREDENTIALS",
    "AWS_SHARED_CREDENTIALS_FILE",
    "AWS_WEB_IDENTITY_TOKEN_FILE",
    "AWS_CONFIG_FILE",
    "CLAUDE_CODE_CLIENT_KEY",
    "ANTHROPIC_IDENTITY_TOKEN_FILE",
    "AZURE_FEDERATED_TOKEN_FILE",
    "AZURE_CLIENT_CERTIFICATE_PATH",
    "AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE",
];

/// The provider variables that name a directory of secrets.
const SECRET_DIR_NAMES: [&str; 2] = ["CLOUDSDK_CONFIG", "AZURE_CONFIG_DIR"];

/// The path the non-empty variable `name` holds, resolved where it exists.
fn named_path(repo_root: &Path, source: &Environment, name: &str) -> Option<PathBuf> {
    let (_, value) = source.iter().find(|(held, _)| held == name)?;
    (!value.is_empty()).then(|| absolute(&repo_root.join(value)))
}

/// The directory `CLAUDE_CONFIG_DIR` names.
pub(super) fn config_dir(repo_root: &Path, source: &Environment) -> Option<PathBuf> {
    named_path(repo_root, source, CONFIG_DIR_ENV)
}

/// `path` as text a deny can name literally.
fn literal(path: &Path) -> Result<&str> {
    let text = path.to_str();
    match text.filter(|text| !text.contains(['*', '?', '[', '{'])) {
        Some(text) => Ok(text),
        None => bail!(
            "cannot deny {}: not UTF-8, or holds a glob character",
            path.display()
        ),
    }
}

/// The read denies, in the `//` spelling of an absolute path, for the existing
/// secrets `source` names: the login file under a moved config directory, the
/// files and directories of the provider variables. The login in
/// `~/.claude` is in every session's denies; an absent path needs none.
pub(super) fn operator_read_denies(repo_root: &Path, source: &Environment) -> Result<Vec<String>> {
    let login = config_dir(repo_root, source).map(|dir| dir.join(".credentials.json"));
    let files = SECRET_FILE_NAMES
        .iter()
        .filter_map(|name| named_path(repo_root, source, name));
    let files = login.into_iter().chain(files).filter(|path| path.is_file());
    let dirs = SECRET_DIR_NAMES
        .iter()
        .filter_map(|name| named_path(repo_root, source, name))
        .filter(|path| path.is_dir());
    files
        .chain(dirs)
        .map(|path| Ok(format!("/{}", literal(&path)?)))
        .collect()
}

/// Repeat under `dir` each write deny `settings` holds on a surface of
/// `~/.claude`, and on `~/.claude.json`, in both layers. A surface absent from
/// `dir` gets none: a deny on an absent path leaves a placeholder.
pub(super) fn deny_moved_surfaces(settings: &mut Value, dir: &Path) -> Result<()> {
    let writes = settings
        .pointer("/sandbox/filesystem/denyWrite")
        .and_then(Value::as_array)
        .context("the session capsule has no write deny list")?;
    let moved: Vec<PathBuf> = writes
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|path| match path.strip_prefix("~/.claude/") {
            Some(surface) => Some(dir.join(surface)),
            None => (path == "~/.claude.json").then(|| dir.join(".claude.json")),
        })
        .filter(|path| path.exists())
        .collect();
    for path in moved {
        let text = literal(&path)?;
        let tail = if path.is_dir() { "/**" } else { "" };
        let rule = format!("Edit(/{text}{tail})");
        push_entry(settings, "/sandbox/filesystem/denyWrite", json!(text))?;
        push_entry(settings, "/permissions/deny", json!(rule))?;
    }
    Ok(())
}

/// Append `entry` to the list at `pointer`.
pub(super) fn push_entry(settings: &mut Value, pointer: &str, entry: Value) -> Result<()> {
    settings
        .pointer_mut(pointer)
        .and_then(Value::as_array_mut)
        .with_context(|| format!("the session capsule has no list at {pointer}"))?
        .push(entry);
    Ok(())
}

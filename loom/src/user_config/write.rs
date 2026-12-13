//! The write half of `~/.loom/config.toml`: [`set`] and [`unset`].
//!
//! Split out of `mod.rs` to keep that file under Rule 17's 400-line limit once
//! the unset path joined the set path. `mod.rs` keeps the struct, the loaders
//! and the resolved getters; this file owns everything that mutates the file,
//! and re-exports through `mod.rs` so callers still say
//! `crate::user_config::set`.
//!
//! All writes use [`update`], which holds the directory lock through publication
//! and may create the user config directory.

use std::path::Path;

use anyhow::{Context, Result};
use toml_edit::DocumentMut;

use super::{keys::ValueKind, parse_document_lenient, write_config_path, ConfigValue, KeySpec};

/// Read-modify-write `spec`'s key in `~/.loom/config.toml`, creating the
/// section if absent. Comments and unrelated keys are preserved verbatim
/// (`toml_edit::DocumentMut`). An empty string clears a free-text key.
///
/// Returns the rendered value `spec` resolved to just before and just after the
/// write, both captured inside the same locked read-modify-write. A caller that
/// instead re-read the config before and after this call
/// (`commands::config::set_key` used to) could report a value written by a
/// concurrent `set` that raced it — `loom` is invoked concurrently from shell
/// hooks, so that race is real.
pub fn set(spec: &KeySpec, value: ConfigValue) -> Result<(ConfigValue, ConfigValue)> {
    set_in(&write_config_path()?, spec, value)
}

/// [`set`] factored over an explicit path so tests can exercise the
/// read-modify-write behavior against a temp file instead of the real
/// `~/.loom/config.toml`.
pub(crate) fn set_in(
    path: &Path,
    spec: &KeySpec,
    value: ConfigValue,
) -> Result<(ConfigValue, ConfigValue)> {
    locked_edit(path, spec, |doc| set_value(doc, path, spec, &value))
}

pub(super) fn set_all(entries: &[(&KeySpec, &ConfigValue)]) -> Result<()> {
    let path = write_config_path()?;
    update(&path, |_, doc| {
        for &(spec, value) in entries {
            set_value(doc, &path, spec, value)?;
        }
        Ok(())
    })
}

pub(super) fn clears_key(spec: &KeySpec, value: &ConfigValue) -> bool {
    spec.kind == ValueKind::String && matches!(value, ConfigValue::Text(text) if text.is_empty())
}

fn set_value(
    doc: &mut DocumentMut,
    path: &Path,
    spec: &KeySpec,
    value: &ConfigValue,
) -> Result<()> {
    if clears_key(spec, value) {
        remove_value(doc, spec);
        return Ok(());
    }
    let table = doc
        .entry(spec.section)
        .or_insert(toml_edit::table())
        .as_table_like_mut()
        .ok_or_else(|| {
            anyhow::anyhow!("[{}] in {} is not a table", spec.section, path.display())
        })?;
    table.insert(spec.field, toml_edit::Item::Value(value.to_toml_edit()));
    Ok(())
}

/// Remove `spec`'s key from `~/.loom/config.toml`, reverting it to loom's
/// built-in default. Absent already, this is a no-op that still reports the
/// resolved value either side.
///
/// Returns the same before/after pair as [`set`], captured under the same lock
/// and for the same reason.
pub fn unset(spec: &KeySpec) -> Result<(ConfigValue, ConfigValue)> {
    unset_in(&write_config_path()?, spec)
}

/// [`unset`] against an explicit path, the test seam [`set_in`] is.
///
/// An emptied section is LEFT in place, unlike the workspace config's
/// [`crate::fs::work_dir::remove_key`]. Both resolve key by key, so a keyless
/// section changes nothing an operator can observe in either file — this one
/// just optimizes for a different property, preserving the comments attached
/// to the section header, which removing an emptied section would discard and
/// [`set_in`] promises to keep.
pub(crate) fn unset_in(path: &Path, spec: &KeySpec) -> Result<(ConfigValue, ConfigValue)> {
    locked_edit(path, spec, |doc| {
        remove_value(doc, spec);
        Ok(())
    })
}

fn remove_value(doc: &mut DocumentMut, spec: &KeySpec) {
    if let Some(table) = doc
        .get_mut(spec.section)
        .and_then(|item| item.as_table_like_mut())
    {
        table.remove(spec.field);
    }
}

/// Apply `edit` to `~/.loom/config.toml` under the exclusive
/// parent-directory lock, reporting what `spec` resolved to on either side of
/// it.
///
/// The whole sequence — the before-read, the edit, the after-read and the
/// crash-atomic write — happens inside one [`crate::fs::locking::locked_update`]
/// call, so the pair returned always describes a state this process actually
/// wrote, never one a concurrent writer interleaved.
fn locked_edit<F>(path: &Path, spec: &KeySpec, edit: F) -> Result<(ConfigValue, ConfigValue)>
where
    F: FnOnce(&mut DocumentMut) -> Result<()>,
{
    let mut old_new: Option<(ConfigValue, ConfigValue)> = None;
    update(path, |existing, doc| {
        let old = resolved(existing, spec);
        edit(doc)?;
        old_new = Some((old, resolved(&doc.to_string(), spec)));
        Ok(())
    })?;
    old_new.ok_or_else(|| anyhow::anyhow!("locked_edit: locked_update returned without a value"))
}

fn update(path: &Path, edit: impl FnOnce(&str, &mut DocumentMut) -> Result<()>) -> Result<()> {
    crate::fs::locking::locked_update(path, |existing| {
        require_writable(path)?;
        let mut doc: DocumentMut = existing.parse().with_context(|| {
            format!(
                "refusing to rewrite unparseable user config at {}",
                path.display()
            )
        })?;
        edit(&existing, &mut doc)?;
        Ok(doc.to_string())
    })
}

// Renaming over a file only requires write access to its directory.
pub(super) fn require_writable(path: &Path) -> Result<()> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.permissions().readonly() => {
            anyhow::bail!("{} is read-only", path.display())
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("cannot inspect {}", path.display())),
    }
}

/// What `spec` resolves to in `text`, built-in default included. An
/// unparseable file renders as all-defaults here rather than failing: the
/// caller is about to refuse the write for that same reason, with a message
/// naming the file.
fn resolved(text: &str, spec: &KeySpec) -> ConfigValue {
    parse_document_lenient(text)
        .map(|(config, _)| config)
        .unwrap_or_default()
        .value_of(spec)
        .0
}

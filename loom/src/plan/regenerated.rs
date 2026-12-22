//! Regenerated paths (decision U3): globs of files a command writes and nobody edits by hand.
//! The entries come from `loom.regenerated`; `loom init` snapshots them into the work directory
//! and every later reader uses the snapshot, never the plan file.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use toml_edit::DocumentMut;

use crate::fs::work_dir::{read_config, update_config};
use crate::plan::schema::{is_wild, RegeneratedPath};
use crate::verify::contracts::{harness_matches, normalize};

/// Section of the work directory's `config.toml` that holds the entries `loom init` copied.
const SECTION: &str = "plan_regenerated";

/// The `[plan_regenerated]` table: the entries sit under one key.
#[derive(Debug, Serialize, Deserialize)]
struct Snapshot {
    entries: Vec<RegeneratedPath>,
}

/// `entry` of a stage's `files:` or a unit's `owns:`, both written relative to the stage's
/// `working_dir`, as a path (or glob) from the repository root.
pub fn from_root(working_dir: &str, entry: &str) -> String {
    crate::context::rank_source::join_working_dir(Some(working_dir), entry)
        .unwrap_or_else(|| normalize(entry))
}

/// Whether `path` (from the repository root) falls under a glob of any entry.
pub fn is_regenerated(path: &str, entries: &[RegeneratedPath]) -> bool {
    let path = normalize(path);
    entries.iter().any(|entry| entry_matches(&path, entry))
}

/// The entries whose globs match `path`, in the order of `entries`.
pub fn matching<'a>(path: &str, entries: &'a [RegeneratedPath]) -> Vec<&'a RegeneratedPath> {
    let path = normalize(path);
    entries
        .iter()
        .filter(|entry| entry_matches(&path, entry))
        .collect()
}

/// Whether the normalized `path` falls under an entry of `entry.paths`: matched as a glob, equal
/// to it, below it when it is literal, or the directory a trailing `/**` names. The entries are
/// normalized the same way, so `./uv.lock` in the plan matches `uv.lock`.
fn entry_matches(path: &str, entry: &RegeneratedPath) -> bool {
    let mut globs: Vec<String> = entry.paths.iter().map(|glob| normalize(glob)).collect();
    let directories: Vec<String> = globs
        .iter()
        .filter_map(|glob| glob.strip_suffix("/**").map(str::to_owned))
        .collect();
    globs.extend(directories);
    let named = globs.iter().any(|glob| {
        path.strip_prefix(glob.as_str())
            .is_some_and(|rest| rest.is_empty() || (rest.starts_with('/') && !is_wild(glob)))
    });
    named || harness_matches(path, &globs)
}

/// Replace the regenerated-paths snapshot; no entries removes the section.
pub fn write_snapshot(work_dir: &Path, entries: &[RegeneratedPath]) -> Result<()> {
    let snapshot = Snapshot {
        entries: entries.to_vec(),
    };
    let rendered = toml::to_string_pretty(&BTreeMap::from([(SECTION, snapshot)]))
        .context("Failed to render the [plan_regenerated] section")?;
    let rendered: DocumentMut = rendered
        .parse()
        .context("Failed to re-parse the rendered [plan_regenerated] section")?;
    update_config(work_dir, |doc| {
        match rendered.get(SECTION).filter(|_| !entries.is_empty()) {
            Some(item) => doc.insert(SECTION, item.clone()),
            None => doc.remove(SECTION),
        };
        Ok(())
    })
}

/// The snapshot's entries; a missing section is no entries.
pub fn read_snapshot(work_dir: &Path) -> Result<Vec<RegeneratedPath>> {
    let doc = read_config(work_dir)?;
    let value: toml::Value =
        toml::from_str(&doc.to_string()).context("Failed to parse config.toml as TOML")?;
    let Some(section) = value.get(SECTION).cloned() else {
        return Ok(Vec::new());
    };
    let snapshot: Snapshot = section
        .try_into()
        .context("Failed to deserialize the [plan_regenerated] section")?;
    Ok(snapshot.entries)
}

#[cfg(test)]
mod tests;

//! Collects execution models from Claude spawns and native worker threads.

use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

use serde_json::Value;

use super::codex_jobs::native_records;
use super::sanitize::valid_stage_id;
use crate::context::untrusted::inline_safe;
use crate::fs::safe_read::open_regular_no_follow;
use crate::fs::work_dir::WorkDir;
use crate::native_worker::index::{threads_in, StageRecords};
use crate::utils::model_display::model_with_effort;

/// Most of one ledger the collector reads.
///
/// The collector re-reads the spawn ledger for every stage once a second, so an
/// unbounded read is an unbounded per-second allocation. A spawn row is a few
/// hundred bytes, so 256 KiB covers several hundred subagents on a single
/// stage — far past anything a real stage records — while capping the read.
const MAX_LEDGER_BYTES: u64 = 256 * 1024;

/// Most distinct model names kept for one stage.
///
/// A stage runs a handful of tiers; there are fewer than eight model names in
/// the whole allocation table. Past that the list has stopped identifying who
/// did the work and started being a payload a ledger file's author controls.
const MAX_EXECUTION_MODELS: usize = 8;

/// Return distinct execution model display names recorded for one stage.
pub fn execution_models_for_stage(work_dir: &WorkDir, stage_id: &str) -> Vec<String> {
    execution_models_in(work_dir, stage_id, &native_records(work_dir, stage_id))
}

/// As [`execution_models_for_stage`], with the stage's native records already loaded.
pub(super) fn execution_models_in(
    work_dir: &WorkDir,
    stage_id: &str,
    native: &StageRecords,
) -> Vec<String> {
    if !valid_stage_id(stage_id) {
        return Vec::new();
    }

    // A linked worktree can use a trusted symlink for `.loom/work`; every
    // ledger beneath its resolved root is still opened without following links.
    let Ok(root) = std::fs::canonicalize(work_dir.root()) else {
        return Vec::new();
    };
    let stage_dir = root.join("subagents").join(stage_id);
    let mut models = Vec::new();
    let mut seen = HashSet::new();
    append_models(
        &root,
        &stage_dir.join("spawns.jsonl"),
        &mut seen,
        &mut models,
    );
    for thread in threads_in(native) {
        if models.len() < MAX_EXECUTION_MODELS {
            let name = display_name(&thread.requested_model, Some(&thread.requested_effort));
            append_model(&requested(&name), &mut seen, &mut models);
        }
    }
    models
}

fn append_models(root: &Path, path: &Path, seen: &mut HashSet<String>, models: &mut Vec<String>) {
    for row in json_lines(root, path) {
        if models.len() >= MAX_EXECUTION_MODELS {
            return;
        }

        let Some(model) = row.get("model").and_then(Value::as_str) else {
            continue;
        };
        let effort = row.get("effort").and_then(Value::as_str);

        // Flatten BEFORE the dedup key is taken. The renderers only ever show
        // the flattened form, so `"sonnet\u{200B}"` and `"sonnet "` are one
        // display name; deduping on the raw name let both through and drew two
        // rows reading `sonnet`. Flattening first also trims, and keeps a
        // trailing zero-width character from hiding a `-YYYYMMDD` date stamp
        // from model-name normalization.
        append_model(&display_name(model, effort), seen, models);
    }
}

/// `model/effort`, or the model alone when no effort is known. Both parts are flattened and
/// the model normalized first, so the dedup key is the string the renderers show.
fn display_name(model: &str, effort: Option<&str>) -> String {
    let model = normalize_model(&inline_safe(model));
    if model.is_empty() {
        return model;
    }
    let effort = effort.map(inline_safe);
    model_with_effort(&model, effort.as_deref())
}

fn requested(name: &str) -> String {
    format!("{name} (requested)")
}

fn append_model(display_name: &str, seen: &mut HashSet<String>, models: &mut Vec<String>) {
    if !display_name.is_empty() && seen.insert(display_name.into()) {
        models.push(display_name.into());
    }
}

/// Parse the rows of a JSONL ledger, reading at most [`MAX_LEDGER_BYTES`].
///
/// A cap truncates the last row rather than the file, and a truncated row
/// fails to parse and is dropped like any other malformed one; the bytes are
/// decoded lossily so a cut multi-byte character costs that row alone and not
/// the whole read.
fn json_lines(root: &Path, path: &Path) -> Vec<Value> {
    let Ok(relative) = path.strip_prefix(root) else {
        return Vec::new();
    };
    let Some(relative) = relative.to_str() else {
        return Vec::new();
    };
    let Ok(Some(file)) = open_regular_no_follow(root, relative, libc::O_RDONLY) else {
        return Vec::new();
    };
    let mut bytes = Vec::new();
    if file.take(MAX_LEDGER_BYTES).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }

    String::from_utf8_lossy(&bytes)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

fn normalize_model(model: &str) -> String {
    crate::utils::model_display::normalize_model(model).to_string()
}

#[cfg(test)]
#[path = "execution_models_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "execution_models_native_tests.rs"]
mod native_tests;

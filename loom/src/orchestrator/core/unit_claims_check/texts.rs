//! The texts the claim checks read: the plan file and all its inputs in the
//! stage worktree.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result};

use crate::fs::safe_read::{read_bounded, OverLimit};
use crate::fs::work_dir::WorkDir;
use crate::models::stage::UnitSpec;
use crate::plan::claims::ClaimText;
use crate::plan::inputs;

pub(super) const MAX_CLAIM_TEXT_BYTES: u64 = 1024 * 1024; // Same bound as loom plan verify.

pub(crate) fn read_claim_texts(
    work_dir: &Path,
    worktree: &Path,
    units: &[UnitSpec],
) -> Result<Vec<ClaimText>> {
    let worktree = worktree.canonicalize()?;
    let paths: Vec<PathBuf> = match crate::fs::get_source_path(work_dir)? {
        Some(plan) => {
            let plan = relative_plan_path(work_dir, &worktree, plan)?;
            let inputs = inputs::collect_inputs(&worktree, &plan)?;
            inputs.files.into_keys().collect()
        }
        None => units
            .iter()
            .map(|unit| PathBuf::from(&unit.brief))
            .collect(),
    };
    let mut sources = BTreeSet::new();
    let mut texts = Vec::new();
    for path in paths {
        if let Some(text) = read_claim_text(&worktree, &path)? {
            if sources.insert(text.source.clone()) {
                texts.push(text);
            }
        }
    }
    Ok(texts)
}

fn relative_plan_path(work_dir: &Path, worktree: &Path, plan: PathBuf) -> Result<PathBuf> {
    if !plan.is_absolute() {
        return Ok(plan);
    }
    if let Ok(path) = plan.strip_prefix(worktree) {
        return Ok(path.to_path_buf());
    }
    let root = WorkDir::new(work_dir)?
        .main_project_root()
        .context("cannot determine repository root for the plan path")?
        .canonicalize()?;
    let path = plan
        .strip_prefix(root)
        .context("plan path is outside the repository")?;
    Ok(path.to_path_buf())
}

fn read_claim_text(worktree: &Path, path: &Path) -> Result<Option<ClaimText>> {
    if path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return Ok(None);
    }
    let path: PathBuf = path
        .components()
        .filter(|part| *part != Component::CurDir)
        .collect();
    let full = worktree.join(&path);
    let Ok(meta) = std::fs::symlink_metadata(&full) else {
        return Ok(None);
    };
    // A regular final component can still sit under a symlinked directory.
    if !meta.is_file() || full.canonicalize().ok().as_ref() != Some(&full) {
        return Ok(None);
    }
    let source = path.to_string_lossy().replace('\\', "/");
    let text = if source.ends_with(".md") && meta.len() <= MAX_CLAIM_TEXT_BYTES {
        match read_bounded(worktree, &path, MAX_CLAIM_TEXT_BYTES as usize) {
            Ok(bytes) => String::from_utf8(bytes).unwrap_or_default(),
            Err(error) if error.is::<OverLimit>() => String::new(),
            Err(error) => return Err(error),
        }
    } else {
        String::new()
    };
    Ok(Some(ClaimText { source, text }))
}

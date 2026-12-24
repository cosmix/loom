//! The roots a session could write, over every stage of the plan, and the
//! daemon PATH entries that lie outside them.

use anyhow::Result;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::absolute;
use crate::fs::docs_root::DocsRoot;
use crate::sandbox::control_surfaces::{session_writable_roots, WritableRootInputs};
use crate::sandbox::settings::policy::relocated_homes;
use crate::stage_cache::StageCache;

/// The stage's cache root, not yet created. Test builds keep it inside the
/// test's own work dir, as scratch directories are, so no launch test writes
/// the operator's cache.
pub(super) fn resolve_stage_cache(
    work_dir: &Path,
    repo_root: &Path,
    stage_id: &str,
) -> Result<StageCache> {
    if cfg!(test) {
        let home = absolute(work_dir).join("cache-home");
        StageCache::resolve(repo_root, stage_id, &home, None)
    } else {
        crate::verify::criteria::stage_cache_for(work_dir, stage_id)
    }
}

/// Every root a session could write, over every stage in the plan (their
/// merged `allowWrite` entries and each stage's cache root), with the caches below
/// a relocated cargo or rustup home.
pub(super) fn writable_roots(
    work_dir: &Path,
    repo_root: &Path,
    scratch_root: &Path,
    home: Option<&Path>,
    docs_root: &DocsRoot,
) -> Vec<PathBuf> {
    let plan = crate::fs::work_dir::read_plan_sandbox(work_dir)
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut allow_write = Vec::new();
    let mut cache_roots = Vec::new();
    for stage in crate::fs::stage_store::list_all_stages(work_dir).unwrap_or_default() {
        if let Ok(cache) = resolve_stage_cache(work_dir, repo_root, &stage.id) {
            cache_roots.push(cache.root().to_path_buf());
        }
        let mut merged =
            crate::sandbox::merge_config(&plan, &stage.sandbox, stage.stage_type, docs_root);
        crate::sandbox::expand_paths(&mut merged);
        allow_write.extend(merged.filesystem.allow_write);
    }
    if let Some(home) = home {
        allow_write.extend(relocated_homes(home, repo_root, scratch_root).allow_write());
    }
    let tmpdir = std::env::var_os("TMPDIR").map(PathBuf::from);
    let mut roots = session_writable_roots(&WritableRootInputs {
        repo_root,
        allow_write: &allow_write,
        scratch_root,
        home,
        tmpdir: tmpdir.as_deref(),
    });
    roots.extend(cache_roots);
    roots
}

/// `path_var`'s entries that are absolute, exist as directories, and
/// canonicalize outside every one of `writable_roots`, each kept in canonical
/// form, first occurrence winning. An entry that cannot be written back into a
/// PATH (non-UTF-8, or holding `:`) is dropped too.
pub(in super::super) fn hook_path_entries(
    path_var: &OsStr,
    writable_roots: &[PathBuf],
) -> Vec<PathBuf> {
    let roots: Vec<PathBuf> = writable_roots.iter().map(|root| absolute(root)).collect();
    let mut kept: Vec<PathBuf> = Vec::new();
    for entry in std::env::split_paths(path_var).filter(|entry| entry.is_absolute()) {
        let Ok(canonical) = entry.canonicalize() else {
            continue;
        };
        let representable = canonical.to_str().is_some_and(|text| !text.contains(':'));
        let writable = roots.iter().any(|root| canonical.starts_with(root));
        if canonical.is_dir() && representable && !writable && !kept.contains(&canonical) {
            kept.push(canonical);
        }
    }
    kept
}

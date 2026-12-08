//! `verification/<stage>/kept.json`: the acceptance passes of the stage's
//! latest completion run. Each call holds the stage lock, which also creates
//! the stage directory.

use super::*;
use crate::host_verify::kept::KeptPasses;

const KEPT_FILE: &str = "kept.json";

pub(crate) fn save_kept(work_dir: &Path, stage_id: &str, kept: &KeptPasses) -> Result<()> {
    let _lock = lock_stage(work_dir, stage_id)?;
    let rel = stage_rel(stage_id)?.join(KEPT_FILE);
    let bytes = serde_json::to_vec_pretty(kept).context("cannot encode the kept passes")?;
    replace_file(&open_root(work_dir)?, &rel, &bytes)
}

/// The stored passes. A file that does not parse holds none; one that cannot
/// be read safely is an error.
pub(crate) fn load_kept(work_dir: &Path, stage_id: &str) -> Result<Option<KeptPasses>> {
    let _lock = lock_stage(work_dir, stage_id)?;
    let rel = stage_rel(stage_id)?.join(KEPT_FILE);
    let bytes = read_in(work_dir, &rel, RECORD_MAX_BYTES)?;
    Ok(bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
}

/// Forget the stored passes; an absent file is fine.
pub(crate) fn remove_kept(work_dir: &Path, stage_id: &str) -> Result<()> {
    let _lock = lock_stage(work_dir, stage_id)?;
    let rel = stage_rel(stage_id)?.join(KEPT_FILE);
    safe_fs::safe_remove_in_workdir(open_root(work_dir)?.as_raw_fd(), &rel)
}

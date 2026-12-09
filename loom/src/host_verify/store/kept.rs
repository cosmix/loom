//! `verification/<stage>/kept.json`: the kept-pass ledger of the stage's
//! latest checks and completions (`host_verify::kept`). Each call holds the
//! stage lock, which also creates the stage directory.

use super::*;
use crate::host_verify::kept::KeptPasses;

const KEPT_FILE: &str = "kept.json";

/// Store `kept`. A record larger than [`load_kept`] reads is not written: the
/// stored file is removed instead, and the call fails.
pub(crate) fn save_kept(work_dir: &Path, stage_id: &str, kept: &KeptPasses) -> Result<()> {
    let _lock = lock_stage(work_dir, stage_id)?;
    let rel = stage_rel(stage_id)?.join(KEPT_FILE);
    let bytes = serde_json::to_vec_pretty(kept).context("cannot encode the kept passes")?;
    let root = open_root(work_dir)?;
    if bytes.len() > RECORD_MAX_BYTES {
        safe_fs::safe_remove_in_workdir(root.as_raw_fd(), &rel)?;
        bail!(
            "the kept passes take {} bytes, more than the {RECORD_MAX_BYTES} a record may; none are stored",
            bytes.len()
        );
    }
    replace_file(&root, &rel, &bytes)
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

//! A contract that fails ends the full checks remembered from before it. The
//! failing job's submission order is kept, and no file removed: the daemon can
//! remember an ended check only after the next job has started.

use std::path::Path;

use anyhow::{Context, Result};

use super::super::quiet::stage_rel;
use crate::host_verify::store_fs::{open_root, read_in, replace_file};
use crate::host_verify::JobRecord;

/// The submission order of the last job that saw a contract fail.
const FAILURE_ORDER_FILE: &str = ".contract-failed-order";

/// Let no full check submitted before `failed`, a job that saw a contract
/// fail, answer a later request. The caller holds the stage lock.
pub(crate) fn outdate_full_checks(work_dir: &Path, failed: &JobRecord) -> Result<()> {
    let order = failed.submission_order;
    if failure_order(work_dir, &failed.stage_id)?.is_some_and(|known| known >= order) {
        return Ok(());
    }
    let rel = stage_rel(&failed.stage_id)?.join(FAILURE_ORDER_FILE);
    replace_file(&open_root(work_dir)?, &rel, order.to_string().as_bytes())
}

/// Whether a contract failed in a job submitted after the full check `stored`.
pub(super) fn outdated(work_dir: &Path, stored: &JobRecord) -> Result<bool> {
    let failed = failure_order(work_dir, &stored.stage_id)?;
    Ok(failed.is_some_and(|order| stored.submission_order < order))
}

fn failure_order(work_dir: &Path, stage_id: &str) -> Result<Option<u64>> {
    let rel = stage_rel(stage_id)?.join(FAILURE_ORDER_FILE);
    let Some(bytes) = read_in(work_dir, &rel, 32)? else {
        return Ok(None);
    };
    std::str::from_utf8(&bytes)?
        .parse()
        .context("invalid order of the last contract failure")
        .map(Some)
}

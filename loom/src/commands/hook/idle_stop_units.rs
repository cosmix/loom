//! CU6: the Stop hook's rule for admitted, unspawned units.
#![allow(dead_code)] // Nothing calls these yet: replaced by stage claude-units.

use std::os::fd::OwnedFd;
use std::path::Path;

/// The rule blocks a stop at most this many times per session.
pub(super) const MAX_UNIT_STOP_BLOCKS: u32 = 3;

/// The block text while the stage's queue holds an admitted, unclaimed
/// Claude unit and the session's count is below the cap; None otherwise.
pub(super) fn unit_stop_reason(
    _work_dir: &Path,
    _stage_id: &str,
    _scratch: &OwnedFd,
) -> Option<String> {
    todo!("replaced by stage claude-units")
}

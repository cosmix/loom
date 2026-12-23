use std::path::Path;

use crate::native_worker::model::{NativeChild, NativeUnitState};

/// The `children:` line of `loom subagents status` and `result`; `None` without children.
/// Inert: returns None until replaced by stage native-subagents.
pub fn children_line(children: &[NativeChild]) -> Option<String> {
    let _ = children;
    None
}

/// NS5: the family section of the unit's review brief; `None` for a unit
/// whose children never ran. `changed`: the unit's files that changed;
/// `work_dir`: where the invocation's `provider.log` is read for the cap marker.
/// Inert: returns None until replaced by stage native-subagents.
pub fn family_record(
    work_dir: &Path,
    state: &NativeUnitState,
    changed: &[String],
) -> Option<String> {
    let _ = (work_dir, state, changed);
    None
}

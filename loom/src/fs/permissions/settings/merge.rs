//! Permission-list merge and attribution defaults for `.claude/settings.json`.

use anyhow::Result;
use serde_json::{json, Map, Value};

use super::require_object;
use crate::fs::permissions::constants::LOOM_PERMISSIONS;

/// Add the missing loom grants to `permissions.allow` and return their count.
///
/// Factored out of [`super::ensure_loom_permissions_inner`], which runs this
/// before migrating hooks, pruning read denies, and ensuring attribution.
pub(super) fn merge_permissions(settings_obj: &mut Map<String, Value>) -> Result<usize> {
    // Get or create permissions object
    let permissions = settings_obj
        .entry("permissions")
        .or_insert_with(|| json!({}));

    let permissions_obj = require_object(permissions, "permissions")?;

    // Get or create allow array
    let allow = permissions_obj.entry("allow").or_insert_with(|| json!([]));

    let allow_arr = allow
        .as_array_mut()
        .ok_or_else(|| anyhow::anyhow!("permissions.allow must be a JSON array"))?;

    // Collect existing permissions as strings for deduplication
    let existing: std::collections::HashSet<String> = allow_arr
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();

    // Add missing loom permissions
    let mut added_permissions = 0;
    for permission in LOOM_PERMISSIONS {
        if !existing.contains(*permission) {
            allow_arr.push(json!(permission));
            added_permissions += 1;
        }
    }

    Ok(added_permissions)
}

/// Turn off Claude Code's commit and PR attribution unless the repository
/// already sets its own `attribution` block. Returns whether it was added.
pub(super) fn ensure_no_attribution(settings_obj: &mut Map<String, Value>) -> bool {
    if settings_obj.contains_key("attribution") {
        return false;
    }
    settings_obj.insert(
        "attribution".to_string(),
        json!({ "commit": "", "pr": "", "sessionUrl": false }),
    );
    true
}

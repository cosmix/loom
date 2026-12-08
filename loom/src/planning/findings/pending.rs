//! Import previously generated run reviews into a feature's ledger.

use anyhow::{ensure, Context, Result};
use std::path::{Path, PathBuf};

use super::import::{candidates, import_candidates};
use crate::fs::docs_root::docs_root_for;
use crate::fs::safe_read::read_to_string_bounded;
use crate::planning::discover::MAX_DOC_BYTES;
use crate::planning::kinds::{self, DocKind};

/// Import the given repository-relative run review paths. The caller supplies the feature
/// because a run review's location alone does not identify its feature.
pub fn import_pending(root: &Path, feature: &str, review_paths: &[PathBuf]) -> Result<usize> {
    ensure!(
        kinds::is_feature_name(feature),
        "invalid feature name {feature:?}"
    );
    let docs_root = docs_root_for(root)?;
    let mut found = Vec::new();
    for path in review_paths {
        let DocKind::RunReview { slug } = kinds::classify(path, &docs_root) else {
            continue;
        };
        let text = read_to_string_bounded(root, path, MAX_DOC_BYTES)
            .with_context(|| format!("reading run review {}", path.display()))?;
        found.extend(candidates(root, &slug, &text));
    }
    import_candidates(root, &docs_root, feature, found)
}

//! Claims that name a symbol beside a path (P1): `pkg/dir.Symbol`, `pkg/Name`, `file.py:name`.
//! Extensions are read from the tracked and owned paths, never from a list of languages.

use std::collections::BTreeSet;

use anyhow::Result;

use super::paths::{owned_by, Known};
use super::TreeView;

/// `path` without the extension of its file name, and that extension; a dotfile has none.
fn split_extension(path: &str) -> Option<(&str, &str)> {
    let (stem, extension) = path.rsplit_once('.')?;
    let named = !stem.is_empty() && !stem.ends_with('/') && !extension.contains('/');
    named.then_some((stem, extension))
}

pub(super) fn extensions<'a>(paths: impl Iterator<Item = &'a String>) -> BTreeSet<String> {
    paths
        .filter_map(|path| split_extension(path))
        .map(|(_, extension)| extension.to_owned())
        .collect()
}

/// `span` without a `:name` or `@name` that follows a file name: `store.py:load`, `store.py@main`.
pub(super) fn cut_symbol(span: &str) -> &str {
    let last = span.rfind('/').map_or(0, |slash| slash + 1);
    match span[last..].find([':', '@']) {
        Some(at)
            if split_extension(&span[last..last + at]).is_some()
                && span[last + at + 1..].split('.').all(identifier) =>
        {
            &span[..last + at]
        }
        _ => span,
    }
}

fn identifier(name: &str) -> bool {
    name.starts_with(|ch: char| ch.is_alphabetic() || ch == '_')
        && name.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
}

fn has_uppercase(name: &str) -> bool {
    name.chars().any(char::is_uppercase)
}

impl Known {
    /// Whether the missing `claim` refers to a symbol of a package or file that is there:
    /// `module.symbol` (`internal/report.First`), or a symbol inside a tracked directory,
    /// bare (`store/LoadOrders`) or qualified by its type (`store/Store.Load`).
    pub(super) fn names_symbol(&self, tree: &dyn TreeView, claim: &str) -> Result<bool> {
        let Some((parent, last)) = claim.rsplit_once('/') else {
            return Ok(false);
        };
        let Some((stem, name)) = last.rsplit_once('.') else {
            return Ok(identifier(last) && tree.exists(parent)?);
        };
        if stem.is_empty() || !identifier(name) || self.extensions.contains(name) {
            return Ok(false);
        }
        let before = format!("{parent}/{stem}");
        let found = tree.exists(&before)?
            || self.is_directory(&before)
            || owned_by(&before, &self.owns)
            || (has_uppercase(name) && self.is_file_stem(&before));
        Ok(found || (has_uppercase(last) && identifier(stem) && tree.exists(parent)?))
    }

    /// Whether a tracked file is `path` plus an extension.
    fn is_file_stem(&self, path: &str) -> bool {
        self.files
            .iter()
            .any(|file| split_extension(file).is_some_and(|(stem, _)| stem == path))
    }
}

//! The stage document of a stage id, and its frontmatter fields.

use std::fs;
use std::path::{Path, PathBuf};

/// The result of looking a stage document up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StageFile {
    /// Exactly one regular, non-symlink document.
    Found(PathBuf),
    /// No document.
    Missing,
    /// An unsafe id, a symlinked candidate or more than one document: a
    /// caller that decides ownership must fail closed.
    Unsafe,
}

/// The document `stages/<id>.md` or `stages/<digits>-<id>.md` under
/// `work_dir`. Candidates come from `read_dir`, so no metacharacter in the id
/// can widen the match.
pub(crate) fn find(work_dir: &Path, stage_id: &str) -> StageFile {
    if !is_stage_id(stage_id) {
        return StageFile::Unsafe;
    }
    let stages = work_dir.join("stages");
    if !fs::symlink_metadata(&stages).is_ok_and(|meta| meta.is_dir()) {
        return StageFile::Missing;
    }
    let mut candidates = vec![stages.join(format!("{stage_id}.md"))];
    let suffix = format!("-{stage_id}.md");
    if let Ok(entries) = fs::read_dir(&stages) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(prefix) = name.to_str().and_then(|n| n.strip_suffix(&suffix)) else {
                continue;
            };
            if !prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit()) {
                candidates.push(entry.path());
            }
        }
    }
    let mut found = Vec::new();
    for candidate in candidates {
        match fs::symlink_metadata(&candidate) {
            Ok(meta) if meta.file_type().is_symlink() => return StageFile::Unsafe,
            Ok(meta) if meta.is_file() => found.push(candidate),
            _ => {}
        }
    }
    match found.len() {
        0 => StageFile::Missing,
        1 => StageFile::Found(found.remove(0)),
        _ => StageFile::Unsafe,
    }
}

/// The trimmed value of `field` in the frontmatter of `file`: a regular
/// non-symlink file whose first line is `---`, holding the field exactly once
/// before the closing `---`. Body text and incomplete or duplicated fields
/// never supply a value.
pub(crate) fn frontmatter_field(file: &Path, field: &str) -> Option<String> {
    if !is_field_name(field) || !fs::symlink_metadata(file).is_ok_and(|meta| meta.is_file()) {
        return None;
    }
    let text = fs::read_to_string(file).ok()?;
    let mut lines = text.split('\n');
    if lines.next()? != "---" {
        return None;
    }
    let mut value = None;
    let mut count = 0;
    for line in lines {
        if line == "---" {
            return (count == 1).then_some(value).flatten();
        }
        if let Some(rest) = line.strip_prefix(field).and_then(|r| r.strip_prefix(':')) {
            count += 1;
            value = Some(rest.trim().to_string());
        }
    }
    None
}

/// `[A-Za-z0-9_-]+`: the shape of a stage or session id loom writes.
pub(crate) fn is_stage_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `[a-z][a-z0-9_-]*`.
fn is_field_name(field: &str) -> bool {
    let mut bytes = field.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

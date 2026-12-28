//! The paths a link-following walk reads files by.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// The bounds of the walk for links, those of the walk that found the files.
const ENTRIES: usize = 5_000;
const DEPTH: usize = 5;

/// Each of the canonical `files` as the paths below the canonical `root` that
/// read it: its own when it lies there, and every link leading to it. One with
/// neither stays as it is.
pub(super) fn read_paths(root: &Path, files: Vec<PathBuf>) -> Vec<PathBuf> {
    let links = links(root);
    files
        .into_iter()
        .flat_map(|file| {
            let mut paths: Vec<PathBuf> = links
                .iter()
                .filter(|(_, target)| *target == file)
                .map(|(link, _)| link.clone())
                .collect();
            if paths.is_empty() || file.starts_with(root) {
                paths.push(file);
            }
            paths
        })
        .collect()
}

/// The links below `root`, each with the file it resolves to.
fn links(root: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([(root.to_path_buf(), 0)]);
    let mut seen = 0;
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten().take(ENTRIES - seen) {
            seen += 1;
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < DEPTH && entry.file_name() != ".git" {
                queue.push_back((entry.path(), depth + 1));
            } else if let Some(target) = kind
                .is_symlink()
                .then(|| entry.path().canonicalize().ok())
                .flatten()
            {
                found.push((entry.path(), target));
            }
        }
    }
    found
}

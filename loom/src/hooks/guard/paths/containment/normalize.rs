use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use super::scratch::{strip_scratch_prefix, BRACED_SCRATCH};
use super::Resolver;

impl Resolver<'_> {
    pub(crate) fn normalize_path(&self, base: &Path, path: &str) -> Option<PathBuf> {
        if path.contains(['`', '\0']) {
            return None;
        }
        let full = if let Some(tail) = path.strip_prefix('~').filter(|tail| path_suffix(tail)) {
            let home = self.ctx.var("HOME")?;
            join_expansion(Path::new(&home), tail)?
        } else if let Some(tail) = strip_scratch_prefix(path).filter(|tail| path_suffix(tail)) {
            if !self.scratch_expand {
                return None;
            }
            join_expansion(self.scratch_root()?, tail)?
        } else {
            if path.starts_with('~') || path.contains('$') {
                return None;
            }
            let path = Path::new(path);
            if path.is_absolute() {
                path.to_path_buf()
            } else if base.is_absolute() {
                base.join(path)
            } else {
                return None;
            }
        };
        normalize_absolute(&full)
    }

    pub(crate) fn normalize_word(&self, base: &Path, word: &str) -> Option<PathBuf> {
        let rest = word.strip_prefix(BRACED_SCRATCH).unwrap_or(word);
        if rest.contains(['\\', '*', '?', '[', '{']) {
            return None;
        }
        self.normalize_path(base, word)
    }
}

fn path_suffix(tail: &str) -> bool {
    tail.is_empty() || tail.starts_with('/')
}

fn join_expansion(root: &Path, tail: &str) -> Option<PathBuf> {
    if !root.is_absolute() || tail.contains('$') {
        return None;
    }
    Some(root.join(tail.trim_start_matches('/')))
}

fn normalize_absolute(path: &Path) -> Option<PathBuf> {
    let mut built = PathBuf::from("/");
    for component in path.components() {
        match component {
            Component::Normal(name) => built.push(name),
            Component::ParentDir => {
                if let Some(physical) = physical_directory(&built).ok()? {
                    built = physical;
                }
                built.pop();
            }
            _ => {}
        }
    }
    physical_prefix(&built)
}

pub(super) fn physical_directory(dir: &Path) -> std::io::Result<Option<PathBuf>> {
    match fs::metadata(dir) {
        Ok(meta) if meta.is_dir() => dir.canonicalize().map(Some),
        Ok(_) => Ok(None),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

pub(super) fn physical_prefix(path: &Path) -> Option<PathBuf> {
    for head in path.ancestors() {
        if let Some(physical) = physical_directory(head).ok()? {
            let tail = path.strip_prefix(head).ok()?;
            return Some(if tail.as_os_str().is_empty() {
                physical
            } else {
                physical.join(tail)
            });
        }
    }
    None
}

//! The files a general shell glob reaches: the one directory it names is
//! listed, and a glob in a directory part is followed by a bounded walk. Only
//! a command that opens its operands gets this far.

use std::fs::{self, DirEntry};
use std::path::{Component, Path, PathBuf};

use super::judge::{absolute_forms, has_sensitive_name, Judge};
use super::names;
use crate::fs::sensitive::{sensitive_files_near, LinkReach};

/// The most entries of a directory held against a glob.
const MAX_LISTED: usize = 4_096;

impl Judge {
    /// The sensitive file in the directory `parent` that the glob `name` reaches.
    pub(super) fn listed_glob(
        &self,
        dir: Option<&Path>,
        parent: &str,
        name: &str,
    ) -> Option<PathBuf> {
        let parent = if parent.is_empty() { "." } else { parent };
        let pattern = names::shell_pattern(name)?;
        let reaches = |entry: &DirEntry| {
            names::shell_matches(&pattern, &entry.file_name().to_string_lossy())
                && (has_sensitive_name(&entry.path())
                    || entry.file_type().is_ok_and(|kind| kind.is_symlink()))
        };
        absolute_forms(dir, parent).into_iter().find_map(|base| {
            fs::read_dir(base)
                .ok()?
                .take(MAX_LISTED)
                .flatten()
                .filter(reaches)
                .map(|entry| entry.path())
                .find(|path| self.closes(path))
        })
    }

    /// The sensitive file the glob `text`, with a glob in a directory part,
    /// reaches. The walk starts at the directories written out in full.
    pub(super) fn walked_glob(&self, dir: Option<&Path>, text: &str) -> Option<PathBuf> {
        let mut fixed = PathBuf::new();
        let mut rest = Vec::new();
        for part in Path::new(text).components() {
            let part = part.as_os_str().to_str()?;
            if rest.is_empty() && !names::has_glob(part) {
                fixed.push(part);
            } else if part != Component::CurDir.as_os_str() {
                rest.push(part);
            }
        }
        let fixed = fixed.to_str().filter(|fixed| !fixed.is_empty());
        let base = self.directory_at(dir, fixed.unwrap_or("."))?;
        let base = base.canonicalize().ok()?;
        let pattern = names::shell_pattern(&rest.join("/"))?;
        let reaches = |file: &Path| {
            let below = file.strip_prefix(&base).ok().and_then(Path::to_str);
            below.is_some_and(|below| names::shell_matches(&pattern, below)) && self.closes(file)
        };
        let found = sensitive_files_near(&base, LinkReach::Anywhere, 1, &reaches);
        found.into_iter().next()
    }
}

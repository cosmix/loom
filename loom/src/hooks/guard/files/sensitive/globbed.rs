//! The files a general shell glob reaches: the one directory it names is
//! listed, and a glob in a directory part is followed by a bounded walk. Only
//! a command that opens its operands gets this far.

use std::fs;
use std::path::{Component, Path, PathBuf};

use super::judge::{absolute_forms, Judge};
use super::names;
use crate::fs::sensitive::{sensitive_files_near, LinkReach};

/// The most entries of a directory held against a glob.
const MAX_LISTED: usize = 4_096;

impl Judge {
    /// The sensitive file, or closed directory, in the directory `parent` that
    /// the glob `name` reaches.
    pub(super) fn listed_glob(
        &self,
        dir: Option<&Path>,
        parent: &str,
        name: &str,
    ) -> Option<PathBuf> {
        let parent = if parent.is_empty() { "." } else { parent };
        let pattern = names::shell_pattern(name)?;
        absolute_forms(dir, parent).into_iter().find_map(|base| {
            fs::read_dir(base)
                .ok()?
                .take(MAX_LISTED)
                .flatten()
                .filter(|entry| {
                    names::shell_matches(&pattern, &entry.file_name().to_string_lossy())
                })
                .map(|entry| entry.path())
                .find(|path| self.closes(path) || self.closes_directory(path))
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
            let matches = |path: &Path| {
                let below = path.strip_prefix(&base).ok().and_then(Path::to_str);
                below.is_some_and(|below| names::shell_matches(&pattern, below))
            };
            // The glob may stop at a closed directory above the file.
            self.closes(file)
                && (matches(file)
                    || file
                        .ancestors()
                        .skip(1)
                        .take_while(|dir| *dir != base)
                        .any(|dir| matches(dir) && self.closes_directory(dir)))
        };
        let found = sensitive_files_near(&base, self.policy(), LinkReach::Anywhere, 1, &reaches);
        found.into_iter().next()
    }
}

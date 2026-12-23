//! Directories a tool made for itself, whose contents no harness glob means.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::listing::{literal_start, Scope};
use super::{as_path, is_dir, Recorded};
use crate::fs::safe_read::open_regular_no_follow;

/// The first bytes of a `CACHEDIR.TAG`, fixed by the cache directory tagging
/// specification.
const CACHE_TAG: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";

/// Which directories are a tool's own: marked as a cache or a virtual
/// environment, holding nothing git or the base records, and named by no glob.
pub(super) struct ToolDirs<'a> {
    scope: &'a Scope<'a>,
    recorded: [&'a [Recorded]; 2],
    known: BTreeMap<PathBuf, bool>,
}

impl<'a> ToolDirs<'a> {
    /// `recorded` is what the index and the base hold.
    pub(super) fn new(scope: &'a Scope<'a>, recorded: [&'a [Recorded]; 2]) -> Self {
        Self {
            scope,
            recorded,
            known: BTreeMap::new(),
        }
    }

    /// Whether a directory between the working directory and `path` is one.
    pub(super) fn hold(&mut self, path: &[u8]) -> bool {
        let Some(relative) = self.scope.relative(path) else {
            return false;
        };
        // A nested repository is itself a directory that can carry a marker.
        let skipped = usize::from(!is_dir(path));
        relative
            .ancestors()
            .skip(skipped)
            .filter(|dir| !dir.as_os_str().is_empty())
            .any(|dir| self.is_tool_dir(dir))
    }

    fn is_tool_dir(&mut self, dir: &Path) -> bool {
        if let Some(known) = self.known.get(dir) {
            return *known;
        }
        let from_root = self.scope.root().join(dir);
        // The plan means the contents of a directory a glob names. A bracket
        // may be part of the name.
        let named = || {
            let mut globs = self.scope.harness.iter();
            globs.any(|glob| literal_start(glob, &['*', '?']).starts_with(dir))
        };
        let tracked = || {
            let mut entries = self.recorded.into_iter().flatten();
            entries.any(|entry| as_path(&entry.path).starts_with(&from_root))
        };
        let own =
            is_marked(&self.scope.repo.work_tree().join(&from_root)) && !named() && !tracked();
        self.known.insert(dir.to_path_buf(), own);
        own
    }
}

/// Whether `dir` holds a `pyvenv.cfg` or a signed `CACHEDIR.TAG`, as a regular
/// file.
fn is_marked(dir: &Path) -> bool {
    let open = |name| open_regular_no_follow(dir, name, libc::O_RDONLY);
    let tagged = || {
        let mut start = Vec::new();
        let tag = open("CACHEDIR.TAG").ok().flatten()?;
        let length = CACHE_TAG.len() as u64;
        tag.take(length).read_to_end(&mut start).ok()?;
        Some(start == CACHE_TAG)
    };
    matches!(open("pyvenv.cfg"), Ok(Some(_))) || tagged().unwrap_or(false)
}

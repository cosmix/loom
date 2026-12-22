//! What git lists in the part of the worktree the `harness` globs cover.

use std::collections::BTreeSet;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::super::{harness_match, WORKTREE_EXCLUDES};
use super::{as_path, is_dir, nul_separated, recorded, Recorded, GITLINK};
use crate::git::changes::read_only;
use crate::git::worktree::{is_worktree_scaffold_path, WorktreeGit};
use crate::process::ProcessOutputLimitError;
use crate::verify::contracts::globs::may_hold_match;
use crate::verify::contracts::normalize;

/// A part of the worktree whose ignored files are to be listed.
pub(super) struct Place {
    pub(super) name: Vec<u8>,
    pub(super) pathspecs: BTreeSet<String>,
}

/// The working directory and globs one check reads, over one worktree.
pub(super) struct Scope<'a> {
    pub(super) repo: &'a WorktreeGit,
    pub(super) prefix: &'a [String],
    pub(super) harness: &'a [String],
}

impl Scope<'_> {
    /// `git ls-files -z <options>` under `pathspecs`; everything when empty.
    fn list(&self, options: &[&str], pathspecs: &[String]) -> Result<Vec<u8>> {
        let mut args = vec!["ls-files", "-z"];
        args.extend(options);
        if !pathspecs.is_empty() {
            // git fails when the directory all pathspecs share lies in one it
            // lists by name; a file at the root leaves them none to share.
            args.extend(["--", ":(literal).gitignore"]);
            args.extend(pathspecs.iter().map(String::as_str));
        }
        read_only(self.repo, &args)
    }

    /// What the index records under the working directory.
    pub(super) fn index(&self) -> Result<Vec<Recorded>> {
        let listed = self.list(&["--stage"], &self.pathspecs(std::iter::once("")))?;
        Ok(recorded(&listed))
    }

    /// The nested repositories that may hold a match and that no ignore rule
    /// hides, as git lists them (`dir/`): untracked, or in `index` as a commit.
    pub(super) fn nested(&self, index: &[Recorded]) -> Result<BTreeSet<Vec<u8>>> {
        let options = [&["--others"], &WORKTREE_EXCLUDES[..]].concat();
        let listed = self.list(&options, &self.pathspecs(std::iter::once("")))?;
        let untracked = nul_separated(&listed)
            .filter(|path| is_dir(path))
            .map(<[u8]>::to_vec);
        let links = index
            .iter()
            .filter(|entry| entry.mode == GITLINK)
            .map(|entry| [&entry.path[..], b"/"].concat());
        Ok(untracked
            .chain(links)
            .filter(|dir| self.may_hold(dir))
            .collect())
    }

    /// The ignored untracked matches, and as `dir/` the directories that may hold
    /// more of them and whose files are not listed.
    pub(super) fn ignored(&self) -> Result<BTreeSet<Vec<u8>>> {
        let options = [
            &["--others", "--ignored", "--directory"],
            &WORKTREE_EXCLUDES[..],
        ]
        .concat();
        let globs = self.harness.iter().map(String::as_str);
        let listed = self.list(&options, &self.pathspecs(globs))?;
        let listed: BTreeSet<&[u8]> = nul_separated(&listed).collect();
        // A directory no rule ignores can be listed for its contents, and these
        // follow it then.
        let entered = |dir: &[u8]| {
            let after = (Bound::Excluded(dir), Bound::Unbounded);
            let next = listed.range::<[u8], _>(after).next();
            next.is_some_and(|path| path.starts_with(dir))
        };
        let kept = listed.iter().filter(|path| match is_dir(path) {
            true => !entered(path) && !self.place(path).pathspecs.is_empty(),
            false => self.matches(path),
        });
        Ok(kept.map(|path| path.to_vec()).collect())
    }

    /// The parts of the ignored directory `dir` a glob may match in: the start of
    /// a glob that lies in it, or all of it; no pathspec when there is none.
    pub(super) fn place(&self, dir: &[u8]) -> Place {
        let path = as_path(dir);
        let mut pathspecs = BTreeSet::new();
        // `.loom/` is no scaffold path itself, but parts of it are.
        let inside = [dir, b"x"].concat();
        if !is_worktree_scaffold_path(&String::from_utf8_lossy(&inside)) {
            for glob in self.harness {
                let start = self.root().join(literal_start(glob, &WILD));
                if start.starts_with(path) {
                    pathspecs.insert(format!(":(literal){}", start.display()));
                } else if self
                    .relative(dir)
                    .is_some_and(|dir| may_hold_match(dir, glob))
                {
                    pathspecs.insert(contents(dir));
                }
            }
        }
        Place {
            name: dir.to_vec(),
            pathspecs,
        }
    }

    /// The matches among `tracked` in `dir`, each a place of its own.
    pub(super) fn tracked_places(&self, dir: &[u8], tracked: &BTreeSet<&[u8]>) -> Vec<Place> {
        tracked
            .range::<[u8], _>((Bound::Excluded(dir), Bound::Unbounded))
            .take_while(|path| path.starts_with(dir))
            .filter(|path| self.matches(path))
            .map(|path| Place {
                name: path.to_vec(),
                pathspecs: BTreeSet::from([contents(path)]),
            })
            .collect()
    }

    /// Add to `found` the ignored matches in `places` and the nested repositories
    /// that may hold one, and to `too_large` the places with more files than a
    /// git listing may hold.
    pub(super) fn files_in(
        &self,
        places: &[Place],
        found: &mut BTreeSet<Vec<u8>>,
        too_large: &mut Vec<Vec<u8>>,
    ) -> Result<()> {
        let options = [&["--others", "--ignored"], &WORKTREE_EXCLUDES[..]].concat();
        let pathspecs: Vec<String> = places.iter().flat_map(|p| p.pathspecs.clone()).collect();
        let listed = match self.list(&options, &pathspecs) {
            Err(error) if error.downcast_ref::<ProcessOutputLimitError>().is_some() => {
                if let [place] = places {
                    too_large.push(place.name.clone());
                    return Ok(());
                }
                let (left, right) = places.split_at(places.len() / 2);
                self.files_in(left, found, too_large)?;
                return self.files_in(right, found, too_large);
            }
            listed => listed?,
        };
        let matches = nul_separated(&listed).filter(|path| match is_dir(path) {
            true => self.may_hold(path),
            false => self.matches(path),
        });
        found.extend(matches.map(<[u8]>::to_vec));
        Ok(())
    }

    fn matches(&self, path: &[u8]) -> bool {
        harness_match(path, self.prefix, self.harness).is_some()
    }

    /// The literal leading directories of each of `globs` beneath the working
    /// directory, as pathspecs; none when one of them is the worktree root.
    fn pathspecs<'g>(&self, globs: impl Iterator<Item = &'g str>) -> Vec<String> {
        let mut pathspecs = Vec::new();
        for glob in globs {
            let dir = self.root().join(literal_start(glob, &WILD));
            if dir.as_os_str().is_empty() {
                return Vec::new();
            }
            // Joining an empty start leaves a trailing slash, which names the
            // directory alone, as the listing means it.
            pathspecs.push(format!(":(literal){}", dir.display()));
        }
        pathspecs
    }

    pub(super) fn root(&self) -> PathBuf {
        self.prefix.iter().collect()
    }

    /// `path` relative to the working directory; `None` for one beside it.
    pub(super) fn relative<'p>(&self, path: &'p [u8]) -> Option<&'p Path> {
        as_path(path).strip_prefix(self.root()).ok()
    }

    fn may_hold(&self, dir: &[u8]) -> bool {
        !is_worktree_scaffold_path(&String::from_utf8_lossy(dir))
            && self
                .relative(dir)
                .is_some_and(|dir| self.harness.iter().any(|glob| may_hold_match(dir, glob)))
    }
}

/// What ends the literal start of a glob: a bracket may be a character class.
const WILD: [char; 3] = ['*', '?', '['];

/// The pathspec for `path` and all beneath it. An argument is text, so a `?`
/// stands for each byte of a name that is none; the files listed are judged by
/// their own names.
fn contents(path: &[u8]) -> String {
    if let Ok(path) = std::str::from_utf8(path) {
        return format!(":(literal){path}");
    }
    let mut spec = String::from(":(glob)");
    for byte in path {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' => spec.push(char::from(*byte)),
            _ => spec.push('?'),
        }
    }
    spec.push_str("**");
    spec
}

/// The components of `glob` before the first that holds one of `wild`.
pub(super) fn literal_start(glob: &str, wild: &[char]) -> PathBuf {
    normalize(glob)
        .split('/')
        .take_while(|part| !part.contains(wild))
        .collect()
}

//! How two paths compare, and where their links lead.

use std::fs;
use std::path::{Component, Path, PathBuf};

use glob::MatchOptions;

use super::super::sensitive::shell;

/// How many links in a row a path that does not exist is followed through.
const MAX_LINKS: u8 = 8;

/// Where a path lies to a protected one.
pub(super) enum Overlap {
    None,
    Same,
    /// The path lies below the surface.
    Below,
    /// The path is a directory above the surface.
    Above,
}

/// How `path`, whose components may be shell globs, lies to `surface`.
pub(super) fn overlap(path: &Path, surface: &Path) -> Overlap {
    let (mut path, mut surface) = (path.components(), surface.components());
    loop {
        match (path.next(), surface.next()) {
            (None, None) => return Overlap::Same,
            (Some(_), None) => return Overlap::Below,
            (None, Some(_)) => return Overlap::Above,
            (Some(part), Some(name)) if same(part, name) => {}
            _ => return Overlap::None,
        }
    }
}

/// Whether the path component `part`, perhaps a glob, names `name`.
pub(super) fn same(part: Component, name: Component) -> bool {
    let options = MatchOptions {
        case_sensitive: !cfg!(target_os = "macos"),
        require_literal_separator: true,
        require_literal_leading_dot: true,
    };
    if part == name {
        return true;
    }
    let (Component::Normal(part), Component::Normal(name)) = (part, name) else {
        return false;
    };
    let (part, name) = (part.to_string_lossy(), name.to_string_lossy());
    if shell::has_glob(&part) {
        return shell::pattern(&part).is_some_and(|glob| glob.matches_with(&name, options));
    }
    !options.case_sensitive && part.eq_ignore_ascii_case(&name)
}

pub(super) fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

/// `path` with the links above its last component resolved.
pub(super) fn entry_form(path: &Path) -> Option<PathBuf> {
    Some(real(path.parent()?).join(path.file_name()?))
}

/// `path` with its links resolved as far as it exists.
pub(super) fn real(path: &Path) -> PathBuf {
    follow(path, MAX_LINKS)
}

fn follow(path: &Path, links: u8) -> PathBuf {
    if let Ok(path) = path.canonicalize() {
        return path;
    }
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return path.to_path_buf();
    };
    let entry = follow(parent, links).join(name);
    match fs::read_link(&entry) {
        Ok(target) if links > 0 => follow(&parent.join(target), links - 1),
        _ => entry,
    }
}

/// A binary cargo built: below `target`, or beside the lock cargo keeps in a
/// target directory of another name.
pub(super) fn is_build_output(path: &Path) -> bool {
    path.iter().any(|part| part == "target")
        || path
            .ancestors()
            .skip(1)
            .take(2)
            .any(|dir| dir.join(".cargo-lock").exists())
}

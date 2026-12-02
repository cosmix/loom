//! Seatbelt profile text shared by every profile loom writes: path quoting,
//! the spellings macOS accepts for one path, and path rules over them.
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

pub(crate) mod ancestors;
pub(crate) mod files;

/// One rule `head` with a `filter` per spelling of each path; empty when
/// `paths` is.
pub(crate) fn rule(head: &str, filter: &str, paths: &[PathBuf]) -> Result<String> {
    let mut filters = Vec::new();
    for path in paths {
        for spelling in spellings(path) {
            let filter = format!("({filter} {})", quote(&spelling)?);
            if !filters.contains(&filter) {
                filters.push(filter);
            }
        }
    }
    if filters.is_empty() {
        return Ok(String::new());
    }
    Ok(format!("({head} {})", filters.concat()))
}

/// `paths` and the canonical target of each one that resolves elsewhere.
pub(crate) fn with_targets(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for path in paths {
        all.push(path.clone());
        if let Ok(target) = path.canonicalize() {
            if target != *path {
                all.push(target);
            }
        }
    }
    all
}

/// Every spelling a process may use for `path`: the `/private` and public
/// forms of `/var`, `/tmp` and `/etc`, and the Data-volume firmlink of each.
/// A caller may name either form, so both directions are needed.
pub(crate) fn spellings(path: &Path) -> Vec<PathBuf> {
    let mut forms = vec![path.to_path_buf()];
    for (private, public) in [
        ("/private/var", "/var"),
        ("/private/tmp", "/tmp"),
        ("/private/etc", "/etc"),
    ] {
        let swapped = match (path.strip_prefix(private), path.strip_prefix(public)) {
            (Ok(rest), _) => Some(join_rest(public, rest)),
            (_, Ok(rest)) => Some(join_rest(private, rest)),
            _ => None,
        };
        forms.extend(swapped);
    }
    let firmlinked: Vec<PathBuf> = forms
        .iter()
        .filter(|form| !form.starts_with("/System/Volumes"))
        .filter_map(|form| form.strip_prefix("/").ok())
        .map(|rest| Path::new("/System/Volumes/Data").join(rest))
        .collect();
    forms.extend(firmlinked);
    forms
}

fn join_rest(base: &str, rest: &Path) -> PathBuf {
    if rest.as_os_str().is_empty() {
        PathBuf::from(base)
    } else {
        Path::new(base).join(rest)
    }
}

/// `path` as an SBPL string literal; the one quoter of every Seatbelt
/// profile loom writes. JSON escapes each character below U+0020 (`\u0001`,
/// `\b`), and SBPL's string reader does not document those escapes, so such
/// a path could reach the profile naming another file or fail to parse with
/// an error that names no path. Refusing it fails the caller with the path
/// named.
pub(crate) fn quote(path: &Path) -> Result<String> {
    let text = path.to_string_lossy();
    if text.chars().any(|c| c < ' ') {
        bail!("cannot name {path:?} in a Seatbelt profile: the path holds a control character");
    }
    Ok(serde_json::to_string(&text)?)
}

/// [`quote`] for a rule builder that takes an infallible quoter, once every
/// path it will name has passed [`quote`].
pub(crate) fn quote_checked(paths: &[PathBuf]) -> Result<impl Fn(&Path) -> String> {
    for path in paths {
        quote(path)?;
    }
    Ok(|path: &Path| serde_json::to_string(&path.to_string_lossy()).unwrap())
}

//! Rust module paths.
//!
//! Three rules. A path that says where it starts from — `crate::`,
//! `self::`, `super::` — is **anchored**: it is joined onto a crate root or onto
//! the module the citing file belongs to, and only files under that anchor can
//! match. When the anchor cannot be established, the path stays unresolved.
//!
//! Any other path (`x::y`) is internal only when its first segment names a module
//! file (`x.rs`, `x/mod.rs`) or directory under the citing file's own crate root
//! (the deepest crate-root directory holding it) or under the citing module's
//! directory. Otherwise the import is external: `use serde::de::*` is never the
//! `de.rs` of this project, and in a workspace `use log::info;` in one crate is
//! never another crate's `log.rs`.
//!
//! A path that no local module answers may start with a crate name a Cargo
//! manifest proves: the citing package's own library or one of its local
//! dependencies (see [`super::packages`]). It is then read from that library's
//! directory, and names the library file when nothing below it matches.
//!
//! Such a proven crate name, not declared as a module by the citing file, is
//! hidden only by a child of the citing module: a module file that is in scope
//! elsewhere is written `crate::x`. In a `lib.rs`, `main.rs` or `mod.rs`, whose
//! siblings may belong to another root, only a declaration hides it.
//!
//! Anchoring is what separates two files of the same name: `crate::codex` is
//! `<crate root>/codex.rs` and never the `codex.rs` sitting four directories
//! deeper. A relative anchor is weaker than a rooted one and is used as such:
//! `self::` and `super::` reach files *below* the module they name but never that
//! module itself, because the same line means different modules at the top of a
//! file and inside an inline `mod` block, and extraction does not record which.

use std::collections::BTreeSet;

use super::{directory_of, family_of, join, last_segment, prefixes, PathIndex};

const FAMILY: &str = "rust";

/// Spellings tried after the bare module path, in order. The first form matching
/// anything decides; later forms are never consulted.
///
/// The `/lib.rs` and `/main.rs` forms are what let a directory match as a crate
/// root, so an item written `crate::x` and defined in `lib.rs` itself is
/// reachable; they stay last so a module file is always preferred.
const MODULE_SUFFIXES: [&str; 4] = [".rs", "/mod.rs", "/lib.rs", "/main.rs"];

/// Path roots that say where the path starts from.
const ANCHORS: [&str; 3] = ["crate", "self", "super"];

/// Files that are the module they sit in rather than a module below it, so a
/// path written inside them starts from their own directory.
const MODULE_ROOT_FILES: [&str; 3] = ["mod.rs", "lib.rs", "main.rs"];

pub(super) fn module_files(paths: &PathIndex, spec: &str, from: &str) -> Vec<String> {
    let written = written_path(spec);
    let (root, rest) = written.split_once("::").unwrap_or((written, ""));
    if !ANCHORS.contains(&root) {
        let local = local_files(paths, written, from);
        if local.is_empty() {
            return in_library(paths, written, from);
        }
        return local;
    }
    anchored(paths, root, &to_path(rest), from)
}

/// The path part of an import as written: everything before a brace group, a
/// glob, or an `as` clause, none of which name a file. A `use` path can arrive
/// wrapped across lines, so whitespace ends the path too.
pub(in crate::context::resolve) fn written_path(spec: &str) -> &str {
    let end = spec
        .find(['{', '*', ' ', '\t', '\n', '\r'])
        .unwrap_or(spec.len());
    spec[..end].trim_end_matches(':')
}

fn to_path(written: &str) -> String {
    written.replace("::", "/")
}

/// Candidates for a path that names where it starts from.
///
/// `crate::` uses the citing file's own crate root and may land on its `lib.rs`.
///
/// `self::` and `super::` are tried strictly *below* the module the citing file
/// belongs to, and never resolve to that module itself.
fn anchored(paths: &PathIndex, root: &str, relative: &str, from: &str) -> Vec<String> {
    let mut matched: Vec<String> = match root {
        "crate" => own_crate_root(paths, from)
            .map(|anchor| under_or_anchor(paths, anchor, relative))
            .unwrap_or_default(),
        "self" => under(paths, &module_dir(from), relative),
        _ => parent_module(from)
            .map(|anchor| under(paths, &anchor, relative))
            .unwrap_or_default(),
    };
    matched.sort();
    matched.dedup();
    matched
}

/// Candidates for a path whose first segment is not an anchor keyword: the path
/// read from the citing file's own crate root and from the citing module's own
/// directory. Each probe is exact, so a first segment that is no module file or
/// directory under either anchor — an external crate — matches nothing.
fn unanchored(paths: &PathIndex, relative: &str, from: &str) -> Vec<String> {
    let crate_root = own_crate_root(paths, from).map(str::to_string);
    let anchors: BTreeSet<String> = crate_root.into_iter().chain([module_dir(from)]).collect();
    let mut matched: Vec<String> = anchors
        .iter()
        .flat_map(|anchor| under(paths, anchor, relative))
        .collect();
    matched.sort();
    matched.dedup();
    matched
}

/// The local files that answer `written`, a path with no anchor. A proven crate
/// name is hidden by a child of the citing module, and in a module root file,
/// where [`library_of`] has already looked for a declaration, by nothing.
fn local_files(paths: &PathIndex, written: &str, from: &str) -> Vec<String> {
    let relative = to_path(written);
    if library_of(paths, written, from).is_none() {
        return unanchored(paths, &relative, from);
    }
    if MODULE_ROOT_FILES.contains(&last_segment(from)) || written.starts_with("::") {
        return Vec::new();
    }
    under(paths, &module_dir(from), &relative)
}

/// Candidates for a path starting with a crate name: the rest of the path below
/// that library's directory, else the library file itself.
fn in_library(paths: &PathIndex, written: &str, from: &str) -> Vec<String> {
    let Some((library, rest)) = library_of(paths, written, from) else {
        return Vec::new();
    };
    let below = under(paths, directory_of(library), &to_path(rest));
    if below.is_empty() {
        return paths.first_exact(FAMILY, &[library.to_string()]);
    }
    below
}

/// The library file the first segment of `written` names, and the rest of the
/// path. A module `from` declares itself hides the crate of that name, unless
/// the path starts with `::`.
fn library_of<'a, 'b>(
    paths: &'a PathIndex,
    written: &'b str,
    from: &str,
) -> Option<(&'a str, &'b str)> {
    let external = written.strip_prefix("::");
    let path = external.unwrap_or(written);
    let (name, rest) = path.split_once("::").unwrap_or((path, ""));
    if external.is_none() && paths.packages.declares_module(from, name) {
        return None;
    }
    let library = paths.packages.library_file(from, name, &paths.files)?;
    Some((library, rest))
}

impl PathIndex {
    /// The library file the crate name `name` means in `from`.
    pub(in crate::context::resolve) fn crate_library(
        &self,
        from: &str,
        name: &str,
    ) -> Option<&str> {
        library_of(self, name, from).map(|(library, _)| library)
    }

    /// The indexed library file of the package `from` belongs to.
    pub(in crate::context::resolve) fn own_library(&self, from: &str) -> Option<&str> {
        self.packages.own_library(from, &self.files)
    }

    /// The first of `candidates` that is a Rust file of the graph.
    pub(in crate::context::resolve) fn first_rust_file(
        &self,
        candidates: &[String],
    ) -> Option<String> {
        self.first_exact(FAMILY, candidates).pop()
    }

    /// The library file and the rest of the path, for a Rust path that starts
    /// with a crate name no local file hides, as [`local_files`] says.
    pub(in crate::context::resolve) fn through_library<'b>(
        &self,
        spec: &'b str,
        from: &str,
    ) -> Option<(&str, &'b str)> {
        let written = written_path(spec.trim());
        let root = written.split("::").next().unwrap_or(written);
        if family_of(from) != Some(FAMILY)
            || ANCHORS.contains(&root)
            || !local_files(self, written, from).is_empty()
        {
            return None;
        }
        library_of(self, written, from)
    }
}

/// The crate-root directory `file` belongs to: the deepest one holding it.
/// `None` for a file outside every crate root — an integration test, bench,
/// example or build script, or any file of a graph with no crate root.
pub(in crate::context::resolve) fn own_crate_root<'a>(
    paths: &'a PathIndex,
    file: &str,
) -> Option<&'a str> {
    paths
        .crate_roots
        .iter()
        .filter(|root| is_within(file, root))
        .max_by_key(|root| root.len())
        .map(String::as_str)
}

/// Whether `file` lies in `dir` or below it, compared on path components. The
/// empty directory is the repository root and holds every file.
pub(in crate::context::resolve) fn is_within(file: &str, dir: &str) -> bool {
    dir.is_empty()
        || file
            .strip_prefix(dir)
            .is_some_and(|tail| tail.starts_with('/'))
}

/// Candidates for `relative` under `anchor`, dropping trailing segments — which
/// name items rather than files — until something matches. The anchor itself is
/// never shortened and never matched, so an anchored path can only ever reach a
/// file *below* the module it named.
fn under(paths: &PathIndex, anchor: &str, relative: &str) -> Vec<String> {
    prefixes(relative, 1)
        .filter(|prefix| !prefix.is_empty())
        .map(|prefix| paths.first_exact(FAMILY, &spellings(&join(anchor, prefix))))
        .find(|matched| !matched.is_empty())
        .unwrap_or_default()
}

/// [`under`], falling back to the anchor's own module file. Only for an anchor
/// that one written path can mean, which is a crate root and nothing else.
fn under_or_anchor(paths: &PathIndex, anchor: &str, relative: &str) -> Vec<String> {
    let below = under(paths, anchor, relative);
    if below.is_empty() {
        return paths.first_exact(FAMILY, &spellings(anchor));
    }
    below
}

/// Every spelling a module path `base` can take as a file.
fn spellings(base: &str) -> Vec<String> {
    if base.is_empty() {
        return Vec::new();
    }
    MODULE_SUFFIXES
        .iter()
        .map(|suffix| format!("{base}{suffix}"))
        .collect()
}

/// The directory a module path written inside `file` starts from: the file's own
/// directory when it is a module root, and the directory the file names
/// otherwise — `src/a.rs` is module `a`, whose children live in `src/a/`.
fn module_dir(file: &str) -> String {
    let name = last_segment(file);
    if MODULE_ROOT_FILES.contains(&name) {
        return directory_of(file).to_string();
    }
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    join(directory_of(file), stem)
}

/// The directory one module above `file`, or `None` at the top of the tree.
fn parent_module(file: &str) -> Option<String> {
    module_dir(file)
        .rsplit_once('/')
        .map(|(head, _)| head.to_string())
}

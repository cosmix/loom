//! The module-level lookups behind an import binding: whether a binding names
//! a module, and a function below an imported module.

use std::collections::BTreeSet;

use crate::context::source_graph::{EdgeProvenance, ImportBinding};

use super::super::rules::{Outcome, Site};
use super::{exported, module_files, MAX_REEXPORT_HOPS, MODULE_IMPORT_FAMILY};

/// Look through a Rust module import to a function in a nested module.
pub(super) fn submodule_call(
    site: &Site,
    binding: &ImportBinding,
    rest: &[&str],
    keys: &mut BTreeSet<String>,
) -> Option<Outcome> {
    if site.family() != MODULE_IMPORT_FAMILY || binding.glob || rest.len() < 2 {
        return None;
    }
    let (name, modules) = rest.split_last()?;
    let (last, parents) = modules.split_last()?;
    let mut parent = binding.clone();
    parent.path = [&[binding.path.as_str()], parents].concat().join("::");
    let mut nested = parent.clone();
    nested.path = format!("{}::{last}", parent.path);
    let files = module_files(site, &nested, site.file, keys);
    // The lookup drops trailing segments, so `last` has to reach a file of its
    // own: in `plan::plan` the parent's `plan.rs` answers to both.
    if files.is_empty()
        || files == module_files(site, &parent, site.file, keys)
        || !names_module(site, last, &files)
    {
        return None;
    }
    let ids = exported(site, &files, name, MAX_REEXPORT_HOPS, keys);
    (!ids.is_empty()).then(|| site.decide(ids, EdgeProvenance::Import))
}

/// Whether a binding of `item` that resolved to `files` names module `item`
/// itself: a Rust binding whose every file is `item.rs` or `item/mod.rs`.
pub(super) fn names_module(site: &Site, item: &str, files: &[String]) -> bool {
    site.family() == MODULE_IMPORT_FAMILY && files.iter().all(|file| module_of(file) == Some(item))
}

/// The module a Rust file is: `b` for `a/b.rs` and for `a/b/mod.rs`.
fn module_of(file: &str) -> Option<&str> {
    let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
    match name {
        "mod.rs" => dir.rsplit('/').next(),
        _ => name.strip_suffix(".rs"),
    }
}

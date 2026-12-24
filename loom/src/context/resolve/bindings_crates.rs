//! The binding rules' side of a path that reaches a library through a crate
//! name: what [`crate_exports`](super::super::crate_exports) exposes there
//! decides it, and an empty answer is a refusal.

use std::collections::BTreeSet;

use crate::context::source_graph::{EdgeProvenance, ImportBinding};

use super::super::crate_exports::{exposed, glob_exposed, glob_local, globs_in_scope};
use super::super::rules::Site;
use super::{exported, module_files, relative_spec, Step, MAX_REEXPORT_HOPS};

/// A qualified spelling no import opens: a path starting with a crate name, or
/// a name a glob in scope would have to supply. A dependency's glob refuses a
/// name that it does not expose, unless the file declares it or another glob
/// does. What a local glob's files define under the spelling binds too, unless
/// the file declares its head.
/// A local module that a glob visible at the site brings in shadows a crate of
/// the same name.
pub(super) fn unbound_path(site: &Site, segments: &[&str], keys: &mut BTreeSet<String>) -> Step {
    let spelling = segments.join("::");
    if let Some(ids) = exposed(site.indexes, &spelling, site.file, &[], keys) {
        let local = glob_local(site, segments, keys);
        return found_or_refused(site, local.unwrap_or(ids));
    }
    // Only a Rust glob can bring in a crate that refuses a name.
    if site.family() != "rust" || relative_spec(&spelling) || segments[0] == "Self" {
        return Step::Next;
    }
    let mut hits = BTreeSet::new();
    let mut local = BTreeSet::new();
    let mut library_glob = false;
    let mut supplied = false;
    for binding in globs_in_scope(site) {
        match glob_exposed(site.indexes, &binding.path, site.file, segments, keys) {
            Some(ids) => {
                library_glob = true;
                hits.extend(ids);
            }
            None => {
                let files = module_files(site, binding, site.file, keys);
                let found = exported(site, &files, segments[0], MAX_REEXPORT_HOPS, keys);
                if !found.is_empty() {
                    supplied = true;
                    let symbols = site.symbols();
                    local.extend(symbols.definitions_in_files("rust", &spelling, &files, keys));
                }
            }
        }
    }
    if !local.is_empty() && !declares(site, segments[0], keys) {
        hits.extend(local);
    }
    if !hits.is_empty() {
        return found_or_refused(site, hits.into_iter().collect());
    }
    if !library_glob || supplied || declares(site, segments[0], keys) {
        return Step::Next;
    }
    Step::Refused
}

/// What a crate exposes under `binding`'s path and then `below`; `None` when
/// the path does not reach a library through a crate name.
pub(super) fn library_ids(
    site: &Site,
    binding: &ImportBinding,
    below: &[&str],
    keys: &mut BTreeSet<String>,
) -> Option<Vec<String>> {
    exposed(site.indexes, &binding.path, site.file, below, keys)
}

pub(super) fn found_or_refused(site: &Site, ids: Vec<String>) -> Step {
    if ids.is_empty() {
        return Step::Refused;
    }
    Step::Decided(site.decide(ids, EdgeProvenance::Import))
}

/// Whether the edge's own file declares `name` where a path or bare call can
/// reach it, which shadows any glob.
pub(super) fn declares(site: &Site, name: &str, keys: &mut BTreeSet<String>) -> bool {
    let own = [site.file.to_string()];
    let symbols = site.symbols();
    let found = symbols.definitions_in_files(site.family(), name, &own, keys);
    !site.bare_reachable(found, keys).is_empty()
}

//! A local module that reaches a call through a glob import shadows the crate
//! of the same name in that call's expression path.
//!
//! A glob counts for a call only where Rust shows it: written in the same
//! innermost inline `mod` block, and, inside a definition such as a function,
//! around the call as well. A parent module's glob reaches a nested module only
//! through that module's own `use super::*`.
//!
//! [`globs_in_scope`] applies the same rule to the globs that supply names to a
//! Rust call, adding what a `use super::*` inherits from an enclosing module.
//!
//! A glob of a module enclosing the one that writes it brings in everything the
//! target binds. A glob of any other module brings in what the target exports,
//! which the graph records for declarations (`pub mod`) and not for `use`
//! statements: a name bound there in a way whose visibility is unknown is
//! neither side's, and the path stays unbound. A module reached through a crate
//! name is foreign to the writer, as is all it globs in turn: none of it
//! encloses the writer, and only `pub` declarations are visible there.

use std::collections::BTreeSet;

use crate::context::graph_store::FileEntry;
use crate::context::source_graph::{ImportBinding, SourceNode, SourceNodeKind, Span};

use super::super::bindings::{exports, MAX_REEXPORT_HOPS};
use super::super::paths::{directory_of, is_within, join, own_crate_root};
use super::super::rules::Site;
use super::{at, Found, Module, Walk};

/// What the globs of a file say about a name; the greatest of them decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reach {
    Absent,
    Hidden,
    Local,
}

/// What `segments`, written at `site` and starting with a crate name, name when
/// a glob visible there brings a local `segments[0]` into scope; empty is a
/// refusal. `None` when the crate name means the crate.
pub(in crate::context::resolve) fn glob_local(
    site: &Site,
    segments: &[&str],
    keys: &mut BTreeSet<String>,
) -> Option<Vec<String>> {
    // `::name` always means the crate.
    let [first, _, ..] = segments else {
        return None;
    };
    if first.is_empty() {
        return None;
    }
    let mut walk = Walk::new(site.indexes, keys);
    let library = walk.crate_root_of(site.file);
    let mut reach = Reach::Absent;
    let mut found = Found::default();
    let globs = site.entry.imports.iter().filter(|binding| binding.glob);
    for binding in globs.filter(|binding| visible(site, binding)) {
        let writer = Module {
            library: library.clone(),
            file: site.file.to_string(),
            scope: module_around(site.entry, binding.site.start_byte)
                .map_or_else(Vec::new, |module| module.scope.clone()),
        };
        let targets = walk.follow(&writer, &binding.path, MAX_REEXPORT_HOPS);
        for target in &targets.modules {
            let foreign = walk.foreign(&writer, &binding.path, target);
            let here = walk.reach(target, &writer, first, foreign, MAX_REEXPORT_HOPS);
            if here == Reach::Local {
                found.merge(walk.walk(target, segments, MAX_REEXPORT_HOPS));
            }
            reach = reach.max(here);
        }
    }
    (reach != Reach::Absent).then(|| found.ids())
}

/// The glob imports that may supply a name at a reference site of `site`'s edge.
/// Outside Rust, and for an edge with no recorded site, every glob of the file.
/// In Rust, those [`visible`] there, plus those written directly in an enclosing
/// module that a `super`-only glob already in scope names.
pub(in crate::context::resolve) fn globs_in_scope<'a>(site: &Site<'a>) -> Vec<&'a ImportBinding> {
    let entry: &'a FileEntry = site.entry;
    let globs: Vec<&ImportBinding> = entry.imports.iter().filter(|b| b.glob).collect();
    if globs.is_empty() || site.family() != "rust" || site.edge.sites.is_empty() {
        return globs;
    }
    let mut scoped: Vec<&ImportBinding> = Vec::new();
    let (mut found, outer): (Vec<_>, Vec<_>) = globs
        .into_iter()
        .partition(|binding| visible(site, binding));
    while let Some(binding) = found.pop() {
        scoped.push(binding);
        let Some(module) = inherited(entry, binding) else {
            continue;
        };
        for next in outer.iter().copied() {
            let start = next.site.start_byte;
            let directly = innermost(entry, start, |_| true).map(|node| node.span);
            let known = scoped.iter().chain(&found).any(|b| std::ptr::eq(*b, next));
            if directly == module && !known {
                found.push(next);
            }
        }
    }
    scoped
}

/// The span of the module of this file that the `super`-only glob `binding`
/// names, `Some(None)` standing for the file's own level. `None` for any other
/// glob, and for one that reaches above the file.
fn inherited(entry: &FileEntry, binding: &ImportBinding) -> Option<Option<Span>> {
    if !binding.path.split("::").all(|segment| segment == "super") {
        return None;
    }
    let mut module = module_around(entry, binding.site.start_byte);
    for _ in binding.path.split("::") {
        let span = module?.span;
        module = innermost(entry, span.start_byte, |node| {
            node.kind == SourceNodeKind::Module && node.span != span
        });
    }
    Some(module.map(|node| node.span))
}

/// Whether the glob `binding` is in scope at a reference site of `site`'s edge:
/// both in the same innermost inline `mod` block or both in none, and the
/// innermost definition around the glob, if any, spans the site too.
fn visible(site: &Site, binding: &ImportBinding) -> bool {
    let glob = binding.site.start_byte;
    let module = module_around(site.entry, glob).map(|node| node.span);
    let holder = innermost(site.entry, glob, |_| true);
    site.edge.sites.iter().any(|call| {
        let call = call.start_byte;
        module_around(site.entry, call).map(|node| node.span) == module
            && holder.is_none_or(|node| spans(node, call))
    })
}

fn spans(node: &SourceNode, byte: usize) -> bool {
    node.span.start_byte <= byte && byte < node.span.end_byte
}

/// The innermost definition of `entry` around byte `start` that `keep` accepts.
fn innermost(
    entry: &FileEntry,
    start: usize,
    keep: impl Fn(&SourceNode) -> bool,
) -> Option<&SourceNode> {
    let symbols = entry.nodes.iter();
    let around = symbols
        .filter(|node| node.kind != SourceNodeKind::File && spans(node, start) && keep(node));
    around.min_by_key(|node| node.span.end_byte - node.span.start_byte)
}

/// The innermost inline `mod` block of `entry` around byte `start`.
fn module_around(entry: &FileEntry, start: usize) -> Option<&SourceNode> {
    innermost(entry, start, |node| node.kind == SourceNodeKind::Module)
}

/// The scope of the innermost definition of `entry` around byte `start`; empty
/// at the file's own level.
pub(super) fn scope_at(entry: &FileEntry, start: usize) -> &[String] {
    innermost(entry, start, |_| true).map_or(&[], |node| node.scope.as_slice())
}

impl Walk<'_, '_, '_> {
    /// The root file of the crate `file` belongs to: the `lib.rs` or `main.rs`
    /// of its crate root, else the library file of its package when `file` lies
    /// in that library's directory or below. Elsewhere a file with a parent
    /// module has an unknown root (empty), and any other file is its own.
    fn crate_root_of(&self, file: &str) -> String {
        if let Some(dir) = own_crate_root(&self.indexes.paths, file) {
            let roots = [join(dir, "lib.rs"), join(dir, "main.rs")];
            if roots.iter().any(|root| root == file) {
                return file.to_string();
            }
            let other = self.indexes.paths.first_rust_file(&roots);
            return other.unwrap_or_else(|| file.to_string());
        }
        let library = self.indexes.paths.own_library(file);
        if let Some(library) = library.filter(|library| is_within(file, directory_of(library))) {
            return library.to_string();
        }
        let mut probe = Module::root("");
        probe.file = file.to_string();
        match self.parent(&probe) {
            Some(above) if !above.file.is_empty() => String::new(),
            _ => file.to_string(),
        }
    }

    /// Whether `target`, reached by the glob path `spec` written in `writer`,
    /// is reached through a crate name. The library comparison alone misses a
    /// file of the binary that shares its root directory with the library.
    fn foreign(&self, writer: &Module, spec: &str, target: &Module) -> bool {
        let paths = &self.indexes.paths;
        target.library != writer.library || paths.through_library(spec, &writer.file).is_some()
    }

    /// Whether a glob of `target` written in `writer` brings `name` into scope
    /// as the head of a path: a module or a type, or what a `use` binds. A
    /// `foreign` target shows only its `pub` declarations.
    fn reach(
        &mut self,
        target: &Module,
        writer: &Module,
        name: &str,
        foreign: bool,
        hops: usize,
    ) -> Reach {
        let encloses = !foreign
            && std::iter::successors(Some(writer.clone()), |module| self.parent(module))
                .any(|module| module == *target);
        if let Some(declared) = self.declared_heads(target, name, encloses, foreign) {
            return declared;
        }
        let imports = self.imports(target);
        let mut named = imports.iter().filter(|binding| !binding.glob);
        if named.any(|binding| exports(binding, name)) {
            return if encloses {
                Reach::Local
            } else {
                Reach::Hidden
            };
        }
        let mut reach = Reach::Absent;
        for binding in imports.iter().filter(|binding| binding.glob && hops > 0) {
            for next in &self.follow(target, &binding.path, hops - 1).modules {
                let foreign = foreign || self.foreign(target, &binding.path, next);
                reach = reach.max(self.reach(next, target, name, foreign, hops - 1));
            }
        }
        // Whether `target` re-exports what its own globs bring in is unknown.
        if !encloses {
            reach = reach.min(Reach::Hidden);
        }
        reach
    }

    /// [`Walk::reach`] for the modules and types `target` declares as `name`;
    /// `None` when it declares none. A `foreign` target exports `pub` alone, and
    /// nothing else there exists for the writer.
    fn declared_heads(
        &mut self,
        target: &Module,
        name: &str,
        encloses: bool,
        foreign: bool,
    ) -> Option<Reach> {
        let entry = self.indexes.entry(&target.file, self.keys)?;
        let heads = entry.nodes.iter().filter(|node| {
            let head = matches!(
                node.kind,
                SourceNodeKind::Module | SourceNodeKind::Type | SourceNodeKind::Interface
            );
            head && at(node, target, name)
        });
        heads
            .map(|node| {
                let signature = node.signature.as_str();
                let exported = signature.starts_with("pub ")
                    || (!foreign && signature.starts_with("pub(crate) "));
                if encloses || exported {
                    Reach::Local
                } else if !foreign && signature.starts_with("pub(") {
                    Reach::Hidden
                } else {
                    Reach::Absent
                }
            })
            .max()
    }
}

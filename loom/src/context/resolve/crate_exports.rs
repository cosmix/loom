//! What a library exposes to a Rust path that reaches it through a crate name.
//!
//! Such a path has no other source of candidates: it names a definition the
//! crate exposes under the written spelling, or nothing. It never falls back to
//! a graph-wide or suffix lookup, which would bind an unrelated namesake.
//!
//! A module exposes the definitions and modules declared at its own level, what
//! a `use` written at that level brings in under the name, and, when neither
//! supplies it, what its glob imports expose. `Type::member` takes the members
//! of an exposed type from the library that declares it. Everything else
//! (an external re-export or glob, a derived method) is not exposed.

use std::collections::BTreeSet;

use crate::context::source_graph::{ImportBinding, SourceNode, SourceNodeKind};

use super::bindings::MAX_REEXPORT_HOPS;
use super::paths::{pathset_key, written_path};
use super::rules::Indexes;
use super::symbols::file_of;

const FAMILY: &str = "rust";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Module {
    /// The root file of the library the module belongs to.
    library: String,
    file: String,
    /// Inline `mod` blocks of `file` down to this module.
    scope: Vec<String>,
}

impl Module {
    fn root(library: &str) -> Self {
        Module {
            library: library.to_string(),
            file: library.to_string(),
            scope: Vec::new(),
        }
    }

    /// The directory holding the files of this module's child modules.
    fn child_dir(&self) -> String {
        let (dir, name) = split_path(&self.file);
        let own = if self.file == self.library || name == "mod.rs" {
            dir.to_string()
        } else {
            join(dir, name.strip_suffix(".rs").unwrap_or(name))
        };
        self.scope.iter().fold(own, |dir, name| join(&dir, name))
    }
}

/// A definition a module exposes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Item {
    id: String,
    file: String,
    library: String,
    scope: Vec<String>,
    has_members: bool,
}

/// What a name means in a module, in both namespaces.
#[derive(Debug, Default)]
struct Found {
    items: BTreeSet<Item>,
    modules: BTreeSet<Module>,
}

impl Found {
    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.modules.is_empty()
    }

    fn merge(&mut self, other: Found) {
        self.items.extend(other.items);
        self.modules.extend(other.modules);
    }

    fn ids(self) -> Vec<String> {
        let ids: BTreeSet<String> = self.items.into_iter().map(|item| item.id).collect();
        ids.into_iter().collect()
    }
}

/// The definitions exposed under `spec`, written in `from`, followed by the
/// segments `below`. `None` when `spec` does not reach a library through a
/// crate name; an empty list is a refusal.
pub(super) fn exposed(
    indexes: &Indexes,
    spec: &str,
    from: &str,
    below: &[&str],
    keys: &mut BTreeSet<String>,
) -> Option<Vec<String>> {
    let (library, rest) = indexes.paths.through_library(spec, from)?;
    let mut segments: Vec<&str> = rest.split("::").filter(|part| !part.is_empty()).collect();
    segments.extend_from_slice(below);
    let root = Module::root(library);
    let mut walk = Walk::new(indexes, keys);
    Some(walk.walk(&root, &segments, MAX_REEXPORT_HOPS).ids())
}

/// [`exposed`] for `below` under a glob import of `spec`: only a module has
/// names a glob brings in.
pub(super) fn glob_exposed(
    indexes: &Indexes,
    spec: &str,
    from: &str,
    below: &[&str],
    keys: &mut BTreeSet<String>,
) -> Option<Vec<String>> {
    let (library, rest) = indexes.paths.through_library(spec, from)?;
    let segments: Vec<&str> = rest.split("::").filter(|part| !part.is_empty()).collect();
    let mut walk = Walk::new(indexes, keys);
    let target = walk.walk(&Module::root(library), &segments, MAX_REEXPORT_HOPS);
    let mut found = Found::default();
    for module in &target.modules {
        found.merge(walk.walk(module, below, MAX_REEXPORT_HOPS));
    }
    Some(found.ids())
}

/// One lookup. `hops` bounds the imports it follows, and `visiting` cuts a
/// name whose imports lead back to it.
struct Walk<'a, 'g, 'k> {
    indexes: &'a Indexes<'g>,
    keys: &'k mut BTreeSet<String>,
    visiting: BTreeSet<(Module, String)>,
}

impl<'a, 'g, 'k> Walk<'a, 'g, 'k> {
    fn new(indexes: &'a Indexes<'g>, keys: &'k mut BTreeSet<String>) -> Self {
        keys.insert(pathset_key(FAMILY));
        Walk {
            indexes,
            keys,
            visiting: BTreeSet::new(),
        }
    }

    /// What `segments` name from `module`; the module itself when there are
    /// none.
    fn walk(&mut self, module: &Module, segments: &[&str], hops: usize) -> Found {
        let mut found = Found::default();
        let Some((first, rest)) = segments.split_first() else {
            found.modules.insert(module.clone());
            return found;
        };
        let head = self.expose(module, first, hops);
        if rest.is_empty() {
            return head;
        }
        for next in &head.modules {
            found.merge(self.walk(next, rest, hops));
        }
        if let [member] = rest {
            for item in head.items.iter().filter(|item| item.has_members) {
                found.items.extend(self.members(item, member));
            }
        }
        found
    }

    fn expose(&mut self, module: &Module, name: &str, hops: usize) -> Found {
        let visit = (module.clone(), name.to_string());
        if !self.visiting.insert(visit.clone()) {
            return Found::default();
        }
        let mut found = self.declared(module, name);
        if hops > 0 {
            let imports = self.imports(module);
            let mut named = imports
                .iter()
                .filter(|binding| !binding.glob && names(binding, name))
                .peekable();
            let shadowed = named.peek().is_some() || !found.is_empty();
            for binding in named {
                found.merge(self.follow(module, &binding.path, hops - 1));
            }
            for binding in imports.iter().filter(|binding| binding.glob && !shadowed) {
                let target = self.follow(module, &binding.path, hops - 1);
                for next in &target.modules {
                    found.merge(self.expose(next, name, hops - 1));
                }
            }
        }
        self.visiting.remove(&visit);
        found
    }

    /// The definitions and modules named `name` declared at `module`'s level.
    fn declared(&mut self, module: &Module, name: &str) -> Found {
        let mut found = Found::default();
        let Some(entry) = self.indexes.entry(&module.file, self.keys) else {
            return found;
        };
        for node in entry.nodes.iter().filter(|node| at(node, module, name)) {
            match node.kind {
                SourceNodeKind::File | SourceNodeKind::Implementation => {}
                SourceNodeKind::Module => {
                    found.modules.insert(self.child(module, name));
                }
                kind => {
                    found.items.insert(Item {
                        id: node.id.clone(),
                        file: module.file.clone(),
                        library: module.library.clone(),
                        scope: node.scope.clone(),
                        has_members: matches!(
                            kind,
                            SourceNodeKind::Type | SourceNodeKind::Interface
                        ),
                    });
                }
            }
        }
        found
    }

    /// The module `mod name` declares: its file, else the inline block.
    fn child(&self, module: &Module, name: &str) -> Module {
        let base = join(&module.child_dir(), name);
        let spellings = [format!("{base}.rs"), format!("{base}/mod.rs")];
        match self.indexes.paths.first_rust_file(&spellings) {
            Some(file) => Module {
                library: module.library.clone(),
                file,
                scope: Vec::new(),
            },
            None => {
                let mut inline = module.clone();
                inline.scope.push(name.to_string());
                inline
            }
        }
    }

    /// The `use` statements written at `module`'s own level: one inside a
    /// nested module, function or `impl` brings nothing into it.
    fn imports(&mut self, module: &Module) -> Vec<ImportBinding> {
        let Some(entry) = self.indexes.entry(&module.file, self.keys) else {
            return Vec::new();
        };
        let symbols = entry.nodes.iter();
        let blocks: Vec<&SourceNode> = symbols
            .filter(|node| node.kind != SourceNodeKind::File)
            .collect();
        let level = |binding: &&ImportBinding| {
            let start = binding.site.start_byte;
            let around = blocks
                .iter()
                .filter(|node| node.span.start_byte <= start && start < node.span.end_byte);
            let innermost = around.min_by_key(|node| node.span.end_byte - node.span.start_byte);
            innermost.map_or(&[][..], |node| node.scope.as_slice()) == module.scope.as_slice()
        };
        entry.imports.iter().filter(level).cloned().collect()
    }

    /// What the path of a `use` written in `module` names.
    fn follow(&mut self, module: &Module, spec: &str, hops: usize) -> Found {
        let parts = written_path(spec.trim()).split("::");
        let segments: Vec<&str> = parts.collect();
        match segments.split_first() {
            Some((&"crate", rest)) => self.walk(&Module::root(&module.library), rest, hops),
            Some((&"self", rest)) => self.walk(module, rest, hops),
            Some((&"super", _)) => self.above(module, &segments, hops),
            Some((&"", rest)) => self.external(module, rest, hops),
            _ => {
                let local = self.walk(module, &segments, hops);
                if local.is_empty() {
                    return self.external(module, &segments, hops);
                }
                local
            }
        }
    }

    /// [`Walk::follow`] for a path that opens with one or more `super`.
    fn above(&mut self, module: &Module, segments: &[&str], hops: usize) -> Found {
        let mut base = module.clone();
        let mut rest = segments;
        while let Some((&"super", tail)) = rest.split_first() {
            let Some(parent) = self.parent(&base) else {
                return Found::default();
            };
            base = parent;
            rest = tail;
        }
        self.walk(&base, rest, hops)
    }

    /// What `segments` name when their first is a crate name; nothing for a
    /// crate outside the graph.
    fn external(&mut self, module: &Module, segments: &[&str], hops: usize) -> Found {
        let Some((name, rest)) = segments.split_first() else {
            return Found::default();
        };
        match self.indexes.paths.crate_library(&module.file, name) {
            Some(library) => self.walk(&Module::root(library), rest, hops),
            None => Found::default(),
        }
    }

    fn parent(&self, module: &Module) -> Option<Module> {
        let mut parent = module.clone();
        if parent.scope.pop().is_some() {
            return Some(parent);
        }
        if module.file == module.library {
            return None;
        }
        let (dir, name) = split_path(&module.file);
        let dir = match name {
            "mod.rs" => split_path(dir).0,
            _ => dir,
        };
        if dir == split_path(&module.library).0 {
            return Some(Module::root(&module.library));
        }
        let spellings = [format!("{dir}.rs"), format!("{dir}/mod.rs")];
        let file = self.indexes.paths.first_rust_file(&spellings)?;
        Some(Module {
            library: module.library.clone(),
            file,
            scope: Vec::new(),
        })
    }

    /// The members named `member` of the type `item`, from the library that
    /// declares it. Those beside the type win; an `impl` in another file counts
    /// only while no other definition of that library shares the type's name.
    fn members(&mut self, item: &Item, member: &str) -> Vec<Item> {
        let Some(name) = item.scope.last() else {
            return Vec::new();
        };
        let symbols = &self.indexes.symbols;
        let paths = &self.indexes.paths;
        let source = split_path(&item.library).0;
        let keys = &mut *self.keys;
        let mut within = |id: &String| {
            let file = file_of(id);
            is_within(file, source) && paths.may_share_type(FAMILY, &item.file, file, keys)
        };
        let mut lookup_keys = BTreeSet::new();
        let mut found = symbols.members(FAMILY, name, member, &mut lookup_keys);
        found.retain(&mut within);
        let mut namesakes = symbols.definitions_in_family(FAMILY, name, &mut lookup_keys);
        namesakes.retain(|id| *id != item.id && id.contains('#') && within(id));
        self.keys.extend(lookup_keys);
        let beside = format!("{}#function:{}::{member}", item.file, item.scope.join("::"));
        if found.contains(&beside) {
            found.retain(|id| *id == beside);
        } else if !namesakes.is_empty() {
            found.clear();
        }
        let items = found.into_iter().map(|id| Item {
            file: file_of(&id).to_string(),
            library: item.library.clone(),
            scope: Vec::new(),
            has_members: false,
            id,
        });
        items.collect()
    }
}

/// Whether `node` is declared as `name` at `module`'s own level.
fn at(node: &SourceNode, module: &Module, name: &str) -> bool {
    node.scope
        .split_last()
        .is_some_and(|(last, owner)| last == name && owner == module.scope.as_slice())
}

/// Whether `binding` brings `name` into the module that writes it.
fn names(binding: &ImportBinding, name: &str) -> bool {
    binding.local_name() == Some(name) || binding.exported_as.as_deref() == Some(name)
}

fn split_path(file: &str) -> (&str, &str) {
    file.rsplit_once('/').unwrap_or(("", file))
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        return name.to_string();
    }
    format!("{dir}/{name}")
}

fn is_within(file: &str, dir: &str) -> bool {
    dir.is_empty()
        || file
            .strip_prefix(dir)
            .is_some_and(|tail| tail.starts_with('/'))
}

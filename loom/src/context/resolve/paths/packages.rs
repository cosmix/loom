//! The libraries the repository's Cargo manifests declare, for a Rust path that
//! starts with a crate name.
//!
//! A name is matched only against the citing package's own library and the
//! local dependencies its manifest lists. A directory name proves nothing, and
//! another manifest repeating a name is never consulted on its own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::context::extract::{is_cargo_manifest, WORKSPACE_ENTRY};
use crate::context::graph_store::FileEntry;
use crate::context::source_graph::{ImportBinding, SourceNodeKind};
use crate::fs::lexical::normalize_lexically;

use super::{directory_of, family_of, join};

#[derive(Debug)]
struct Library {
    package: String,
    name: String,
    file: String,
}

#[derive(Debug)]
struct Dependency {
    key: String,
    package: String,
    /// As written; `None` when the workspace supplies the dependency.
    path: Option<String>,
}

#[derive(Debug, Default)]
struct Manifest {
    library: Option<Library>,
    dependencies: Vec<Dependency>,
    workspace: Vec<Dependency>,
}

impl Manifest {
    fn read(directory: &str, bindings: &[ImportBinding]) -> Self {
        let mut manifest = Manifest::default();
        for binding in bindings {
            let (Some(alias), Some(package)) = (&binding.alias, &binding.name) else {
                continue;
            };
            if !binding.glob {
                manifest.library = normalized(directory, &binding.path).map(|file| Library {
                    package: package.clone(),
                    name: alias.clone(),
                    file,
                });
                continue;
            }
            let dependency = Dependency {
                key: alias.clone(),
                package: package.clone(),
                path: Some(binding.path.clone()).filter(|path| !path.is_empty()),
            };
            if binding.exported_as.as_deref() == Some(WORKSPACE_ENTRY) {
                manifest.workspace.push(dependency);
            } else {
                manifest.dependencies.push(dependency);
            }
        }
        manifest
    }
}

/// `relative` read from `directory`; `None` when it leaves the repository, as
/// an absolute path does.
fn normalized(directory: &str, relative: &str) -> Option<String> {
    if Path::new(relative).has_root() {
        return None;
    }
    let normal = normalize_lexically(Path::new(&join(directory, relative)))?;
    normal.to_str().map(str::to_string)
}

/// Manifests by the directory holding them, and the modules Rust files declare.
#[derive(Debug, Default)]
pub(super) struct Packages {
    manifests: BTreeMap<String, Manifest>,
    modules: BTreeSet<(String, String)>,
}

impl Packages {
    /// Record what the entry of `path` declares: a manifest's bindings, or the
    /// names of a Rust file's modules.
    pub(super) fn add(&mut self, path: &str, entry: &FileEntry) {
        if is_cargo_manifest(Path::new(path)) {
            let directory = directory_of(path);
            let manifest = Manifest::read(directory, &entry.imports);
            self.manifests.insert(directory.to_string(), manifest);
        } else if family_of(path) == Some("rust") {
            let modules = entry.nodes.iter();
            let names = modules
                .filter(|node| node.kind == SourceNodeKind::Module)
                .filter_map(|node| node.scope.last());
            self.modules
                .extend(names.map(|name| (path.to_string(), name.clone())));
        }
    }

    /// Whether the file at `path` itself declares a module `name`.
    pub(super) fn declares_module(&self, path: &str, name: &str) -> bool {
        self.modules.contains(&(path.to_string(), name.to_string()))
    }

    /// The library file that the crate name `segment` means in `from`: the own
    /// library of the nearest manifest above `from`, or the one indexed library
    /// in the directory a local dependency of that manifest points to.
    pub(super) fn library_file(
        &self,
        from: &str,
        segment: &str,
        indexed: &BTreeSet<String>,
    ) -> Option<&str> {
        let (directory, manifest) = self.ancestors(directory_of(from)).next()?;
        let present = |library: &&Library| indexed.contains(&library.file);
        let own = manifest.library.as_ref().filter(present);
        if let Some(own) = own.filter(|own| own.name == segment) {
            return Some(&own.file);
        }
        let named: BTreeSet<&str> = manifest
            .dependencies
            .iter()
            .filter_map(|dependency| {
                let (target, package) = self.target(directory, dependency)?;
                let library = self.manifests.get(&target)?.library.as_ref();
                let library = library.filter(present)?;
                // A renamed dependency is written by its key, any other by the
                // name of its library.
                let written = if dependency.key == package {
                    &library.name
                } else {
                    &dependency.key
                };
                (library.package == package && written == segment).then_some(library.file.as_str())
            })
            .collect();
        named.first().copied().filter(|_| named.len() == 1)
    }

    /// The library file of the nearest manifest above `from`, when it is indexed.
    pub(super) fn own_library(&self, from: &str, indexed: &BTreeSet<String>) -> Option<&str> {
        let (_, manifest) = self.ancestors(directory_of(from)).next()?;
        let own = manifest.library.as_ref()?;
        indexed.contains(&own.file).then_some(own.file.as_str())
    }

    /// The directory and package `dependency` of the manifest in `directory`
    /// names. An inherited one is read from the nearest workspace entry of that
    /// key, whose path starts at the workspace's own directory.
    fn target<'a>(
        &'a self,
        directory: &'a str,
        dependency: &'a Dependency,
    ) -> Option<(String, &'a str)> {
        let (base, declared) = match dependency.path {
            Some(_) => (directory, dependency),
            None => self.ancestors(directory).find_map(|(root, manifest)| {
                let mut entries = manifest.workspace.iter();
                let entry = entries.find(|entry| entry.key == dependency.key)?;
                Some((root, entry))
            })?,
        };
        let target = normalized(base, declared.path.as_deref()?)?;
        Some((target, &declared.package))
    }

    /// The manifests in `directory` and above it, nearest first.
    fn ancestors<'s: 'out, 'd: 'out, 'out>(
        &'s self,
        directory: &'d str,
    ) -> impl Iterator<Item = (&'d str, &'s Manifest)> + 'out {
        std::iter::successors(Some(directory), |directory| {
            (!directory.is_empty()).then(|| directory_of(directory))
        })
        .filter_map(|directory| Some((directory, self.manifests.get(directory)?)))
    }
}

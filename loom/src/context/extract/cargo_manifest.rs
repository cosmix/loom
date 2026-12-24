//! The crate names a Cargo manifest proves, carried as the manifest's import
//! bindings so module resolution can read them from the graph.
//!
//! The package's own library is a binding with `glob: false`: `alias` is the
//! crate name code writes, `name` the package name and `path` the library file
//! as written, relative to the manifest. A local dependency is a binding with
//! `glob: true`: `alias` is the dependency key, `name` the package it names and
//! `path` the directory as written, empty when the workspace supplies it. A
//! `[workspace.dependencies]` entry with a `path` is the same binding with
//! `exported_as` set to [`WORKSPACE_ENTRY`].
//! Every name has `-` written as `_`, as a Rust path spells it.

use std::path::Path;

use toml::{Table, Value};

use crate::context::source_graph::{ImportBinding, Span};

/// Where Cargo looks for a library when `[lib] path` is not written.
const DEFAULT_LIBRARY: &str = "src/lib.rs";

/// The tables that list dependencies, at the top level and per target.
const DEPENDENCY_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// Marks the binding of a `[workspace.dependencies]` entry.
pub(crate) const WORKSPACE_ENTRY: &str = "workspace";

/// Whether `path` names a Cargo manifest.
pub(crate) fn is_cargo_manifest(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "Cargo.toml")
}

/// The bindings of the manifest in `bytes`; empty when it does not parse.
pub(crate) fn manifest_bindings(bytes: &[u8]) -> Vec<ImportBinding> {
    let Some(manifest) = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| toml::from_str::<Table>(text).ok())
    else {
        return Vec::new();
    };
    let targets = manifest.get("target").and_then(Value::as_table);
    let scopes = std::iter::once(&manifest).chain(
        targets
            .into_iter()
            .flat_map(|targets| targets.values().filter_map(Value::as_table)),
    );
    let dependencies = scopes.flat_map(|scope| {
        DEPENDENCY_TABLES
            .iter()
            .filter_map(|table| scope.get(*table).and_then(Value::as_table))
            .flatten()
            .filter_map(|(key, value)| local_dependency(key, value))
    });
    own_library(&manifest)
        .into_iter()
        .chain(dependencies)
        .chain(workspace_entries(&manifest))
        .collect()
}

/// The `[workspace.dependencies]` entries that name a directory.
fn workspace_entries(manifest: &Table) -> impl Iterator<Item = ImportBinding> + '_ {
    manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
        .filter(|(_, value)| value.get("path").is_some())
        .filter_map(|(key, value)| local_dependency(key, value))
        .map(|entry| ImportBinding {
            exported_as: Some(WORKSPACE_ENTRY.to_string()),
            ..entry
        })
}

fn own_library(manifest: &Table) -> Option<ImportBinding> {
    let package = manifest.get("package")?.get("name")?.as_str()?;
    let lib = manifest.get("lib");
    let field = |key: &str| lib.and_then(|lib| lib.get(key)).and_then(Value::as_str);
    Some(binding(
        field("path").unwrap_or(DEFAULT_LIBRARY),
        field("name").unwrap_or(package),
        package,
        false,
    ))
}

/// The binding of a dependency that can name a package of this repository: one
/// given by `path` or inherited from the workspace.
fn local_dependency(key: &str, value: &Value) -> Option<ImportBinding> {
    let path = value.get("path").and_then(Value::as_str);
    let inherited = value.get("workspace").and_then(Value::as_bool) == Some(true);
    if path.is_none() && !inherited {
        return None;
    }
    let package = value.get("package").and_then(Value::as_str).unwrap_or(key);
    Some(binding(path.unwrap_or_default(), key, package, true))
}

fn binding(path: &str, alias: &str, package: &str, glob: bool) -> ImportBinding {
    ImportBinding {
        path: path.to_string(),
        name: Some(package.replace('-', "_")),
        alias: Some(alias.replace('-', "_")),
        glob,
        exported_as: None,
        site: Span::default(),
    }
}

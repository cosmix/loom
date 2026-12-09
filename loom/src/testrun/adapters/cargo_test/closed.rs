//! Whether a `cargo test --lib` command can run tests of one package only. The
//! impact gate's graph binds calls inside the code of the criterion's package;
//! a workspace member or a path dependency has tests whose cross-package calls
//! never bind, so a pass of such a command says nothing the gate can check.

use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

const MANIFEST: &str = "Cargo.toml";
const DEPENDENCY_TABLES: &[&str] = &[
    "dependencies",
    "dev-dependencies",
    "build-dependencies",
    "dev_dependencies",
    "build_dependencies",
];

/// Whether the manifest `argv` selects, run in `dir`, names no other package of
/// the repository: it can be read, declares a `[package]` and no path
/// dependency (`[patch]`, `[replace]` and `[workspace.dependencies]` entries
/// included), and either is its own workspace root with no member but itself
/// (cargo then looks no further up) or has no workspace manifest above it.
pub(super) fn selection_closed(argv: &[String], dir: &Path) -> bool {
    let Some(manifest) = manifest_path(argv, dir) else {
        return false;
    };
    let Some(root) = manifest.parent().and_then(|root| root.canonicalize().ok()) else {
        return false;
    };
    let Some(table) = read_manifest(&manifest) else {
        return false;
    };
    if !table.contains_key("package") || declares_path(&table) {
        return false;
    }
    match table.get("workspace") {
        Some(workspace) => workspace.as_table().is_some_and(lists_only_itself),
        None => !root.ancestors().skip(1).any(holds_workspace),
    }
}

/// Whether a `[workspace]` table of a package manifest has no member but the
/// package itself: `members` and `default-members` absent, empty, or naming
/// only `.`. Other keys (`exclude`, `resolver`, `package`, `lints`) add none.
fn lists_only_itself(workspace: &Table) -> bool {
    ["members", "default-members"]
        .iter()
        .all(|key| match workspace.get(*key) {
            None => true,
            Some(members) => members.as_array().is_some_and(|members| {
                members
                    .iter()
                    .all(|member| matches!(member.as_str(), Some("." | "./")))
            }),
        })
}

/// The `--manifest-path` value of `argv` resolved against `dir`, else the
/// nearest `Cargo.toml` at `dir` or above it, as cargo looks it up.
fn manifest_path(argv: &[String], dir: &Path) -> Option<PathBuf> {
    let cargo_args = argv.iter().take_while(|arg| *arg != "--");
    let mut words = cargo_args.skip(2);
    while let Some(arg) = words.next() {
        let value = match arg.strip_prefix("--manifest-path=") {
            Some(value) => Some(value),
            None if arg == "--manifest-path" => words.next().map(String::as_str),
            None => continue,
        };
        return value.filter(|value| !value.is_empty()).map(|v| dir.join(v));
    }
    dir.ancestors()
        .map(|ancestor| ancestor.join(MANIFEST))
        .find(|manifest| manifest.is_file())
}

fn read_manifest(manifest: &Path) -> Option<Table> {
    fs::read_to_string(manifest).ok()?.parse().ok()
}

/// Whether the directory holds a manifest with a `[workspace]` table. A
/// manifest that cannot be read or parsed counts as one: it may be.
fn holds_workspace(dir: &Path) -> bool {
    let manifest = dir.join(MANIFEST);
    manifest.is_file()
        && read_manifest(&manifest).is_none_or(|table| table.contains_key("workspace"))
}

/// Whether any dependency table of the manifest, under `[target.*]` and
/// `[workspace]` too, or any `[patch]` or `[replace]` entry has a `path` key.
fn declares_path(manifest: &Table) -> bool {
    let targets = manifest
        .get("target")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(|targets| targets.values().filter_map(Value::as_table));
    let workspace = manifest.get("workspace").and_then(Value::as_table);
    std::iter::once(manifest)
        .chain(targets)
        .chain(workspace)
        .flat_map(|table| DEPENDENCY_TABLES.iter().filter_map(|name| table.get(*name)))
        .any(has_path_entry)
        || manifest.get("replace").is_some_and(has_path_entry)
        || manifest
            .get("patch")
            .and_then(Value::as_table)
            .is_some_and(|patch| patch.values().any(has_path_entry))
}

/// Whether a table of dependencies has an entry with a `path` key.
fn has_path_entry(dependencies: &Value) -> bool {
    dependencies.as_table().is_some_and(|table| {
        table
            .values()
            .any(|entry| entry.as_table().is_some_and(|dep| dep.contains_key("path")))
    })
}

#[cfg(test)]
#[path = "closed_tests.rs"]
mod tests;

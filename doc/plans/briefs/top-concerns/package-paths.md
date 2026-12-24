# package-paths: resolve a Rust path that starts with the package's own name

Read `common.md` beside this file first.

**Defect.** `use loom::cli::dispatch;` in `main.rs` is treated as an external crate, because `loom/src/context/resolve/paths/rust.rs::unanchored` probes only the crate root and the module directory. A plan's `reachable` entry with `from: main` then fails at every completion attempt in any crate with a binary and a library.

**Owns:** `loom/src/context/extract/mod.rs`, `loom/src/context/extract/lexical.rs`, `loom/src/context/extract/cargo_manifest.rs` (new), `loom/src/context/resolve/paths/mod.rs`, `loom/src/context/resolve/paths/rust.rs`, `loom/src/context/resolve/paths/packages.rs` (new), `loom/src/context/resolve/record.rs`, `loom/src/context/view/identity.rs`, `loom/src/context/worktree_graph.rs`, `loom/src/context/worktree_graph_tests.rs`, `loom/src/context/resolve/tests_paths_packages.rs`.

**Design**

1. `cargo_manifest.rs`: `pub(crate) fn manifest_bindings(bytes: &[u8]) -> Vec<ImportBinding>`, parsed as `toml::Table`. The facts travel in the manifest entry's existing `imports`, so the graph schema does not change.
   - Own library: `name` is `[lib] name`, else the package name with `-` as `_`; `path` is `[lib] path`, else `src/lib.rs`.
   - A dependency with `path` or `workspace = true`: `glob: true`, `alias` the key, `name` the `package` value or the key, normalised the same way.
   - A manifest that does not parse gives an empty list.
2. `lexical::extract` fills `imports` when the file name is `Cargo.toml`.
3. `packages.rs`: `pub(super) struct Packages` with `add(manifest_path, &[ImportBinding])` and `library_file(from, first_segment) -> Option<&str>`. Use the nearest ancestor manifest of the citing file; match its own library name, or a listed local dependency naming exactly one indexed library.
4. `rust::module_files`: run `unanchored` first, so a local module still wins. When it is empty, look under the library's directory for the rest of the path, else return the library file itself. The file must be in the index.
5. `worktree_graph.rs::from_scratch`: its filter keeps only paths that have an extractor; it also admits files named `Cargo.toml`. Without this, a repository with no published base layer still fails from `main`. `record::touched_keys`: a `Cargo.toml` entry with imports inserts the Rust path-set key, or a manifest edit relinks nothing.
6. Bump `RESOLVER_VERSION` (`view/identity.rs`) and `LEXICAL_PARSER_VERSION` (`lexical.rs`) by one. Without the second, unchanged manifests are reused without bindings. Leave `GRAPH_SCHEMA_VERSION`.
7. Correct the `rust.rs` module comment that says package names are not indexed.

**Traps.** `paths/mod.rs` is 385 lines. `use serde::...` must stay external. Never guess the package from a directory name: `package_directory_does_not_prove_the_package_name` pins that. Workspace and fixture manifests repeat names, so match only the own library or a declared dependency.

**Tests.** In `tests_paths_packages.rs`: package `my-pkg`, `my_pkg::cli::run` from `src/main.rs` gives `src/cli.rs`; from `tests/it.rs` too; a `[lib] name` override is honoured; `serde::add` stays empty; two workspace members each resolve to their own library. In `worktree_graph_tests.rs`: `main` calling an imported `demo::run` gets a bound edge, both over a published base and in a repository with none.

**Contract file (never write):** `loom/src/context/resolve/own_package_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib context::` passes.

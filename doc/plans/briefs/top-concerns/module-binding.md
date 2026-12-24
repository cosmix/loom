# module-binding: follow module::submodule::function through an imported module

Read `common.md` beside this file first.

**Defect.** With `use crate::commands::plan;`, the call `plan::serve::execute()` stays unresolved: `bindings::qualified_import` (`loom/src/context/resolve/bindings.rs`) looks `serve::execute` up only in the files of `plan` itself, never in `plan/serve.rs`.

**Owns:** `loom/src/context/resolve/bindings.rs`, `loom/src/context/resolve/tests_submodule_calls.rs` (new), `loom/src/context/resolve.rs` (only the `mod` line for that test file).

**Change.** In `qualified_import`, when `inside(..)` returns `None`, the binding is a non-glob import of the Rust family (`MODULE_IMPORT_FAMILY`) and `rest` has at least two segments: resolve the module path made of the binding's path plus all of `rest` but the last segment, with the same module-file lookup `bound_files` uses, and look the last segment up in those files with `exported`. Use the files only when `names_module` says the last module segment names one of them: the path lookup drops trailing segments until a file matches, so `plan::Foo::new()` would otherwise bind any `new` in `plan.rs`. A hit is `Step::Decided` with `EdgeProvenance::Import`; no hit falls through to `Step::Next` as today. Put it in its own function. Record every lookup in `keys` as the neighbouring code does, or an edit to the submodule will not relink the caller.

**Traps.** Keep today's order: a definition in the imported module wins. An import that resolves to no file still refuses (`use std::io;` with `io::sink::x()`). Other languages are unchanged. The resolver version is bumped by `package-paths`; do not touch it. The file is 349 lines.

**Tests.** The case above binds to `plan/serve.rs`; an `execute` in an unrelated module is not chosen; `std::io` stays refused; a two-level path `a::b::c::f` binds; `plan::Foo::new()`, with `Foo` re-exported into `plan.rs`, does not bind the `new` of another type there.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib context::resolve::` passes.

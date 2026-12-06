# w5b — signals: remaining work of w5

Continuation of `w5-signals.md` in this directory. Read that brief first (files owned, do-not-change
list, rules, tasks). A previous worker finished only Task 3's production half and Task 4:
`orchestrator/terminal/launch/prepare/host.rs` (`wrapper_env` returns `Result` and sets
`docs_root`), `prepare.rs` (propagates with `?`) and
`session_settings/contents.rs` (uses `DocsRoot::plans()`). Do not redo them; check them against
Task 3/4 and fix only what is wrong.

The tree compiles as a whole now (`cargo check --manifest-path loom/Cargo.toml --lib`); other
workers' edits are finished. You write no git commands and never touch `.loom/`.

## Still to do

1. **Task 1** of `w5-signals.md`: signal text uses the resolved root in `signals/knowledge.rs`,
   `signals/merge.rs` (including `git diff --cached --name-only -- doc/loom/knowledge`),
   `signals/generate.rs`, `signals/format/section_boxes.rs`, and the rest of
   `rg -n 'doc/' loom/src/orchestrator/signals --glob '!*tests*'` that is not on the
   do-not-change list. Resolve once per signal with `docs_root_for` from the repo or worktree
   path the function holds; pass `&DocsRoot` down; propagate with `?`.
2. **Task 2**: remap line on the standard header (`format/mod.rs`, via a new
   `pub docs_root: Option<DocsRoot>` on `EmbeddedContext` in `types.rs`, set in
   `build_signal_context` in `generate.rs`), the recovery header (`recovery_format.rs`
   `format_recovery_header`), the merge signal and the knowledge signal. Use
   `crate::fs::docs_root::docs_root_remap_line`; never write the sentence yourself. The header for
   `doc` stays byte-identical. One test per header: the line appears for a `docs` root, not for
   `doc`.
3. **Task 3 test**: the wrapper script for a `docs` repo exports `LOOM_DOCS_ROOT=docs`
   (unit test beside the launch tests; never edit the frozen
   `launch/wrapper/docs_root_contract_tests.rs`).
4. `signals/merge.rs` is near 400 lines: move code into `signals/merge/<name>.rs` rather than grow it.
   Functions at most 50 lines. No `unwrap()` in production code.

Existing tests must pass unchanged: never edit an existing assertion (a call gaining a `&DocsRoot`
argument is the only allowed edit).

## Verify

- `cargo check --manifest-path loom/Cargo.toml --lib --tests`
- `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::`
- `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::`
- `rustfmt --edition 2021 --config skip_children=true` on each file you changed (plain rustfmt on a
  parent file rewrites frozen contract files; never run `cargo fmt`).

Final message: files changed; any site left as `doc` and why; any `doc/` literal in a file you do not own.

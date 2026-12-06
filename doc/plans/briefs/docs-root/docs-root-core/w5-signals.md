# w5-signals — signal text, remap line, wrapper env, session settings (codex unit)

Repository: the loom Rust crate at `loom/` (CLI `loom`). This change makes loom's documentation
root configurable. It was always `doc/`, as in `doc/plans/` and `doc/loom/knowledge/`; a
project may now use another first-level directory such as `docs/`.

## What already exists (do not change it)

`loom/src/fs/docs_root.rs` exports:

```rust
pub const DEFAULT_DOCS_ROOT: &str = "doc";
pub struct DocsRoot; // Clone, PartialEq, Eq, Debug, Default = "doc"
impl DocsRoot {
    pub fn parse(name: &str) -> Result<DocsRoot, DocsRootError>;
    pub fn name(&self) -> &str;              // "doc"
    pub fn path(&self) -> &Path;             // "doc"
    pub fn plans(&self) -> PathBuf;          // "doc/plans"
    pub fn knowledge(&self) -> PathBuf;      // "doc/loom/knowledge"
    pub fn summaries(&self) -> PathBuf;      // "doc/loom/summaries"
    pub fn product(&self) -> PathBuf;        // "doc/product"
    pub fn prefix(&self) -> String;          // "doc/"
    pub fn knowledge_prefix(&self) -> String; // "doc/loom/knowledge/"
}
pub fn docs_root_for(repo_root: &Path) -> anyhow::Result<DocsRoot>;
/// None for "doc"; otherwise the one-line remap sentence.
pub fn docs_root_remap_line(root: &DocsRoot) -> Option<String>;
```

`WrapperHostEnv` (`orchestrator/terminal/launch/wrapper/host_env.rs`) already has
`pub docs_root: Option<String>`, and its `render()` already exports `LOOM_DOCS_ROOT` when it is
`Some`. `sandbox::config::merge_config` already takes a trailing `&DocsRoot`.

## Files you own (write nothing else)

- `loom/src/orchestrator/signals/knowledge.rs`
- `loom/src/orchestrator/signals/merge.rs` and a new `loom/src/orchestrator/signals/merge/`
- `loom/src/orchestrator/signals/generate.rs`
- `loom/src/orchestrator/signals/types.rs`
- `loom/src/orchestrator/signals/recovery_format.rs`
- `loom/src/orchestrator/signals/format/**`
- `loom/src/orchestrator/terminal/launch/**`, except
  `loom/src/orchestrator/terminal/launch/wrapper/docs_root_contract_tests.rs` (frozen; never
  edit it)

## Do not change (static text shared by every project)

These keep the literal `doc/`; the remap line (task 2) covers them:
`orchestrator/signals/cache.rs`, `orchestrator/signals/cache/blocks.rs`
(`KNOWLEDGE_CONSUMPTION_CONTRACT`), `orchestrator/signals/helpers.rs`
(`commit_command_rule("doc/loom/knowledge/")`), `native_worker/prompt.rs`,
`fs/permissions/constants.rs`, and the text in `signals/format/codex.rs` and
`signals/format/codex_native.rs` that describes the codex worker preamble. Tests pin them byte
for byte (`native_worker/prompt_tests.rs` pins `WORKER_PREAMBLE` by its SHA-256).

## Tasks

1. **Signal text uses the resolved root.** In `signals/knowledge.rs`, `signals/merge.rs`
   (including the `git diff --cached --name-only -- doc/loom/knowledge` step),
   `signals/generate.rs` and `signals/format/section_boxes.rs`, replace `doc/loom/knowledge`,
   `doc/plans` and `doc/` path text with values from a `DocsRoot`. Find the rest with
   `rg -n 'doc/' loom/src/orchestrator/signals --glob '!*tests*'`, skipping doc comments and
   the files listed above. Resolve the root once per signal, in the function that generates
   it, from the repo or worktree path it holds, with `docs_root_for`, and pass `&DocsRoot`
   down. Propagate errors with `?`.
2. **Remap line.** When the root is not `doc`, every signal header built under
   `orchestrator/signals/` carries `docs_root_remap_line(&root)` on its own line: the standard
   header (`signals/format/mod.rs`), the recovery signal (`recovery_format.rs`,
   `format_recovery_header`), the merge signal (`merge.rs`) and the knowledge signal
   (`knowledge.rs`). For the standard header, add `pub docs_root: Option<DocsRoot>` to
   `EmbeddedContext` (`signals/types.rs`; it derives `Default`, and every test literal ends in
   `..Default::default()`), set it in `build_signal_context` (`signals/generate.rs`), and read
   it in `format/mod.rs`. Call `crate::fs::docs_root::docs_root_remap_line`; never write the
   sentence yourself. For `doc` the header is byte-identical to today, so the size tests in
   `signals/tests_size.rs` keep passing. Add one test per header that the line appears for a
   `docs` root and not for `doc`.
3. **Wrapper env.** `LaunchHost::wrapper_env` (`orchestrator/terminal/launch/prepare/host.rs`)
   returns `anyhow::Result<WrapperHostEnv>` and sets
   `docs_root: Some(docs_root_for(&self.repo_root)?.name().to_owned())`. Update its caller
   in `orchestrator/terminal/launch/prepare.rs` (`..host.wrapper_env(scratch_dir, &cache,
   cwd)` becomes `..host.wrapper_env(scratch_dir, &cache, cwd)?`). Add a test that the
   wrapper script for a `docs` repo exports `LOOM_DOCS_ROOT=docs`.
4. **Session settings.** `orchestrator/terminal/launch/session_settings/contents.rs` builds
   `join("doc").join("plans")`; use the resolved root's `plans()`.

## Rules

- Do not change behaviour for the default root `doc`. Every existing test must pass unchanged,
  so never edit an existing assertion.
- Files at most 400 lines and functions at most 50 lines; split a function rather than grow it.
  `signals/merge.rs` is near 400 lines: move code into a child module declared in `merge.rs`
  (`signals/merge/<name>.rs`) rather than grow it.
- No placeholders, no `unwrap()` in production code.
- No git commands. Never touch `.loom/`.
- Verify:
  - `cargo build --manifest-path loom/Cargo.toml`;
  - `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::`;
  - `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::`;
  - `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`;
  - `cargo fmt --manifest-path loom/Cargo.toml`.
- Final message:
  - files changed;
  - any site you left as `doc` and why;
  - any `doc/` literal you saw in a file you do not own.

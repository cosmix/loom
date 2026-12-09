# a1: quick read path for `loom map --outline` and `--find-all`

Tier: `loom-senior-software-engineer` (opus). You are a leaf worker: no subagents, no git, no
`loom stage` commands.

## Problem

`loom map` rebuilds or re-validates the whole source graph before answering
(`loom/src/commands/map.rs:342-381`, `load_graph` calls
`ensure_snapshot(.., SnapshotPolicy::LocalCurrent)` and then loads the full resolved view).

- With a warm, writable cache a `Reused` call still takes over 2 s, most of it parsing the full
  view file (about 235 MB in this repository). `rg` answers in 0.4 s, so agents use `rg`.
- In a stage session `.loom` is write-denied (`loom/src/sandbox/control_surfaces/session_denies.rs:72-73`).
  Every call rebuilds layers in memory (`loom/src/context/graph_store/fallback.rs`), takes 6 to
  20 s and prints warnings.
- The host does not guarantee a base layer for a stage's HEAD; it builds a complete per-stage
  overlay at spawn at `.loom/work/context/<plan>/<stage>/graph.json`
  (`MergeLifecycle::reconcile_overlay`, `loom/src/orchestrator/merge_lifecycle.rs:82-93`).

`--outline` and `--find-all` need only per-file nodes (name, kind, span, signature). They need no
edge resolution and no snapshot write.

## What to build

A read-only path, `loom/src/map/quick.rs`, that answers definitions and outlines from a persisted
graph plus an in-memory patch for files that changed since it was built. It never writes a cache
file and never calls `ensure_snapshot`.

Pinned interface (a2 compiles against it; do not change names or types):

```rust
// loom/src/map/quick.rs
pub(crate) struct Definition {
    pub path: String,          // repository-relative
    pub line: u32,             // 1-based first line of the node
    pub kind: String,          // node kind as `loom map --find-all` prints it
    pub signature: Option<String>,
}

/// Exact-name definitions from the persisted graph for the checkout at `project_root`,
/// patched with files that changed since it was built. `None` when no persisted graph is
/// readable. Never builds or writes a graph layer.
pub(crate) fn definitions(project_root: &Path, name: &str, limit: usize) -> Option<Vec<Definition>>;
```

Steps:

1. **Load.** Resolve the scope the way `loom/src/commands/hook/target.rs:36-40` does
   (`HookTarget::for_stage`: `LOOM_STAGE_ID` plus `LOOM_WORK_DIR`, then `delivery::plan_key`):
   a stage session reads its stage overlay, any other checkout reads the layers for HEAD
   (`OverlayScope::Local`). Read through `GraphStore::graph_read` (`graph_store/mod.rs:276`) and
   `GraphStore::retrieval_graph` (`loom/src/context/view/slim.rs:102`), which loads the slim index
   and never rebuilds source layers. The slim graph keeps every `FileEntry` with full `nodes`
   and `content_hash` (`slim.rs:62-84`). If the host does not already persist a slim index for a
   stage overlay at spawn, make the spawn-time refresh persist one
   (`loom/src/orchestrator/merge_lifecycle.rs`), so a session only reads.
2. **Patch dirty files.** `WorkingTree { head, generation, dirty }`
   (`loom/src/context/refresh/source_graph/generation.rs:11`) lists paths changed since HEAD.
   For each dirty path whose current identity (`source_identity`,
   `loom/src/context/source_graph/read.rs:124`) differs from the entry's `content_hash`, extract
   that one file with the extractor the refresh pipeline uses per file and replace its entry;
   drop entries for deleted paths; add untracked files the enumeration would index. Patch at most
   200 files. Past that, answer from the persisted graph and print one stdout line:
   `note: <n> files changed since the graph was built; results may miss them`.
3. **Answer.** `--find-all` through `find_symbol_matches`
   (`loom/src/map/views/matching.rs:47`, make it `pub(crate)`), `--outline` through the existing
   outline renderer (`loom/src/map/views/outline.rs`). Output format for both views stays
   byte-identical to today's on the same graph.
4. **Wire.** In `loom/src/commands/map.rs`, `--outline` and `--find-all` take the quick path when
   a persisted graph is readable; every other view, and these two when nothing is persisted,
   keep `load_graph`. On the quick path stderr stays empty.
5. **Quiet the expected denial.** A write the sandbox denies is the normal state of a stage
   session. Change these to `tracing::debug!` when `is_write_denied` holds
   (`graph_store/fallback.rs:119`): the `eprintln!` at
   `loom/src/context/refresh/structural_snapshot.rs:36`, the warns at
   `graph_store/fallback.rs:50,73` and at `loom/src/context/refresh/source_graph.rs:292,314`.
   Leave `SnapshotOutcome::describe` alone: `tests_states.rs:312` pins
   `; not persisted (cache read-only)`.

## Files you own

- `loom/src/map/quick.rs`, `loom/src/map/quick/tests.rs`, the `mod quick;` line in
  `loom/src/map/mod.rs`
- `loom/src/commands/map.rs`
- `loom/src/map/views/matching.rs` (visibility only), `loom/src/context/view/slim.rs`
- `loom/src/context/graph_store/fallback.rs`, `loom/src/context/refresh/structural_snapshot.rs`,
  `loom/src/context/refresh/source_graph.rs` (log level only)
- `loom/src/orchestrator/merge_lifecycle.rs` (only if step 1 needs it)

Read-only for you: `loom/src/context/retrieve/graph.rs` and `loom/src/context/pack.rs` (a3 owns
them), everything under `loom/src/hooks/guard/` (a2), the frozen contract files
`loom/tests/map_quick_contracts.rs`.

## Traps

- `find_symbol_matches` takes a `ResolvedGraph`; the slim graph is one. Do not load the full view.
- A layer held only in memory has no mtime (`layer_modified` returns `None`); do not depend on
  it.
- The extractor must see the same path filters as enumeration
  (`loom/src/context/refresh/source_graph/enumerate.rs`: excluded roots, `linguist-generated`),
  or a patched untracked file under `target/` appears in answers.
- Symbol matching is language-agnostic today. Keep it so: no Rust-only shortcuts.
- Files stay under 400 lines and functions under 50; `loom/maintainability-baseline.txt` rows may
  only shrink.

## Acceptance

- The frozen contracts in `loom/tests/map_quick_contracts.rs` pass.
- Unit tests in `loom/src/map/quick/tests.rs` cover: stage scope picks the stage overlay; a
  deleted file's symbols disappear; the 200-file cap prints the note; no persisted graph returns
  `None`.
- `cargo test --manifest-path loom/Cargo.toml --lib map::` and `--lib context::graph_store::`
  pass; `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings` is clean for
  your files.

## Report

Files changed, the measured wall time of `--find-all` on this repository before and after (use
the worktree's own debug binary for the after figure), whether the host already persisted a slim
index for stage overlays, anything unresolved. Record surprises with `loom memory note`.

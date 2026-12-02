# file-shape / T12: context retrieval, planning session, knowledge files, tokens

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md` (the rules for the three jobs). Both come before this file.

## Goal

The seven `clippy::too_many_arguments` allows under `src/context` and the one under `src/fs/knowledge` are gone: four functions take a struct and four need no struct because their signatures sit at clippy's limit of seven. The `default_content` ledger row is retired, and the `prose_walk.rs` fragment is folded into `prose.rs`. Ranking scores, ordering, graph layer contents and knowledge file templates stay bit for bit as they are. `src/plan_session/**` and `src/tokens/**` hold no ledger row, allow or listed fragment and need no edit.

## Files owned

`src/context/**`, `src/plan_session/**`, `src/fs/knowledge/**`, `src/tokens/**`. Delete `src/fs/knowledge/catalog/prose_walk.rs`. You edit no file outside these globs. `src/fs/memory/**` and the rest of `src/fs` belong to T11 and T10.

## Read only

`tests/file_shape_contracts.rs` (frozen). The tests under `src/context/tests/` and `src/context/refresh/tests_source_graph/` exercise every function below; do not edit them. `src/commands/knowledge/bootstrap/**` (T7) compares `default_content` against files on disk.

## Re-derive before starting

From `loom/`:

```bash
rg -n 'too_many_arguments' src/context src/plan_session src/fs/knowledge src/tokens
rg -n '^(file|function) src/(context|plan_session|fs/knowledge|tokens)/' maintainability-baseline.txt
fd prose_walk src
wc -l src/context/rank_source.rs src/context/retrieve/channels.rs src/context/refresh/source_graph.rs src/context/refresh/source_graph/layer.rs src/fs/knowledge/templates.rs src/fs/knowledge/catalog/prose.rs
cargo test --test maintainability 2>&1 | rg 'src/(context|plan_session|fs/knowledge|tokens)/'
```

Expected allows: `retrieve/channels.rs` `rank_channels_cached` (8 parameters), `rank_source.rs` `score_node` (9), `refresh/source_graph/layer.rs` `build_layer` (8), `refresh/source_graph.rs` `persist_and_stamp` (8), and four with seven parameters: `rank.rs` `score_chunk`, `rank/corpus.rs` `score_bm25`, `refresh/snapshot.rs` `ensure_local_overlay`, `fs/knowledge/chunker.rs` `build_chunk`. Every call site is inside this territory. Test-path rows (the unreadable-file test of `refresh/tests_source_graph/enumeration.rs`) are not yours.

## Steps

1. `src/context/retrieve/channels.rs`: add `struct ChannelRun<'a> { catalog: &'a Catalog, chunks_by_id: &'a BTreeMap<&'a str, &'a KnowledgeChunk>, graph: Option<&'a ResolvedGraph>, lifecycle: LifecyclePolicy, config: &'a RetrievalConfig, cache_root: Option<&'a Path> }` and change the function to `rank_channels_cached(channels: &[Channel], rank_query: &RankQuery, run: &ChannelRun<'_>) -> RankedChannels`. Its two callers in the same file, `rank_channels` (test-only) and `rank_stage_channels`, build the struct. Delete the allow and the two-line comment above it that argues against a struct.
2. `src/context/rank_source.rs`: add `struct NodePass<'a, 'g> { corpus: &'a LexicalCorpus, gate: &'a ExactGate<'g>, config: &'a RetrievalConfig, surviving: &'a BTreeSet<&'a str>, corpus_size: f32, lexical_weight: f32 }` and change `score_node` to `score_node(query: &RankQuery, node: &SourceNode, index: usize, pass: &NodePass<'_, '_>) -> Option<RankedCandidate>`. `score_nodes` builds the struct once, after it computes `corpus_size` and `surviving`, and calls `score_node(query, node, index, &pass)`. Delete the allow. The file is 379 lines now and ends near 385; the split into a new file is not allowed (the rung scoring is about 40 lines, too small for a file of its own). If it passes 395 lines after `cargo fmt`, stop this item and report the size.
3. `src/context/refresh/source_graph/layer.rs`: `FileContext` already holds seven of `build_layer`'s eight parameters. Make it `pub(super)` with `pub(super)` fields, rewrite its doc to say it carries everything one layer build reads, and change `build_layer` to `build_layer(ctx: &FileContext<'_>, revision: String) -> LayerBuild`. The body reads `ctx.project_root`, `ctx.scope`, `ctx.enumeration`, `ctx.tree`, `ctx.base` where it read the parameters, and no longer builds `ctx` itself. Delete the allow.
4. `src/context/refresh/source_graph.rs`: in `reconcile_scope` bind `let extractors = extract::registry();`, build `layer::FileContext { project_root, scope: &scope, tree, enumeration: &enumeration, previous: previous.as_ref(), base: base.as_ref(), extractors: &extractors }` and call `build_layer(&ctx, revision.clone())`. Add `struct PersistTarget<'a> { store: &'a ContextStore, graph_store: &'a GraphStore, scope: &'a SourceGraphScope, previous: Option<&'a GraphLayer>, base: Option<&'a GraphLayer>, write: BaseWrite }` and change `persist_and_stamp` to `persist_and_stamp(target: PersistTarget<'_>, built: layer::LayerBuild, revision: String)`, taking the struct by value. Delete the allow.
5. `src/context/rank.rs` `score_chunk`, `src/context/rank/corpus.rs` `score_bm25`, `src/context/refresh/snapshot.rs` `ensure_local_overlay` and `src/fs/knowledge/chunker.rs` `build_chunk` each have seven parameters, and clippy fires only above seven. Delete the `#[allow(clippy::too_many_arguments)]` line of each and nothing else. Run `cargo clippy --lib` and read it for `too_many_arguments`; if one still fires, say which in the report and leave that function alone.
6. `src/fs/knowledge/templates.rs` `default_content` (62): one `const` per tier-1 file (`ARCHITECTURE_TEMPLATE`, `ENTRY_POINTS_TEMPLATE`, `PATTERNS_TEMPLATE`, `CONVENTIONS_TEMPLATE`, `MISTAKES_TEMPLATE`, `STACK_TEMPLATE`, `CONCERNS_TEMPLATE`), each the same raw string as today moved by copying; `default_content` matches on `KnowledgeFile` and returns `X.to_string()` per arm.
7. `src/fs/knowledge/catalog/prose.rs`: fold `collect_prose_files` and `normalize_relative` from `prose_walk.rs` into it as private fns after the last production item of the file. Drop `#[path = "prose_walk.rs"] mod walk;`, call `collect_prose_files` directly in `ProseSources::files` (it calls `walk::collect_prose_files` today), call `prose_lifecycle` by its own name, and add `list_dir_no_follow` and `EntryKind` to the existing `crate::fs::safe_read` import. `collect_prose_files` recurses; keep its signature and doc. Delete `prose_walk.rs`.

## Traps

- Float arithmetic is order sensitive. `score_node`, `score_chunk` and `score_bm25` keep their expressions exactly; only where the values come from changes. The persistent index must score bit for bit like the scan (`rank/corpus.rs` module doc).
- `templates::default_content` is compared by `commands/knowledge/bootstrap` against files on disk: a changed byte breaks that match. Move each raw string with its trailing newline and no re-indent.
- `FileContext` becoming `pub(super)` must stay reachable from `source_graph.rs` and no wider; check with `cargo build --all-targets`. Knowledge mistake "Moving helpers changed module visibility".
- Comments above the deleted allows that explain why a struct was avoided go with them; keep any comment that states ranking behaviour (the lexical-index oracle comment on `rank_channels_cached` stays).
- `src/context/window_stream.rs`, `impact_trust.rs` and `src/plan_session/scope_snapshot.rs` are private children of one parent each, not in the contract list, and merging them passes 400 lines. Leave them.
- `src/tokens/tracker_handle.rs` has three callers and stays.
- Ledger: no row of `maintainability-baseline.txt` names a function that moves in this unit besides the rows this brief retires (checked for `default_content`, `collect_prose_files` and `normalize_relative`). Re-run `rg -n '<path>' maintainability-baseline.txt` for each file you move or rename; a function with a row keeps under 50 lines at its new path.

Report the call sites you changed (all in `src/context`), the seven-parameter functions where clippy stayed silent, and the ledger rows you expect to disappear (`function src/fs/knowledge/templates.rs default_content`).

## Done when

`rg too_many_arguments src/context src/plan_session src/fs/knowledge src/tokens` is empty; `src/fs/knowledge/catalog/prose_walk.rs` does not exist; no production ledger row names a file under your globs; `cargo build --all-targets` passes. Contracts `no-too-many-arguments-allow`, `single-caller-fragments-are-merged` and `production-ledger-rows-are-retired` can pass for these paths.

## Proof

```bash
cd loom
cargo build --all-targets
cargo test --lib -- context:: plan_session:: fs::knowledge::
cargo test --test maintainability 2>&1 | rg 'src/(context|fs/knowledge)/'
```

Tests that build a git repository or a tmux server are compiled, not run; say so in the report.

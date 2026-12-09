# a3: per-file staleness, plan-prose prior, lexical-only notice

Tier: `loom-software-engineer` (sonnet). You are a leaf worker: no subagents, no git, no
`loom stage` commands.

Three changes to `loom knowledge context` and the Knowledge Brief. All three sit in the retrieval
pipeline described in `doc/loom/knowledge/architecture/context-retrieval.md` (rank, lifecycle
filter, fuse, pack).

## 1. Stale caveat only on files that changed

Today one dirty file marks the whole source layer stale
(`loom/src/context/retrieve/graph.rs:104-108`:
`layer.revision != tree.head || layer.generation != tree.generation`), and every source candidate
is multiplied by `CAVEAT_SCORE_FACTOR = 0.6` (`loom/src/context/pack.rs:63,73-90`) and stamped
`caveat: snapshot stale` (`pack.rs:297`, `loom/src/context/pack/source_item.rs:19`). During
development the tree is always dirty, so source hits are always demoted.

Change:

- In `load_resolved_graph` (`retrieve/graph.rs:78`), when `layer.revision == tree.head` and only
  the generation differs, compute the set of changed paths: each path in `tree.dirty`
  (`WorkingTree.dirty`, `loom/src/context/refresh/source_graph/generation.rs:11`) whose current
  identity (`source_identity`, `loom/src/context/source_graph/read.rs:124`) differs from the
  layer entry's `content_hash`, plus dirty paths the layer does not hold. Carry it on `GraphLoad`
  as `changed_paths: Option<BTreeSet<String>>` (`None` means the whole layer is stale, as today
  for a revision mismatch or a missing overlay).
- Pass it through `PackRequest` (`pack.rs:~29`). `apply_caveat_factors` and
  `stamp_snapshot_caveat` apply the factor and the caveat only to candidates whose `node.path` is
  in the set when it is `Some`; with `None` they behave as today.
- The header line keeps reporting `Semantic: stale (...)`; add the count:
  `working tree changed since the source graph overlay was built (<n> files)`. The string is
  asserted at `loom/src/context/tests/retrieve_source.rs:354`: update that assertion to the new
  text and report it (an expected integrity event).

The five tests in `loom/src/context/tests/pack_caveats.rs` pin whole-layer behaviour; they stay
valid because `None` keeps it. Do not edit them.

## 2. Plan prose ranks below curated knowledge and code

Plan briefs and plan files under the docs root's plans directory are indexed as `prose:` chunks
with lifecycle `Draft` (`loom/src/fs/knowledge/catalog/prose.rs:247-287`). They are instructions
for past work and outrank the code they describe on behaviour questions.

- Add `[retrieval] plan_prose_prior` (default `10.0`) beside `knowledge_curated_prior`
  (`loom/src/context/config.rs:131,165`, TOML table at `config.rs:20-35`).
- In `prose_demotion` (`loom/src/context/rank.rs:62-68`, applied at `:252`), a `prose:` chunk
  whose `file` lies under the docs root's plans directory gets `plan_prose_prior` in addition to
  `knowledge_curated_prior`. Derive the directory from `DocsRoot::plans()`
  (`loom/src/fs/docs_root.rs`); never hard-code `doc/plans`.
- Curated `mistakes` chunks keep their rank. They are prevention knowledge the stage briefs exist
  to deliver.
- Test with a non-default value (`RetrievalConfig { plan_prose_prior: 0.0, ..Default::default() }`,
  pattern at `loom/src/context/rank/tests_prior.rs:77`) so the test proves the setting is read.

## 3. Lexical-only notice

A result whose top item has `Confidence::Low` (`loom/src/context/schema.rs:171`: no exact id,
path or symbol match, no link) is a word match. `loom knowledge context` prints it like any other
answer.

- In `print_human` (`loom/src/commands/knowledge/context.rs:156`), after the freshness lines,
  when `pack.items.first()` has confidence `Low`, print:
  `No strong match: these are word matches only. Name a symbol or path in the query, or use loom map --find-all <symbol>.`
- No change to JSON output, to the Knowledge Brief, or to which items are returned.

## Eval gate

Before your first edit and after your last, run the retrieval eval with the worktree's debug
binary (`cargo run --manifest-path loom/Cargo.toml -- knowledge eval --json`, cases in
`loom/eval/retrieval-cases.yaml`). Hit@5, MRR and precision@5 must not drop and no `forbid`
violation may appear. Put both result summaries in your report. If the eval cannot run in the
session (it reads the live index), say so and report the error text; do not skip silently.

## Files you own

- `loom/src/context/retrieve/graph.rs`, `loom/src/context/pack.rs`,
  `loom/src/context/pack/source_item.rs`
- `loom/src/context/rank.rs`, `loom/src/context/rank/tests_prior.rs`,
  `loom/src/context/config.rs`, `loom/src/context/config/values.rs`,
  `loom/src/context/config_tests.rs`
- `loom/src/commands/knowledge/context.rs`, `loom/src/commands/knowledge/tests_context.rs`
- `loom/src/context/tests/retrieve_source.rs` (the one assertion), new test files beside the code
  you change

Read-only for you: `loom/src/context/view/**`, `loom/src/context/graph_store/**`,
`loom/src/context/refresh/**` (a1), the frozen contract files
`loom/src/context/changed_file_caveat_contract_tests.rs` and
`loom/src/commands/knowledge/context_notice_contract_tests.rs`.

## Acceptance

- The frozen contracts pass.
- `cargo test --manifest-path loom/Cargo.toml --lib context::tests::pack`,
  `--lib context::tests::retrieve`, `--lib context::rank::`, `--lib commands::knowledge::` pass.

## Report

Files changed, both eval summaries, the edited assertion at `retrieve_source.rs:354`, anything
unresolved. Record surprises with `loom memory note`.

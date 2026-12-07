# C1: ledger format, run-review evidence, import and past-run import

Read `doc/plans/briefs/findings-rethink/common.md` first: D1 to D5 are your spec. Rust, in
`loom/`. Codex unit; no git, no `.loom/`. Line numbers below are from the tree before this plan;
locate each site with `rg` or `loom map --outline`, never by line.

## Files you own

- `loom/src/planning/findings.rs`, `loom/src/planning/findings/**` except `apply.rs`,
  `apply_tests.rs` (C3) and the contract test files (read-only, frozen)
- `loom/src/fs/plan_review/sections.rs`, `loom/src/fs/plan_review/tests.rs` (it calls
  `review_item_line`; new select-evidence tests go there, `sections.rs` has no test module)
- `loom/src/planning/run_review.rs`, `loom/src/planning/run_review/tests.rs`
- `loom/src/fs/plan_lifecycle.rs` (only the `import_review_findings` call),
  `loom/src/fs/plan_lifecycle/import_tests.rs`

Module lines you write in `findings.rs` (today private `mod`s only, ~13-17): `pub mod pending;`
with `pub use pending::import_pending;`, and the contract modules
`#[cfg(test)] mod ledger_contract_tests;` if the contract session left it out. C3 (queued after you) adds `pub mod apply;`, `#[cfg(test)] mod apply_tests;` and
`mod apply_contract_tests;` once its files exist; a `mod` line for a missing file breaks your
`cargo check`.

## Where things are (read before editing)

- `findings.rs:53-70` `Finding`; `parse` takes level-2 headings as entries (~100); `set_status`
  (~244, bails on `!is_valid()`); `next_id` (~199); `entry_text`.
- `findings/status.rs:8-37` `FindingStatus` (`Open | Addressed | Unaddressed | Dismissed`),
  `Severity`, `is_valid` (requires a reason), `parse` (~48-50, needs a non-empty reason).
- `findings/body.rs:4` `META_KEYS`; `body::scan` (~38-43) ends the metadata run at the first line
  not in the list.
- `findings/text.rs` `title` (80 chars), `reason` (200, ~115-120), `paragraph` and
  `opens_structure` (~51-56, escape a leading META key).
- `findings/same.rs:36-50` `same_finding` (place: leading `path:line`, else Evidence, else About;
  the no-path branch uses `same_quote || same_primary_node`, both deleted); `cited()` ~73
  (private, requires `:line`).
- `findings/import.rs:56-90` `import_review(root, plan_rel, review_text)`: classify plan,
  `read_to_string_bounded(plan_rel)` for `Implements:` (~71-73; delete), `lock_plan`, fresh read,
  `append`, `replace_no_follow`; `known_sources` ~101-107; candidate order ~195-211.
- `fs/locking.rs:41-46` `lock_plan` canonicalizes the ledger's parent: a missing
  `doc/plans/<feature>/` fails with "Failed to resolve plan parent for lock".
- `fs/plan_review/sections.rs:24-31` `review_item_line`, `:110-126` `select()` returns
  `(stage_name, stage_id, content)`; its pick closure receives `&MemoryEntry`;
  `MemoryEntry.evidence` at `fs/memory/types.rs:159-162` (up to 16 refs of 256 characters, which
  may hold spaces, commas and parentheses).
- `planning/run_review.rs:26-33` `ReviewItem`, `parse_item`.
- `planning::paths::symlink_component`; `planning::kinds::classify` (`DocKind::RunReview { slug }`,
  `DocKind::ProductSection { feature, number }`).
- `planning::trace::settle::short_hash`, `planning::sections::normalized_hash` (the `Sorted:`
  hash; precedent `trace/build/docs.rs:93`).

## Required outcome

1. `Finding { id, title, text, where_: Option<String>, source, group: Option<String>, importance:
   Importance, status: FindingStatus, decided_by: Option<String>, note: Option<String>, sorted:
   Option<String>, pinned: bool }` (`note` is the D1 `Note:` line); `FindingStatus = Open | Dropped(String) | Closed(String) | Duplicate(String /*F-n*/)`;
   `Importance = High | Normal | Low` (default Normal); `FindingGroup { id, title, summary,
   importance, pinned }`; `Ledger { findings, groups, problems }`. Parse and render both; a round
   trip of a well-formed ledger is byte-identical. `next_group_id`.
2. Status rules (D1): `Dropped` is valid with an empty reason, renders as bare `dropped` and
   parses from it; `Closed` needs a reason; a trailing `(<citation>)` on a closure is never cut by
   `reason()` on parse or render. Old statuses map (`addressed` closed, `unaddressed` open,
   `dismissed` dropped) and count toward `findings-old-format`, never `findings-bad-status`, even
   on an entry that carries none of the legacy keys. Parsing never writes: the file's bytes are
   unchanged after any read.
3. Legacy keys (D1): `LEGACY_KEYS = [About:, Evidence:, Severity:]` stay inside the metadata run
   in `body::scan`, are ignored, and raise one `findings-old-format` problem per file naming the
   first offending line. `paragraph`/`opens_structure` escape both lists. A `Group:` naming a
   missing group reads as ungrouped with a `findings-unknown-group` problem.
4. Pure text transforms (no I/O), each returning the new ledger text or an error:
   `set_status(text, id, &FindingStatus, decided_by: Option<&str>)` (`Some` rewrites or inserts
   `Decided-by:`, `None` leaves it, `Open` removes it), `set_group(text, ids, group)`,
   `set_pinned(text, id, bool)`, `upsert_group(text, FindingGroup)`, `set_sorted(text, id, hash)`,
   `set_importance(text, id, importance)`, `set_note(text, id, Option<&str>)`,
   `append_entry(text, NewEntry)`. They rewrite or insert only the lines they own.
5. D3: `review_item_line(stage_name, stage_id, text)` keeps its signature; a new function writes
   the line with ` (evidence: <ref>, …)` from refs matching `path[:line[-line]]` (no spaces,
   parentheses or commas), at most three, last on the line. `ReviewItem.evidence: Vec<String>`;
   `parse_item` strips only a trailing suffix of that exact form, and `ReviewItem.text` never holds
   it. A test in `fs/plan_review/tests.rs` drives the real generator (`select` over a memory
   entry) into `review_items`: refs `src/a,b.rs:3` (a comma: skipped), `src/ok.ts:4` and
   `docs/x.md` yield evidence `[src/ok.ts:4, docs/x.md]`; an item whose own prose ends in
   `(evidence: see the log)` (spaces: not the exact form) keeps that text and gets no evidence.
6. D4 import: no plan read; create the feature's plans directory before `lock_plan` when missing;
   `Where:` per D2 (first evidence ref, else a leading `path[:line]` or bare path, else
   `<slug> › <stage id>` with U+203A, the slug from `kinds::classify`); a candidate path counts
   only when relative, without `..`, without a symlink component, and naming a file under
   `root`; `cited()` learns a bare path and becomes `pub(super)`; importance floor; `same_finding`
   on `Where:` (same path and lines within `NEAR_LINES`, a lineless path against the same path, or
   equal fallback values) plus the word overlap; the `Source:` hash over the stripped text, with
   `source_line` still using `PLAN-{slug}.md` so hashes equal those imported at plan completion.
7. D5: `import_pending(root, feature, review_paths: &[PathBuf]) -> Result<usize>` in
   `findings/pending.rs`: the feature is given, so no plan rel is needed; same lock, dedupe and
   write path as `import_review`; a second call with the same reviews adds nothing.
8. Update every test in your files to the new format. Delete tests of removed behaviour. The
   sample strings in `findings/same_tests.rs` (~25, 27) that mention "ReviewFeature" become neutral
   text, so the stage's leftover gate stays clean.

## Verify

The lib test binary does not compile until trace, wire and routes compile against your types.
While C2 and C3 are still working, verify with

```bash
cargo check --manifest-path loom/Cargo.toml --lib --message-format short 2>&1 | rg 'src/(planning/findings|planning/run_review|fs/plan_review|fs/plan_lifecycle)'
```

and aim for zero errors in your own files; report errors elsewhere, do not fix them. The main
agent runs these after the wave:

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::findings::
cargo test --manifest-path loom/Cargo.toml --lib planning::run_review
cargo test --manifest-path loom/Cargo.toml --lib fs::plan_review
cargo test --manifest-path loom/Cargo.toml --lib fs::plan_lifecycle
```

Files under 400 lines, functions under 50.

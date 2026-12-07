# C1: ledger format, run-review evidence, import and past-run import

Read `doc/plans/briefs/findings-rethink/common.md` first: D1 to D5 are your spec. Rust, in
`loom/`. Codex unit; no git, no `.loom/`, no fixture-backed test runs beyond the module filters
below.

## Files you own

- `loom/src/planning/findings.rs`, `loom/src/planning/findings/**` except `apply.rs`,
  `apply_tests.rs` (C3) and the contract test files
- `loom/src/fs/plan_review/sections.rs` and its tests
- `loom/src/planning/run_review.rs`, `loom/src/planning/run_review/tests.rs`
- `loom/src/fs/plan_lifecycle.rs` (only the `import_review_findings` call), `loom/src/fs/plan_lifecycle/import_tests.rs`

## Where things are (read before editing)

- `findings.rs:56-74` `Finding`; `:100-101` `parse` takes level-2 headings as entries; `set_status`
  (~:203) finds entries at level 2; `next_id` (~:186); `entry_text`.
- `findings/status.rs:8-18` `FindingStatus` (`Open | Addressed | Unaddressed | Dismissed`),
  `Severity`.
- `findings/body.rs:4` `META_KEYS`; `body::scan` is a first-metadata-run scanner.
- `findings/text.rs` `title` (80 chars), `reason` (200), `paragraph` (escapes a leading META key).
- `findings/same.rs:40-52` `same_finding` (place: leading `path:line`, else Evidence, else About);
  `cited()` ~:75.
- `findings/import.rs:56-90` `import_review(root, plan_rel, review_text)`: classify plan,
  `read_to_string_bounded(plan_rel)` for `Implements:` (~:71; delete), `lock_plan`, fresh read,
  `append`, `replace_no_follow`; `known_sources` ~:104-110; candidate order ~:193-205.
- `fs/plan_review/sections.rs:24-31` `review_item_line`, `:110-125` `select()` returns
  `(stage_name, stage_id, content)`; `MemoryEntry.evidence` at `fs/memory/types.rs:160-162`.
- `planning/run_review.rs:26-33` `ReviewItem`, `parse_item`.
- `plan_server/review/built.rs:~163` `run_review_paths(project, slug)` (`pub(crate)`; you call it
  from `import_pending`, which may live in `plan_server` if `planning` cannot see it: put
  `import_pending` in `loom/src/planning/findings/pending.rs` taking the list of review paths and a
  feature, and leave the path gathering to the caller C3 wires).

## Required outcome

1. `Finding { id, title, text, where_: Option<String>, source, group: Option<String>, importance:
   Importance, status: FindingStatus, decided_by: Option<String>, sorted: Option<String>, pinned:
   bool }`; `FindingStatus = Open | Dropped(String) | Closed(String) | Duplicate(String /*F-n*/)`;
   `Importance = High | Normal | Low` (default Normal); `FindingGroup { id, title, summary,
   importance, pinned }`; `Ledger { findings, groups, problems }`. Parse and render both; a round
   trip of a well-formed ledger is byte-identical. `findings-old-format` for `About:`/`Evidence:`/
   `Severity:` lines (D1). `next_group_id`.
2. Pure text transforms (no I/O), each returning the new ledger text or an error:
   `set_status(text, id, status, decided_by)`, `set_group(text, ids, group)`,
   `set_pinned(text, id, bool)`, `upsert_group(text, FindingGroup)`, `set_sorted(text, id, hash)`,
   `set_importance(text, id, importance)`, `append_entry(text, NewEntry)`. They rewrite or insert
   only the lines they own.
3. `META_KEYS` per D1; `paragraph` escapes every one of them.
4. D3: review items carry evidence paths; `ReviewItem.evidence`.
5. D4 import: no plan read; `Where:` per D2 (a leading `path[:line]` counts only when the path
   exists under `root`); importance floor; `same_finding` on `Where:`.
6. D5: `import_pending(root, feature, review_paths: &[PathBuf]) -> Result<usize>`; a plan rel for
   attribution is not needed (the feature is given); same lock, dedupe and write path as
   `import_review`.
7. Update every test in your files to the new format. Delete tests of removed behaviour.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::findings::
cargo test --manifest-path loom/Cargo.toml --lib planning::run_review
cargo test --manifest-path loom/Cargo.toml --lib fs::plan_review
cargo test --manifest-path loom/Cargo.toml --lib fs::plan_lifecycle
```

Other modules (trace, wire, routes) will not compile against your types until C2 to C4 finish;
report their errors, do not fix them. Files under 400 lines, functions under 50.

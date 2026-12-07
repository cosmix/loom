# C2: Resolves, trace states, wire and checklist candidates

Read `doc/plans/briefs/findings-rethink/common.md` first: D6, D7 and "Pinned wire shape" are
your spec. Rust. Codex unit queued after C1 (`--after codex:C1`): build on C1's `Finding`,
`FindingGroup` and `Ledger` types. Line numbers below are from the tree before this plan; locate
each site with `rg` or `loom map --outline`, never by line.

## Files you own

- `loom/src/planning/resolves.rs` (new) and its tests; `loom/src/planning/mod.rs` (only the
  `pub mod resolves;` line; the planner-chat-guidance plan edits adjacent lines, so add one line
  and touch nothing else)
- `loom/src/planning/project.rs`, `loom/src/planning/project/parse.rs` (store `resolves` per plan
  slug beside `implements`)
- `loom/src/planning/metaplan.rs` (per-entry `Resolves:` beside `covers_of`)
- `loom/src/planning/trace/**` except contract test files (keep `mod resolves_contract_tests;` in
  `trace/mod.rs`)
- `loom/src/planning/problems.rs`, `loom/src/planning/problems/**`
- `loom/src/plan_server/wire/trace.rs`, `loom/src/plan_server/wire/trace/**`,
  `loom/src/plan_server/wire/fixtures/trace.json` (regenerated only, never hand-edited)
- `loom/src/plan_server/wire/checklist_candidates.rs`,
  `loom/src/plan_server/wire/checklist_candidates_tests.rs` (it writes `Severity: medium` ledgers
  and calls `review_item_line`). C4 owns `wire/checklist.rs`, which re-exports
  `CandidateKind, CandidateView` (~22) and calls `ledger_candidates(project, &feature.name)`
  (~325): keep those names and that signature.

## Where things are

- `planning/implements.rs:70-98` `parse` (first unfenced line, `fence_mask`, stops at
  `<!-- loom METADATA`); `project/parse.rs:87-94` fills `Project.implements` from
  `tree.plans.values()` (archived plans included; `tree.plans` is keyed by slug across features).
- `metaplan.rs:75-81` `covers_of`.
- `planning/slug.rs:21-80` `PlanState`, archive means Done, `plan_feature` strips `archive`.
- `trace/mod.rs:~190-262` `TraceEntry.revisit`, `TraceFinding`, `actionable()`, `GapKind`
  (`Revisit`, `Triage`); `trace/build/verify.rs` (delete); `trace/build/ledger.rs` (`findings()`,
  `attach()` ~141-159 maps by `About:` nodes today, `Revisit` ~204-240, `heading_line` level 2;
  the `findings-bad-severity` and `findings-evidence-missing` codes ~18); `trace/build/gaps.rs`
  `gaps` ~22-60 and `revisit_gaps` ~64-79; `trace/build.rs:33-44`.
- `problems.rs:11-15` code list doc; `unlocked(project, path)` is in `planning/problems.rs`
  (private, reachable from child modules as `super::unlocked`).
- `wire/trace.rs:91-130,207-240` finding views; `wire/trace/convert.rs:~85-170`;
  `wire/trace/tests.rs`: consts `LEDGER`, `PLAN`, `METAPLAN` (~13-37), `fixture_view()` (~56),
  `trace_fixture_matches_serde_output` (~94, byte-for-byte against `serde_json::to_string_pretty`),
  and `trace_enum_wire_values_are_in_trace_schema` (~280-297: `include_str!` of
  `web/src/plan/api/schema-trace.ts`, requiring every Rust variant in a TS array by constant name).
- `wire/checklist_candidates.rs:49-66` `ledger_candidates` uses `actionable()`.

## Required outcome

1. `planning::resolves::parse(text) -> Vec<String>` (ids `F-<n>`, comma separated, dedup, order
   kept) for plans and metaplan entries; stored on the project.
2. Trace per D6: only plans and metaplan entries of the ledger's feature count; Done wins; the
   first non-done plan in slug order names `plan`; a metaplan entry with no written plan is
   `planned` with the entry's slug. `TraceFinding { finding, state: FindingState, plan:
   Option<String>, heading: Option<NodeRef> }`; `TraceView` gains `finding_groups` with members
   in ledger order; heading attach from a spec `Where:` classified with `kinds::classify` as this
   feature's `ProductSection` (D2; no anchor or a missing anchor gives `None`); delete
   verification, `Revisit`, `revisit_gaps`, `actionable()`; the `Triage` gap counts the D7
   attention number (one per open `high` group plus one per open ungrouped `high` entry).
3. `findings-unknown-resolves` problem (D6, unlocked plans and metaplans only). The `problems.rs`
   code list gains `findings-old-format`, `findings-unknown-resolves` and
   `findings-unknown-group`, and drops `findings-bad-severity` and `findings-evidence-missing`.
4. Wire views exactly as pinned in common.md, with the Rust names `FindingStatusView`,
   `FindingKindView`, `FindingStateView`, `ImportanceView`. W5 adds the TS constants
   `FINDING_KINDS`, `FINDING_STATES`, `IMPORTANCES` to `schema-trace.ts` and deletes
   `SEVERITIES` and `FINDING_CHECKS` first; the enum-list test reads them.
5. Fixture: extend `LEDGER`, `PLAN`, `METAPLAN` and `fixture_view()` in `wire/trace/tests.rs` so
   the project yields G-1 (F-1, F-2, importance high), G-2 (F-3, pinned), one ungrouped entry, and
   the states open, planned (a written plan with `Resolves:`), done (a DONE plan with
   `Resolves:`), dropped, closed with `decided_by: "claude"`, and duplicate, and one open entry
   with a `Note:` line (`FindingView.note`, common.md "Pinned wire shape"); keep at least three
   frontier items once `Revisit` is gone (add an uncovered heading or a draft section;
   `trace-ui.contracts.test.tsx` asserts `frontier.length > 2`); keep the document with
   `my_calls` and `open_questions`. Regenerate with
   `LOOM_WRITE_FIXTURES=1 cargo test --manifest-path loom/Cargo.toml --lib trace_fixture` once the
   lib compiles; the main agent copies the bytes to the web twin with `cp`. Never hand-edit or
   format either copy.
6. Candidates per common.md (`{id, kind: "group"|"finding", title, count, importance}`).
7. Update every test in your files; delete tests of removed behaviour (Revisit, verification).

## Verify

The lib test binary does not compile until C3 and C4 finish. While they work, verify with

```bash
cargo check --manifest-path loom/Cargo.toml --lib --message-format short 2>&1 | rg 'src/(planning/(resolves|project|metaplan|trace|problems)|plan_server/wire/(trace|checklist_candidates))'
```

and aim for zero errors in your own files. The main agent runs these after the wave:

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::
```

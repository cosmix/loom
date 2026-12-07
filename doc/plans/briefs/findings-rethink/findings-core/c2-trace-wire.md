# C2: Resolves, trace states, wire and checklist candidates

Read `doc/plans/briefs/findings-rethink/common.md` first: D6, D7 and "Pinned wire shape" are
your spec. Rust. Codex unit queued after C1 (`--after codex:C1`): build on C1's `Finding`,
`FindingGroup` and `Ledger` types.

## Files you own

- `loom/src/planning/resolves.rs` (new) and its tests
- `loom/src/planning/project.rs`, `loom/src/planning/project/parse.rs` (store `resolves` per plan
  slug beside `implements`)
- `loom/src/planning/metaplan.rs` (per-entry `Resolves:` beside `covers_of`)
- `loom/src/planning/trace/**` except contract test files
- `loom/src/planning/problems.rs`, `loom/src/planning/problems/**`
- `loom/src/plan_server/wire/trace.rs`, `loom/src/plan_server/wire/trace/**`,
  `loom/src/plan_server/wire/fixtures/trace.json`
- `loom/src/plan_server/wire/checklist_candidates.rs` and its tests (C4 owns
  `loom/src/plan_server/wire/checklist.rs`; keep the candidate type's name so that file needs no
  edit, or tell the main agent the one line it must change)

## Where things are

- `planning/implements.rs:68-96` `parse` (first unfenced line, `fence_mask`, stops at
  `<!-- loom METADATA`); `project/parse.rs:87-94` fills `Project.implements`.
- `metaplan.rs:73-81` `covers_of`.
- `planning/slug.rs:20-63` `PlanState`, archive means Done.
- `trace/mod.rs:~190-262` `TraceEntry.revisit`, `TraceFinding`, `actionable()` (:212), `GapKind`
  (`Revisit`, `Triage`); `trace/build/verify.rs` (delete); `trace/build/ledger.rs` (`findings()`,
  `attach()` :141-158, `Revisit` :204-240, `heading_line` level 2); `trace/build/gaps.rs:52-80`;
  `trace/build.rs:33-44`.
- `problems.rs:11-15` code list doc; `problems/plans.rs` `unlocked(project, path)`.
- `wire/trace.rs:91-130,207-240` finding views; `wire/trace/convert.rs:~85-170`;
  `wire/trace/tests.rs:84-116` (fixture twin) and `:264-297` (enum lists vs
  `web/src/plan/api/schema-trace.ts`; the web lead updates that file to the same lists).
- `wire/checklist_candidates.rs:49-62` `ledger_candidates` uses `actionable()`.

## Required outcome

1. `planning::resolves::parse(text) -> Vec<String>` (ids `F-<n>`, comma separated, dedup, order
   kept) for plans and metaplan entries; stored on the project.
2. Trace: `TraceFinding { finding, state: FindingState, plan: Option<String>, heading:
   Option<NodeRef> }` per D6; `TraceView` gains `finding_groups` with members in ledger order;
   heading attach from a spec `Where:` (D2); delete verification, `Revisit`, `actionable()`;
   `Triage` gap counts the D7 attention number.
3. `findings-unknown-resolves` problem (D6), listed in the `problems.rs` doc comment.
4. Wire views exactly as pinned; `trace.json` fixture rewritten with two groups (one pinned), one
   ungrouped entry, states open, planned (with a plan slug), done, dropped, closed with
   `decided_by: "claude"`, and one duplicate. Format note: the web lead runs `oxfmt` on the web copy
   and copies it back here; keep the JSON keys in the order of the views.
5. Candidates per common.md (`{id, kind: "group"|"finding", title, count, importance}`).
6. Update every test in your files; delete tests of removed behaviour (Revisit, verification).

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib planning::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::
```

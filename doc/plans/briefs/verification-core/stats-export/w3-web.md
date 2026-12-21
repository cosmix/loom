Read doc/plans/briefs/verification-core/common.md first, in full: decision D2.6 and the rules bind you. This brief is otherwise self-contained.

# stats-export / w3-web

Statements about the repository were read at 62beb743c, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code and no reader for an older record shape (an added field is optional on read through `#[serde(default)]`, the repository convention for additive fields, and `SCHEMA_VERSION` does not change); errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; comments and test names hold for a project in any language; no names of people, no home or scratch paths in code, tests or fixtures. You write no git and nothing under `.loom/`. Run no whole-suite command; the scoped commands below are yours.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

## Problem

The Rust record gains two optional fields: `StageStats.review_rounds` (a count) and `PlanStatsRecord.languages` (a list of strings). The web schema is strict (`.strict()`): until it names them, the dashboard refuses a record that carries them. `schema_version` stays 2. Leave `schema_version: z.literal(2)` as it is: the Rust reader returns a version 1 record in the current shape, so the web never sees a version 1 record. You update the schema and the web fixtures. The dashboard shows neither field; this is the contract only.

## Files you own

- web/src/api/schema.ts (`planStageStatsSchema` and `planStatsSchema` only)
- web/src/api/fixtures/plan-stats-snapshot.json (the `plan_stats` block)
- web/src/components/plan-overview/sample-record.ts
- web/src/components/plan-overview/plan-stats-schema.test.ts

Read-only: `web/src/api/schema-gates.ts` (plan 1's), `web/src/api/plan-stats-fixture.test.ts`, `plan-overview.contract.test.tsx` and `gate-time.contract.test.tsx` (both parse records without the optional keys and need no edit; if the typechecker names either, report).

## Edits

1. `schema.ts` (398 lines at 30ecfcef1; your two lines bring it to 400, which is the most a file may hold, so add no blank line and no comment line; if it would pass 400, stop and report): in `planStageStatsSchema` add `review_rounds: z.number().int().nonnegative().optional(),` after `tokens` and before `gates`; in `planStatsSchema` add `languages: z.array(z.string()).optional(),` after `models`. Rust omits a `None`, so `optional()` is the exact shape (not `nullish`).
2. `sample-record.ts`: `review_rounds` on the `server` stage 3, none on `docs`, the third row 2; `languages: ["rust", "typescript"]` on the record.
3. `plan-stats-snapshot.json`, block `status.plan_stats`: `"review_rounds": 3` on the `server` stage row (key absent on `docs`) and `"languages": ["rust", "typescript"]` on the record; key order is free (the Rust test compares parsed values; `model_tests_plan_stats` pins the same values).
4. `plan-stats-schema.test.ts`: add `it("accepts a record without review_rounds and languages, and with them", ...)`, `it("rejects a negative or fractional review_rounds and a non-string language", ...)`. The existing version pin test stays unchanged.

## Planned edits of frozen tests

None.

## Commands

```text
bun run --cwd web typecheck
bun run --cwd web test src/components/plan-overview src/api
bun run --cwd web lint
bun run --cwd web format:check
```

If the typechecker names a file you do not own, report the file and the error; edit nothing outside your list.

## Report

Files changed, test names added, command output.

Read doc/plans/briefs/compiled-plans/common.md in full first, then this brief.

# w4-registrations: two BusyOp variants, the web schema, the unit-claims state read directory

Lane: agy neon (gemini-4-neon), effort high; common.md rule 13 binds you. About 20 minutes. Wave 1, beside w1-types and w2-regenerated. You need nothing from them.

## What you build and why

Decision U5. Stage `regenerated-merge` wraps its provision and commands in `busy::while_busy(BusyOp::Regeneration, ...)`; stage `stage-start-claims` wraps its claim check in `BusyOp::UnitClaims` and stores its record under `<work dir>/unit-claims/`, which a stage session reads through the file tools. Both stages compile against names that this stage registers once, so neither edits `busy.rs`, `busy-schema.ts` or `sandbox/settings.rs`. Nothing here changes behaviour for a plan without the new keys: no code calls the two variants yet.

## Files you own (exhaustive)

- loom/src/orchestrator/busy.rs
- loom/src/orchestrator/busy_tests.rs
- loom/src/commands/status/web/schema_parity.rs
- web/src/api/busy-schema.ts
- web/src/lib/daemon-line-busy.test.ts
- web/src/api/schema.ts (one key)
- web/src/lib/format-activity.ts, web/src/lib/format-activity.test.ts
- loom/src/sandbox/settings.rs
- loom/src/sandbox/settings/tests.rs

`web/dist/**` is rebuilt by the main agent after you return: never run `bun run build`. `schema_parity.rs` and `busy_tests.rs` hold an exhaustive `match` and a variant list; they do not compile without the new variants, so they are yours although the stage map names only `busy.rs` and `busy-schema.ts`.

## Code map (read at d1f0d20c6; read again at the stage base; anchor by symbol; report a name that moved)

| File | Symbol | Sites |
| --- | --- | --- |
| orchestrator/busy.rs | `BusyOp` | the enum, `as_str`, `parse` (an array of every variant), `ceiling_secs`, `describe`; the ceiling constants above the enum (`AGY_LANE_PROBE_CEILING_SECS` is the last) |
| orchestrator/busy_tests.rs | `ALL_OPS: [BusyOp; 5]`, `ceilings_and_wording_match_the_contract` (ceilings array `[300, 1_200, 600, 120, 120]`) | `op_names_round_trip` and `over_ceiling_flips_at_each_operations_ceiling` iterate `ALL_OPS` |
| commands/status/web/schema_parity.rs | `all_busy_ops` | one exhaustive `match` (a compile guard) and one `vec!`; test `busy_op_wire_values_are_in_web_schema` reads the zod text |
| web/src/api/busy-schema.ts | `busySchema` | the `op` `z.enum` list ends with `"agy-lane-probe"` |
| web/src/lib/daemon-line-busy.test.ts | | lists wire names in a test; add the two if it enumerates them |
| sandbox/settings.rs | `STATE_READ_DIRS: [&str; 7]` (line marked `#[rustfmt::skip]`) | read by two loops: the absolute rules and the `Read(.loom/work/{dir}/**)` allow list |
| sandbox/settings/tests.rs | the test with the comment "need (config.toml, signals/handoffs/..." and `dirs = "config.toml signals/** ..."`; a second test with the comment "allow.len() is 1 (allow_write) + 8" | `assert_eq!(allow.len(), 9)` at both |

## Pinned names (other stages compile against these)

```rust
// loom/src/orchestrator/busy.rs
pub const REGENERATION_CEILING_SECS: i64 = 1_200;   // one busy line per provision entry (600 s) or regeneration command (300 s), with slack, as MERGE_VERIFICATION
pub const UNIT_CLAIMS_CEILING_SECS: i64 = 120;      // one tree listing and a few batched searches of 15 s
pub enum BusyOp { /* existing five, then */ Regeneration, UnitClaims }
// as_str: "regeneration", "unit-claims"
// describe: format!("regenerating files for the merge of {stage_id}"), format!("checking the unit claims of {stage_id}")
```

```text
web enum entries, appended after "agy-lane-probe": "regeneration", "unit-claims"
sandbox: STATE_READ_DIRS: [&str; 8] with "unit-claims" appended (the directory <work dir>/unit-claims)
```

## Steps

1. `busy.rs`: add the two constants with a doc comment each (what the operation covers), the two variants at the end of the enum, and a line in each of `as_str`, `parse`, `ceiling_secs`, `describe`.
2. `busy_tests.rs`: `ALL_OPS` to seven entries; the ceilings array to `[300, 1_200, 600, 120, 120, 1_200, 120]`; two `describe` assertions with the wording above.
3. `schema_parity.rs`: both lists in `all_busy_ops`.
4. `busy-schema.ts`: the two strings in the enum, one per line, as the existing ones. Run `cd web && bun run format` on the file only if `format:check` complains.
   Then the web side of the companion contract writer. Stage `contract-liveness` sends a new boolean `contract_writer` in a stage summary; `stageSummarySchema` in `web/src/api/schema.ts` ends in `.strict()`, so without the key the dashboard would reject every snapshot of a stage whose writer lives. Add `contract_writer: z.boolean().optional(),` after `verdict_completing` with the comment "true while the stage's contract writer runs beside its stage session". In `web/src/lib/format-activity.ts` `isContractPhase` returns `stage.status === "executing" && (stage.session_type === "contract" || stage.contract_writer === true)`, and its doc comment says that the writer is a companion session: `session_type` names the stage session, `contract_writer` the writer. In `format-activity.test.ts` add `shows the contract phase for a stage session with a live writer`: `stage({ status: "executing", session_type: "stage", contract_writer: true })` is a contract phase, the same with `contract_writer: false` or absent is not, and a `blocked` stage with it is not. The callers (`stage-strip.tsx`, `stage-node.tsx`, `state-key.tsx`) read the function and need no edit.
5. `daemon-line-busy.test.ts`: if it iterates wire names, add the two; otherwise leave it as is and say so in the report.
6. `settings.rs`: `[&str; 8]`, append `"unit-claims"`; keep the `#[rustfmt::skip]` line on one line.
7. `settings/tests.rs`: the `dirs` string and its comment gain `unit-claims/**` and `unit-claims`; both `allow.len()` assertions become 10 and the comment "+ 8" becomes "+ 9". Add `the_unit_claims_directory_is_readable_by_a_session`: the generated settings of a default config hold `Read(.loom/work/unit-claims/**)`, copying the config construction of `test_generate_settings_includes_work_dir_read_allows`.

## Tests

Beyond the edits above: `busy_tests.rs` gains `the_new_operations_have_their_wire_names_and_wording` (`parse("regeneration")` and `parse("unit-claims")` return the variants; `parse("unit_claims")` and `parse("Regeneration")` return `None`; `as_str` round trips; `describe("s")` texts). It rejects a variant added to the enum but not to `parse`, which would make a tick line unreadable after a daemon restart.

## Checks

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/orchestrator/busy.rs loom/src/orchestrator/busy_tests.rs loom/src/commands/status/web/schema_parity.rs loom/src/sandbox/settings.rs
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::busy
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::schema_parity
cargo test --manifest-path loom/Cargo.toml --lib sandbox::settings
cd web && bun run typecheck && bunx vitest run src/lib/daemon-line-busy src/lib/format-activity src/components/graph
```

## Traps

- knowledge `mistakes/plan-authoring.md`, "A Wire-Type Change Breaks Parity Tests Across the Rust/Web Boundary": the Rust enum, the parity list and the zod enum change together.
- knowledge `mistakes/plan-authoring.md`, "Web stages left the embedded bundle stale": `web/dist` is the main agent's step after you; say in the report that `web/src/api/busy-schema.ts`, `web/src/api/schema.ts` and `web/src/lib/format-activity.ts` changed.
- `sandbox/settings.rs` builds absolute rules from the same array: a directory name with a glob character or a slash would change the rule shape. `unit-claims` has neither.
- `orchestrator/tick.rs` parses the busy line through `BusyOp::parse`; the wire names contain no space or colon.

## Report

Files changed, compile and test tails, whether `daemon-line-busy.test.ts` needed an edit, any name that moved.

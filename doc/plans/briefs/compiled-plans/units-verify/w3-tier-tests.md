Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w3-tier-tests: tests that pinned worker rows become unit tests

Stage `units-verify`. Worker `w3-tier-tests`. Lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you (about 25 minutes). Builds decisions V3 (the test side) and V5 of common.md, and the fixture of V6, section "Stage `units-verify`". You start after w1-units-rules and w2-delete-table have returned: their code is in the tree. Tree read at d1f0d20c6, which holds plan 1 (stage `plan-shape`).

## Files you own

- `loom/tests/plan_shape_contracts.rs` (plan 1 builds it; edit)
- `loom/tests/integration/plan_verify.rs` (edit)
- `loom/tests/fixtures/plans/later-plan-units.md` (new; `loom/tests/fixtures/plans/` exists and holds `v2-valid.md`)
- `loom/tests/fixtures/old-form-plan/**` (new directory: one plan and five briefs, step 10)

Read only: `loom/tests/fixtures/plans/v2-valid.md` (the shape of a valid version 2 plan), `loom/tests/integration/helpers.rs` (`minimal_valid_plan`, `loom_cmd`), `doc/plans/briefs/compiled-plans/units-verify/later-plan-unit-blocks.md` (the blocks of the fixture), `doc/plans/briefs/compiled-plans/units-verify/old-form-plan.md` (the six files of the old-form fixture), `doc/plans/briefs/compiled-plans/units-verify/w1-units-rules.md` (message texts), `loom/src/plan_check/report.rs` (`verify_text`, `VerifyReport`, `PlanShape`, `TierCounts`).

## Code map (read at the stage base)

- Plan 1, stage `plan-shape`, built in `loom/tests/plan_shape_contracts.rs` the tests `shape_counts_standard_stages_through_bookends`, `shape_edge_files_follow_the_overlap_rule`, `shape_adds_no_warning`, `tier_floor_forms_and_reasons`, `tier_check_needs_a_tier_column_and_a_sound_table`, `worker_counts_count_rows_once`, `grouping_warning_is_gone`, `dependency_reason_is_required_past_depth_two`; and in `loom/tests/integration/plan_verify.rs` the helper `shape_plan(tier: &str, docs_why: &str) -> String` and the tests `test_verify_prints_the_plan_shape`, `test_tier_above_the_floor_needs_a_reason`, `test_dependency_reason_is_required_past_depth_two`. Their scenarios are in plan 1's plan file, `doc/plans/execution-rebuild/DONE-PLAN-tail-and-shape.md`, stage `id: plan-shape` (contracts from `test: shape_counts_standard_stages_through_bookends`). All exist at d1f0d20c6, with `dependency_reason_follows_the_dependencys_own_chain` and `dependency_reason_keys_are_checked` beside them in the contract file (keep both unchanged).
- `verify_text(repo_root: Option<&Path>, plan_path: &Path, text: &str) -> VerifyReport` in `loom/src/plan_check/report.rs` (read at d1f0d20c6). `VerifyReport.shape` is `Option<PlanShape>`; `shape.workers` is `TierCounts { floor, above }` and after this stage counts units by `Lane::is_floor`, once per unit, over every stage.

Read this map again at the stage base before your first edit. Anchor by test name and sentinel phrase, never by line number. Run `rg -n 'Tier|tier' loom/tests loom/src/commands/plan loom/src/plan_check` first and list every hit in your report; a hit outside your files goes in the report, you edit nothing there. If a name above is missing, report it and stop on that test.

## What each test becomes

| Test | Fate | Reason |
| --- | --- | --- |
| `tier_floor_forms_and_reasons` | delete | It pins the spelling of Tier cells (effort notes, case, U+0130). A lane is one of ten exact strings parsed by serde, so no spelling variants reach a rule. The property "above the floor needs a why" is pinned by `test_tier_above_the_floor_needs_a_reason` below and by w1's `lane_fact_warnings_per_lane`. |
| `tier_check_needs_a_tier_column_and_a_sound_table` | delete | It pins the table parser (a Tier column, two Tier columns, a short row). No parser remains; a malformed table is plain description text. |
| `worker_counts_count_rows_once` | rewrite as `unit_counts_count_units_once` | Same property through lanes, see below. |
| `grouping_warning_is_gone` | keep unchanged | It builds a four-row table in a description and asserts no warning: still true, and it now also proves the table has no reader. Do not edit it. |
| `test_verify_prints_the_plan_shape` | rewrite on a units fixture | The block is the same; the last line counts units. |
| `test_tier_above_the_floor_needs_a_reason` | rewrite on a units fixture (name kept) | See below. |
| `test_dependency_reason_is_required_past_depth_two` | keep; only its calls of `shape_plan` change to the new signature | |
| the three `shape_*` tests and `dependency_reason_is_required_past_depth_two` of the contract file | keep unchanged | Version 1 plans without units; they read no table. |

## Steps

1. Delete `tier_floor_forms_and_reasons` and `tier_check_needs_a_tier_column_and_a_sound_table` and the helpers only they use (a table builder, a Tier-cell list). Keep a helper another test uses.
2. In `plan_shape_contracts.rs` write `unit_counts_count_units_once` in place of `worker_counts_count_rows_once`. Add a private helper `fn units_plan(flavour: Flavour) -> String` returning a version 2 plan text built on the shape of `v2-valid.md`: a knowledge-bootstrap stage, a standard stage `build` (summary, `implementers: ["claude", "codex"]`, `files` covering the owns paths, one contract copied from `v2-valid.md` with the file, test and runner of the flavour, `acceptance`, and the four units below), an `integration-verify` stage depending on `build` with one haiku unit owning nothing, and a knowledge-distill stage. Units of `build`, each with `id`, `owns`, `brief` (any relative path such as `doc/plans/briefs/fixture/<id>.md`), `lane`, and `facts`:
   - `w1-a`: lane `haiku`, owns three paths.
   - `w2-b`: lane `codex terra`, owns `[]`.
   - `w3-c`: lane `sonnet`, `why: "the retry order is open"`, facts `{settled: false, risk: open-design}`, owns two paths.
   Flavours (a three-variant enum local to the test file) set the paths, the contract and the checks: Python (`src/store/load.py`, `src/store/save.py`, `src/store/index.py`, `src/store/cache.py`, `src/store/merge.py`; contract file `tests/store/test_load.py`, runner `pytest`; unit check `pytest tests/store`), TypeScript (`web/src/store/load.ts` and four siblings; contract file `web/src/store/load.test.ts`, runner `bun-test`; check `bun test web/src/store`), Rust (`loom/src/store/load.rs` and four siblings; contract file `loom/tests/store.rs`, runner `cargo-test`; check `cargo test --test store`). Read `v2-valid.md` and the contract runner names accepted at the base and copy them; do not invent a runner. The test runs the plan through `verify_text(None, Path::new("PLAN.md"), &text)` for all three flavours and asserts: `report.valid`, no error, and `report.shape.unwrap().workers` equals `TierCounts { floor: 3, above: 1 }`. It rejects a count per owned path (floor 3, above 2), a count that drops a unit owning no path (floor 1, above 1), a count that skips the integration-verify stage, and a count that reads the description table. Add to the same stage description a table of two sonnet rows as text, to prove no reader remains: the counts stay 3 and 1.
3. In `plan_verify.rs` change `shape_plan(tier, docs_why)` to `shape_plan(lane: &str, why: &str, docs_why: &str)`: the plan of plan 1's helper as `version: 2`. Keep the stage ids, `files`, `dependencies`, `dependency_why` and the `acceptance` of the standard stages; the integration-verify stage's acceptance becomes `cargo test --all-targets`, because a version 2 plan refuses an integration-verify stage with no whole-suite command (`INTEGRATION_VERIFY_STAGE` holds `"true"` today and stays as it is for the version 1 tests). Give each standard stage a summary and the contract shape of `v2-valid.md`; remove the description table. `skeleton` carries units `w1` (haiku, owns `src/lib.rs`, facts settled true) and `w2` (lane `{lane}`, `why: "{why}"`, owns `src/api/mod.rs`, facts `{settled: false, risk: open-design}`); `api`, `ui` and `docs` carry one haiku unit each owning one path under their own `files` (`src/api/handlers.rs`, `src/ui/view.rs`, `docs/index.md`); `integration-verify` carries one haiku unit owning nothing. Every brief path is a distinct relative path.
4. `test_verify_prints_the_plan_shape`: `shape_plan("sonnet", "the registry order is undecided", <the reason line>)` through `run_verify(&plan, &["--no-color"])`: exit 0, stdout contains the block of plan 1 as one multi-line string with its last line `  Workers: 5 on a floor lane, 1 above it` (units: `w1`, `api`, `ui`, `docs`, `integration-verify` on a floor lane, `w2` above). The other lines of the block are unchanged; copy them from the test at the base.
5. `test_tier_above_the_floor_needs_a_reason`: use `shape_plan` as the plan 1 test does, and again for a TypeScript and a Python flavour through one extra helper `fn lane_plan(files: &str, owns: &str, check: &str, lane: &str, why: &str) -> String` (a version 2 plan in the shape of `v2-valid.md`: a knowledge bootstrap, one standard stage with a contract, its acceptance and one unit, an integration-verify stage with `cargo test --all-targets` and a knowledge-distill stage; without the bookends the plan has errors and never exits 0). For each: lane `sonnet` with blank why: exit 0 without `--strict`, stdout contains `above the floor lanes`; with `--strict` the exit is non-zero; the same with `why` set: stdout does not contain `above the floor lanes`. A lane `haiku` with blank why draws no such text. It rejects a rule that warns floor lanes, a rule that ignores why, and a rule that does not fail under `--strict`.
6. `test_dependency_reason_is_required_past_depth_two`: only the calls change to `shape_plan("haiku", "", "")` and `shape_plan("haiku", "", <the reason line>)`. Its assertions stay.
7. If a run of `plan_verify.rs` fails with an error about a brief path that does not exist or a plan input (the plan-claims stage may check them), write the file into the test's temp directory before the run, at the path the plan names; do not weaken an assertion.
8. The fixture of V5. Read `doc/plans/briefs/compiled-plans/units-verify/later-plan-unit-blocks.md`: it lists the unit blocks to copy, each with the stage it belongs to. If the file does not exist, stop and report; invent no block. Write `loom/tests/fixtures/plans/later-plan-units.md` as a version 2 plan text in the form of `v2-valid.md` (a title, a metadata marker, one yaml block): a knowledge-bootstrap stage, one standard stage per stage the file lists (id as listed, `name`, `working_dir: "."`, summary, `dependencies` as listed or the bootstrap, a description of one sentence, one contract in the form of `v2-valid.md`, `acceptance`), `implementers` listing every provider the blocks' lanes use, an `integration-verify` stage and a `knowledge-distill` stage. Each stage's `units:` list is the blocks of the file copied exactly as they stand (keys, values, spacing), with the marker removed and nothing else changed. Each stage's `files:` list holds one entry that covers every owns path of its units (the owns path itself, or a glob over its directory); no owns path falls outside. Add no key a unit block does not hold. The fixture holds no personal data and no absolute path.
9. Check the fixture: temporarily add a test to `plan_shape_contracts.rs` that reads the file with `include_str!("fixtures/plans/later-plan-units.md")`, calls `verify_text(None, Path::new("PLAN.md"), text)` and asserts `report.valid`, `report.errors.is_empty()` and `report.warnings.structural.is_empty()`; run it; fix the fixture (never a block) until it passes; delete the test before you report. The permanent contract is `later-plan-unit-blocks-verify` in `loom/tests/units_verify_contracts.rs`, written by the contract session: it calls `verify_text` over this fixture and asserts a valid report with no error and no structural warning. Tell it in your report where the fixture lives.

10. The fixture of V6. Read `doc/plans/briefs/compiled-plans/units-verify/old-form-plan.md` and write its six files under `loom/tests/fixtures/old-form-plan/`, each at the relative path its heading gives, content byte for byte. If the file does not exist, stop and report; invent no fixture. Check it the way step 9 checks the other fixture: a temporary test in `plan_shape_contracts.rs` that reads `fixtures/old-form-plan/plans/PLAN-orders.md` with `std::fs::read_to_string` from `CARGO_MANIFEST_DIR`, calls `verify_text(None, Path::new("PLAN.md"), &text)` and asserts `!report.valid`, that `report.errors` has exactly three entries, that each contains "at least one unit", and that exactly one contains "/loom-plan-writer". Run it; when another error or a structural warning shows, fix the plan text outside its two tables and its order sentence until it passes; delete the test before you report. The permanent contract is `old-form-plan-names-the-conversion`, written by the contract session.

## Checks to run

```bash
rustfmt --check --edition 2021 loom/tests/plan_shape_contracts.rs loom/tests/integration/plan_verify.rs
cargo test --manifest-path loom/Cargo.toml --test plan_shape_contracts
cargo test --manifest-path loom/Cargo.toml --test integration plan_verify::
```

## Traps

- `deny_unknown_fields` rejects any key a unit does not define; use only `id, owns, creates, changes, brief, after, lane, facts, check, why` (source: common.md, "The unit schema").
- A unit lane naming a provider the stage's `implementers` omits is an error: `codex terra` needs `codex` in the list (source: w1 rule).
- A unit owns path outside `files` is an error; the same path owned by two units is an error, so give each unit its own paths.
- A standard stage of a version 2 plan needs a contract (`contract_count_problem` in `validation/v2_fields.rs`); copy the form of `v2-valid.md`.
- A version 1 plan with a `units` key is an error; the fixtures with units are version 2. The contract tests of plan 1 that stay are version 1.
- Soft warnings do not appear when a schema error exists; an unexpectedly missing warning means look at `report.errors` first.
- Test fixtures in this file: Python and TypeScript beside Rust, as step 2 and 5 say.

## Report back

Files changed; each deleted test with the reason kept in the commit message of the main agent; the hits of the `rg` search; the location of the fixture; what you changed in the old-form fixture against its brief, if anything; any warning you saw on the fixture and how you fixed it; any name that moved or was missing.

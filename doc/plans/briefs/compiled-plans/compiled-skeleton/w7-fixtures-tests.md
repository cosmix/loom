Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w7-fixtures-tests: one unit for every version 2 fixture stage that a test validates

Stage `compiled-skeleton`, worker `w7-fixtures-tests`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you. Above the floor because each fixture builds its plan and its repository differently, and every assertion must keep its meaning. About 25 minutes. Wave 2: you start after w1-types returned, because `UnitSpec`, `Lane` and the key `units` must exist. Decision U7.

## Why

A later stage of this plan, `units-verify`, makes it an error for a standard stage of a version 2 plan to carry no unit, and stage `plan-claims` makes it an error for a unit's brief to be missing from the checkout. Both rules arrive after this stage. Every test fixture that holds a version 2 plan with a standard stage and that some test validates would then fail for a reason the test does not mean. You give each such stage one unit now, while the key is accepted and nothing requires it. No assertion changes.

## Files you own

- `loom/tests/adjudication_e2e/kinds.rs`
- `loom/tests/doctrine_guard_contracts.rs`
- `loom/tests/fixtures/plans/v2-environment-lints.md`
- `loom/tests/fixtures/plans/v2-valid.md`
- `loom/tests/fixtures/signal_replay/plan.md`
- `loom/tests/foreground_timeout_contracts.rs`
- `loom/tests/gate_dedup_contracts/support.rs`
- `loom/tests/plan_environment_contracts.rs`
- `loom/tests/plan_handoff_operator/common.rs`
- `loom/tests/pressure_pipeline_contracts/support.rs`
- `loom/tests/criteria_authoring_contracts/plans.rs` (`v2_plan`, stage `add-greeting`; `committed_plan` in the same directory's `support.rs` runs `verify_text(None, ..)` on it and asserts that it has no error: with no root the fixture needs no brief file)
- `loom/tests/refusal_adjudication_contracts.rs` (`PLAN_CONTENT`, stage `stage-h`: `apply_amendment` runs `schema::validate` on it)

The list was read at 62beb743c with this search (at d1f0d20c6 it also names `orchestrator/signals/tail_shape_doctrine_contract_tests.rs`, `orchestrator/signals/verification_core_doctrine_contract_tests.rs` and `verify/review/coverage_contract_tests.rs` under `loom/src`, which build stage records and no plan), which you run again at the stage base: `rg -l -e 'version: 2' -e 'version: \{' loom/src loom/tests --glob '*.rs' --glob '*.md'` (the second pattern finds a builder that formats the version in), keeping the files that hold a plan text with `loom:` followed by `version: 2`, or a builder of `LoomConfig` or `LoomMetadata` with `version: 2`, together with a standard stage (`stage_type: standard`, `StageType::Standard`, or a stage with `contracts`). A file the search names at the stage base that is in neither fixture worker's list (this one takes the files under `loom/tests`, w6-fixtures-src those under `loom/src`) is reported to the main agent with its path, and you edit it only when the main agent says so.

Read only: `loom/src/plan/schema/tests/mod.rs` (w1-types owns it; it holds `create_valid_metadata_v2`, which w1-types gives a unit, and the helper `fixture_unit(stage_id: &str) -> UnitSpec` that w1-types adds for builders), `loom/src/models/stage/units.rs`.

## The unit

For a plan text:

```yaml
      units:
        - id: <stage id>-work
          owns: []
          brief: doc/plans/briefs/<fixture>/<stage id>.md
          lane: haiku
```

- `id`: the stage's id followed by `-work`; it is unique in the fixture's plan.
- `owns`: empty, so the stage's `files:` need no change. Where a test asserts something about owned paths, leave it as it is and report it.
- `brief`: under `doc/plans/briefs/`, in a directory named after the fixture (a short word of your choice, the same for every stage of one fixture), one file per stage.
- `lane`: `haiku`. No `facts`, `check`, `after` or `why`.
- Put the key after the stage's `dependencies:` or `files:` line, at the indentation of the stage's keys.

For a builder in Rust: set `units: vec![fixture_unit("<stage id>")]` on the standard stage, with the helper w1-types adds in `loom/src/plan/schema/tests/mod.rs` (inside `loom/src/plan/schema`), or build the same `UnitSpec` by hand where the helper is out of reach (an integration test under `loom/tests`, another module tree): `id` as above, `owns` empty, `brief` as above, `lane: Lane::Haiku`, every other field at its default.

## Steps

1. For each file of your list, find every version 2 plan it holds and every standard stage in it. Read the tests that use the fixture.
2. Decide per fixture whether a test validates it: it is passed to `loom plan verify`, `loom init`, `loom run`, `verify_text`, `verify_path`, `schema::validate`, `validate_structural_preflight` or the version 2 lints. A fixture that is only parsed (to build stage records, a signal, a handoff) gets no unit: adding one would change output that golden files pin. List each fixture you left alone, with the reason, in your report.
3. For a validated fixture, give every standard stage the unit above.
4. Where the test builds a repository and validates the plan with a repository root (it writes the plan into a temporary directory that is a git repository, then runs verify, init or run), the fixture's setup also writes the brief file of each unit, one line of text, and commits it wherever the setup commits the plan. A fixture validated with no root (`verify_text(None, ...)`, `schema::validate`) needs no file.
5. A test that asserts the exact text or the exact error list of a fixture plan: check that the unit changes neither; where it would (a byte-for-byte golden of the plan text, a count of keys), report the test and leave that fixture as it is.
6. Change no assertion, no expected message and no test name.

## Tests

None added. The fixtures' own tests are the check: they pass before and after, since nothing requires or forbids a unit at this stage.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --tests
cargo test --manifest-path loom/Cargo.toml --test plan_environment_contracts
cargo test --manifest-path loom/Cargo.toml --test doctrine_guard_contracts
cargo test --manifest-path loom/Cargo.toml --test integration plan_verify
cargo test --manifest-path loom/Cargo.toml --test plan_lints_contracts
cargo test --manifest-path loom/Cargo.toml --test dry_run_contracts
cargo test --manifest-path loom/Cargo.toml --test refusal_adjudication_contracts
cargo test --manifest-path loom/Cargo.toml --test maintainability
```

## Traps

- A unit key in a version 1 fixture is wrong: only version 2 plans take units. Leave version 1 fixtures alone.
- A triple backtick inside a plan fixture's description ends its metadata fence; add none.
- `fn plan` in `loom/tests/plan_environment_contracts.rs` is ledgered in `loom/maintainability-baseline.txt` at 64 lines, its length today, and the ledger may not grow: move the standard stage's YAML, with its new unit, out of the function into a `const` and interpolate it. Never edit the ledger. The 50-line limit holds for every other function, test files included.
- `UnitSpec` rejects unknown keys: write the keys as above and no other.
- The brief path is a plan input once a test verifies the fixture with a repository root: the missing-file error names the path, which is how a later stage's failure would read if step 4 was skipped for a fixture.
- Stages that are not standard (knowledge, integration-verify, knowledge-distill) need no unit.

## Report back

Per file: the fixtures given a unit, the fixtures left alone with the reason, the brief files a setup now writes. Any file the search named beyond the two lists. Nothing for the doctrine stage; nothing for plan 5.

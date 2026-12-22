Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w5-signal: the units section of the stage session's signal

Stage `stage-start-claims`, worker `w5-signal`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you, wave 1 beside w1, w2, w4, w6. Builds decision C5. About 20 minutes. Tree facts read at 62beb743c.

## Files you own

- `loom/src/orchestrator/signals/units_section.rs` (new; the main agent declared `mod units_section;` in `orchestrator/signals/mod.rs` and left a stub `append_units_section`: you replace it)
- `loom/src/orchestrator/signals/units_section_tests.rs` (new; declared from `units_section.rs` as in step 6)
- `loom/src/orchestrator/signals/v2_section.rs` (one call)
- `loom/src/orchestrator/signals/parse.rs` (one entry of `EXPECTED_SECTIONS`)

Read only: `loom/src/unit_claims/mod.rs` (pinned types, `load`), `loom/src/utils/text.rs` (`single_line`), `loom/src/orchestrator/signals/contract.rs` (`table_cell`, `pub(super)`), `loom/src/models/stage/units.rs` (`UnitSpec`, `Lane::as_str`), `loom/src/models/stage/checks.rs` (`AcceptanceCriterion::command`), `loom/src/orchestrator/signals/v2_section_tests.rs` (the model of a signal test).

## Code map (read at 62beb743c)

| File | Symbols | Today |
| --- | --- | --- |
| `orchestrator/signals/v2_section.rs` | `append_v2_section(content, stage, work_dir)` (`pub(super)`): returns at once unless `stage.plan_version == 2`, then `append_frozen_contracts`, `review::append_review_gate`, `review::append_reviewer_suggestions`, `handoffs::append_plan_handoffs`, `review::append_unimplemented_suggestions`. Imports `table_cell` from `super::contract`. | called by `signals/generate.rs` (fresh signal) and `signals/recovery.rs` (recovery signal); the contract writer's signal (`format_contract_signal` in `contract.rs`) never calls it, and gets no units section. |
| `utils/text.rs` | `single_line(&str) -> String` | drops Unicode format characters, splits on whitespace and control characters, joins with one space. |
| `orchestrator/signals/contract.rs` | `table_cell(&str) -> String` | escapes `|` and replaces line breaks. |
| `models/stage/units.rs` (compiled-skeleton) | `UnitSpec { id, owns, creates, changes, brief, after: Vec<String>, lane: Lane, facts, check: Vec<AcceptanceCriterion>, why }`; `Lane::as_str() -> &'static str` | `Stage.unit_record.units: Vec<UnitSpec>`. |

Read this map again at the stage base before the first edit, anchor by symbol and never by line number, and report a name that moved. If `Stage.unit_record.units`, `Lane::as_str` or the foundation's `unit_claims::load` is missing, report it and stop.

## Pinned signatures

```rust
// loom/src/orchestrator/signals/units_section.rs
pub(crate) fn append_units_section(content: &mut String, stage: &Stage, work_dir: &Path);
// consumed:
// crate::unit_claims::load(work_dir: &Path, stage_id: &str) -> anyhow::Result<Option<UnitClaims>>
// UnitClaims { stage_id, units: BTreeMap<String, UnitClaim>, notes }; UnitClaim { state: ClaimState, failures: Vec<String>, amended, brief: String }
// UnitClaims::is_held(&self, unit_id: &str) -> bool
```

## Steps

1. `units_section.rs` constants: `const MAX_UNITS: usize = 40;` `const MAX_BYTES: usize = 8 * 1024;` `const MAX_CHECKS_PER_UNIT: usize = 3;`.
2. `append_units_section`: return at once when `stage.unit_record.units.is_empty()`. Load the record: `let claims = crate::unit_claims::load(work_dir, &stage.id).ok().flatten();` (a missing or unreadable record renders the table with no held marks).
3. A private `fn cell(value: &str) -> String { super::contract::table_cell(&crate::utils::text::single_line(value)).replace('`', "'") }` is the only way plan text reaches the output. Every plan string (id, lane text, `after` entries, brief, check commands, failures, stage id) goes through `cell`. `single_line` already strips control characters.
4. Build the section in a local `String` `out`, then append it to `content`. Heading and sentence: `\n## Units\n\n` then `"The stage's units, from the plan. A held unit failed its claim check at stage start; the daemon refuses to start it as a native unit and the spawn guard denies a Claude spawn that names its brief (advisory: the main agent doing the work itself is not stopped). The stage completes with held units and completion lists them.\n\n"`. Table header `| Unit | Lane | Waits for | Brief | Checks |` and separator `| --- | --- | --- | --- | --- |`. One row per unit, at most `MAX_UNITS`, in plan order: unit id in a code span, with `(held)` appended after the span when `claims.is_held(&unit.id)`; the lane as `unit.lane.as_str()`; `after` joined by `, ` or `-` when empty; the brief in a code span; the first `MAX_CHECKS_PER_UNIT` commands (`criterion.command()`) each in its own code span joined by `<br>` or `-` when there are none, and `and N more` appended when the unit has more.
5. After the table, when at least one listed unit is held, a `### Held units\n\n` block with one bullet per held unit: `- \`<id>\` is held: <failures joined by "; ", each through cell>. Run \`loom stage units amend <stage-id> <id> --owns <glob>\` (\`--creates\` and \`--changes\` take the other claims) and start it again. \`loom stage units show <stage-id>\` prints the record.` When the record has `notes` (failures that name no unit), one more bullet per note, through `cell`. A held unit with no recorded failure shows `no reason recorded`.
6. Cap: stop adding rows when the row count reaches `MAX_UNITS` or `out.len()` reaches `MAX_BYTES` (check before pushing each row and each bullet; never cut inside a row). When units were left out, end the section with the line `and N more units: loom stage units show <stage-id>` where N is `stage.unit_record.units.len()` minus the rows listed. Held units that did not fit in the rows still get their bullet if the byte budget allows; the count line is the fallback.
7. Declare tests at the end of the file: `#[cfg(test)] #[path = "units_section_tests.rs"] mod tests;`. Keep every function under 50 lines (split row rendering, the held block and the cap into helpers) and the file under 400 lines.
8. `v2_section.rs`: in `append_v2_section`, directly after `append_frozen_contracts(content, stage, work_dir);` add `super::units_section::append_units_section(content, stage, work_dir);`. Nothing else changes in that file.
9. `loom/src/orchestrator/signals/parse.rs`: add `"Units"` to `EXPECTED_SECTIONS` after `"Frozen Contracts"`; without it every reader of a stage signal with units prints an "unexpected section" warning. Nothing else in that file.
10. Run `rg -l 'append_v2_section|v2_section' loom/src --glob '*tests*'` and read each hit that builds a stage with `units` or asserts the exact text of a signal; report each one that changes (none is expected: no stage in the existing tests has units).

## Tests

`units_section_tests.rs`. Fixtures: a stage `py-stage` (`plan_version: 2`, working dir irrelevant) with units `u-py` (lane haiku, brief `briefs/u-py.md`, check `pytest tests/test_cli.py -q`) and `u-js` (lane sonnet, `after: ["u-py"]`, brief `briefs/u-js.md`, check `bunx vitest run`), and a second stage `rs-stage` with one unit `u-rust` (check `cargo test --lib parser`). Build units the way the tests of compiled-skeleton do. A temp work dir; save the record with `crate::unit_claims::save`.
- `a_held_unit_lists_its_failure_and_amend_command`: record with `u-py` Held (failure `symbol parse_args not found`) and `u-js` Resolved. Output contains `## Units`, `u-py` followed by `(held)`, `is held: symbol parse_args not found`, `loom stage units amend py-stage u-py`, the lane words `haiku` and `sonnet`, the `pytest` and `bunx vitest` commands, and the wait `u-py` in the `u-js` row; `u-js` has no `(held)`. Repeat with `rs-stage`/`u-rust` Held and assert `cargo test --lib parser` appears. Rejects omitting the amend command or the failure.
- `the_section_is_capped`: a stage with 60 units named `u-0`..`u-59` and no record. Output holds `u-0` and `u-39`, not `u-40`, ends with `and 20 more units: loom stage units show`, and its length is at most `MAX_BYTES` plus the intro and count line (assert < 10 * 1024). A second case: 5 units whose check commands are 3000 bytes each stop before 5 rows and the count line says how many were left out. Rejects an uncapped table and a missing count.
- `plan_text_is_single_line`: a held unit whose failure is `"bad\u{1b}[31m\nsecond | line"` (ESC, newline, pipe; written with Rust escapes in the test file) and whose id-free fields are normal. Output has no ESC byte, the failure text sits on one line, and the pipe is escaped as `\|` inside the table. Rejects printing plan text raw.
- `a_stage_without_units_gets_no_section`: `Stage::default()` leaves `content` unchanged. Rejects an empty heading.

## Checks to run

```bash
cargo build 2>&1 | tail -20
cargo test --lib units_section
cargo test --lib orchestrator::signals::v2_section
```

## Traps

- The contract writer's signal must not get the section: do not touch `contract.rs` or `generate.rs`.
- A check command may hold a backtick or a pipe: `cell` replaces the first and escapes the second, so a code span never breaks.
- The section reads only `Stage.unit_record.units` and the record; it never reads the plan file and never writes anything.
- Doctrine surfaces (skills, the signal preamble) are the doctrine stage's, not yours: do not edit them.

## Report back

Files changed; every existing test you had to change and why; a name that moved; anything for plan 5.

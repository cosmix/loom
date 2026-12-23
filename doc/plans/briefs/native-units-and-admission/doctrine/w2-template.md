# doctrine / w2-template

Read `doc/plans/briefs/native-units-and-admission/common.md` (stage `doctrine`) first. The tree was read at 62beb743c. Plan 1 edits the same template row and the same frozen list before this stage runs: read both files again at the stage base, anchor edits by the sentinels below with `rg -F`, never by line number.

Lane: agy helium, effort high; common.md rule 13 binds you. Facts settled, mechanical. About 15 minutes. Wave 1, beside w1, w3 and w4.


Before you reword any sentence, read item DOC5 of `common.md`: the needles of the verification plan's frozen contract that your surface must keep.

## Goal

Items DOC1 and DOC2 for `CLAUDE.md.template`, inside sentences that already stand: the staffing sentence of Rule 6 gains the queue phrase, the Rule 7 native row loses the start command and its flags, the Rule 7 routing sentence loses the `Routing:` clause.

## Files owned

- `CLAUDE.md.template`
- `loom/src/orchestrator/signals/tests_guidance_manifest.rs`
- `loom/src/codex/limits_contract_tests.rs`
- `loom-hooks/_spawn_policy.sh` (text only, see the section below)
- `loom/tests/integration/hooks_spawn_guard_codex.rs`

`AGENTS.md.template` and `loom-hooks/_subagent-preamble.txt` hold no sentinel of this plan (checked with `rg -n -i 'codex|agy|native|wave|routing|loom subagents'` at 62beb743c): leave both.

At HEAD: the Rule 6 bullet is unchanged; its sibling `ONE WORKER PER INDEPENDENT PIECE` bullet stays. The native row's second cell names the luna, astra and carbon conditions and its third cell ends `a failed native unit moves up its own provider's ladder (codex luna, terra, sol, astra; agy helium, neon, carbon); a fix for returned work goes to a Claude worker`; the replacement in step 2 covers that whole cell. The phrases `no lane is first or default` and `one rung up` are not in the template; `gpt-6-luna for mechanical work only` stands in the second cell, which stays. The template is 21,725 bytes against a 21,745 ceiling (`tests_size.rs`): 20 bytes of headroom. The edits of this brief, applied to a copy at 92a48901c, give 21,542 bytes, 183 fewer, so the ceiling holds without a raise and w6 lowers it.

## Sentinels and replacements

| Sentinel (`rg -nF` in `CLAUDE.md.template`) | At 62beb743c | Pin that covers it | Survives? |
| --- | --- | --- | --- |
| `- Inside a loom stage, wait for a Claude-only wave` | Rule 6, fourth bullet (line 107) | `tests_guidance_manifest.rs` FROZEN_LINES holds the bullet whole | rewritten; the frozen entry is edited by this worker, because a frozen line may change only with its entry |
| `Native Codex or agy worker` (first cell) | Rule 7 table, last row (line 122) | `limits_contract_tests.rs::codex_deadline_has_one_source` finds the row by `--model <tier>`; `agy_doctrine_contract_tests.rs::doctrine_names_the_agy_lane` needs the three agy model names in the template and `loom subagents start --provider codex\|agy` (w6 edits the second) | the row stays; its third cell is rewritten |
| `loom subagents start --provider codex\|agy` | the row's third cell | `agy_doctrine_contract_tests.rs` (w6) | deleted |
| `--model <tier> --effort high` | the row's third cell | `limits_contract_tests.rs` | does not survive: the pin test is edited here (it finds the row by its first cell) |
| `one concern per job within the 1500 s deadline` | the row's third cell | `limits_contract_tests.rs` needs `1500 s deadline` in the row | the phrase `1500 s deadline` survives in the new cell |
| `re-split overruns against the partial tree` | the row's third cell | none | deleted: the daemon queues the unit again one rung up with its partial tree |
| `` A signal's `Routing:` line directs the choice, never overriding `implementers`, a lane-unavailable instruction or this rule's tier. `` | Rule 7, paragraph that starts `Outside a loom stage` (line 126) | none | deleted |
| `no lane is first or default` | plan 1's read-only pin, in the row after plan 1 | plan 1's contract | survives wherever it stands at the stage base: do not touch a sentence that holds it |
| `gpt-6-luna for mechanical work only`, `luna, terra, sol, astra`, `one rung up` | plan 1's ladder text, if it stands in the template | plan 1's `tail_shape_doctrine_contract_tests.rs` | survive: the new cell holds `one rung up`; leave the model column and any sentence holding the other two untouched |

## The change

1. Rule 6, fourth bullet: replace the whole line by this text. If plan 1 or plan 2 reworded the bullet, keep their additions and make only the one insertion `` ; in a stage whose signal lists units, spawn what the queue names, as named, from `loom subagents watch --queue` `` after `` with one background `loom subagents watch` ``; the words `Codex or agy workers` go.

```text
- Inside a loom stage, wait for a Claude-only wave with foreground parallel `Agent` calls, and for `run_in_background` spawns with one background `loom subagents watch`; in a stage whose signal lists units, spawn what the queue names, as named, from `loom subagents watch --queue`; never poll. Outside a stage the watch exits 5 (no `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`) and a background Agent-tool subagent reports its own completion.
```

2. Rule 7 native row: keep the first and second cells byte for byte. Replace the third cell (from `` On stages listing codex or agy in `implementers` `` to the closing `|`) by:

```text
On stages listing codex or agy in `implementers` whose signal lists units, the daemon starts each native unit from its queue on the lane the plan names; the main agent never starts one, and a unit has a 1500 s deadline. A unit whose own attempt fails goes one rung up on its own provider; a fix of returned work goes to a Claude worker through `loom subagents start --unit-id <id> --brief <path>`
```

   Keep `no lane is first or default` in the cell if plan 1 put it there.
3. Rule 7 paragraph that starts `Outside a loom stage`: delete the last sentence `` A signal's `Routing:` line directs the choice, never overriding `implementers`, a lane-unavailable instruction or this rule's tier. `` Keep the two sentences before it. If plan 1 reworded the paragraph, delete only the clause that names `Routing:`.
4. `tests_guidance_manifest.rs`: in `FROZEN_LINES` replace the entry whose text starts `- Inside a loom stage, wait for a Claude-only wave` by the new bullet of step 1, as a `r#"..."#` literal. `RELOCATIONS` holds no needle naming a retired sentence (checked): leave it. `frozen_list_counts_the_base_template_shape` keeps 40 and 21: the entry count does not change.
5. `limits_contract_tests.rs::codex_deadline_has_one_source`: find the row with `line.starts_with("| Native Codex or agy worker")` (the old finder was `line.contains("--model <tier>")`); the two `1500 s deadline` asserts stay. Reason for the edit: the flag the finder used is deleted with the command.
6. Search the template for `--provider`, `--model`, `--effort`, `--after`, `Routing`, `wave` after the edits. `wave` in the Rule 6 bullet is allowed (Claude-only waves of integration-verify stay). Report every other hit.

## Tests

No new test. Edited: `tests_guidance_manifest.rs` (one frozen entry), `limits_contract_tests.rs` (one finder).

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_guidance_manifest
cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_guidance_manifest.rs loom/src/codex/limits_contract_tests.rs
wc -c CLAUDE.md.template
```

## The plugin-spawn refusal text and its pin (added by the plan owner)

Files added to the ones owned above: `loom-hooks/_spawn_policy.sh` and `loom/tests/integration/hooks_spawn_guard_codex.rs`.

- In `_spawn_policy.sh`, `loom_native_lane_refusal` prints six lines on stderr (find it with `rg -nF loom_native_lane_refusal loom-hooks/_spawn_policy.sh`). The file holds 399 lines: change the text in place and add no line. Keep the first line (`⛔ BLOCKED: Codex plugin agent ${1} cannot be spawned inside a loom stage.`) and the empty second argument, and replace the four lines after them by exactly four:

```text
A codex or agy worker is a unit the daemon starts from its queue; spawn what the queue names (loom subagents watch --queue).
To have something fixed, write a brief and run this alone in its own Bash call:
  loom subagents start --unit-id <id> --brief <path>
A unit whose lane is unavailable runs on another provider or on Claude; you change nothing.
```

- `hooks_spawn_guard_codex.rs`: the const `NATIVE_START` (line 5) becomes `loom subagents start --unit-id <id> --brief <path>`; the assert at line 39 stays. Search the hook tests for the old lines: `rg -n -F -e 'Start each Codex unit' -e '--effort medium for a terra' loom-hooks/tests loom/tests`; a hit in a file you do not own goes in the report.
- Check: `cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard_codex` (read the test target name in `loom/Cargo.toml` first), and `bash -n loom-hooks/_spawn_policy.sh`; `wc -l loom-hooks/_spawn_policy.sh` stays 399 or fewer.

## Traps

- The template is installed into other projects: no path, tool or setting only some projects have. The new row names the queue and the one start form, nothing else.
- A frozen line that no longer matches fails `every_frozen_template_line_survives_or_is_relocated`: copy the bullet from the file after editing, not from this brief, if plan 1 changed it.
- The plugin-spawn refusal text is yours (section above).
- Byte ceilings of the template are w6's. Report `wc -c`.

## Report

Files changed; each sentinel with hits before and after; the template needles now present (`spawn what the queue names, as named`, `loom subagents watch --queue`, `loom subagents start --unit-id <id> --brief <path>`, `the daemon starts each native unit`, `1500 s deadline`, `one rung up`); `wc -c`; lines added and deleted.

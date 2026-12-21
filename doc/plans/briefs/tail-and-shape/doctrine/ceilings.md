Read doc/plans/briefs/tail-and-shape/common.md first.

# doctrine / ceilings

## Problem

Five byte ceilings pin the size of doctrine text. The wave of edits that precedes this worker changes each measured size. Common.md decision E sets every ceiling to the measured size after the edits; the plan authorizes the change. This worker measures and sets them. It runs after the other five workers of the stage have returned. The new text is longer than the old at every ceiling: the gate paragraph G1 (after-a-fix and `--rerun` sentences), BLOCK_B and the template row (the ladders and luna's scope), BLOCK_F's neighbours and the stage end sequence all grow, and nothing shrinks but the retired dispute and gate sentences. Expect B1 to B6 to rise; the sizes follow what the five workers wrote, never a figure fixed here. The template's measured size also grows by the one sentence the skill-template worker adds to rule 2 (T7: the skeleton-stage exception to NO PLACEHOLDERS, about 200 bytes), so B1 and B5 take a value that includes it. The ceilings brief states no number for that reason.

## Files you own

loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs

Read only: everything else. Edit nothing outside these three files.

## Edit table

| ID | Constant | File | Measure with |
| --- | --- | --- | --- |
| B1 | CLAUDE_MD_TEMPLATE_MAX_BYTES | tests_size.rs | `wc -c CLAUDE.md.template` |
| B2 | ORCHESTRATION_SKILL_MAX_BYTES | tests_size.rs | `wc -c skills/loom-orchestration/SKILL.md` |
| B3 | STABLE_PREFIX_MAX_BYTES | tests_size.rs | the procedure below |
| B4 | STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES | tests_size.rs | the procedure below |
| B5 | CLAUDE_MD_TEMPLATE_CAP, ORCHESTRATION_SKILL_CAP | delegation_doctrine_contract_tests.rs | the values of B1 and B2 |
| B6 | STANDARD_PREFIX_CEILING | exit_doctrine_contract_tests.rs | the value of B3 |

Set each constant to the measured size, with Rust digit separators (`21_044`). Do not round up and do not add headroom. Update the doc comment beside a constant only if it states the old number. The agy plan's stage agy-lane-guidance edits `tests_size.rs` and `delegation_doctrine_contract_tests.rs` (it raises the byte ceilings) before this plan runs: read the constants as you find them and set them to the sizes measured after the doctrine wave.

### Procedure for B3 and B4

The tests print the size only when they fail. Set B3 and B4 to 1, run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size`, and read the two messages: "generate_stable_prefix() regrew to N bytes" gives B3, and the floor message "(stable S, semi-stable M, ...)" gives B4 as S plus M. Write those values into the constants. Run the module again; it passes.

## Pins that change with the text

None change. The three files hold the pins.

## Byte ceilings

Report one table: constant, value before, value after, and every constant that rose. A rise is allowed here and only here (the plan authorizes it); name the worker whose text caused it when the sizes make that clear. The sizes are read after the wave and again after every review fix round that changes a doctrine file.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exit_doctrine_contract_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_size.rs loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs
```

## Traps

- doc/loom/knowledge/patterns/doctrine-cross-surface.md, "Doctrine Block Cross-Surface Pinning": the same two file ceilings sit in two constants each (tests_size.rs and delegation_doctrine_contract_tests.rs), and the standard prefix ceiling in two files (B3, B6). Set all of them.
- Measure after every other worker has returned. The ceilings are exact, with no headroom, so the procedure runs again after every review fix round that changes a doctrine file (the template, a skill, the stable prefixes, the README or a signal constant): B1 to B6 in full, from the measured sizes. The fix worker's report lists the doctrine files it changed, and the main agent reruns this procedure, or sends a fresh ceilings worker, before the final gate; the gate fails on a constant set before the fix.
- Never cut guidance to fit a ceiling.
- Plain declarative sentences in any comment you touch.

## Report

The table above and the exact commands you ran.

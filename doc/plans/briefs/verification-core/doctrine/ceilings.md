# Worker: ceilings (runs last; sets every byte ceiling to the measured size)

Read `doc/plans/briefs/verification-core/common.md` (rules 1 and 2), then this brief. Start only after the four other workers of the stage have returned. You never spawn subagents and you touch only the three files below. Run no git command.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

## Files owned

`loom/src/orchestrator/signals/tests_size.rs`, `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`, `loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs`.

## Constants (names at 3d7d3271f; search each with `rg -nF`)

| File | Constant | Measured surface |
| --- | --- | --- |
| `tests_size.rs` | `CLAUDE_MD_TEMPLATE_MAX_BYTES` | `wc -c CLAUDE.md.template` |
| `tests_size.rs` | `ORCHESTRATION_SKILL_MAX_BYTES` | `wc -c skills/loom-orchestration/SKILL.md` |
| `tests_size.rs` | `STABLE_PREFIX_MAX_BYTES` | `generate_stable_prefix()` length |
| `tests_size.rs` | `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` | stable plus semi-stable length |
| `delegation_doctrine_contract_tests.rs` | `CLAUDE_MD_TEMPLATE_CAP` | same as `CLAUDE_MD_TEMPLATE_MAX_BYTES` |
| `delegation_doctrine_contract_tests.rs` | `ORCHESTRATION_SKILL_CAP` | same as `ORCHESTRATION_SKILL_MAX_BYTES` |
| `exit_doctrine_contract_tests.rs` | `STANDARD_PREFIX_CEILING` | same as `STABLE_PREFIX_MAX_BYTES` |

`PLAN_OVERVIEW_MAX_BYTES` is a truncation cap, not a measure: leave it. If plan 1 added another size constant to one of these files, treat it the same way and report it.

## Steps

1. B1. `wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md`. Record both numbers.
2. B2. In `tests_size.rs` set `STABLE_PREFIX_MAX_BYTES` and `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` to `0`, run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size` and read the sizes in the two failure messages (the floor is the sum of the stable and the semi-stable size the message prints).
3. B3. Set each constant of the table to the number measured for its surface, with no headroom. The prefix constant in `exit_doctrine_contract_tests.rs` takes the prefix number; the two caps in `delegation_doctrine_contract_tests.rs` take the template and skill numbers.
4. B4. Run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size`, `orchestrator::signals::delegation_doctrine_contract_tests` and `orchestrator::signals::exit_doctrine_contract_tests`: all pass. Run `rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_size.rs loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs`.
5. B5. After any review fix round that changes a doctrine file of this stage, the main agent runs this brief again from step 1; the fix worker's report lists the doctrine files it changed.

The ceilings are raised or lowered by this stage on purpose: the template shrinks by 17 bytes (21,767 to 21,750), the orchestration skill grows by about 1.2 KB (27,730 to about 28,900) and the stable prefix by about 14 bytes. The plan states these raises (section "Stage: doctrine"); they are no worker's choice. The operator approved them on 2026-12-22. A template above 21,767 bytes, or a skill above 29,100, is text no brief asked for: stop and report it before you set a constant. Report each constant with its old and new value.

## Pin tests

The three files are frozen doctrine tests: an edit of a constant raises an expected test-integrity event, and the main agent files it. Change nothing else in them.

## Report

Each constant: old value, new value, measured surface; the two `wc -c` numbers; the sizes the two failure messages printed.

# doctrine / w6-contracts-and-ceilings

Read `doc/plans/briefs/native-units-and-admission/common.md` (stage `doctrine`) first. The tree was read at 62beb743c. This worker starts in wave 2, when w1 to w4 have returned, beside w5. Read each surface as it stands, not as the briefs describe it. The README is w5's: write contract 7 against the key names below and leave it to the stage's main agent to run it once w5 has returned.

At HEAD: the template is 21,725 bytes (ceiling 21,745) and the orchestration skill 29,585 (ceiling 29,793); `append_units_section` exists (`units_section.rs`), so contract 1 renders it.

| Ceiling | Constants | Now | File at 92a48901c | Expected new value |
| --- | --- | --- | --- | --- |
| Orchestration skill | `ORCHESTRATION_SKILL_MAX_BYTES`, `ORCHESTRATION_SKILL_CAP` | 29,793 | 29,585 | 32,180 (raised by 2,387) |
| `CLAUDE.md.template` | `CLAUDE_MD_TEMPLATE_MAX_BYTES`, `CLAUDE_MD_TEMPLATE_CAP` | 21,745 | 21,725 | 21,542 (lowered by 203) |
| Standard prefix | `STABLE_PREFIX_MAX_BYTES`, `STANDARD_PREFIX_CEILING` | 8,418 | 8,418 | unchanged |

The expected values come from applying the briefs of w1 and w2 to copies of the files. The value you write is the size you measure.

Lane: codex sol, effort high; common.md rule 13 binds you. Why: it brings the pins that span surfaces in line with wording that only exists after five other workers wrote it, and sets two byte ceilings to measured sizes. About 30 minutes. Wave 2, beside w5.

## Goal

The pin tests that span surfaces brought in line with the new text, the byte ceilings set to the measured sizes, and the stage's frozen doctrine contracts run green on the finished surfaces.

## Before this worker starts (the stage's main agent)

- Remove `mod routing_signal_contract_tests;` and `mod effort_doctrine_contract_tests;` from `loom/src/orchestrator/signals/mod.rs` (w3 deletes both files).
- The contract file and its module line are the skeleton's, and the stage's contract writer writes and freezes it. No worker edits it.

## Files owned

- `loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs`
- `loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs`
- `loom/src/orchestrator/signals/tests_size.rs`
- `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` (the two `*_CAP` constants only)
- `loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs` (`STANDARD_PREFIX_CEILING` only: w3 edits signal text the standard prefix carries, so measure it again and set it to the measured size with no headroom, as plan 1 sets it; expect a change only if the prefix moved, and report the two numbers)

## Edits to existing pins (each with its reason)

1. `exploration_doctrine_contract_tests.rs::codex_may_take_bounded_exploration_and_debugging_stays_with_claude`: the surface list loses `BLOCK_B`, `orchestration SKILL.md` and `native signal`: w1 and w3 removed the bounded-exploration sentences from them because the daemon, and no session, decides what a native lane takes. The list keeps `plan-writer SKILL.md` and `codex-implementers.md`. Delete `block_b()`, `native_signal()`, their consts and imports.
2. `agy_doctrine_contract_tests.rs::doctrine_names_the_agy_lane`: the template keeps the three agy model names (its Rule 7 row); replace the needle `` `loom subagents start --provider codex|agy` `` by `loom subagents start --unit-id`; the orchestration skill no longer names agy models or `--worker agy:<unit-id>`: delete those two asserts (reason: the models and the selectors are the daemon's and the signal's). Keep the lead-engineer needle `Never start a native Codex or agy unit`. The other two tests stay.
3. `tests_size.rs`: `CLAUDE_MD_TEMPLATE_MAX_BYTES` and `ORCHESTRATION_SKILL_MAX_BYTES` become the measured sizes (`wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md`), with no headroom, as plan 1 sets its ceilings. Run the four size tests: `STABLE_PREFIX_MAX_BYTES` and the boilerplate floor change only if their measured size changed (this stage edits no prefix: expect no change; if one moved, set it to the measured size and report why). Keep the doc comments, and change "a budget with headroom" to "set to the measured size" in the two you touch.
4. `delegation_doctrine_contract_tests.rs`: `CLAUDE_MD_TEMPLATE_CAP` and `ORCHESTRATION_SKILL_CAP` take the same two numbers.

## The contract file

The stage's contract writer writes `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs` from this section and freezes it. This worker never edits it: it runs it, fixes its own pin files, and reports a surface another worker left unfinished.

Header: a doc comment saying it pins the doctrine of the native-units-and-admission plan on every surface that must carry it, and that the retired sentences are searched in pieces. Imports: `super::test_prose::{collapse_whitespace, CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL}`, `super::format::format_signal_content`, `super::tests::{create_test_session, create_test_stage, create_test_worktree}`, `super::types::EmbeddedContext`, `super::units_section::append_units_section`, `crate::agy::AgyLane`, `crate::codex::CodexLane`, `crate::models::stage::{Implementer, Implementers}`. `include_str!` (relative to the file, five levels up as the sibling tests do): `README.md`, `agents/loom-lead-engineer.md`, and from `skills/loom-plan-writer/references/`: `codex-implementers.md`, `agy-implementers.md`, `parallelization.md`, `stage-sizing.md`, `authoring-detail.md`.

Helpers (each under 50 lines): `surfaces()` returns `Vec<(&str, String)>` of every fixed surface above plus the template, the orchestration skill and the plan-writer skill, each `collapse_whitespace`d; `native_sections()` returns the rendered text of: Codex native alone, Codex native with claude, agy native alone, agy native with codex (both lanes native), Codex unavailable with a reason, agy unavailable with a reason. Render each through `format_signal_content` with an `EmbeddedContext { implementers, codex_lane, agy_lane, ..EmbeddedContext::default() }`, as `agy_lane_contract_tests.rs` does, then cut each section from its `## Codex Implementers` or `## Agy Implementers` heading to the next `\n## `; assert only on the cut section. Name no other field of `EmbeddedContext` and call neither section function directly: the file must compile at the stage base and after the stage; `RETIRED` is a `&[&str]` of phrases, each built with `concat!` split in the middle of a word-boundary-safe place so the file holds no phrase as one literal (the same convention as `RETIRED_PHRASES` in `tests_doctrine_blocks.rs`).

`RETIRED` holds these phrases, every one searched in every surface and every rendered section:

```text
loom subagents start --provider
--after codex:
--after agy:
CHAIN a unit's ordered jobs
at most 6 running workers
up to 6 workers at once
Up to 6 jobs run at once
Up to 6 units at once
At most 6 units run at once
none of the 6 slots
32 queued
6 running and 32 queued
is refused (exit 3). Fixes go to a Claude worker
full (unscoped) review round
native worker <unit-id> admitted as
start it only after `loom request status`
directs the choice
directs lane choice
when Claude is at 75% or more
at most one routing line
With Claude under pressure, recommend
`Routing:` line
--worker claude:<agent-id> --worker codex
per Claude subagent in the wave
WAIT with ONE background
waves follow real dependencies
Never slice a list of jobs into waves
Never slice a list into waves
PARALLEL FAN-OUT
reroutes terra- and sol-tier work to sonnet
--effort xhigh
start N codex units
only the stage's main agent can start one
```

Tests (ids are the function names; each scenario names its preconditions):

1. `queue_sentence_on_every_staffing_surface`: the template, the orchestration skill and, when `append_units_section` exists in `loom/src/orchestrator/signals/units_section.rs` (`rg -n append_units_section loom/src`), its rendering for a stage record that holds two units contain `spawn what the queue names, as named`. Preconditions of the units renderer: read its early returns at the stage base (a stage with no units renders nothing; give it two units with ids, lanes and owned paths) and name them in the test's doc comment. The skill also holds `loom subagents watch --queue`, `Exit 7`, `Exit 8` and `loom subagents start --unit-id`. Rejects: a surface that kept the wave text and omits the queue; a signal that tells the session to staff.
2. `retired_start_commands_are_absent_from_every_surface`: for every surface and every rendered section, no `RETIRED` phrase (case-sensitive; collapse whitespace first). `RETIRED` also holds plan 1's two retired phrases, `write first implementations only` and `writes first implementations only`, checked on the plan-writer skill, the orchestration skill, the template and `codex-implementers.md`, so that no text of this stage writes them back. Failure message names the surface and the phrase. Rejects: a partial deletion that leaves one surface naming the old start command, chain, cap or routing sentence.
3. `native_sections_say_the_daemon_starts_every_unit`: each native rendering has `THE DAEMON STARTS EVERY CODEX UNIT` (agy: `AGY`), `loom subagents start --unit-id <unit-id> --brief`, `loom subagents probe --provider`, `loom subagents status --worker`; lacks `--model`, `--effort`, `--after`, `subagent_type`. Rejects: a section that gives the session a start command with a model or an effort.
4. `unavailable_lane_leaves_the_placement_to_the_daemon`: both unavailable renderings have `UNAVAILABLE`, the reason, `another licensed provider`, `Claude at the equivalent rung`; lack `loom subagents start`, `loom-software-engineer`, `sonnet`. Rejects: the session-side fallback that routes work itself.
5. `ladder_paragraph_states_what_the_code_applies`: the orchestration skill and the README each hold `one rung up on its own provider`, `luna, terra, sol, astra`, `never at codex astra`, `no provider has a count bound by default`, `ceilings.shift_percent`, `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, `0 is none`. Rejects: a surface that keeps plan 1's ladder prose without the daemon's rules, or drops a key name.
6. `plan_writer_says_lane_start_and_after_order`: the plan-writer skill (lowercased) holds `a unit's lane is where it starts`, `` `after` is the only order ``, `no lane is first or default`, `gpt-6-luna for mechanical work only`, `luna, terra, sol, astra` and `one rung up`; `codex-implementers.md` holds `luna, terra, sol, astra`, `one rung up` and `after` as the order, and lacks `xhigh`; `agy-implementers.md` lacks `xhigh`. Rejects: a plan-writer that still teaches waves, start commands or a cap.
7. `readme_documents_ceiling_keys_and_queue_watch`: the README holds `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, `ceilings.shift_percent`, `ceilings.max_parallel`, `native.codex_subagents`, `native.agy_subagents`, `loom subagents watch --queue`, `loom subagents probe --provider codex|agy`, `### Admission and ceilings`. Rejects: a settings list that omits a registered key.
8. `template_carries_the_queue_needles`: the template holds `spawn what the queue names, as named`, `loom subagents watch --queue`, `loom subagents start --unit-id <id> --brief <path>`, `the daemon starts each native unit`, `1500 s deadline`, `one rung up`, `gpt-6-luna for mechanical work only`; lacks `--model <tier>`. Rejects: a template row that tells the main agent to start native workers.
9. `lead_engineer_leaves_native_start_to_the_daemon`: `agents/loom-lead-engineer.md` holds `Never start a native Codex or agy unit; the daemon starts them.` and lacks `only the stage's main agent can`.
10. `no_surface_promises_a_machine_bound`: over the surfaces and the rendered sections, no phrase `at most <digits>` with a word starting with `worker`, `unit` or `job` among the next three words (write a small scanner, no new dependency), and none of `per machine` and `on this machine at once`; `machine-wide` fails only within 40 characters of `worker`, `unit`, `job` or `ceiling`. A sentence about the lead's team of subagents does not match. Rejects: any text that promises a bound the daemon does not hold.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::native_units_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exploration_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::agy_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_size.rs
```

## Traps

- The contract tests stay red while a surface is unfinished: run them after w1 to w4 returned (contract 7 after w5); a failure naming a surface is that worker's miss, not yours to patch in a file you do not own. Report it.
- A ceiling set above the measured size defeats the ratchet; a ceiling below fails the build. Measure after the last doctrine worker returned.
- `RETIRED` holds no phrase as one literal, so that a search for the retired wording finds nothing in the contract file.
- Test functions stay under 50 lines; split a long sweep into helpers.

## Report

Files changed; the final byte sizes and the four ceilings; the list of retired phrases as written; the surfaces any test found unfinished; lines added.

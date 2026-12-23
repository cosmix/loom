# doctrine / w3-signal-text

Read `doc/plans/briefs/native-units-and-admission/common.md` (stage `doctrine`, items DOC1 to DOC3) first. The tree was read at 62beb743c. At the stage base plan 1 and plan 3 and this plan's `native-lane` stage have edited neighbouring text (`native-lane` edits two test lines of `format/codex_native.rs` that name `MAX_ACTIVE_PER_STAGE`); read every file again, anchor by sentinel with `rg -F`, never by line number.

Lane: agy neon, effort high; common.md rule 13 binds you. Why: it collapses one shared text template into a short one, deletes a module and recomputes golden fixtures and SHA-256 section digests against a base other plans edited; the worker reconciles the tests with the new text. About 30 minutes. Wave 1, beside w1, w2 and w4.

## Goal

DOC2 for the native text of the stage signal: the Codex and agy Implementers sections say that the daemon starts every native unit, that fixes go to Claude through the one start form, how to inspect, steer and stop, and the state of a worker's own subagents. The start, chain, wait, wave, sizing and session-side fallback text goes.

## Files owned

- `loom/src/orchestrator/signals/format/native_doctrine.rs` (rewritten)
- `loom/src/orchestrator/signals/format/codex.rs` (section function, unavailable function, its tests)
- `loom/src/orchestrator/signals/format/codex_native.rs` (deleted, with its `#[path = "codex_native.rs"] mod codex_native;` line in `codex.rs`)
- `loom/src/orchestrator/signals/format/agy.rs`
- `loom/src/orchestrator/signals/format/sections/semi_stable.rs` (the `ULTRACODE_SECTION` sentence and the call of the agy section)
- `loom/src/orchestrator/signals/format/fixtures/codex_native_only.txt`, `codex_native_codex_first.txt`, `codex_native_claude_first.txt`, `codex_unavailable.txt` (all under `format/fixtures/`)
- `loom/src/orchestrator/signals/format/codex_golden_tests.rs`, `loom/src/orchestrator/signals/format/agy_tests.rs`
- `loom/src/orchestrator/signals/native_doctrine_contract_tests.rs`, `agy_lane_contract_tests.rs`, `allocation_contract_tests.rs` (one test), `tests_cache.rs` (three tests), all under `loom/src/orchestrator/signals/`
- `loom/src/orchestrator/signals/routing_signal_contract_tests.rs` (deleted)
- `loom/src/orchestrator/signals/effort_doctrine_contract_tests.rs` (deleted)
- `loom/src/orchestrator/signals/tests_doctrine_gate.rs` (one test deleted)
- `loom/src/orchestrator/signals/format/helpers.rs` (one sentence of `format_subagent_timeout_section`)
- `loom/src/orchestrator/signals/types.rs`, `generate.rs` and `recovery_sections.rs` (the no-unit-queue flag, step 10)
- `loom/src/models/stage/implementers.rs` (doc comments only; outside the doctrine territory of rule 2, named by the plan owner)

The stage's main agent removes the `mod routing_signal_contract_tests;` and `mod effort_doctrine_contract_tests;` lines from `signals/mod.rs` before you start. Do not edit `signals/mod.rs` or `format/mod.rs`.

At HEAD the section text differs from 62beb743c: the fix bullet reads `{upper} TAKES NO FIXES`, the verification bullet already says the daemon starts the stage's gate, the tier wording names luna and astra conditions, and the `at most 6 running workers` text and the `MAX_ACTIVE_PER_STAGE` test lines are gone from `codex_native.rs` (the constant no longer exists).

## Read first (62beb743c)

- `native_doctrine.rs`: `NativeLane` (name, upper, provider, effort, plugin_rule, five push functions), `push_native_doctrine`, `push_unavailable_fallback(content, provider, light, heavy, reason)`, and the consts for the lane statement, start, verdict and chain, wait, harvest and steer, sizing, fan-out, brief, blast radius, scope and verification bullets.
- `codex.rs`: `format_codex_implementers_section(implementers, lane)`, `push_codex_unavailable_fallback`, `push_codex_intro`, `codex_lane_warning` and the tests. `agy.rs`: `format_agy_implementers_section(implementers, agy_lane, codex_lane)`, `AGY_LANE_DESCRIPTOR`, `agy_lane_warning`, `push_short_form`.
- Callers: `rg -n "format_agy_implementers_section|format_codex_implementers_section|push_unavailable_fallback" loom/src`. `semi_stable.rs::push_implementer_lanes` calls both section functions.

## Sentinels (rg -F over loom/src/orchestrator/signals) and the pin that covers each

| Sentinel | Where | Pin test | Action |
| --- | --- | --- | --- |
| `loom subagents start --provider` | `native_doctrine.rs` start text, `agy.rs` short form, 3 native fixtures | `native_doctrine_contract_tests.rs`, `allocation_contract_tests.rs::codex_section_names_the_sol_spawn_form`, `agy_lane_contract_tests.rs`, `tests_cache.rs`, `codex_native.rs` tests | gone; the new text names `loom subagents start --unit-id <unit-id> --brief` |
| `--after`, `CHAIN a unit`, `start it only after`, `admitted as` (the ledger line), `at most 6 running workers`, `none of the 6 slots`, `32 queued` | `native_doctrine.rs` verdict and chain text | `codex_native.rs` tests `native_text_names_every_command`, `native_text_states_the_start_refusals` | gone |
| `is refused (exit 3). Fixes go to a Claude worker`, `full (unscoped) review round` | same | `native_text_states_the_start_refusals` | gone: `fix_lane.rs` is deleted by `native-lane`; the one start form is the fix request |
| `WAIT with ONE background`, `--worker claude:<agent-id>` per Claude subagent | wait text | `agy_lane_contract_tests.rs` (WAIT_BULLET), `agy_tests.rs` | gone |
| `PARALLEL FAN-OUT`, `up to 6 workers at once`, `Waves follow real dependencies`, `Never slice units into waves` | fan-out text | `tests_cache.rs` (`share a wave`, `DISJOINT file set`) | gone |
| `Each unit starts near`, `--effort xhigh`, `--model gemini`, `--model gpt` | the lane push functions | `routing_signal_contract_tests.rs` (deleted), `tests_cache.rs`, `agy_lane_contract_tests.rs` | gone: the ladder never gives xhigh, and a session names no model |
| `Route {light}` and the UNAVAILABLE text with sonnet and haiku | `push_unavailable_fallback` (the session-side fallback) | `tests_cache.rs::test_codex_implementers_section_unavailable_falls_back_to_sonnet`, `agy_lane_contract_tests.rs::agy_unavailable_routes_to_claude`, `codex.rs` tests | replaced: the daemon moves the unit |
| `PER SUBAGENT`, `no lane is first or default` | intro functions | `agy_lane_contract_tests.rs::agy_intro_names_no_default_lane`, `tests_cache.rs` | gone from the signal; the sentence lives in the plan-writer skill and the orchestration skill |
| `Workflow fan-out spawns CLAUDE subagents only: the native lanes` | `semi_stable.rs` ULTRACODE_SECTION | `agy_tests.rs::ultracode_signal_names_every_agy_model` | sentence rewritten |
| `Native Codex workers launched with`, `Native agy workers launched with` | `implementers.rs` doc comments | none | reworded |

## The change

1. `native_doctrine.rs` becomes about 90 lines:

```rust
pub(super) struct NativeLane {
    /// Prose name: "Codex" or "agy".
    pub(super) name: &'static str,
    /// Bullet-label name: "CODEX" or "AGY".
    pub(super) upper: &'static str,
    /// The provider word of a worker selector: "codex" or "agy".
    pub(super) provider: &'static str,
    /// Text that follows the first sentence of the daemon bullet; Codex forbids the plugin's rescue agent, agy has "".
    pub(super) plugin_rule: &'static str,
}

pub(super) fn push_native_doctrine(content: &mut String, implementers: &Implementers, lane: &NativeLane);
pub(super) fn push_unavailable_fallback(content: &mut String, provider: &str, reason: &str);
```

   `push_native_doctrine` writes `Implementation lanes licensed for this stage: {implementers}.\n` (the line stands today) and then `NATIVE_UNITS`, one `concat!` const with the tokens `{name}`, `{upper}`, `{provider}`, `{plugin_rule}`, filled by the existing `subst`. The text of `NATIVE_UNITS`, in the order written (a trailing blank line ends it, as the verification bullet does today):

```text
- THE DAEMON STARTS EVERY {upper} UNIT. Each {name} unit of this stage starts from the stage's unit queue, on the lane its unit names. {plugin_rule}You never start one and never choose its model, effort or number of workers; `loom subagents watch --queue` names only the Claude units you spawn.
- A unit whose own attempt fails its check is queued again one rung up on {name}'s own ladder. A unit moves to another licensed provider only when {name} has no room, shows the shift signal or is unavailable. A failure at the top rung reaches you as an exhausted entry (watch exit 8).
- A FIX OF {upper} WORK GOES TO A CLAUDE WORKER: a review finding or a gate failure in code a unit of {name} wrote is fixed by a Claude worker. Write one brief, a file inside the stage worktree of at most 262144 bytes, and run `loom subagents start --unit-id <unit-id> --brief <absolute brief path>` alone in its own Bash call (`--mechanical` when every finding is mechanical; `--check <command>` once per command that proves the fix).
- INSPECT a unit with `loom subagents status --worker {provider}:<unit-id>` (a one-shot diagnostic) and `loom subagents result --worker {provider}:<unit-id>` (its final report; `--full` for the whole text, `--json` for a record). A worker whose processes could not be proven stopped is NEVER success: it may still be writing. Do not restart that unit; inspect the worktree and ask the operator to run `loom subagents release`.
- STEER OR STOP a running worker by its invocation id, each command ALONE in its own Bash call, then read the verdict with `loom request status <id> --wait 90` in another:
  `loom subagents message --worker {provider}:<unit-id> --invocation <invocation id> --delivery steer|next-turn --message-id <message-id> --text <text>`
  (`--file <path>` for a longer text; at most 16384 bytes; `steer` reaches the running turn, `next-turn` waits for it to end; repeat a message only with the identical id and text; ledger line `message <message-id> accepted for <invocation id>`), and
  `loom subagents cancel --worker {provider}:<unit-id> --invocation <invocation id> --reason <text>`
  (ledger line `cancel requested for <invocation id>`). Both are refused for an invocation that is not the unit's running one.
- SUBAGENTS OF A {name} WORKER are switched on only while a probe of {name} has passed on this installation (the daemon runs it at {name}'s first unit; `loom subagents probe --provider {provider}` runs it by hand): `loom subagents status` shows the state and, when off, the reason. A program that cannot switch its subagents off may still use them then, counted in the unit's total. What a worker's subagents wrote is reviewed with the unit, and their tokens are counted with its.
- BLAST RADIUS: {name} workers get no git and no `.loom/`; the read-only `.git` enforces it. While any worker of the stage runs, or its processes could not be proven stopped, `loom stage reset`, `loom stage retry` (even with `--force`), `loom stage skip`, `loom stage commit`, `loom check` and `loom stage complete` are refused, naming the worker: cancel it and wait for its terminal record first.
- VERIFICATION NEVER GOES TO {upper}: {provider} subagents implement and report, never verify, commit, or run `loom stage complete`. The gate is the stage's gate, which the daemon starts when the last worker returns (integration-verify keeps its own gate); YOU own the six-dimension review and commit at the end of the stage through `loom stage commit` - never take a {provider} agent's word its own work is correct, and never have {provider} review its own output.

```

   Delete every other const of the file and the five function pointers of `NativeLane`. Delete the `effort` field and the imports nothing else uses.
2. The unavailable text, written by `push_unavailable_fallback` (`{provider}` is the provider word; then `Reason: {reason}\n` when the reason is not empty, as today):

```text
This stage lists {provider} in `implementers`, but the lane is UNAVAILABLE on this machine.
The daemon starts each {provider} unit on another licensed provider that can take it, and on Claude at the equivalent rung when none can; nothing is held and you change nothing.
```

   The Codex caller passes `"codex"`, the agy caller `"agy"`.
3. `codex.rs`: `CodexLane::Native` calls `native_doctrine::push_native_doctrine(&mut content, implementers, &CODEX_LANE)` with a `const CODEX_LANE: NativeLane` (name "Codex", upper "CODEX", provider "codex", plugin_rule `` "Never spawn the plugin's `codex:codex-rescue`. " ``). Delete `push_codex_intro`, the `codex_native` module and file, and the unused imports. The `codex_lane_warning` text becomes `Warning: stage {stage_id} lists codex in implementers but the Codex lane is unavailable{reason}; its Codex units move to another licensed provider or run on Claude`. Keep the tests of `codex.rs` that stay true; edit `unavailable_text_appends_the_reason`: it asserts `loom-software-engineer` today, and asserts `another licensed provider`, `Claude at the equivalent rung` and the absence of `loom subagents start` and `sonnet` after. Update the warning test strings.
4. `agy.rs`: same shape with `const AGY_LANE: NativeLane` (name "agy", upper "AGY", provider "agy", plugin_rule `""`). `format_agy_implementers_section` loses its `codex_lane` parameter (the short form is deleted; both lanes render the same text); update `semi_stable.rs::push_implementer_lanes` and every test call. Delete `push_agy_intro`, the model, size, kit and scope functions and `push_short_form`. The warning text becomes `Warning: stage {id} lists agy in implementers but the agy lane is unavailable{reason}; its agy units move to another licensed provider or run on Claude`.
5. `semi_stable.rs` ULTRACODE_SECTION: replace the lines that start at `Workflow fan-out spawns CLAUDE subagents only` and end at `outside the Workflow.` by:

```text
Workflow fan-out spawns CLAUDE subagents only: the native lanes (codex and agy) are the daemon's, which starts their units from its queue, so a Workflow script never addresses them.
```

6. `implementers.rs`: the doc comments of `Codex` and `Agy` become `Native Codex workers; the daemon starts each from the stage's unit queue.` and the agy equivalent; read the doc of `Implementers` below them and drop any sentence about launching or lane choice by the session.
7. Fixtures: regenerate the four files from the code (a failing pin test prints the rendered text) and check each against the text above. `codex_native_only.txt` starts with `## Codex Implementers`, a blank line, `Implementation lanes licensed for this stage: codex.` and `- THE DAEMON STARTS EVERY CODEX UNIT.`; the other two differ only in the implementers list (`codex, claude`, `claude, codex`). `codex_unavailable.txt` is the heading plus the unavailable text.
8. Tests (each rejects the named wrong implementation):
   - `native_doctrine_contract_tests.rs` (rewrite): `native_lane_signal_names_the_queue_and_the_fix_request` (Codex native, mixed with claude: has `THE DAEMON STARTS EVERY CODEX UNIT`, `loom subagents watch --queue`, `loom subagents start --unit-id <unit-id> --brief`, `loom subagents probe --provider codex`, `loom subagents status --worker codex:<unit-id>`; lacks `--provider codex --unit-id`, `--model`, `--effort`, `--after`, `subagent_type`; rejects a section that still tells the session to start a worker); `unavailable_native_boundary_reports_unavailability` (reason, `UNAVAILABLE`, `another licensed provider`; lacks `loom subagents start`, `loom-software-engineer`, `subagent_type`; rejects the session-side fallback); `agy_section_is_the_same_text_with_agy_names` (`THE DAEMON STARTS EVERY AGY UNIT`, `--worker agy:<unit-id>`, `loom subagents probe --provider agy`; lacks `Codex` and `codex`).
   - `codex_golden_tests.rs`: the four pin tests stay and read the regenerated fixtures.
   - `agy_lane_contract_tests.rs`: rewrite `agy_stage_gets_agy_launch_doctrine` (needles the agy heading, `THE DAEMON STARTS EVERY AGY UNIT`, `--worker agy:<unit-id>`; no `WAIT with ONE`, no `--provider agy --unit-id`); `both_native_lanes_share_one_watch` becomes `both_native_lanes_render_each_section_once` (each heading once, `WAIT with ONE` nowhere); delete `agy_full_doctrine_when_codex_unavailable` and `agy_intro_names_no_default_lane` and the consts they leave unused; `agy_unavailable_routes_to_claude` becomes `agy_unavailable_names_who_places_the_unit` (`UNAVAILABLE`, the reason, `another licensed provider`; lacks `loom subagents start`, `gpt-6.1-terra`, `loom-software-engineer`); keep `agy_section_follows_the_list`; keep `codex_section_unchanged_for_every_list` and recompute its five digest pairs from the new output (it proves an agy licence does not change the Codex section).
   - `agy_tests.rs`: `full_form_start_line_carries_the_implementer_effort` and `short_form_holds_no_wait_bullet` are deleted; `ultracode_signal_names_every_agy_model` becomes `ultracode_signal_leaves_native_lanes_to_the_daemon` (the text has `the native lanes (codex and agy) are the daemon's` and none of `gemini-helium`, `gpt-6.1-terra`). Keep the others.
   - `allocation_contract_tests.rs`: replace `codex_section_names_the_sol_spawn_form` by `codex_section_names_no_model_flags` (the native Codex section lacks `--model`, `--effort`, `gpt-6.2-sol`); drop the imports it no longer uses.
   - `tests_cache.rs`: `test_signal_codex_implementers_section_gated`: needles become `## Codex Implementers`, `THE DAEMON STARTS EVERY CODEX UNIT`, `loom subagents start --unit-id <unit-id> --brief`, `loom subagents probe --provider codex`; the mixed list needs `claude, codex`; delete the needles `PER SUBAGENT`, `share a wave`, `DISJOINT file set`, the model constants, `luna and astra` and the deadline. `test_codex_implementers_section_unavailable_falls_back_to_sonnet` becomes `test_codex_implementers_section_unavailable_names_the_daemon_placement` (`UNAVAILABLE`, the reason, `another licensed provider`, no `loom subagents start`). The recovery test that asserts `loom subagents start --provider codex` uses the same new needles.
   - Delete `routing_signal_contract_tests.rs`: it pins the terra and astra effort rules of a section that no longer holds them.
At 30ecfcef1 `agy.rs` builds its model names from the constants `AGY_MODEL_HELIUM`, `AGY_MODEL_NEON` and `AGY_MODEL_CARBON` in `push_short_form` (194 lines); the function goes with step 4, and an import it alone used goes with it.
9. Search the signals tree afterwards for `--provider`, `--after`, `xhigh`, `gpt-6`, `gemini-`, `MAX_ACTIVE_PER_STAGE`, `UNIT_DEADLINE_MS`. A constant or import left unused in a file you own is removed; one in another file is reported.

10. **Stages without units.** Add `pub no_unit_queue: bool` to `EmbeddedContext` (`types.rs`) with a doc comment: the stage has no units, so it has no queue and no native lane. `generate.rs`, beside the line that copies `stage.implementers`, sets it to `stage.unit_record.units.is_empty()`; `recovery_sections.rs::push_semi_stable` does the same. The default is `false`, so a context a test builds with `..EmbeddedContext::default()` renders the full section. In `semi_stable.rs::push_implementer_lanes`, when `no_unit_queue` is set, each licensed native lane renders only its heading (`## Codex Implementers` or `## Agy Implementers`), a blank line and:

    ```text
    This stage has no unit queue: the Codex lane is not available; give the work to Claude workers.
    ```

    (`agy` in place of `Codex` for the agy heading). Pin it in `tests_cache.rs` with `a_stage_without_units_has_no_native_lane`: with `no_unit_queue: true` and both lanes licensed, the signal holds the two sentences and neither `THE DAEMON STARTS` nor `loom subagents watch --queue`.
11. **The wait sentence.** In `format/helpers.rs::format_subagent_timeout_section` delete `(and for native workers)` and add after the sentence that ends `never issue another watch.` this one: `In a stage whose signal lists units, the queue watch (loom subagents watch --queue) is the wait, run again after each batch.` with the command in backticks. The file holds 394 lines: add no line beyond the sentence.
12. **Two pins of the deleted text.** Delete `effort_doctrine_contract_tests.rs` (it requires `--effort high` in the Codex section). Delete `codex_job_doctrine_pins_sizing_and_brief_handoff` from `tests_doctrine_gate.rs`, with the `UNIT_DEADLINE_MS` import that only it uses.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_gate
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::helpers
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::agy_lane_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::native_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_cache
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::allocation_contract_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/format/native_doctrine.rs loom/src/orchestrator/signals/format/codex.rs loom/src/orchestrator/signals/format/agy.rs loom/src/orchestrator/signals/format/sections/semi_stable.rs
wc -l loom/src/orchestrator/signals/format/native_doctrine.rs loom/src/orchestrator/signals/format/codex.rs loom/src/orchestrator/signals/format/agy.rs
```

## Traps

- A signal prefix is byte-pinned (`tests_size.rs`): this worker does not touch `cache.rs` or `cache/blocks.rs`.
- The Codex section must not change when agy is licensed (`codex_section_unchanged_for_every_list`): the Codex text never reads the agy lane.
- The new text names no model id, no path and no setting only some projects have; the read-only directories it names are loom's own.
- `Implementers::is_mixed` loses its two signal callers; it stays (plan tests call it).
- Plan 3's units section (owned by w1) and this section appear in one signal; they must not repeat each other: this text never says what the queue prints.
- `native-lane` may already have deleted `MAX_ACTIVE_PER_STAGE`: the test `native_text_constants_match_the_runtime` in `codex_native.rs` goes with the file.
- A stage without units has no native lane: step 10 renders one line in place of this section, so no session is told the daemon starts units that do not exist.

## Report

Files changed; the section text as rendered for Codex only and for agy only (paste both); the five new digests; every sentinel with hits before and after; sentences left false outside your files; lines added and deleted outside tests.

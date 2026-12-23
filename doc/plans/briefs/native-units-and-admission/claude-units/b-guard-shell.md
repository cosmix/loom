# claude-units / b-guard-shell

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Statements about the tree were read at 3d7d3271f; the stage base holds the skeleton and plans 1 to 3. Read every file named below again at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: opus (agent loom-senior-software-engineer) (why: a guard that must fail closed inside a daemon-run stage and change nothing outside one, sourced under `set -euo pipefail` into a hook whose exit code auto mode reads, and the removal of plan 3's arm, which exists only at the stage base). About 30 minutes. Wave 1, beside a-token-claim and g-worker-ends. You do not need any other worker's code: your hook test uses a stub `loom`.

## Goal

Item CU2: `spawn-guard.sh` sources a new file `loom-hooks/_unit_queue.sh` and, inside a daemon-run stage, pipes every spawn of the main agent but three read-only agent types to `loom hook unit-claim`, denies with exit 2 unless the command answers allow or pass, and denies the spawn of a subagent that is no lead engineer. Outside a daemon-run stage the guard behaves as at the stage base. You also register the file and add it to every Rust test that installs `spawn-guard.sh` by hand.

## Files owned

- `loom-hooks/_unit_queue.sh` (new)
- `loom-hooks/spawn-guard.sh`
- `loom-hooks/tests/spawn-guard-unit-queue.sh` (new, executable)
- `loom-hooks/tests/run-all.sh` (one `run_test` line)
- `loom/src/fs/permissions/constants.rs` (constant and `LOOM_HOOKS` row)
- `loom/src/fs/permissions/tests/hooks_tests.rs` (sourced-only list)
- `loom/tests/integration/hooks_spawn_guard.rs` (`setup_hook` list)
- `loom/tests/integration/hooks_spawn_guard_gate.rs` (the source test list only)
- `loom/tests/spawn_guard_model_contracts.rs`, `loom/tests/reviewer_brief_guard_contracts.rs`, `loom/tests/spawn_compaction_contracts.rs` (their hook lists)
- Plan 3's held-unit arm, which this stage deletes (section 6): `loom-hooks/_unit_claims.sh` (deleted), `loom-hooks/tests/spawn-guard-held-unit.sh` (deleted; its row in `loom-hooks/tests/run-all.sh` goes), and every other file that names `_unit_claims.sh` or `loom_held_unit_spawn`. If plan 3 named a file differently at the stage base, the file you find by section 6's search is the one; report the name.

## Read first (at 3d7d3271f)

- `loom-hooks/spawn-guard.sh` (300 lines at 92a48901c): sources `_common.sh`, `_spawn_policy.sh`, `_read_discipline.sh`; sets `INPUT_JSON`, `AGENT_TYPE_REQ`, `ADVISORY`; `GATE_PASSED` (sentinel `GATE_PASSED=0`); section 2 denies untyped spawns; section "4b. REVIEWER MODEL FROM CONFIG" denies a reviewer off the configured pair and ends with `WARN_TEXT=...`; section "5. WORKER BRIEF HANDOFF"; `record_spawn` writes `spawns.jsonl`. A denial prints `⛔ BLOCKED: <text>` and the advisory on stderr and exits 2. The header comment lists the hook's items 1 to 6.
- `loom-hooks/_spawn_policy.sh`: `loom_worker_brief` is the pattern for a bounded delegate call: `printf '%s' "$INPUT_JSON" | LOOM_HOOK_CONTEXT=1 loom_run_bounded 5 "${LOOM_BIN:-loom}" hook worker-brief 2>/dev/null`. It is at 398 lines at 92a48901c: add nothing to it.
- `loom-hooks/_identity.sh`: `loom_payload_agent_verdict <payload>` echoes `main`, `subagent` or `unknown`; `is_ancestor`.
- `loom-hooks/_lifecycle.sh`: load guard `_LOOM_LIFECYCLE_LOADED`; sources `_common.sh`; `loom_lifecycle_resolve_work_root <dir>` (physical path, refuses a symlinked component); `loom_lifecycle_safe_id`; `loom_lifecycle_stage_binding <work> <stage> <session>` (true when the stage file's `id` and `session` frontmatter equal both). `subagent-stop.sh` shows the call order.
- `loom-hooks/tests/spawn-guard-reviewer-model.sh` (stub `LOOM_BIN`, `env -i`, the `spawn` helper) and `loom-hooks/tests/stage-terminal-guard.sh` (a stage file fixture with `id` frontmatter, `pwd -P` temp dir).
- `loom/src/fs/permissions/constants.rs`: `HOOK_LIFECYCLE` and `HOOK_SPAWN_POLICY` constants, `LOOM_HOOKS`.
- `loom/src/fs/permissions/tests/hooks_tests.rs::assert_sourced_libraries_not_registered`; `tests/constants_tests.rs` already fails when a `LOOM_HOOKS` script sources a file with no row.
- `loom/tests/integration/hooks_spawn_guard_gate.rs::spawn_guard_source_never_rewrites_a_call`.

## The change

### 1. `loom-hooks/_unit_queue.sh`

Bash 3.2 compatible, sourced only. Shape:

```bash
#!/usr/bin/env bash
# _unit_queue.sh - spawn-guard's unit-queue check (decision D4.2). Inside a
# daemon-run stage the main agent spawns only units the daemon admitted; the
# claim itself and every comparison run in `loom hook unit-claim`. Never
# rewrites a call: it only sets LOOM_UNIT_QUEUE_DENY.
if [[ "${_LOOM_UNIT_QUEUE_LOADED:-}" == 1 ]]; then return 0; fi
_LOOM_UNIT_QUEUE_LOADED=1
source "$(dirname "${BASH_SOURCE[0]}")/_lifecycle.sh" || return 1

# Agent types that read and never write: they are no units and pass, whoever
# spawns them (loom-advisor sends Explore). One line per type. The contract
# writer is a companion session, never a subagent of the stage session, so it
# needs no line here.
LOOM_UNIT_QUEUE_EXEMPT_TYPES=(
	Explore
	loom-logic-prober
	loom-advisor
)
```

`loom_unit_queue_applies GATE_PASSED` returns 0 only when all four conditions of CU2 hold, checked in this order, each a plain test that cannot trip `set -e`. Who spawns is no condition: a subagent's spawn is judged too.

1. `GATE_PASSED` is 1;
2. `LOOM_SESSION_TYPE` is `stage`;
3. `work=$(loom_lifecycle_resolve_work_root "${LOOM_WORK_DIR:-}")` succeeds, `loom_lifecycle_safe_id "${LOOM_STAGE_ID:-}"` holds and `loom_lifecycle_stage_binding "$work" "$LOOM_STAGE_ID" "${LOOM_SESSION_ID:-}"` holds;
4. something exists at `$work/units/$LOOM_STAGE_ID/queue.json` (`-e` or `-L`). A symlink or a directory there counts as present: the Rust side refuses anything that is not a regular file, so a planted link denies and never opens the check.

It stores the resolved work root in `LOOM_UNIT_QUEUE_WORK` for the call below.

`loom_unit_queue_check INPUT_JSON AGENT_TYPE_REQ GATE_PASSED` returns 0 on every path, because its call in `spawn-guard.sh` is a bare statement under `set -e`: a non-zero return would end the hook with exit 1, which Claude Code reads as a hook error and lets the spawn go ahead. A refusal is a non-empty `LOOM_UNIT_QUEUE_DENY` and nothing else. It sets that variable to empty and then decides in this order:

1. `loom_unit_queue_applies "$3"` fails: return.
2. The requested agent type is in `LOOM_UNIT_QUEUE_EXEMPT_TYPES` (exact match), whoever asks: return.
3. `caller=$(printf '%s' "$1" | jq -r '.agent_type // empty' 2>/dev/null) || caller=""`; `loom-lead-engineer`: return (a lead's team works inside the lead's unit).
4. Any other non-empty `caller`, or `loom_payload_agent_verdict "$1"` is `subagent`: set the denial to `Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents, and every writing worker is a unit of the queue. A <caller, or "subagent"> worker reports the need to its orchestrator.` and return.
5. Otherwise the caller is the main agent, the verdict `unknown` included (an unrecognised payload is checked, never waved through). Ask the command:

- `bin="${LOOM_BIN:-loom}"`; when `command -v "$bin"` fails, deny with the fallback text;
- `envelope=$(printf '%s' "$INPUT_JSON" | LOOM_WORK_DIR="$LOOM_UNIT_QUEUE_WORK" LOOM_HOOK_CONTEXT=1 loom_run_bounded 5 "$bin" hook unit-claim 2>/dev/null) || envelope=""`;
- an envelope holding a newline, or not a JSON object, is malformed;
- `verdict` is `.verdict | strings` read with `jq -r`; `allow` and `pass` return 0; `deny` sets `LOOM_UNIT_QUEUE_DENY` to `.reason | strings` when it is non-empty, else the fallback; any other value, an empty answer, a non-zero exit or a timeout set the fallback.

Fallback text, one constant `LOOM_UNIT_QUEUE_FALLBACK`:

```text
this stage runs a unit queue and the unit check could not run (`loom hook unit-claim` is missing, failed, timed out or answered malformed output), so the spawn is refused. Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents, and every writing worker is a unit of the queue. Run `loom subagents watch --queue` and spawn each unit it names exactly as listed.
```

The rule sentence is the one `loom hook unit-claim` puts in its own denials (worker d), word for word. Nothing in this stage gives a Claude worker a spawn: developer, engineer and senior engineer workers stay leaves with no spawn tool, as at 62beb743c, and step 3 lets a lead engineer's own spawns through. The Rust command prints the admitted units in its own denial. When the command itself fails the shell cannot list them; the fallback names the watch, which prints the same lines.

### 2. `loom-hooks/spawn-guard.sh`

- After `source "$(dirname "$0")/_read_discipline.sh"`: `source "$(dirname "$0")/_unit_queue.sh"`. Unconditional: a missing file aborts the hook, as for the other sourced files; production installs it from `LOOM_HOOKS`, and the constants test refuses a sourced file with no row.
- Header comment: after item 4, add item "4c. Inside a daemon-run stage (the stage's unit queue exists, _unit_queue.sh), DENIES a spawn by the main agent that is no admitted unit, naming the units to spawn, and a spawn by a subagent that is no lead engineer; the claim is a rename in `loom hook unit-claim`. Explore, loom-logic-prober and loom-advisor pass."
- A new section after the line that builds `WARN_TEXT` from `WARN_REVIEWER` and before "--- 5. WORKER BRIEF HANDOFF":
  ```bash
  # --- 4c. UNIT QUEUE (header item 4c) ------------------------------------------
  # Last of the denials: a claimed unit always belongs to a call that goes ahead.
  loom_unit_queue_check "$INPUT_JSON" "$AGENT_TYPE_REQ" "$GATE_PASSED"
  if [[ -n "$LOOM_UNIT_QUEUE_DENY" ]]; then
  	loom_debug "DEBUG: BLOCKED spawn outside the stage's unit queue"
  	{
  		printf '⛔ BLOCKED: %s\n' "$LOOM_UNIT_QUEUE_DENY"
  		if [[ -n "$ADVISORY" ]]; then printf '%s\n' "$ADVISORY"; fi
  	} >&2
  	exit 2
  fi
  ```
The file stays near 315 lines. No `updatedInput`, no `permissionDecision` anywhere.

### 3. Registration

- `constants.rs`: `/// Unit-queue check sourced by \`spawn-guard.sh\` (never registered as a hook directly)` and `pub const HOOK_UNIT_QUEUE: &str = include_str!("../../../../loom-hooks/_unit_queue.sh");` beside `HOOK_SPAWN_POLICY`; the row `("_unit_queue.sh", HOOK_UNIT_QUEUE),` after `("_lifecycle.sh", HOOK_LIFECYCLE),` in `LOOM_HOOKS`.
- `hooks_tests.rs`: add `"_unit_queue.sh"` to the list in `assert_sourced_libraries_not_registered`.
- `run-all.sh`: `run_test "spawn-guard: a daemon-run stage spawns only admitted units" "$SCRIPT_DIR/spawn-guard-unit-queue.sh"` after the `spawn-guard-records-effort.sh` line.

### 4. The hand-installed subsets

Of the eleven Rust test files that copy `_spawn_policy.sh`, four install `spawn-guard.sh` (read at 3d7d3271f with `rg -c "HOOK_SPAWN_GUARD"`): `loom/tests/integration/hooks_spawn_guard.rs` (`setup_hook`, also used by `hooks_spawn_guard_gate.rs` and `hooks_spawn_guard_cases.rs`), `loom/tests/spawn_guard_model_contracts.rs`, `loom/tests/reviewer_brief_guard_contracts.rs`, `loom/tests/spawn_compaction_contracts.rs`. Add `("_lifecycle.sh", hooks::HOOK_LIFECYCLE)` and `("_unit_queue.sh", hooks::HOOK_UNIT_QUEUE)` to each list (use the import form the file uses). The other seven run `read-guard.sh` or `subagent-start.sh`, which do not source the new file: leave them. Run `rg -l "HOOK_SPAWN_GUARD" loom/tests` at the stage base and treat every file it prints that writes the guard to disk the same way; report any beyond these four.

In `spawn_guard_source_never_rewrites_a_call` add `("_unit_queue.sh", HOOK_UNIT_QUEUE)` to the list (import it as `HOOK_SPAWN_POLICY` is imported there). Change no assertion of any existing test.

### 5. The hook test `loom-hooks/tests/spawn-guard-unit-queue.sh`

`set -euo pipefail`; a physical temp dir (`pwd -P`) with an EXIT trap. Fixture: `$T/work/stages/01-s1.md` with frontmatter `id: s1` and `session: sess-1`; `$T/work/units/s1/queue.json` holding `{}`; a stub `$T/bin/loom` that appends `$*` to `$T/calls` and for `hook unit-claim` prints `$STUB_REPLY` and exits `$STUB_EXIT` (`sleep 9` when `STUB_EXIT=sleep`), exiting 0 with no output for anything else. A payload for the main agent: `{"tool_name":"Agent","session_id":"claude-1","transcript_path":"$T/claude-1.jsonl","tool_input":{"subagent_type":"loom-software-developer","model":"haiku","effort":"high","description":"u1: store","prompt":"Unit u1, attempt 1, stage s1. ..."}}`. Run the hook as the reviewer-model test does, with `env -i PATH HOME TMPDIR LOOM_BIN=$T/bin/loom LOOM_STAGE_ID=s1 LOOM_SESSION_ID=sess-1 LOOM_SESSION_TYPE=stage LOOM_WORK_DIR=$T/work LOOM_MAIN_AGENT_PID=$$`. Before the cases, source `_identity.sh` and `is_ancestor $$`; when it fails print `skip: the enforcement gate needs a visible process tree` and exit 0.

Cases, each named in its `fail` message:

1. reply `{"verdict":"allow","unit":"u1"}`: exit 0, `calls` holds `hook unit-claim`, stdout has no `updatedInput` or `permissionDecision`.
2. reply `{"verdict":"deny","reason":"unit u9 is not admitted\n- u1: ..."}`: exit 2, stderr starts with `⛔ BLOCKED: unit u9 is not admitted` and holds the `- u1:` line.
3. reply `{"verdict":"pass"}`: exit 0.
4. fails closed: `STUB_EXIT=1` with an allow reply, an empty reply, `not json`, `{"verdict":"maybe"}`, a reply of two lines, `STUB_EXIT=sleep` (the 5 s bound), and `LOOM_BIN` naming a missing file: each exit 2 with the fallback text on stderr.
5. does not apply (each: exit 0 and `calls` has no `unit-claim` line, with the stub set to deny): no queue file; `LOOM_SESSION_TYPE=contract`; the payload carries `"agent_type":"loom-lead-engineer"` (a lead's spawn of its own team, which works inside the lead's unit); the stage file names `session: sess-2`; `LOOM_MAIN_AGENT_PID` unset.
6. a symlink at `queue.json` (to `/dev/null`): the check applies (`calls` holds `unit-claim`).
7. exempt types: `Explore`, `loom-logic-prober`, `loom-advisor` with the stub set to deny: exit 0, no `unit-claim` call.
8. a worker's spawn is refused (the operator's rule: only the stage's main agent, or a lead engineer it spawned, creates Claude subagents). With the queue file present and the requested type `loom-software-developer`, a payload that carries `"agent_type"` with any value other than `loom-lead-engineer` (`loom-software-developer`, `loom-software-engineer`, `loom-senior-software-engineer`, `loom-code-reviewer`, `loom-advisor`, an unknown type): exit 2 (never 1), stderr starts with `⛔ BLOCKED:` and holds `Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents`, and `calls` has no `unit-claim` line. The same for a payload with no `agent_type` whose `transcript_path` is `$T/claude-1/subagents/agent-a1.jsonl`: the caller is known by its transcript alone, and the denial names it `subagent`.
9. an advisor's sweep passes: a payload with `"agent_type":"loom-advisor"` that spawns `Explore`, the stub set to deny: exit 0, no `unit-claim` call; the same payload with the caller `loom-software-developer`: exit 0, because the exempt types pass whoever asks.
10. an unrecognised payload is checked: no `agent_type` and a `transcript_path` that is neither the session's nor a subagent's, the stub set to deny: exit 2.

The agent definitions are the first line of defence for case 8 (no worker type lists the Agent tool), and a pin test holds them: add `loom/tests/agent_definitions_pins.rs` (a new integration test target, yours) with `worker_agent_types_have_no_spawn_tool`: the `tools:` line of `agents/loom-software-developer.md`, `agents/loom-software-engineer.md` and `agents/loom-senior-software-engineer.md` (read with `include_str!`) holds no `Agent` entry, and the one of `agents/loom-lead-engineer.md` holds one. It passes on the tree as it stands, so it is a pin in the stage's acceptance and no contract; it fails the day a worker type gains a spawn tool.

Case 5's first row is the acceptance "outside a daemon-run stage the guard behaves as today"; the existing tests `spawn-guard-reviewer-model.sh` and `hooks_spawn_guard` must pass unchanged.

### 6. Plan 3's held-unit arm goes (conditional)

At 92a48901c the arm is in the tree: a sourced hook file `loom-hooks/_unit_claims.sh` with a function `loom_held_unit_spawn`, called from `spawn-guard.sh` right after the `loom_native_lane_spawn` line (`# held unit (C4)`), with `HOOK_UNIT_CLAIMS` in `constants.rs`, rows in the hand-installed lists of five test files and `loom-hooks/tests/spawn-guard-held-unit.sh`. It refuses a spawn of a unit plan 3's stage-start check holds. After this stage a held entry has no token, so the queue check refuses it by construction (CU2). At the stage base:

1. `rg -n -F "_unit_claims.sh" .` and `rg -n -F "loom_held_unit_spawn" .` over the whole repository (a hook script is named in about fifteen places: `constants.rs`, the hook lists of the Rust tests, `run-all.sh`, hook tests, docs). Read every hit.
2. Delete the call of `loom_held_unit_spawn` and the `source` line of `_unit_claims.sh` in `spawn-guard.sh`, and the header item that describes them.
3. Delete `loom-hooks/_unit_claims.sh`; its `HOOK_*` constant and `LOOM_HOOKS` row in `constants.rs`; its rows in every hand-installed hook list of the Rust tests; its entry in any sourced-only list.
4. Add a test `the_held_unit_arm_is_retired` to `loom/src/fs/permissions/tests/hooks_tests.rs`: `RETIRED_HOOK_ASSETS` holds `_unit_claims.sh`, no row of `LOOM_HOOKS` names it, and the embedded hook assets hold no file of that name (the plan's acceptance names this test).
5. Add `"_unit_claims.sh",` to `RETIRED_HOOK_ASSETS` in `constants.rs` (at 62beb743c that list holds `commit-guard.sh`, `learning-validator.sh`, `_git-command.sh`): an install removes a retired asset, and a removed script otherwise stays on disk and keeps being sourced by an older installed guard. The test that refuses a name both retired and in `LOOM_HOOKS` (`constants_tests.rs`) checks it.
6. A hook test that only tests the held arm is deleted, with its `run_test` line; a test that tests other things keeps them. Name each deleted test in your report: the plan lists them under INTEGRITY.
7. Hits in docs or knowledge files are not yours: list them in your report with file and line for the doctrine and knowledge stages.

When the first search prints nothing, the arm changed after 92a48901c: stop this section and report what the stage base holds. `loom/tests/fixtures/plans/later-plan-units.md` names these files as fixture text: leave it.

## Check

```bash
bash loom-hooks/tests/spawn-guard-unit-queue.sh
bash loom-hooks/tests/spawn-guard-reviewer-model.sh
bash loom-hooks/tests/spawn-guard-records-effort.sh
bash loom-hooks/tests/spawn-guard-home-agent-tier.sh
cargo test --manifest-path loom/Cargo.toml --lib fs::permissions
rg -n -F "_unit_claims.sh" . && echo "only RETIRED_HOOK_ASSETS and docs may remain"
rg -n -F "loom_held_unit_spawn" .
cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard
cargo test --manifest-path loom/Cargo.toml --test spawn_guard_model_contracts
cargo test --manifest-path loom/Cargo.toml --test reviewer_brief_guard_contracts
cargo test --manifest-path loom/Cargo.toml --test spawn_compaction_contracts
bash -n loom-hooks/_unit_queue.sh loom-hooks/spawn-guard.sh loom-hooks/tests/spawn-guard-unit-queue.sh
```

When `shellcheck` is installed, run it on the three files too and report its findings.

## Traps

- `set -e` in the sourcing hook: every test inside a function is an `if` or `||`-guarded; `$(...)` that can fail ends in `|| x=""`.
- Never `return 1` from `loom_unit_queue_check`, and end no path of it on a failing test: exit 1 of the hook lets the spawn go ahead.
- `LOOM_STAGE_ID` leaks into plain shells; every condition sits behind `GATE_PASSED`.
- Never pipe a payload into a command that does not read stdin (SIGPIPE under `pipefail`); `unit-claim` reads it.
- The array under `set -u`: `"${LOOM_UNIT_QUEUE_EXEMPT_TYPES[@]}"` is non-empty, so bash 3.2 accepts it.

## Report

Files changed with line counts, every hit of the two searches of section 6 and what you did with it, each deleted test, each check and its result, every hand-installed test list you changed and any beyond the four, any statement here the tree contradicted, lines added and deleted outside tests.

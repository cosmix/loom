# G1: spawn guard resolves `Explore` to haiku

Agent: `loom-software-engineer`. First read `common.md` in this directory.

## Files owned

- `loom-hooks/_spawn_policy.sh`
- `loom-hooks/spawn-guard.sh`
- `loom/tests/integration/hooks_spawn_guard_gate.rs`
- `loom/tests/integration/hooks_spawn_guard_cases.rs`

## What exists

- `resolve_defined_tier` (`loom-hooks/_spawn_policy.sh:185`) resolves an agent type to a model:
  the agent's definition file first, then a built-in table (lines 211-217) with one arm,
  `Explore | claude-code-guide)`, that sets `RESOLVED_TIER="sonnet"` and
  `RESOLVE_SOURCE="table"`.
- `loom-hooks/spawn-guard.sh:154-159` writes the resolved tier into a typed spawn that passed
  no `model`. Lines 160-174 set `WARN_ESCALATION` when an explicit model ranks above the
  resolved tier (`tier_rank`: haiku 0, sonnet 1, opus 2, fable 3).
- The file header says "Bash 3.2 compatible": no `declare -A`, `${var,,}`, `mapfile`,
  `[[ -v ]]`, `|&`.

## Change

1. `_spawn_policy.sh`: split the arm. `Explore)` resolves to `haiku`; `claude-code-guide)`
   keeps `sonnet`. Both keep `RESOLVE_SOURCE="table"`. Update the comment above the table.
2. `spawn-guard.sh`, the escalation block: `Explore` spans haiku (locate) and sonnet (read
   behaviour), so an explicit model on `Explore` warns only when it ranks above sonnet. Every
   other agent type keeps today's comparison. Add a two-line comment that states this rule.
   An agent definition file for `Explore` (`.claude/agents/Explore.md`) still wins over the
   table, and the exemption applies only when the tier came from the table
   (`RESOLVE_SOURCE` is `table`).
3. `spawn-guard.sh:120`, the `TYPED_AGENTS` text: `Explore` becomes `Explore (haiku; sonnet to
   read behaviour)`. Leave `loom-software-engineer (sonnet, default)` word for word:
   `hooks_spawn_guard_cases.rs:103` pins it.
4. The wiring check of the stage matches the literal `Explore)` in `_spawn_policy.sh`: the
   split arm is written `Explore)` exactly (at base only `Explore | claude-code-guide)`
   exists).
5. `_spawn_policy.sh`, `loom_native_lane_refusal` (`:121-126`): after the
   `loom subagents start ...` line add the line
   `'Use --effort medium for a terra boilerplate unit; gpt-6.2-astra only on request.'`.
   The command line stays word for word: `loom/tests/integration/hooks_spawn_guard_codex.rs:5`
   pins it, and a second wiring check matches the new line literally. Run
   `cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard_codex`.

## Tests

`loom/tests/integration/hooks_spawn_guard_gate.rs`:

- `explore_without_definition_resolves_builtin_sonnet` (lines 138-155) becomes
  `explore_without_definition_resolves_builtin_haiku` and expects `haiku`.
- Add, with the same helpers (`setup_hook`, `gated_task`, `get_str`): `Explore` with
  `model: "sonnet"` yields no `escalation` text in `additionalContext`; `Explore` with
  `model: "opus"` yields `LOOM_HOOK_WARN:` and `escalation`; `claude-code-guide` with no model
  gets `sonnet`; an `Explore.md` definition with `model: haiku` in the fixture home plus
  `model: "sonnet"` in the spawn does warn (the exemption is for the table only).
  `explicit_model_escalation_only_warns_above_defined_tier`
  (`loom/tests/integration/hooks_spawn_guard_cases.rs:183`) shows how a test writes a
  definition file and reads the warning.
- Tests in this file that begin with `require_gate_visible!` skip where the gate cannot see the
  process; put the new cases in whichever of the two files lets them run in your session, and
  say which in your report. Each new test function stays under 50 lines (the maintainability
  ledger counts test functions too); both files are test files, exempt from the 400-line file
  cap. Never define a local git runner or set `user.email` in test code
  (`loom/tests/test_git_guard_contracts.rs`).
- The frozen `loom/tests/routing_guidance_contracts.rs` runs the hook with a cleared
  environment (PATH, HOME and the working directory only). The hook must keep working there:
  no new dependency on a `LOOM_*` variable or a repository root.

Run: `cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard`,
`cargo test --manifest-path loom/Cargo.toml --test spawn_guard_model_contracts`,
`bash -n loom-hooks/spawn-guard.sh && bash -n loom-hooks/_spawn_policy.sh`,
`bash loom-hooks/tests/spawn-guard-records-effort.sh`,
`bash loom-hooks/tests/spawn-guard-reviewer-brief.sh`.

## Report

Files changed, each command with its result, and which file holds the new cases.

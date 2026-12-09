# b1: subagent preamble and the sibling-read warning

Tier: `loom-software-engineer` (sonnet). You are a leaf worker: no subagents, no git, no
`loom stage` commands.

## Problem

1. Every typed subagent, `Explore` included, gets `loom-hooks/_subagent-preamble.txt` prepended by
   `loom-hooks/spawn-guard.sh:197-214`. Its first line says "The knowledge you need for this task
   is quoted in this brief - do not open doc/loom/knowledge/ unless the brief says a pull came
   back empty." Outside a stage no brief is quoted, and the file never names `loom map` or
   `loom knowledge context`. `Explore` receives no CLAUDE.md, so the preamble is the only loom
   guidance it has. Subagents whose prompt names the commands use them three to six times as
   often as those whose prompt does not.
2. The sibling-read warning (`loom-hooks/_read_ledger.sh:206-228`) tells the agent to run
   `loom map --outline <path>` itself. Across 680 firings agents did so 7 times. The large-file
   warning already inlines the outline (`loom-hooks/_read_discipline.sh:251-252`); the sibling
   warning should do the same.

## Part 1: preamble

Replace line 1 of `loom-hooks/_subagent-preamble.txt` with exactly:

```text
CLAUDE.md is already in your context; the rules below are the ones that bind you as a subagent. Knowledge quoted in this brief was selected for the task; for anything else ask loom (below) and never page doc/loom/knowledge/ file by file.
```

Insert after it, separated by one blank line from line 1 and from `SUBAGENT RESTRICTIONS`:

```text
FINDING CODE AND KNOWLEDGE - ASK LOOM BEFORE SEARCHING:
- Where a symbol is defined: `loom map --find-all <symbol>`. What a file holds, with line ranges: `loom map --outline <file>`. What calls or imports it: `loom map --impact <symbol|path>`.
- How something works, or a project convention: `loom knowledge context --query "<question>" --budget-tokens 1500`.
- `rg` is for literal text. Read the line ranges a lookup names, not the whole file.
- No Bash tool: these need a shell. Use Grep and Read, and name in your report any lookup you needed.
```

Every other line of the file stays byte-identical (`tests_doctrine_prefixes.rs:243-262` pins
lines of the verification block).

The first line is the guard's "already has it" key. Update every copy to the new line, byte for
byte:

- `PREAMBLE_LINE='...'` at `loom-hooks/spawn-guard.sh:76`
- `const PREAMBLE_LINE` at `loom/tests/integration/hooks_spawn_guard.rs:15`
- any shell test under `loom-hooks/tests/` that spells the line (`rg -lF 'already in your context' loom-hooks/tests`)

The coordinator preamble fence in `skills/loom-orchestration/SKILL.md:123` starts with the same
line; b3 owns that file and replaces it with the same text. Tell the orchestrator if you find
another copy.

`loom/src/fs/permissions/tests/hooks_tests.rs:165-172` extracts `PREAMBLE_LINE` from the guard
and compares it with the preamble's first line; it passes unedited once both match. Do not edit
that file (the other stage owns it).

`Explore` already reaches the preamble step (it is absent from the untyped case at
`spawn-guard.sh:127`). Add a case to `loom/tests/integration/hooks_spawn_guard_cases.rs` proving
an `Explore` spawn's rewritten prompt contains `loom map --find-all`.

## Part 2: sibling-read warning

In `_read_ledger.sh` (the message built near `:206-228`), when
`_loom_outline_covered_rows "$path"` (`_read_discipline.sh:158-166`, 2 s bound) returns rows,
the warning becomes:

```text
<path> (<n> lines) was requested whole by <who> (an attempt, not proof of delivery) and is unchanged since. Outline: <rows>
Read only the range you need with offset/limit.
```

`<who>` keeps today's wording (`agent <id>`, `the main agent`, `and N other agent(s)`). When no
rows come back, keep today's text unchanged. `read-guard.sh:9-11` says the shell gate and its
Rust twin change together: mirror the change in
`loom/src/hooks/guard/discipline/read_discipline/mod.rs` if the twin carries the sibling rule;
if it does not, say so in your report.

Tests that pin the current sibling text and must be updated to the new text:
`loom-hooks/tests/read-guard-sibling-receipts.sh:70`,
`loom/tests/integration/hooks_read_guard_repeat.rs:95,118`,
`loom/src/hooks/guard/discipline/read_discipline/tests.rs:253`. Change only the expected string;
report each edited assertion (expected integrity events). Add a shell test
`loom-hooks/tests/read-guard-sibling-outline.sh` for the rows branch and list it in
`loom-hooks/tests/run-all.sh` (new tests are added to its static list by hand,
`CONTRIBUTING.md:173`).

## Files you own

- `loom-hooks/_subagent-preamble.txt`, `loom-hooks/spawn-guard.sh`
- `loom-hooks/_read_ledger.sh`, `loom-hooks/_read_discipline.sh`
- `loom/src/hooks/guard/discipline/read_discipline/mod.rs`, `.../read_discipline/tests.rs`
- `loom/tests/integration/hooks_spawn_guard.rs`, `hooks_spawn_guard_cases.rs`,
  `hooks_spawn_guard_gate.rs`, `hooks_read_guard_repeat.rs`
- `loom-hooks/tests/read-guard-sibling-receipts.sh`, `read-guard-sibling-outline.sh`,
  `run-all.sh`, and any `loom-hooks/tests/spawn-guard-*.sh` that spells the first line

Read-only for you: `skills/**`, `CLAUDE.md.template`, `loom/src/fs/permissions/**`,
`loom/src/hooks/guard/tools/**`, the frozen contract files
`loom/tests/spawn_retrieval_contracts.rs` and `loom/tests/read_gate_outline_contracts.rs`.

## Traps

- The hook scripts are embedded with `include_str!` (`loom/src/fs/permissions/constants.rs`), so
  Rust tests see your edits only after a rebuild.
- `with_preamble()` at `hooks_spawn_guard.rs:62-67` pins the rewritten shape: the file with
  trailing newlines trimmed, a blank line, then the prompt. Keep the file's trailing newline
  count.
- Shell must stay portable to BSD userland (`LOOM_HOOK_TEST_BSD=1` runs exist): no GNU-only flags.
- A single shell test runs with `bash loom-hooks/tests/<name>.sh`; tests that wrap the Rust
  binary read `loom/target/debug/loom` and skip when it is missing.

## Acceptance

- The frozen contracts pass.
- `cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard` and
  `hooks_read_guard`, and `--lib hooks::guard::discipline::` pass.
- `bash loom-hooks/tests/read-guard-sibling-outline.sh` and
  `bash loom-hooks/tests/read-guard-sibling-receipts.sh` pass.

## Report

Files changed, every assertion you edited with file and line, whether the Rust twin carries the
sibling rule, anything unresolved. Record surprises with `loom memory note`.

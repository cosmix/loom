---
---

# Plan Yaml And Hooks

>

## Plan YAML Schema

Required fields per stage: `id`, `name`, `working_dir` ("." or subdir), `dependencies` (list), `acceptance` (list)

Optional: `description`, `parallel_group`, `setup`, `files`, `auto_merge`, `stage_type` ("standard"|"knowledge"|"integration-verify"|"knowledge-distill")

Only `version: 1` supported.

## Hook Conventions

- Location: `~/.claude/hooks/loom/`
- Naming: `<event>-<action>.sh` (e.g., `session-start.sh`, `post-tool-use.sh`)
- Source of truth is the repo: `loom-hooks/*.sh`, embedded into the binary by `include_str!` in `fs/permissions/constants.rs` and written out by `install.sh` / `loom repair`. Loom runs on other people's machines, so a hook defect is fixed in `loom-hooks/` (with its `loom-hooks/tests/` case) and shipped in a patch release. Never patch the installed copy under `~/.claude/hooks/loom/`: it is an artifact, it drifts from the embedded copy, and no one else receives the fix.

## Skill File Format

Directory: `skills/<skill-name>/SKILL.md`

Frontmatter fields: `name` (kebab-case, required), `description` (required; one inline scalar, never a `|`/`>` block, and the whole `description:` line at most 160 bytes because core-skill descriptions sit resident in every request; enforced over every `skills/loom-*/SKILL.md` by `no_skill_description_exceeds_the_resident_cost_cap` in `loom/src/skills/index_catalog.rs`; keywords go in `triggers`, description prose is not a trigger source), `triggers` (YAML array, highest priority), `trigger-keywords` (CSV string, fallback), `allowed-tools` (optional CSV).

Trigger priority: (1) triggers YAML array, (2) trigger-keywords CSV, (3) "TRIGGERS:"/"Trigger keywords:" in description text. Matching: phrase=2pts, word=1pt, threshold 2.0, max 5 per signal.

Body sections: Overview, When to Use, Instructions.

## Knowledge Files

Seven files: architecture, entry-points, patterns, conventions, mistakes, stack (aliases: deps, tech), concerns (aliases: debt, issues)

An entry states what is true and valid now: the rule, the fact, the fix to apply. It never narrates what an agent did, what was dropped, or what a session decided along the way; that history belongs to git and to the session, not to knowledge.

## Signal File Format

Signal files at .loom/work/signals/{session-id}.md use markdown with structured sections. Knowledge/merge/recovery signals have distinct formats. All share .loom/work/signals/ directory.

## Permission Mode YAML Values

`permission_mode` YAML values are kebab-case: `"auto"`, `"accept-edits"`, `"plan"`, `"default"`

## Plan YAML Schema: Acceptance Field

The `acceptance` field in stage definitions uses `Vec<AcceptanceCriterion>` (not `Vec<String>`).
Two forms in YAML:

- Simple: `- "cargo test"` (plain string)
- Extended: `- command: "loom --help"\n  stdout_contains: ["Usage:"]` (object with TruthCheck fields)

`has_any_goal_checks()` counts artifacts, wiring, wiring_tests, dead_code_check, regression_test and reachable (`models/stage/shared_fields.rs::declares_goal_checks`).
Validation requires: acceptance OR goal-backward checks for standard/integration-verify stages.

`StageDefinition` has no `truths`/`truth_checks` fields; strict deserialization rejects them. `before_stage`/`after_stage` remain supported and still use `TruthCheck`.

Plan deserialization is strict at every policy-bearing layer: the metadata root, `LoomConfig`, `StageDefinition`, and nested sandbox, filesystem, network, Linux, adjudication, code-review, truth-check, wiring-test, and dead-code structures use `deny_unknown_fields`. A typo or retired field must fail parsing with an actionable unknown-field error; it must never disappear before validation. In particular, top-level `truths` is rejected.

**`loom knowledge sync` (and anything that reaches `context::retrieve::resolve_roots` → `ContextStore::open` → a `refresh` write) can never sit in a worktree stage's acceptance list.** `ContextStore::open` (`context/store.rs::open`) resolves the context cache under `WorkDir::main_project_root().join(".loom/cache/context-v1")` — deliberately OUT of the worktree, through the `.loom/work` symlink, to the MAIN repository, so parallel stages share one cache instead of each growing an immediately-stale private copy. `sync`'s `refresh` step (`context/refresh.rs::short_revision`) then WRITES there via `ContextStore::save_catalog`, and both settings emitters strip `.loom` from `allow_write`, so that write always trips the sandbox from inside a worktree. `loom knowledge context` (retrieval) also opens the same store but is safe: its refresh failure downgrades to a warning and it builds the catalog in memory instead (`context/retrieve.rs::ResolvedRoots`), which is why the signal footer tells agents to run it directly. `loom knowledge check` was written specifically to be safe as an acceptance criterion by NEVER opening the context store at all — it resolves only the knowledge root and calls the pure, read-only `catalog::build` (the module doc of `commands/knowledge/check.rs`); do not "simplify" it back into `context::resolve()`.

## Hook Output Contract

Claude Code hooks communicate with the host process via stdin/stdout and exit codes.

**Exit codes:**

- `exit 0` — allow the operation to proceed (default, no output needed)
- `exit 2` — block the operation; stderr is shown to Claude as a `PreToolUse:` prefixed message
- Any other exit code — treated as an error (non-blocking, but logged)

**hookSpecificOutput (JSON response for warnings):**
To issue a warning without blocking, exit 0 and write one JSON object to stdout whose
`hookSpecificOutput` is an object naming the hook event and carrying the text in
`additionalContext`; Claude Code adds that text to the model's context. Example (a PreToolUse
hook; a PostToolUse or SessionStart hook names its own event):

```json
{
  "hookSpecificOutput": {
    "hookEventName": "PreToolUse",
    "additionalContext": "LOOM_HOOK_WARN: consider using rg instead of grep"
  }
}
```

`LOOM_HOOK_WARN:` is the prefix loom's hooks put on warning text (for example
`loom-hooks/_read_discipline.sh`, which builds this object with `jq`); it is a convention for the
reader, not a field Claude Code parses.

**PostToolUse stdin schema:**

```json
{
  "tool_name": "Bash",
  "tool_input": {"command": "...", ...},
  "tool_result": {"output": "...", "is_error": false, "exit_code": 0},
  "session_id": "...",
  "session_info": {...}
}
```

Some fields may use `tool_response` instead of `tool_result` depending on Claude Code version — always use `(.tool_result.x // .tool_response.x)` patterns in shell hooks.

**PreToolUse stdin schema:** `tool_name` and `tool_input` fields only (no result yet).

**Stop hook (session end):** receives `{"reason": "...", "exit_code": N}`. The Claude Stop hook is `loom-relay-stop.sh`; Codex has no PostToolUse hook.

## Verification v2 Conventions

- **Plans:** `version: 2` on new plans; every `standard` stage has contracts, one contract per behaviour, each with a
  `scenario` and the `rejects` wrong implementation; `harness` globs cover test-only files; `wiring` pins the entry
  module or uses `reachable`; `ratchet_files` lists every baseline or ledger file a stage could loosen (this repo:
  `loom/maintainability-baseline.txt`); integration-verify lists the full test command. Detail:
  [plan-lifecycle-and-fields](../architecture/plan-lifecycle-and-fields.md).
- **Adapter commands:** every `{test}` and `{file}` is shell-quoted through `testrun/command.rs`, regex-escaped where
  the runner's filter is a regex; a fixture is captured from a real run or carries a `PROVENANCE.md`.
- **New relay `RequestKind`:** one case in `loom-hooks/_relay_kinds.sh::relay_kind_at`, plus a
  `relay_kind_is_control` case when `is_control()` (pinned by `relay/kind_hook_parity_tests.rs`), and a
  `loom-hooks/tests/*.sh` test with its `run_test` line in the same change. A new control kind the relay guard
  should cover also goes in `loom-relay-guard`'s guarded list and its must-block cases. A new sourced helper
  needs its `LOOM_HOOKS` row, and a new registered hook moves the count pins in
  `fs/permissions/tests/hooks_tests.rs` (PreToolUse 40, PostToolUse 1, Stop 2).
- **Worker briefs for a wave:** shared declaration sites owned by one worker, at most about 30 files per worker, no
  `name` parameter on stage workers, `cargo fmt` by the main agent before the maintainability test. Detail:
  [verification-v2-delivery](../mistakes/verification-v2-delivery.md).
- **Pre-commit gate:** build, `cargo clippy --all-targets -D warnings`, `cargo fmt --check`,
  `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps`, full `cargo test`.

## Additive Schema Fields: Prefer `#[serde(default)]` Over Bespoke Migration

For a new additive stage field, `#[serde(default)]` carries existing plan files and in-flight
`.loom/work/stages/*.md` without a bespoke upgrade pass. This compatibility rule does not make removed or
misspelled plan fields permissive: strict plan structs still reject unknown fields. The shape used
for `implementers` and `subagent_timeout_secs`:

- Plan schema `StageDefinition` (`plan/schema/types.rs`) — `#[serde(default)]`; add
  `skip_serializing_if = "Option::is_none"` for `Option` fields so re-serialized plans stay clean.
- Runtime `Stage` (`models/stage/types.rs`) — `#[serde(default)]`, so a stage file written
  before the field existed still loads mid-run.
- Prefer a **closed enum over a string**: `Implementer` (`models/stage/implementers.rs`) derives
  `Default` + `#[serde(rename_all = "kebab-case")]`, so a typo is a parse ERROR (`unknown variant
'bogus-lane', expected 'claude' or 'codex'`), never a silent fallback. Pin `Display` to the serde
  spelling with a test (`plan/schema/tests/implementer_tests.rs`).
- Propagate along the existing chain — see [Adding New Plan Fields Checklist](../architecture.md):
  plan → canonical `Stage::from_definition` (`models/stage/methods.rs`) → signal
  `EmbeddedContext` (`orchestrator/signals/generate.rs`).

**Use a list for per-stage capabilities that can coexist.** `Implementers` is a
`#[serde(transparent)]` newtype over `Vec<Implementer>` that defaults to `[Claude]`.
Membership licenses each lane and routing is decided per unit. List order is informational.
Use `includes_codex()` to gate Codex safety doctrine. Plan validation rejects empty lists
and duplicate entries.

**Guard the default with the `implementer_defaults` pair** — copy these two tests verbatim in shape
for any new field (`loom/tests/integration/implementer_defaults.rs`):

1. `*_plan_yaml_without_field_*` — parse plan markdown whose YAML has NO such key; assert every
   stage gets the default.
2. `*_stage_file_without_field_*` — write `.loom/work/stages/*.md` frontmatter with no such key, call
   `load_stage()`, assert it loads and defaults.

Schema-only tests are not enough: they never touch the state files already on disk, which is exactly
where a non-defaulted field breaks a running plan.

## A Main-Agent Smoke Command Must Not Unset `LOOM_MAIN_AGENT_PID`

A Bash command that unsets `LOOM_MAIN_AGENT_PID` (`unset` or `env -u`) is blocked by `commit-filter`
(`isolation_bypass`, `hooks/guard/git/commit_filter/mod.rs`), whether the main agent or a subagent runs
it: that variable is the subagent-detection gate. This covers stage smoke and acceptance commands and
shell snippets prescribed in agent files, skills and briefs.
`tests/integration/helpers.rs::RELAY_ENV_VARS_TO_CLEAR` is a template for scratch-repo smoke tests; a
command copied from it drops that one variable (every other entry is safe to unset). `wiring_tests`
entries run by `loom check` are a different execution path and are unaffected.

## A Substantial Plan-Structure Change Bumps `version`

`loom.version` is checked in `plan/schema/validation/plan_rules.rs::push_plan_errors`; versions 1 and 2 are accepted (`matches!(metadata.loom.version, 1 | 2)`). Operator rule: a substantial change to the structure of a loom plan (new verification sections, changed stage shape) ships as the next plan version, with the version check, the plan-writer skill template and the parser changed together. Additive optional fields that leave every existing plan's meaning unchanged follow the `#[serde(default)]` convention above and do not need a bump.

## Acceptance Lines Run Under sh -c

A plan acceptance string runs as `sh -c <line>` (`loom/src/verify/criteria/confine.rs::SHELL`). On Linux `/bin/sh` is dash, so a bash script (`#!/usr/bin/env bash`, `[[`, `pipefail`, every `loom-hooks/tests/*.sh`) run as `sh <script>` exits 127 or takes a false branch. Invoke such a script with `bash`, and for hook changes run the suite the way CI does: `bash loom-hooks/tests/run-all.sh` (it scrubs the session's `LOOM_*` variables), `LOOM_HOOK_TEST_BSD=1 bash loom-hooks/tests/run-all.sh`, and `bash scripts/check-hook-syntax.sh`. A plan-level `!` negation works under dash.

## A Stage That Owns Files Outside One Package Is Rooted at the Repository Top

For work across packages, set `working_dir: "."`, use repository-relative paths in `files`, `contracts` and unit `owns`, and run a package criterion from the root with the tool's own path flag (`cargo test --manifest-path loom/Cargo.toml`, `bun --cwd web test`, `go -C server test ./...`). A unit `owns` entry is read from the stage `working_dir`, so it may climb out with `..` (`../web/x.json` under `working_dir: loom`) when the stage's `files:` covers the same repository path; an entry that leaves the repository is an error (`loom/src/plan/schema/validation/v2_units.rs`, `inside_files`).

## The Maintainability Ledger Criterion Is the Plain Test

`loom/maintainability-baseline.txt` is exact in both directions (`loom/tests/maintainability/baseline.rs`, `validate`), and the pre-commit hook lowers stale or shrunk rows at commit (`LOOM_LEDGER_TIGHTEN=1`), so no stage owns the ledger and a plan carries no growth-only criterion. Every stage that touches ledgered code lists `cargo test --test maintainability` with its plain exit status; `! cargo test --test maintainability 2>&1 | rg -q "..."` raises the `NegatedSearch` warning and fails `--strict`. Two stages with no dependency between them cannot both list the ledger in `files:`; `loom plan verify` warns on the overlap. Mechanism and rules: [git-and-build-workflow](git-and-build-workflow.md#the-maintainability-ledger-the-commit-hook-lowers-rows-nothing-raises-them).

## A Logic-Risk Stage Carries an `INVARIANTS:` Line

A plan stage that changes a logic-risk area (list in `skills/loom-orchestration/references/logic-probe.md`)
writes `INVARIANTS:` in its description, followed by the properties the change must preserve, one per
sentence. The orchestrator passes the line to `loom-logic-prober` and to every reviewer; a supplied
invariant is what makes the probe effective. Rule and template: `skills/loom-plan-writer/SKILL.md` and
`references/plan-template.md`. An integration-verify description says "logic prober" and does not spell
the agent type: the description is pasted into every reviewer brief, and the brief carrying the probe
report must not name that type.

## A Unit Above the Floor Lanes States Why

`loom plan verify` warns (`plan/schema/validation/v2_units_warn.rs`, so `--strict` fails) when a unit on a lane above the floor (floor: `haiku`, `codex luna`, `codex terra`, `agy helium`) has a blank `why` or facts that say `settled: true` with `risk: none`, when `codex luna` lacks `mechanical: true`, and when `codex astra` has a blank `why` (astra is exempt from the two floor warnings). `why` states the open decision, the cross-module invariant, or the concurrency or security risk.

## Goal-Backward Checks the Source Graph Cannot Satisfy

A `reachable` check fails when the only call is written through a `pub use` re-export or a full path the graph leaves unresolved: import the function and call it by bare name. A `wiring` check on a test-only contract module can never pass, since it has no consumer.

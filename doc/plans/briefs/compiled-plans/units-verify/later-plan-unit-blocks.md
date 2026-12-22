Read `doc/plans/briefs/compiled-plans/common.md` in full before this file.

# The unit blocks of the fixture `loom/tests/fixtures/plans/later-plan-units.md`

Stage `units-verify`, worker `w3-tier-tests`, decision V5. The two later plans of the program carry their units as commented YAML behind a marker; before each runs, the marker is removed. The fixture is a version 2 plan text that holds six of those unit blocks with the marker removed, so the contract `later-plan-unit-blocks-verify` proves the form those plans use passes the unit rules this stage builds.

The blocks below are copied from the two plans as they stand at d1f0d20c6, with three changes made for a fixture that stands alone: `after` lists are reduced to units the fixture holds; each `brief` value is written with a placeholder for the plan's brief directory, which you replace as the table says; long `owns` lists are whole, as the plans hold them.

| Placeholder | Replace with |
| --- | --- |
| `<P4>` | the directory name `native-units-and-admission` |
| `<P5>` | the directory name `rebuild-cleanup` |

## What the fixture holds

A plan titled "Later plan units", with the line `Implements: none` under the title, and a YAML block of `version: 2` with four stages:

1. `admission`: `stage_type: standard`, `working_dir: "."`, `implementers: ["codex", "claude"]`, `files:` covering every `owns` entry of its three units, `acceptance: ["true"]`, one contract (any id, file `loom/tests/later_plan_units_stub.rs`, a scenario and a rejects line), a summary, and the units of the first block below.
2. `cleanup-doctrine`: `stage_type: standard`, `working_dir: "."`, `implementers: ["codex", "agy", "claude"]`, `dependencies: ["admission"]`, `files:` covering every `owns` entry of its three units, `acceptance: ["true"]`, one contract, a summary, and the units of the second block.
3. `integration-verify`, depending on `cleanup-doctrine`, with a whole-suite acceptance command the adapter of its runner recognises.
4. `knowledge-distill`, depending on `integration-verify`.

Take the bookend stages from the plan template of the plan-writer skill as it stands at the stage base. The fixture must draw no error and no structural warning from `verify_text` called with no repository root; if a rule outside the unit rules warns on it (a missing before or after check, a summary), add what that rule asks for to the fixture and change nothing in the unit blocks.

## Block 1: three units of plan 4 (stage `admission` of the fixture)

```yaml
units:
  - id: p1-pressure
    owns: ["loom/src/quota/pressure.rs", "loom/src/quota/pressure_tests.rs"]
    brief: "doc/plans/briefs/<P4>/admission/p1-pressure.md"
    lane: "codex terra"
    facts: {settled: true, mechanical: false, risk: "none"}
    check:
      - "cargo test --manifest-path loom/Cargo.toml --lib quota::pressure"
  - id: b-guard-shell
    owns: ["loom-hooks/_unit_queue.sh", "loom-hooks/spawn-guard.sh", "loom-hooks/tests/spawn-guard-unit-queue.sh", "loom-hooks/tests/run-all.sh", "loom/src/fs/permissions/constants.rs", "loom/src/fs/permissions/tests/hooks_tests.rs", "loom/tests/integration/hooks_spawn_guard.rs", "loom/tests/integration/hooks_spawn_guard_gate.rs", "loom/tests/spawn_guard_model_contracts.rs", "loom/tests/reviewer_brief_guard_contracts.rs", "loom/tests/spawn_compaction_contracts.rs", "loom-hooks/_unit_claims.sh", "loom-hooks/tests/spawn-guard-held-unit.sh", "loom/src/assets/tests/hooks.rs", "loom/tests/agent_definitions_pins.rs"]
    brief: "doc/plans/briefs/<P4>/claude-units/b-guard-shell.md"
    lane: "opus"
    facts: {settled: true, mechanical: false, risk: "security"}
    check:
      - "bash loom-hooks/tests/spawn-guard-unit-queue.sh"
      - "bash loom-hooks/tests/spawn-guard-reviewer-model.sh"
    why: "a guard that must fail closed inside a daemon-run stage and change nothing outside one, sourced under set -euo pipefail into a hook whose exit code decides a spawn"
  - id: d1-admission-delete
    owns: ["loom/src/native_worker/admission.rs", "loom/src/native_worker/admission_chain.rs", "loom/src/native_worker/admission_control.rs", "loom/src/native_worker/admission_tests.rs", "loom/src/native_worker/ingress_contract_tests.rs", "loom/src/native_worker/provider_contract_tests.rs", "loom/src/native_worker/chain_contract_tests.rs", "loom/src/native_worker/mod.rs", "loom/src/native_worker/admission_held_tests.rs"]
    brief: "doc/plans/briefs/<P4>/native-lane/d1-admission-delete.md"
    lane: "codex terra"
    facts: {settled: true, mechanical: false, risk: "none"}
    check:
      - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::unit_admission_contract_tests"
      - "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::control_subagents"
```

## Block 2: three units of plan 5 (stage `cleanup-doctrine` of the fixture)

```yaml
units:
  - id: template
    owns:
      - "CLAUDE.md.template"
      - "AGENTS.md.template"
      - "loom-hooks/_subagent-preamble.txt"
      - "doc/evidence/execution-rebuild/cleanup/template.md"
    brief: "doc/plans/briefs/<P5>/cleanup-doctrine/template.md"
    lane: "agy neon"
    facts: { settled: false, mechanical: false, risk: none }
    check:
      - 'test "$(wc -c < CLAUDE.md.template)" -lt "$(git cat-file -s HEAD:CLAUDE.md.template)"'
    why: "sentences of four earlier plans are placed by what each tells a session to do"
  - id: orchestration-skill
    owns:
      - "skills/loom-orchestration/**"
      - "doc/evidence/execution-rebuild/cleanup/orchestration-skill.md"
    brief: "doc/plans/briefs/<P5>/cleanup-doctrine/orchestration-skill.md"
    lane: "codex sol"
    facts: { settled: false, mechanical: false, risk: none }
    check:
      - 'web/node_modules/.bin/markdownlint-cli2 "skills/loom-orchestration/**/*.md"'
    why: "deciding which sentence a session still acts on is reading behaviour"
  - id: ceilings
    owns:
      - "loom/src/orchestrator/signals/tests_size.rs"
      - "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"
      - "loom/src/orchestrator/signals/tests_doctrine_commands.rs"
      - "doc/evidence/execution-rebuild/cleanup/start-sizes.txt"
      - "doc/evidence/execution-rebuild/cleanup/ceilings.md"
    brief: "doc/plans/briefs/<P5>/cleanup-doctrine/ceilings.md"
    after: ["template", "orchestration-skill"]
    lane: "agy helium"
    check:
      - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
        timeout_secs: 1800
```

## What the blocks exercise

A flow map and a block map for `facts`, with `risk` quoted and bare; `check` as strings, as a string holding a command substitution, and as a map with a timeout; a unit with no `facts` and one with no `check` key omitted elsewhere; `after` naming two units; native lanes in stages that license their providers; three lanes above the floor (`opus`, `agy neon`, `codex sol`), each with a `why` and a fact that allows it; a glob beside files in `owns`; an `owns` entry that does not exist at the base.

The two stages lie on one dependency path, and no entry of one overlaps an entry of the other. Keep it so: the ownership rule is proved by its own tests and contract.

## Report back

The fixture as written, and any rule that refused a block as it stands here: that is a defect of the rule or of this file, and the plan's main agent decides which.

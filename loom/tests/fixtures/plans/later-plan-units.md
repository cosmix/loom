# Later plan units

Implements: none

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Knowledge bootstrap"
      summary: "Re-verifies the knowledge topics the later stages are briefed from."
      stage_type: knowledge
      working_dir: "."
      dependencies: []
      description: "Re-verify the knowledge topics the later stages are briefed from."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"

    - id: admission
      name: "Admission"
      summary: "Exercises the unit blocks taken from plan 4."
      stage_type: standard
      working_dir: "."
      implementers: ["codex", "claude"]
      dependencies: ["knowledge-bootstrap"]
      description: "Apply the admission and guard unit blocks."
      files:
        - "loom/src/quota/**"
        - "loom/src/fs/permissions/**"
        - "loom/src/assets/tests/**"
        - "loom/src/native_worker/**"
        - "loom/tests/integration/hooks_spawn_guard.rs"
        - "loom/tests/integration/hooks_spawn_guard_gate.rs"
        - "loom/tests/spawn_guard_model_contracts.rs"
        - "loom/tests/reviewer_brief_guard_contracts.rs"
        - "loom/tests/spawn_compaction_contracts.rs"
        - "loom/tests/agent_definitions_pins.rs"
        - "loom/tests/later_plan_units_stub.rs"
        - "loom-hooks/_unit_queue.sh"
        - "loom-hooks/spawn-guard.sh"
        - "loom-hooks/_unit_claims.sh"
        - "loom-hooks/tests/**"
      contracts:
        - id: admission-unit-blocks-stub
          file: "loom/tests/later_plan_units_stub.rs"
          test: "admission_stub"
          runner: cargo-test
          scenario: "the admission unit blocks verify cleanly"
          rejects: "a rule that rejects a valid plan 4 unit block"
      acceptance:
        - "true"
      units:
        - id: p1-pressure
          owns: ["loom/src/quota/pressure.rs", "loom/src/quota/pressure_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/admission/p1-pressure.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib quota::pressure"
        - id: b-guard-shell
          owns: ["loom-hooks/_unit_queue.sh", "loom-hooks/spawn-guard.sh", "loom-hooks/tests/spawn-guard-unit-queue.sh", "loom-hooks/tests/run-all.sh", "loom/src/fs/permissions/constants.rs", "loom/src/fs/permissions/tests/hooks_tests.rs", "loom/tests/integration/hooks_spawn_guard.rs", "loom/tests/integration/hooks_spawn_guard_gate.rs", "loom/tests/spawn_guard_model_contracts.rs", "loom/tests/reviewer_brief_guard_contracts.rs", "loom/tests/spawn_compaction_contracts.rs", "loom-hooks/_unit_claims.sh", "loom-hooks/tests/spawn-guard-held-unit.sh", "loom/src/assets/tests/hooks.rs", "loom/tests/agent_definitions_pins.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/b-guard-shell.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "security"}
          check:
            - "bash loom-hooks/tests/spawn-guard-unit-queue.sh"
            - "bash loom-hooks/tests/spawn-guard-reviewer-model.sh"
          why: "a guard that must fail closed inside a daemon-run stage and change nothing outside one, sourced under set -euo pipefail into a hook whose exit code decides a spawn"
        - id: d1-admission-delete
          owns: ["loom/src/native_worker/admission.rs", "loom/src/native_worker/admission_chain.rs", "loom/src/native_worker/admission_control.rs", "loom/src/native_worker/admission_tests.rs", "loom/src/native_worker/ingress_contract_tests.rs", "loom/src/native_worker/provider_contract_tests.rs", "loom/src/native_worker/chain_contract_tests.rs", "loom/src/native_worker/mod.rs", "loom/src/native_worker/admission_held_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-lane/d1-admission-delete.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::unit_admission_contract_tests"
            - "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::control_subagents"

    - id: cleanup-doctrine
      name: "Cleanup doctrine"
      summary: "Exercises the unit blocks taken from plan 5."
      stage_type: standard
      working_dir: "."
      implementers: ["codex", "agy", "claude"]
      dependencies: ["admission"]
      description: "Apply the doctrine cleanup unit blocks."
      files:
        - "CLAUDE.md.template"
        - "AGENTS.md.template"
        - "loom-hooks/_subagent-preamble.txt"
        - "skills/loom-orchestration/**"
        - "loom/src/orchestrator/signals/**"
        - "doc/evidence/execution-rebuild/cleanup/**"
        - "loom/tests/cleanup_doctrine_stub.rs"
      contracts:
        - id: cleanup-doctrine-unit-blocks-stub
          file: "loom/tests/cleanup_doctrine_stub.rs"
          test: "cleanup_doctrine_stub"
          runner: cargo-test
          scenario: "the cleanup doctrine unit blocks verify cleanly"
          rejects: "a rule that rejects a valid plan 5 unit block"
      acceptance:
        - "true"
      units:
        - id: template
          owns:
            - "CLAUDE.md.template"
            - "AGENTS.md.template"
            - "loom-hooks/_subagent-preamble.txt"
            - "doc/evidence/execution-rebuild/cleanup/template.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/template.md"
          lane: "agy neon"
          facts: { settled: false, mechanical: false, risk: none }
          check:
            - 'test "$(wc -c < CLAUDE.md.template)" -lt "$(git cat-file -s HEAD:CLAUDE.md.template)"'
          why: "sentences of four earlier plans are placed by what each tells a session to do"
        - id: orchestration-skill
          owns:
            - "skills/loom-orchestration/**"
            - "doc/evidence/execution-rebuild/cleanup/orchestration-skill.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/orchestration-skill.md"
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
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/ceilings.md"
          after: ["template", "orchestration-skill"]
          lane: "agy helium"
          check:
            - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
              timeout_secs: 1800

    - id: integration-verify
      name: "Integration verification"
      summary: "Runs the whole suite on the merged tree."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["cleanup-doctrine"]
      description: "Verify the merged tree."
      acceptance:
        - "cargo test --manifest-path loom/Cargo.toml --all-targets"

    - id: knowledge-distill
      name: "Knowledge distillation"
      summary: "Curates what the stages recorded into knowledge."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: "Curate the stage memories into knowledge."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
```

<!-- END loom METADATA -->

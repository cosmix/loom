# Model Routing Followups

> Unmeasured routing defaults, open review suggestions, recurring-slip proposals

## Routing Defaults Not Yet Measured

- No turn has run at effort low, so no default uses it.
- Sonnet at medium has thin evidence for behaviour reads.
- The seven-day usage check of the routing change is owed: compare `loom usage` model and effort
  shares with the pre-change split (about half of weighted Claude tokens on opus and fable, most
  sonnet tokens at effort high, haiku under 1% of coding and scouting).
- A verdict recorded by hand without a judge session stores the model configured for the
  dispute's slot at record time; every judged verdict stores the launched model.

## Rejected Routing Options

A Codex pass inside integration-verify and a `loom plan verify` model-tier lint were considered
and not built. Revisit the lint if plans keep allocating sonnet to settled work.

## Open Review Suggestions From Model Routing

- The `_spawn_policy.sh:27` reviewer warning and `signals/v2_section_review.rs:54` name only
  `models.code_reviewer_model`; a standard stage's first round reads
  `models.standard_code_reviewer_model` first. The signal text is pinned by
  `v2_section_tests.rs:197`.
- `commands/hook/reviewer_model.rs` treats a stage file it cannot load as non-standard without
  logging, so a configured standard reviewer is skipped silently.
- `loom-hooks/spawn-guard.sh`: the escalation text for a table-resolved `Explore` reports
  "defined tier: sonnet" while an omitted model resolves to haiku ("allowed up to sonnet" fits),
  and `TYPED_AGENTS` labels `loom-software-engineer` "(sonnet, default)" although the developer
  is the default for settled briefs.
- `signals/format/codex.rs` single-lane intro and scope bullet name luna and omit astra.
- The medium-effort trigger reads "boilerplate or scaffolding" in `codex_native.rs` and
  "boilerplate and/or wiring" in the template and plan-writer.
- `git/merge/index_conflict.rs`: `diff-tree --name-only` runs without `-z`, so a quoted path
  leaves the conflict to a resolver (safe); a persistent knowledge-root mismatch repeats about six
  git subprocesses each daemon tick until a resolver is admitted; an index-only conflict is
  resolved twice per daemon landing (the precheck, then `merge_stage`).
- `adjudication/record.rs`: a corrupt record for the judge's session fails verdict recording;
  treating it as "no launch model" would fall back to the slot model.
- `commands/stage/merge_resolver.rs` teardown proof duplicates
  `resolver_stop.rs::teardown_proves_gone` without the timed confirmation, so a slow-dying
  resolver keeps its attempt (safe).
- `fs/work_dir/config_sections/routing.rs` re-imports `super::resolve_*_from` inside three
  functions so the `reachable` source-graph edges resolve; no comment states the reason.
- `tests/integration/hooks_spawn_guard_gate.rs` writes the `Explore` agent definition to the cwd
  only; no case covers the `HOME` definition path.

## Proposals for Slips That Recurred in Model Routing

Each already has a mistakes entry; prose has not stopped it.

- **Contract mod line.** The contract signal says "No scaffold edits" while freeze refuses until
  the parent declares the `#[cfg(test)] mod`. Proposal: the signal lists the missing `mod`
  declarations, or freeze accepts them as scaffold edits.
- **Contract test names.** `freeze` refuses a bare function name for a lib-crate test and keeps no
  `--test` flags. Proposal: freeze resolves a unique bare name, or prints the full module path.
- **Final re-review recorded as scoped.** A brief naming "files changed since round N" makes the
  reviewer echo `scope:`. Proposal: the review harvest warns when a scoped round follows a full one
  with no unit still out.
- **Pinned values after a default change.** Tests assert launched model and effort pairs without
  naming the key. Proposal: a brief for a default change names `rg` for the old value pair across
  `loom/src` and `loom/tests`, and the plan writer's risk checklist asks for it.
- **New spawning tests.** A test that spawns loom or a child process trips `binary_spawn_guard` or
  `stand_in_signal_guard` only in the full suite
  ([proposal](code-quality-and-hook-debt.md#the-binary-spawn-guard-runs-only-in-integration-verify));
  the check should cover `stand_in_signal_guard` too.
- **Load-sensitive web waits.** `findByRole` at its 1 s default fails under the full vitest run.
  Proposal: set `asyncUtilTimeout` in the web test setup, below vitest's 5 s test timeout.

## Loom Does Not Build Without Default Features

`verify/impact_tests/reach/vouch.rs:10` imports `context::extract::rust`, which
`context/extract/mod.rs:64` gates behind the `source-graph` feature. A crate depending on loom by
path keeps default features.

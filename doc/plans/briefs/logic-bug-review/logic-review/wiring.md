# Worker `wiring`: orchestration doctrine, plan-writer, signal, spawn guard, usage

Read `doc/plans/briefs/logic-bug-review/logic-review/common.md` first, then the plan's `#### Pinned text` section (`rg -n '^#### Pinned text' doc/plans/PLAN-logic-bug-review.md`, read that range). You own exactly these files:

- `skills/loom-orchestration/SKILL.md`
- `skills/loom-orchestration/references/logic-probe.md` (new)
- `skills/loom-plan-writer/SKILL.md`
- `skills/loom-plan-writer/references/bookend-stages.md`
- `skills/loom-plan-writer/references/plan-template.md`
- `skills/loom-plan-writer/references/v2-contracts.md`
- `loom-hooks/spawn-guard.sh`
- `loom/src/orchestrator/signals/v2_section_review.rs`
- `loom/src/orchestrator/signals/tests_size.rs`
- `loom/src/commands/usage/sections/agents.rs`, `agents_tests.rs`
- `loom/src/commands/usage/sections/lifecycle_orientation.rs`, `lifecycle_tests.rs`
- `loom/src/assets/mod.rs`
- existing tests in `loom/src/orchestrator/signals/` and `loom/src/commands/usage/sections/` that your edits break (never `logic_review_contract_tests.rs`, which is frozen)
- `loom/tests/integration/install_assets.rs`

Never edit `CLAUDE.md.template` (no row is added there; see the plan's Decisions) or points 1-5 of `## Rule 7 — Model allocation` in the orchestration skill (`BLOCK_B`, pinned byte for byte).

## 1. Signal: `loom/src/orchestrator/signals/v2_section_review.rs`

Add `const LOGIC_PROBE_BULLET: &str` beside `REVIEW_ORDER`, holding the plan's pinned signal bullet (one rendered line, ending in `\n`; use `\` line continuations as the neighbouring strings do). In `append_review_gate`, interpolate it into the existing `format!` as a named argument `{probe}` placed right after the first bullet (`- Spawn a \`loom-code-reviewer\` BY AGENT TYPE ...`), with `probe = LOGIC_PROBE_BULLET` beside `id = stage.id`. The function is 41 lines against the 50-line limit (`loom/tests/maintainability/scanner.rs`); it may grow by at most two lines. Do not touch `REVIEW_ORDER`. No test pins the bullet list or its count. If a signal size test in `signals/` fails, shorten the bullet's wording without dropping a pinned substring (`spawn ONE \`loom-logic-prober\` BY AGENT TYPE`, `` `INVARIANTS:` ``, `` `## Probe Report` ``, `first review round`, `never on a re-review`); raise no ceiling for it.

## 2. `skills/loom-orchestration/SKILL.md`, its new reference, and the size ceiling

- `**The review loop**`: add the plan's pinned item `0.` before item 1, and append the pinned step-2 sentence to item 2. Nothing else in this file changes, and nothing in `## Rule 7 — Model allocation`.
- `skills/loom-orchestration/references/logic-probe.md` (new, under 120 lines, `# Logic probe` title): the contents the plan's `#### Pinned text` lists, in that order, with the two bash blocks copied byte for byte and the restore rules and failure rule as prose. It is installed with the skill (`loom_skill_files` walks every file under `skills/loom-*`).
- `loom/src/orchestrator/signals/tests_size.rs`: set `ORCHESTRATION_SKILL_MAX_BYTES` to the skill's new byte size exactly (`wc -c < skills/loom-orchestration/SKILL.md`), at most 23,400 (an acceptance check enforces that bound), and amend its doc comment: the ceiling still equals the actual size; the model-allocation plan and the logic-bug-review plan (review-loop step 0) authorized the raises. Leave `CLAUDE_MD_TEMPLATE_MAX_BYTES` alone. Report the new value in your final message.

## 3. `skills/loom-plan-writer/SKILL.md` and references

- `SKILL.md` Section 4, the paragraph `**Stage descriptions carry decomposable detail:**`: add that a stage changing a logic-risk area carries an `INVARIANTS:` line naming the properties the change must preserve; the orchestrator passes it to the prober and every reviewer, and a supplied invariant is what makes the prober effective. Keep the addition to two sentences.
- `references/plan-template.md`: in the integration-verify `description: |` block, add a line before `BUILD & TEST`: `LOGIC PROBE: before loom check and the reviewers, one loom-logic-prober over the plan's changed files in logic-risk areas (review-loop step 0); its ## Probe Report goes into exactly one first-round reviewer brief, the reviewer covering those files.` Keep the YAML valid and the indentation of its neighbours: `planning_guidance_contracts.rs` (`template_skeleton_carries_implements_and_verifies`) runs `loom plan verify` on this block.
- `references/bookend-stages.md`: the integration-verify section is a bullet list after "must:", not description text. Add a bullet after `- **Build & test**`: `- **Logic probe** — before the code review, one \`loom-logic-prober\` over the plan's changed files in logic-risk areas, per the orchestration skill's review-loop step 0; its \`## Probe Report\` goes into exactly one first-round reviewer brief, the reviewer covering those files.` Keep the existing words `performance` and `build/test/sandbox`, and do not write `test coverage` in that file (`tests_doctrine_v2.rs` checks all three).
- `references/v2-contracts.md` Section 2, the risk checklist: add area 8, **Check-then-use and rule scope**, in the same form as areas 1-7 (what applies, what to reject, an *Escaped:* example). Reject the implementation that validates one copy or form of a resource and acts on another, or applies a rule written for one case to a sibling case. The section's lead says every area cites a defect that escaped loom's own verification, so use this loom defect: *Escaped:* recording validated an adjudication verdict's final plan while the apply validated the plan after each patch, so a delete-then-insert verdict on a one-contract stage passed recording and wedged the apply on its empty intermediate plan (`doc/loom/knowledge/mistakes/contract-autonomy-delivery.md`). No file states the number of areas; there is no count to update.

## 4. `loom-hooks/spawn-guard.sh`

In `TYPED_AGENTS` (anchor by the variable name), insert ` / loom-logic-prober (opus, scratch probes)` right after `loom-code-reviewer`, so the value contains `loom-code-reviewer / loom-logic-prober (opus, scratch probes)`. Nothing else: the guard fills the model from the installed agent's frontmatter (`resolve_defined_tier`, `loom-hooks/_spawn_policy.sh`), and the reviewer-brief append stays reviewer-only. Run `bash -n loom-hooks/spawn-guard.sh`.

## 5. `loom usage` agent registries

- `loom/src/commands/usage/sections/agents.rs`: add `"loom-logic-prober"` to `KNOWN_AGENT_TYPES` (bump the array length).
- `loom/src/commands/usage/sections/lifecycle_orientation.rs`: add `"loom-logic-prober"` to `READ_ONLY_TYPES` and rewrite its doc comment, which says these types' "last act is a recorded verdict" (wrong for the prober): "Subagent types that never edit, commit or spawn, so they have no orientation end to measure."
- Tests: in `agents_tests.rs`, a transcript with no joined type whose first prompt names `loom-logic-prober` infers that type, and one whose first prompt names both `loom-code-reviewer` and `loom-logic-prober` infers `unknown` (the existing ambiguity rule; this is why reviewer briefs never name the prober's type). In `lifecycle_tests.rs`, mirroring the existing read-only case, a transcript with `agent_type = Some("loom-logic-prober")` is counted in `skipped_read_only`.

## 6. Embed and install tests: `loom/src/assets/mod.rs`, `loom/tests/integration/install_assets.rs`

In the test `codex_and_claude_tables_include_required_files`, add `assert!(has_key(CLAUDE_AGENTS, "loom-logic-prober.md"));` beside the `loom-software-engineer.md` assertion. `loom install-assets` writes `CLAUDE_AGENTS` to `~/.claude/agents/`; this proves the binary ships the prober. In `loom/tests/integration/install_assets.rs`, add `claude_dir.join("agents/loom-logic-prober.md")` to the installed-asset list in `assert_claude_tree` beside `agents/loom-code-reviewer.md`: this proves `loom install-assets` writes it into a scratch home.

## Verification

`cargo fmt --manifest-path loom/Cargo.toml`, then `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::`, `cargo test --manifest-path loom/Cargo.toml --lib commands::usage::`, `cargo test --manifest-path loom/Cargo.toml --lib assets::`, `cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts`, `cargo test --manifest-path loom/Cargo.toml --test integration install_assets`, `bash -n loom-hooks/spawn-guard.sh`, `cargo build --manifest-path loom/Cargo.toml --bin loom` then each `loom-hooks/tests/spawn-guard-*.sh` with `LOOM_HOOK_TEST_REQUIRE_BINARY=1`, and `web/node_modules/.bin/markdownlint-cli2` over your six markdown files. The doctrine worker writes `agents/loom-logic-prober.md` in parallel; until it exists the frozen `prober-has-no-edit-tools` contract fails at run time, which is expected and does not block compiling. Report each result.

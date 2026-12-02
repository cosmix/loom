# file-shape / T2: signal sections and the stable prefixes

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child.

## Goal

`format/sections.rs` (533 lines; `format_semi_stable_section` 276, `format_dynamic_section` 169, `format_recitation_section` 57), `cache.rs` (508; `generate_knowledge_distill_stable_prefix` 74), `format/helpers.rs` (`format_structured_handoff` 107) and `knowledge.rs` (`format_knowledge_signal_content` 75) leave the ledger. Every byte of every signal stays the same: other tools parse the text, and the stable-prefix hash depends on it.

## Files owned

`src/orchestrator/signals/format/**`, `src/orchestrator/signals/cache.rs`, `src/orchestrator/signals/cache/**` (holds `blocks.rs` and `distill_ordering.rs`, which stay as they are), `src/orchestrator/signals/knowledge.rs`. Create `src/orchestrator/signals/format/sections/semi_stable.rs`, `dynamic.rs`, `recitation.rs` and `src/orchestrator/signals/cache/tests.rs`. You edit no file outside these paths. T3 owns `generate.rs`, `parse.rs`, `crud.rs`, `recovery.rs`, `recovery_parsing.rs`, `mod.rs`, `types.rs` and `continuation/` beside them; do not edit them. T3 adds a re-export to `signals/mod.rs`, which does not touch `format/` or `cache.rs`.

## Read only

`src/orchestrator/signals/format/sections_contract_tests.rs` (frozen contract; never edit). It builds the semi-stable, dynamic and recitation sections for a standard-stage fixture and a knowledge-distill fixture, using `create_test_session`, `create_test_stage` and `create_test_worktree` over a worktree path that does not exist (the dynamic section canonicalizes it), compares each to recorded bytes, and reads `format::sections::semi_stable::STAGE_MEMORY_TABLE` to find it inside the standard semi-stable section. Its fixtures set these `EmbeddedContext` fields, so every branch you rewrite is byte-checked: the standard-stage semi-stable call has `implementers` listing codex and claude (`codex_lane` at its default), `subagent_timeout_secs: Some(900)`, `ultracode: true`, a `sandbox_summary` and one `skill_recommendations` entry; the knowledge-distill semi-stable call has `knowledge_tree_empty: true` (the empty-tree box with its misaligned border); one more semi-stable call uses `StageType::Knowledge` with `knowledge_tree_empty: false` (the extend-the-knowledge-base text). The dynamic and recitation calls set `plan_overview`, `cross_stage_summary`, `dependency_findings`, `model_budget`, `memory_content`, `context_tokens` and `context_ceiling_tokens`, and a `parsed_handoff` (`HandoffV2`) whose lists are all non-empty with a `|` inside one decision and one rationale (the seven structured-handoff sub-sections and their blank lines); two more dynamic calls cover the `handoff_content` branch and the `handoff_file` branch with `git_history: Some(..)`. The test asserts that the worktree path does not exist before it builds the sections. `src/orchestrator/signals/parse.rs` (`EXPECTED_SECTIONS`). `src/orchestrator/signals/tests.rs` (`create_test_session`, `create_test_stage`, `create_test_worktree`), `tests_brief.rs` (`sample_context_pack`), `tests_cache.rs`, `tests_size.rs`.

## Start from

Entry symbols: `format_semi_stable_section`, `format_dynamic_section`, `format_recitation_section` in `format/sections.rs`; `generate_knowledge_distill_stable_prefix` in `cache.rs`; `format_structured_handoff` in `format/helpers.rs`; `format_knowledge_signal_content` in `knowledge.rs`. Re-derive the lists before you start.

```bash
rg -n '^(file|function) src/orchestrator/signals/(cache|knowledge|format/)' maintainability-baseline.txt
rg -n 'mod sections_contract_tests' src/orchestrator/signals/format/mod.rs
```

Keep `#[cfg(test)] mod sections_contract_tests;` in `format/mod.rs`; add it after the other `mod` lines if the second command shows nothing.

## Steps

1. `sections.rs` stays a file and becomes the interface: its `mod acceptance;` and `mod goal_backward_section;` lines and their `pub(in crate::orchestrator::signals) use` lines stay; add `pub(in crate::orchestrator::signals::format) mod semi_stable;`, `mod dynamic;`, `mod recitation;` and re-export `format_semi_stable_section` and `format_recitation_section` as `pub(in crate::orchestrator::signals) use`, `format_dynamic_section` as `pub(in crate::orchestrator::signals::format) use`. Its old `use` block moves to the children that need each import; use absolute `crate::orchestrator::signals::...` paths instead of `super::super::`.
2. `sections/semi_stable.rs`: `format_semi_stable_section(embedded_context: &EmbeddedContext, stage_type: StageType, stage_id: &str) -> String` keeps signature and visibility (`pub(in crate::orchestrator::signals)`). Order of output: brief, knowledge-updates box (knowledge and distill only), the stage-type arm, codex implementers, subagent timeout, ultracode, sandbox, skills. Convert each run of consecutive `push_str` literals into a `concat!` constant, copying literals one by one and in order: `KNOWLEDGE_EMPTY_TREE_GUIDE` (the box and the exploration list, gated on `knowledge_tree_empty`), `KNOWLEDGE_EXTEND_GUIDE`, `KNOWLEDGE_COMMANDS` (the `**Commands:**` table through the `replace-section` sentence), `DISTILL_REVIEW_DOC` (`**Review Document:**` through the closing fence and blank line), `ULTRACODE_SECTION`, and `pub(in crate::orchestrator::signals::format) const STAGE_MEMORY_TABLE: &str`, which is the whole static block of the standard and integration-verify arm, from `## Stage Memory\n\n` through the auto-memory prohibition and its blank line. Add `push_knowledge_management(content, embedded_context, stage_type)` for the knowledge and distill arm.
3. `sections/dynamic.rs`: `format_dynamic_section` keeps its seven parameters and returns the same text; visibility `pub(in crate::orchestrator::signals::format)`. Extract `push_target` (the Target list, the execution-path box, the `cd` reminder), `push_worktree_isolation`, `push_assignment`, `push_handoff` (the three handoff branches), `push_acceptance` (criteria and goal-backward section), `push_files_to_modify`. The main function ends near 40 lines.
4. `sections/recitation.rs`: `format_recitation_section(stage, embedded_context)` keeps its signature and visibility. Extract `push_immediate_tasks` and `push_memory_commands(content, stage_id)`; the latter pushes `MEMORY_COMMANDS_HEAD`, the `loom memory list --stage {id}` line, then `MEMORY_COMMANDS_TAIL` (two `concat!` constants around the one interpolated line).
5. `cache.rs`: move `mod tests { .. }` to `cache/tests.rs` (the directory `cache/` exists beside the file), leaving `#[cfg(test)] mod tests;`. In `generate_knowledge_distill_stable_prefix` extract `append_distill_gather_steps` (workflow header, ordering doctrine, steps 1 to 4) and `append_distill_write_steps` (steps 5 to 9), both private functions of `cache.rs`; the function keeps its text and calls them in that order before the single-agent block.
6. `format/helpers.rs`: split `format_structured_handoff` into `push_completed_tasks`, `push_key_decisions`, `push_bullet_section` (shared by discovered facts and open questions), `push_next_actions`, `push_git_state`, `push_files_read`, `push_files_modified`. `knowledge.rs`: extract `push_assignment` and `push_immediate_tasks` out of `format_knowledge_signal_content`.
7. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- Signals are `header + stable prefix + semi-stable + dynamic + recitation` joined with no separator (`format/mod.rs`, `format_signal_with_metrics`). Each section keeps its trailing blank line; add no `\n` between pieces.
- `stable_prefix_hash` is a sha256 over header and prefix; the four `generate_*_stable_prefix` outputs must be byte-identical.
- Two box borders are misaligned today (the `Before implementing ANYTHING` row of the empty-tree box and the `Do NOT modify the project's CLAUDE.md` row of the documentation box). Copy them as they are.
- `## Stage Memory` appears in the semi-stable section (standard stages) and in the recitation section; they are different texts.
- The dynamic section calls `worktree.path.canonicalize()`, which depends on the file system; do not change the call.
- `tests_size.rs` ceilings (`STABLE_PREFIX_MAX_BYTES` 8192 and the template floors) read these bytes; `tests_cache.rs` and `tests_doctrine_*` pin order and wording.
- Do not name two functions in one file alike; the ledger keys duplicates by occurrence.

## Done when

No file you wrote passes 360 lines and no function passes 50. Contract `signal-sections-keep-their-bytes` passes (`format_*_section` names and signatures unchanged, `STAGE_MEMORY_TABLE` found inside the standard semi-stable section). `cargo test --test maintainability` lists `cache.rs`, `sections.rs` and the six function rows above as stale.

## Proof

```bash
cargo check --all-targets
cargo test --lib orchestrator::signals::
cargo test --test maintainability
```

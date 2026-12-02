# removals / C2: session, plan-field and memory compatibility (codex unit)

Tier: codex gpt-6.2-sol, effort high. Wave 1, beside G1. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

Run no git, never touch `.loom/`, run no test that needs a git fixture, tmux, network or a confined child. Leave 10% under the size limits (`cargo fmt` reflows). Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`; errors in files you do not own come from the wave-mate and are not yours.

## Goal

Three routines that only serve state or input written by an older loom are gone: the pre-`loom-v2-` pid-file key adoption, the `context_budget` plan trap field, and the `## Summary` line in the memory journal parser. A re-export doc comment that calls itself back-compat is reworded.

## Files owned

- `loom/src/orchestrator/session_registry.rs`, `loom/src/orchestrator/orphan_candidates.rs`
- `loom/src/orchestrator/tests_session_registry_adoption.rs` (tests follow the code)
- `loom/src/models/session/methods.rs` (deleting `legacy_tracking_key` also removes its `SessionType::BaseConflict` arm; `types.rs` there is not edited)
- `loom/src/plan/schema/types.rs`, `loom/src/plan/schema/validation.rs`, `loom/src/plan/parser/validation.rs`
- `loom/src/plan/schema/tests/validation_tests.rs`
- `loom/src/fs/stage_loading.rs`, `loom/src/fs/tests_stage_loading_round_trip.rs`, `loom/src/models/stage/methods_tests.rs`
- `loom/src/fs/memory/parser.rs`

## Read only

`loom/src/fs/memory/tests/parser_escaping.rs:36` (a body line `## Summary` must still round-trip; it keeps passing because `escape_body` escapes it). `loom/src/models/constants.rs:68` (`MIN_CONTEXT_CEILING_TOKENS`).

## Steps

1. Legacy tracking key. In `session_registry.rs` `stage_candidates` (around line 214-230) delete the `for legacy in [false, true]` loop and call `orphan_candidates::orphan_candidate(work_dir, stage_id, kind, stem, *mtime, claimed)` once. In `orphan_candidates.rs` drop the `legacy` parameter of `orphan_candidate` and `owner_matches`, the `if legacy { Session::legacy_tracking_key } else { derive_tracking_key }` choice (always `Session::derive_tracking_key`), the whole `if legacy { ... ambiguous ... }` block of `owner_matches`, and keep the `else if owner != Some(tracking_key) { return false; }` check as the only owner test. Keep `is_adoptable_session_id` and its "tracking keys are not self-delimiting" comment: it belongs to the current scheme. Delete `Session::legacy_tracking_key` in `models/session/methods.rs:89-101`.
2. In `tests_session_registry_adoption.rs` delete `ambiguous_legacy_tracking_key_is_never_adopted` and `an_unambiguous_legacy_stage_pid_is_still_adopted`. Keep `a_stage_session_aliasing_another_stages_contract_keeps_its_owner` and `missing_new_owner_metadata_cannot_be_adopted_as_a_legacy_stage` (both exercise the current key scheme; do not rename them).
3. `removed_context_budget`. Delete the field and its doc (`plan/schema/types.rs:241-251`) and the validation block at `plan/schema/validation.rs:586-599`. Delete the line `removed_context_budget: None,` (with the comment above it) from the three struct literals: `fs/stage_loading.rs:73-76`, `fs/tests_stage_loading_round_trip.rs:164`, `models/stage/methods_tests.rs:68`. These are the only literals that name the field; `rg -n removed_context_budget loom` must print nothing afterward.
4. Keep the guidance for plan authors through the existing table: in `plan/parser/validation.rs` add a `CONTEXT_BUDGET_GUIDANCE` constant and the entry `("context_budget", CONTEXT_BUDGET_GUIDANCE)` to `RETIRED_STAGE_FIELDS`. The text says `context_budget` (a percentage) was replaced by `context_ceiling_tokens` (an absolute resident-token ceiling, at least 60000), and to remove the old key. Rework `test_parse_metadata_retired_field_guidance` so its loop iterates `RETIRED_STAGE_FIELDS` (each `(field, guidance)` pair) and asserts `rendered.contains(guidance)` with the guidance paired to that field, in place of the fixed `RETIRED_TRUTHS_GUIDANCE` assertion; the `truths` and `truth_checks` cases keep their text. Add one assertion that `CONTEXT_BUDGET_GUIDANCE` contains `crate::models::constants::MIN_CONTEXT_CEILING_TOKENS.to_string()`, so the number cannot drift.
5. In `plan/schema/tests/validation_tests.rs` delete `a_plan_still_using_context_budget_is_told_what_replaced_it` (line 789-826): its subject is gone and the parser test of step 4 replaces it.
6. `## Summary`. Delete the four-line `if line.starts_with("## Summary") { finish_entry(...); continue; }` branch at `fs/memory/parser.rs:27-30`.
7. `plan/schema/types.rs:104-108` and `:346-350`: the two `pub use` lines stay (about 30 files import `plan::schema::StageType`, `ExecutionMode` and `ALLOWED_REASONING_EFFORTS` through them). Reword their doc comments to say what is re-exported and where the definition lives, without the words "backward compatibility" or "for API convenience".

## Traps

- `StageDefinition` is built with `..Default::default()` in most of the 118 literals; only the three above set the removed field. Do not touch the others.
- `deny_unknown_fields` on `StageDefinition` makes a plan that still has `context_budget:` fail with serde's `unknown field` text; `retired_field_guidance` matches that text with `unknown field \`context_budget\``. Test through `parse_metadata`, not through `serde` directly.
- `session_registry.rs` `SESSION_KINDS` lists `SessionType::BaseConflict`; leave that line. A later wave deletes the variant and edits the array in this file after you.
- Knowledge note (`doc/loom/knowledge/mistakes`): a doc comment links only public items; write private ones as code spans.
- `plan/schema/validation.rs` is a ledgered file (1,062 lines). Do not add lines to it.

## Done when

- `rg -n 'legacy_tracking_key|removed_context_budget' loom/src` prints nothing, and `rg -n 'starts_with\("## Summary"\)' loom/src/fs/memory` prints nothing.
- Parsing a plan with `context_budget: 65` fails with the guidance text.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib plan::parser::validation
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::
cargo test --manifest-path loom/Cargo.toml --lib fs::memory::
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::session_registry::
```

The last filter (the tests of `session_registry.rs`, including the `adoption_tests` module) starts a live process in each test; if it cannot run in your sandbox, say so in the report.

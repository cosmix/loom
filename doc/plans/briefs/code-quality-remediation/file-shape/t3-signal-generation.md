# file-shape / T3: signal generation and parsing

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child.

## Goal

Two `too_many_arguments` allows in `generate.rs` (`generate_signal_with_skills` 9 parameters, `assemble_signal` 9) are replaced by one parameter struct, and three function rows leave the ledger: `parse_signal_content` (113 lines), `update_signal` (69), `read_recovery_signal` (61). Signal text and parse results stay identical.

## Files owned

`src/orchestrator/signals/generate.rs`, `parse.rs`, `crud.rs`, `recovery.rs`, `recovery_parsing.rs`, `mod.rs` and `types.rs` (all in `src/orchestrator/signals/`). `recovery_parsing.rs` holds the `read_recovery_signal` row, `mod.rs` takes one re-export line and `types.rs` takes the new struct. T2 owns `src/orchestrator/signals/format/**`, `cache.rs`, `cache/**` and `knowledge.rs`; do not edit them.

Files outside your row that you edit, each a call expression plus its `use` line, nothing else:

- `src/orchestrator/core/stage_spawn_signal.rs` (inside T4a's territory; T4a leaves it alone).
- `src/orchestrator/signals/tests.rs` (in no unit's row).
- `tests/signal_replay/render.rs` (in no unit's row; an ignored harness, compile it and do not run it).

## Read only

`src/orchestrator/signals/format/mod.rs` (`format_signal_with_metrics`), `src/orchestrator/signals/helpers.rs` (`signal_sections`, `field_value`, `numbered_item`), `src/orchestrator/signals/types.rs` outside the struct you add.

## Start from

```bash
rg -n '^(file|function) src/orchestrator/signals/(generate|parse|crud|recovery)' maintainability-baseline.txt
rg -n 'clippy::too_many_arguments' src/orchestrator/signals
rg -n 'generate_signal_with_skills|assemble_signal' src tests -g '*.rs'
```

Entry symbols: `generate_signal_with_skills`, `assemble_signal`, `generate_signal`, `generate_signal_with_metrics` in `generate.rs`; `parse_signal_content` in `parse.rs`; `update_signal` in `crud.rs`; `read_recovery_signal` in `recovery_parsing.rs`. Re-run the commands before you start; a row or call site the tree no longer shows is done.

## Steps

1. `types.rs`: add `#[derive(Clone, Copy)] pub struct SignalInputs<'a>` with public fields `session: &'a Session`, `stage: &'a Stage`, `worktree: &'a Worktree`, `dependencies_status: &'a [DependencyStatus]`, `handoff_file: Option<&'a str>`, `git_history: Option<&'a GitHistory>`, `work_dir: &'a Path`, `skill_index: Option<&'a SkillIndex>`, `detected_languages: &'a [DetectedLanguage]`, with a one-line doc comment on `skill_index` and `detected_languages` (both are `None` and empty for the plain `generate_signal` path). It sits in `types.rs` because `generate.rs` stands at 398 lines. Add the imports it needs.
2. `mod.rs`: add `SignalInputs` to the existing `pub use types::{ .. }` list. The other signals consumers and the external crate `tests/signal_replay` import it as `loom::orchestrator::signals::SignalInputs`.
3. `generate.rs`: change `generate_signal_with_skills` to `pub fn generate_signal_with_skills(inputs: &SignalInputs<'_>) -> Result<PathBuf>` and `assemble_signal` to `fn assemble_signal(inputs: &SignalInputs<'_>) -> (FormattedSignal, EmbeddedContext)`; read the fields as `inputs.session` and so on, so no destructuring block adds lines. Delete both allows. `generate_signal` and `generate_signal_with_metrics` keep their seven-parameter signatures and build a `SignalInputs` with `skill_index: None` and `detected_languages: &[]`; `generate_signal` passes it to `generate_signal_with_skills`, `generate_signal_with_metrics` passes it to `assemble_signal`, and `generate_signal_with_skills` also calls `assemble_signal` with its own `inputs`. Import `SignalInputs` from `super::types`. The file stays at or under 400 lines.
4. Pinned signature other units rely on: `crate::orchestrator::signals::generate_signal_with_skills(&SignalInputs { session, stage, worktree, dependencies_status, handoff_file, git_history, work_dir, skill_index, detected_languages }) -> Result<PathBuf>`, each field in the role its old positional argument had. Edit the three callers listed above to build that literal with the same values in the same roles: `core/stage_spawn_signal.rs` (import `SignalInputs` next to `generate_signal_with_skills`), `signals/tests.rs` (add `SignalInputs` to its `use super::types::{..}` line), `tests/signal_replay/render.rs` (add `SignalInputs` to its `loom::orchestrator::signals::{..}` import).
5. `parse.rs`: replace the eight `let mut` accumulators of `parse_signal_content` with a private `#[derive(Default)] struct ParsedFields` holding `stage_id`, `plan_id`, `stage_name`, `description`, `tasks`, `acceptance_criteria`, `context_files`, `files_to_modify`. Give it `record_target(&mut self, line: &str)` (stage id; plan id through a free function `strip_plan_suffix`, which keeps both suffix strings), `record_assignment`, `record_context_file` (the `strip_suffix` chain, unchanged) and `record(&mut self, section: &str, line: &str)` dispatching on the section name exactly as the `match` does today. The loop keeps `validate_signal_format`, heading tracking, `validate_field_format` and the fence rule (`!outside_fence && current_section != "Assignment"` skips). `EXPECTED_SECTIONS` and `REQUIRED_SECTIONS` do not change.
6. `crud.rs`: extract `insert_tasks(content: &mut String, tasks: &[String])`, `replace_dependency_table(content: &mut String, deps: &[DependencyStatus])` and `insert_context_files(content: &mut String, files: &[String])`, each holding the matching `if let Some(..)` block body unchanged (the `is_empty` guard moves in with it), including the "append at the end when no next section" branch of the task insert and its absence in the others.
7. `recovery_parsing.rs`: `read_recovery_signal` is 61 lines and one extraction of the two timestamp fields leaves it near 57, so extract five helpers: `read_signal_text(work_dir: &Path, session_id: &str) -> Result<Option<String>>` (the signal path, the `exists` check returning `None`, and the read with its context message), `parse_stage_id(content: &str) -> Result<String>` (the `## Target` section lookup, the `Stage` field, the non-empty filter and the `Recovery signal is missing stage_id` context), `parse_recovery_attempt(context: &str) -> u32` (default 1), `parse_crash_report_path(context: &str) -> Option<PathBuf>` and `parse_detected_at(context: &str) -> DateTime<Utc>` (falls back to `Utc::now`). The function ends near 42 lines and keeps the `## Recovery Context` check, `previous_session_id`, `parse_recovery_reason`, `parse_last_heartbeat`, `parse_recovery_actions` and the final struct literal in their current order.
8. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- `generate_signal` has callers in many test files and in `tests/e2e/manual_mode.rs`; its signature must not change.
- The signal text is parsed back by `parse_signal_content`; the section names are the contract with `format/sections`.
- `update_signal` edits text in place by `find`; keep each helper's search strings exactly (`## Immediate Tasks`, `## Dependencies Status`, `| Dependency`, `\n\n## `, `## Context Restoration`).
- `ParsedFields` fields must not trim or reorder: `description` joins lines with `\n` only when a line is non-empty and a description exists.
- `SignalInputs` is `Copy`; `assemble_signal` runs `build_signal_context(session, stage, work_dir, handoff_file)` first, then the skills branch, then `format_signal_with_metrics`: keep that order.

## Done when

No `clippy::too_many_arguments` under `src/orchestrator/signals`; the three function rows (`parse_signal_content`, `update_signal`, `read_recovery_signal`) are stale; `cargo test --test maintainability` lists no `new violation` in your files. Report the three call-site files.

## Proof

```bash
cargo check --all-targets
cargo test --lib orchestrator::signals::
cargo test --test maintainability
```

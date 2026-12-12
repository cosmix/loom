# Brief: context-removal

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` Design item 7 first. You delete `loom context` and every caller, and fix one doc comment that names the deleted `commit-guard.sh`. Codex terra: deletions the brief settles; the compiler finds the orphans.

Owner decision you must respect: the skills mechanism stays whole. `loom skill-index`, `loom hook project-types`, the keyword index (`loom/src/skills/keyword_index*`), `ProjectProfile::for_prompt`, the index rebuild in `assets/install.rs` and `commands/repair/hooks.rs`, and the capsule's Python interpreter wrapping are NOT yours and must not change.

## Rules you must follow (quoted; you open no other instruction file)

- Never run git. Never touch `.loom/`. Edit only the files you own.
- No placeholders, stubs, TODO markers, `#[allow(...)]` (a dead-code warning is fixed by deleting the dead item), commented-out code, or attribution. Production files under 400 lines, functions under 50.
- No backward-compatibility shims or aliases: a removed command is gone.
- `rg` for search, never `grep`. Doc comments must build under `RUSTDOCFLAGS="-D warnings"`.
- Time limit 1500 s. Compile with `cargo check --manifest-path loom/Cargo.toml --lib` and `--bin loom`. Do not run tests (other rows edit the shared tests and the lib test target will not compile until they finish).

## Files you own

Delete: `loom/src/commands/context/mod.rs`, `loom/src/commands/context/record_edit.rs`, `loom/src/commands/context/tests_record_edit.rs`.

Edit: `loom/src/commands/mod.rs` (the `pub mod context;` line only), `loom/src/cli/types.rs`, `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`, `loom/src/main.rs`, `loom/src/orchestrator/terminal/launch/wrapper.rs` (one doc line).

## Read-only

`loom/src/commands/knowledge/context*` and `KnowledgeCommands::Context` (`loom knowledge context`, unrelated; stays), `loom/src/commands/hook/mod.rs` and `project_types.rs` (stay), `loom/src/commands/skill_index.rs` (stays), `loom-hooks/` and README (other rows).

## Interfaces pinned

- Removed: `pub mod context` (commands), `Commands::Context { command }`, `ContextCommands` (`cli/types_ops.rs`), `dispatch_context` and its dispatch arm and imports (`cli/dispatch.rs`).
- Stay: `Commands::SkillIndex`, `HookCommands::ProjectTypes` and their dispatch arms; `CompletionContext`; `KnowledgeCommands::Context`.
- `main.rs`: `MACHINE_PROTOCOL_COMMANDS: [&str; 2] = ["hook", "config"]`, `UPDATE_SILENT_COMMANDS: [&str; 3] = ["hook", "complete", "run"]`, doc comments no longer name `context`; the test `hook_entry_points_are_exempt_from_terminal_recovery` asserts `!writes_a_machine_protocol(Some("context"))` for the `context` line.
- `wrapper.rs` (about line 166): "`LOOM_MERGE_SESSION` — only `Merge`, which `commit-guard.sh` lets exit" becomes "`LOOM_MERGE_SESSION` — only `Merge`, which `stage-terminal-guard.sh` exempts".

## Steps

1. Delete the three files; remove the mod line, the variant, the enum, the dispatch function and arm, and the imports; `cargo check --manifest-path loom/Cargo.toml --lib`.
2. Let the compiler list orphans (unused imports, functions); delete each. Never silence with `#[allow]`.
3. `rg -n -e ContextCommands -e record_edit -e dispatch_context -e 'Commands::Context' loom/src` returns nothing in the files you own; hits elsewhere are reported.
4. Both `cargo check --manifest-path loom/Cargo.toml --lib` and `--bin loom` pass or fail only on errors in files you do not own (list them).

## Traps

- Anything named `context` that is not `commands::context` or `Commands::Context` stays (`CompletionContext`, `KnowledgeCommands::Context`, `knowledge::context`). Check each `rg` hit before deleting.
- `loom-hooks/tests/post-tool-use-*-record.sh` stub `loom context record-edit` to assert it is never called; leave them.
- Do not touch `skill-index`, `project-types` or anything under `loom/src/skills/`.

## Report

Files changed or deleted, remaining check errors with file:line and owner, any orphan you deleted that was not in the list above.

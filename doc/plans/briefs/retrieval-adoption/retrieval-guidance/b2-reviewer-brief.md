# b2: reviewer brief without a shell footer, with changed-file outlines

Tier: `loom-software-engineer` (sonnet). You are a leaf worker: no subagents, no git, no
`loom stage` commands.

## Problem

`loom-code-reviewer` has no Bash tool (`agents/loom-code-reviewer.md:4`: `tools: Read, Glob,
Grep`). In a stage the spawn guard appends a Knowledge Brief to its prompt
(`loom-hooks/_spawn_policy.sh:70-83` runs `loom hook worker-brief`), and that brief ends with a
command the reviewer cannot run (`loom/src/orchestrator/signals/format/brief.rs:88-107`,
"Pull more with: loom knowledge context --stage ..."). Reviewers are a quarter of all subagents
and locate code with Grep and whole-file reads.

## What to build

1. **No pull footer for the reviewer.** `loom/src/commands/hook/worker_brief.rs` knows the
   spawn's `subagent_type` (`ToolInput.subagent_type`, `:36`). When it equals the reviewer type
   (`REVIEWER_AGENT_TYPE`, `loom/src/verify/review/gate.rs`), render the brief without the
   `Pull more with:` paragraph and its command. Give `format_knowledge_brief` (`brief.rs`, called
   at `worker_brief.rs:226`) an explicit option for the footer; every other caller keeps the
   footer. `commands/hook/user_prompt_compose.rs:173-186` (`without_omitted_line`) matches the
   exact text `Omitted: {n} weaker matches.\n\n`: leave that line and its spacing as they are.
2. **Changed files with outlines.** `loom hook reviewer-brief`
   (`loom/src/commands/hook/reviewer_brief.rs`, `emit_reviewer_brief` near `:73`) lists the
   plan's changed files only for integration-verify (`reviewer_brief_plan.rs:48-70`,
   `plan_changed_files`, cap `MAX_LISTED_FILES = 200`). For a standard stage, add a section:

   ```text
   ## Changed files
   <path>
     L<start>-L<end>  <kind>  <name>
     ...
   ```

   - Files: the stage worktree's changes against its merge base with the target branch,
     committed and uncommitted, using the same git helper `plan_changed_files` uses
     (`loom/src/git/merge/control_paths.rs:84`, `changed_paths`). At most 40 files, sorted.
   - Outline rows: from the stage's source graph through `GraphStore::retrieval_graph`
     (`loom/src/context/view/slim.rs:102`, never rebuilds) and the outline view
     (`loom/src/map/views/outline.rs`). At most 12 rows per file, top-level nodes first. A file
     the graph does not hold is listed by path alone.
   - The brief keeps its `MAX_BRIEF_BYTES` (16 KiB) cap. Integrity events come first; when the
     cap is near, drop outline rows before paths, and paths before events.
   - The hook fails open as today: any error prints the brief without the section.
3. **Reviewer agent text.** In `agents/loom-code-reviewer.md`, add one line where it describes
   finding code: the brief lists the changed files with outline ranges; Read those ranges before
   searching.

## Files you own

- `loom/src/commands/hook/worker_brief.rs`, `loom/src/commands/hook/tests_worker_brief.rs`
- `loom/src/commands/hook/reviewer_brief.rs`, `reviewer_brief_plan.rs`,
  `reviewer_brief_tests.rs`, `reviewer_brief_budget_tests.rs`, and a new
  `loom/src/commands/hook/reviewer_brief_changes.rs` if the section needs its own file
- `loom/src/orchestrator/signals/format/brief.rs`, `brief_tests_footer.rs`
- `agents/loom-code-reviewer.md`

Read-only for you: `loom/src/map/**` and `loom/src/context/**` (call them, do not edit),
`loom-hooks/**` (b1), the frozen contract file
`loom/src/commands/hook/reviewer_brief_contract_tests.rs`.

## Traps

- The reviewer brief runs under a 5 s bound in the spawn guard and inside a nonce envelope;
  loading the slim graph must stay inside it. Skip the outlines when the graph is not readable.
- Existing footer tests (`brief_tests_footer.rs`, `tests_user_prompt_ceiling.rs:80`) assert the
  footer is present for the default path. Add tests; do not edit their assertions.
- The outline row format must match what `loom map --outline` prints, so the reviewer sees one
  format everywhere.
- Paths in the section are repository-relative.

## Acceptance

- The frozen contracts pass.
- `cargo test --manifest-path loom/Cargo.toml --lib commands::hook::` and
  `--lib orchestrator::signals::format::` pass.

## Report

Files changed, a sample of the new section from a test fixture, the time the brief took with a
graph loaded, anything unresolved. Record surprises with `loom memory note`.

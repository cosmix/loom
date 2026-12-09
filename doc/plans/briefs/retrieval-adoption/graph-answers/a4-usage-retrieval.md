# a4: `loom usage` retrieval section

Tier: `loom-software-engineer` (sonnet). You are a leaf worker: no subagents, no git, no
`loom stage` commands.

## Problem

Nothing reports how often agents ask the source graph or the knowledge retriever compared with
raw search. `loom usage` already parses every `tool_use` block of the Claude transcripts
(`loom/src/commands/usage/transcript_content.rs:6-27`, `transcript_types.rs:13`) but lumps every
`loom` command into `bash:loom` (`sections/attribution/classify.rs:64-85`).

## What to build

A new section `retrieval` in `loom usage`, in text and `--json` output.

Follow the section pattern in `loom/src/commands/usage/sections/mod.rs:30-79`: a file
`sections/retrieval.rs` with `pub struct Retrieval: Serialize`, `pub fn build(&[Transcript]) ->
Retrieval`, `pub fn render(&Retrieval)`, wired into `Report`, `build` and `render`, with a
`retrieval_tests.rs` sibling. Render with `sections/fmt.rs` (`heading`, `row`, `no_data`).

Classify each tool call of each transcript into exactly one class:

| Class | Rule |
| --- | --- |
| `loom_map` | Bash, a command segment whose program is `loom` with first argument `map` |
| `knowledge_context` | Bash, a segment whose program is `loom` with arguments `knowledge context` |
| `raw_search` | Bash, a segment whose program is `rg`, `grep`, `fd`, `find`, `ls`, `cat`, `head`, `tail`, or `sed` with `-n`; or the `Grep` or `Glob` tool |
| `file_read` | the `Read` tool |
| none | everything else |

A Bash call with several segments takes the first class above that any segment matches, so
`loom map --find-all X | head` is `loom_map` and `rg -n 'loom map' src/` is `raw_search`. Use the
program-word parsing the other sections use (`program_words` in `sections/tools.rs`, or
`crate::parser::shell_lex`); never substring-match the command text.

Shape:

```rust
pub struct Retrieval { pub groups: Vec<RetrievalGroup>, pub total: RetrievalCounts }
pub struct RetrievalGroup {
    pub scope: String,              // "main" or "subagent"
    pub in_stage: bool,             // transcript belongs to a stage worktree slug
    pub agent_type: Option<String>, // Transcript.agent_type; None for main
    #[serde(flatten)] pub counts: RetrievalCounts,
}
pub struct RetrievalCounts {
    pub agents: usize,                 // transcripts with at least one classified call
    pub agents_without_lookup: usize,  // of those, with zero loom_map + knowledge_context
    pub loom_map: usize,
    pub knowledge_context: usize,
    pub raw_search: usize,
    pub file_read: usize,
    pub lookups_per_100: f64,          // 100 * (loom_map + knowledge_context) / all four
}
```

`in_stage` comes from the project slug (`stage_from_project_slug`,
`loom/src/commands/usage/discovery.rs:274`). Groups are sorted by scope, `in_stage`, then
`agent_type`. With no classified call the section renders `no_data`.

Also add one paragraph to the `loom usage` part of `README.md` (near lines 819-877) naming the
section and what `lookups_per_100` means.

## Files you own

- `loom/src/commands/usage/sections/retrieval.rs`, `retrieval_tests.rs`,
  `loom/src/commands/usage/sections/mod.rs`
- `README.md` (the `loom usage` part only)

Read-only for you: the rest of `loom/src/commands/usage/`, the frozen contract file
`loom/tests/usage_retrieval_contracts.rs`.

## Traps

- Tests never read the host's `~/.claude`: build transcripts in a tempdir and pass
  `--claude-root`, as `loom/src/commands/usage/sidecar_attribution_tests.rs:15-50` and
  `discovery_tests.rs` do. Use slugs such as `-repo--worktrees-measure`.
- Subagent type comes from `Transcript.agent_type` (ledger, then the `agent-<id>.meta.json`
  sidecar; `usage/mod.rs:77-112`). Do not re-derive it.
- `lookups_per_100` with a zero denominator is `0.0`, not NaN (NaN does not serialize).
- Files stay under 400 lines and functions under 50.

## Acceptance

- The frozen contract in `loom/tests/usage_retrieval_contracts.rs` passes.
- `cargo test --manifest-path loom/Cargo.toml --lib commands::usage::` passes.

## Report

Files changed, a sample of the rendered section from your test fixture, anything unresolved.
Record surprises with `loom memory note`.

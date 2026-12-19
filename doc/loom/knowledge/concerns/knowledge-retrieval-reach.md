# Knowledge Retrieval Reach

> Lookup guidance per agent surface, how adoption is measured, remaining gaps

## Lookup Guidance Reaches Every Typed Subagent

**Where the guidance lives.** `loom-hooks/_subagent-preamble.txt` opens with a lookup block
(`loom map --find-all|--outline|--impact`, `loom knowledge context --query`, `rg` for literal text, read the
ranges a lookup names); `subagent-start.sh` delivers it to every typed subagent as SubagentStart `additionalContext`, `Explore` included. The three
implementer agent files carry a "Locate before reading" line (`agents/loom-software-*.md`), and
`loom-lead-engineer`, `loom-logic-prober`, `CLAUDE.md.template` (KNOWLEDGE-FIRST), the orchestration skill and the
stage signal header carry their own. `loom-code-reviewer` has no Bash: its preamble line tells it to use Grep and
Read and to name any lookup it needed, and its brief carries the answer instead (changed files with outline rows,
[Reviewer Brief Hook](../architecture/hook-system.md)). Hooks answer at search time too: the `graph-answer` guard
and the worker brief deliver results, not command names ([Hooks Deliver the Answer](../patterns/hooks-deliver-the-answer.md)).

**Measuring.** `loom usage --since 7d --json`, section `retrieval` (`lookups_per_100` per agent kind, from
`commands/usage/sections/retrieval.rs`). Baseline before this guidance, over 2,493 transcripts and 116,000 tool calls:
1.0 lookups per 100 exploration calls, 85% of agents never asking, stage subagents at 0.2 per 100 (96% never).
Target after a reinstall: 10 to 15 per 100. The embedded template, agents, skills and hooks reach a project only on
reinstall, so a reading taken before one measures the old text.

## Remaining Gaps

- **A project without `linguist-generated` on its build output indexes it.** This repository excludes `web/dist/**`
  through `.gitattributes` (`context/refresh/source_graph/enumerate.rs:78-92`); a project that lacks the attribute
  gets its bundles ranked and answered by `loom map`. No heuristic was added.
- **The preamble's opening clause is false for `Explore`.** "CLAUDE.md is already in your context" is the spawn
  guard's dedupe key and a frozen prefix (`delegation_doctrine_contract_tests.rs:51`), so it stays; the lookup block
  after it is self-contained.
- **`--require-id` hides the low-confidence notice.** A required item is reserved first at high confidence
  (`ExplicitId`), so `format_low_confidence_notice` (`commands/knowledge/context.rs:200`) reads a high-confidence first
  item for an otherwise word-only query. Judge the first item that is not `ExplicitId`.
- **The reviewer brief can lose its outlines silently.** `reviewer_brief_changes.rs` has no `with_older_base`
  fallback (`context/retrieve/graph.rs`), so with no overlay and no base at the main checkout's HEAD the rows vanish,
  and an overlay not refreshed after the stage's latest edits gives ranges from an earlier version. The whole
  `reviewer-brief` delegate shares one 5 s bound (`loom-hooks/_spawn_policy.sh::loom_reviewer_brief`); an overrun drops the integrity
  events with the outlines. Bound the changed-files section separately.
- **The read guard computes an outline twice** for a whole read of a file over 400 lines with a sibling hit
  (`loom-hooks/_read_discipline.sh:323`, Rust `read_discipline/mod.rs:68`): rule 1 runs `loom map --outline`, then
  the sibling closure runs it again and discards the text. A cold graph doubles the hook's latency (2 s to 4 s). Skip
  the sibling closure when rule 1 fired.
- **`graph-answer` gaps** (`hooks/guard/tools/graph_answer/`). A miss (0 or more than 8 definitions, no graph, timeout)
  writes no ledger row, so every repeat of a common-word search reloads the graph and can cost 1 s. `consumes_pipe`
  misses a consumer inside a subshell (`cat x | (rg name)`). GNU grep long-option abbreviations (`--exclude-d`) are
  read as a bare flag followed by the pattern. A lookup abandoned at `LOOKUP_BOUND` leaves its pinned-git scratch
  directory in the system temp dir (0700) until the OS cleans it; `scratch_admin_files.rs` reaps only the state-root
  parent. For a Bash `grep` call, `prefer-modern-tools` says "do NOT run this grep command" while `graph-answer` says
  "This search still runs" (both texts are pinned by tests). `TOOL_SCOPES` is a side table keyed by guard name; a `tools`
  field on `Guard` would sit next to each registration.
- **Timing.** On this repository a debug build of `quick::definitions` exceeds the 1 s bound, so the guard stays
  silent there; a release build takes about 0.3 s.
- **Test and constant nits.** `tests_prior.rs` asserts the default-prior score only `> 0`; assert too that a plans-dir
  file takes only the curated prior under the default `plans_dir`. `spawn_retrieval_contracts.rs:73` sets
  `PATH=/usr/bin:/bin` and needs `jq` there (prepend the resolved `jq` directory). `map/quick/tests.rs` has no test that an
  untracked `linguist-generated` file stays out of the patch. `quick.rs` and `retrieve/graph.rs` build the same
  dirty-plus-`worktree_built_paths` candidate set under different contracts; a shared helper would keep them from
  drifting. The size caps in `delegation_doctrine_contract_tests.rs:17` duplicate `tests_size.rs`. The preamble's
  trailing ", not the whole file" is close to Rule 19's contrastive pattern; "Read only the line ranges a lookup
  names." says the same. `skills/loom-orchestration/SKILL.md:136` writes `loom map --find-all|--outline|--impact`,
  which is not a runnable command; three commands would read more clearly.

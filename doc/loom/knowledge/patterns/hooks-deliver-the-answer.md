# Hooks Deliver the Answer
>
> Hook that carries the result beats a hint naming a command; adoption figures

## A Hook That Names a Command Is Rarely Followed; One That Carries the Result Needs No Follow-Up

A hint such as "use `loom map --outline`" asks the agent to spend another turn. Across 2,493 Claude Code transcripts
and 116,000 tool calls in this repository (2026-11-09 to 2026-12-09), a warning that named `loom map --outline` fired
680 times and was followed 7 times, about 1%. Hooks pushed agents to `rg`, `fd` and Read about 2,600 times and
mentioned a loom command in 18 of those events. Lookups (`loom map` plus `loom knowledge context`) were 1.0 of every
100 exploration calls, 85% of agents never made one, and subagents whose prompt named the commands used them three to
six times as often as those whose prompt did not.

**The rule.** A hook that can compute the answer in its bounded time prints the answer; it does not print the
command that would produce it. The retrieval-adoption plan applies it three times:

- `graph-answer` (`hooks/guard/tools/graph_answer/`, [Hook System](../architecture/hook-system.md)) puts the
  definition sites in the output of an `rg`/`grep`/Grep search for one identifier. Advisory (it never blocks, denies or
  rewrites), once per symbol per agent, silent unless the pattern is one identifier with 1 to 8 exact definitions, and
  bounded at 1 s.
- The worker brief and reviewer brief (`commands/hook/worker_brief.rs`, `reviewer_brief_changes.rs`) carry retrieved
  knowledge and outline rows, because a reviewer has no shell to run a lookup.
- The quick path of `loom map --outline|--find-all` ([source graph](../architecture/source-graph.md)) makes the
  lookup cheap enough to compete with `rg`: median wall time was `rg` 0.4 s, `loom knowledge context` 2.5 s,
  `loom map` 6 to 9 s, because a stage session's write-denied `.loom` forced an in-memory rebuild on every call.

**Constraints that shaped it.** Nothing blocks or delays `rg`. A session may not widen its `.loom` write deny, and
persisting layers under the scratch directory costs about 490 MB of RAM-backed storage per session, so the quick path
reads the persisted slim index and patches changed files in memory. Only about 30% of raw searches are replaceable
(definition lookups, whole-file skims, "how does X work"); literal-text searches, files a brief names and ranged reads
are not, which is why the guard answers only the identifier case.

**Re-measure.** `loom usage --since 7d --json`, section `retrieval`: `lookups_per_100` by agent kind
(`commands/usage/sections/retrieval.rs`); the target after a reinstall is 10 to 15 per 100. A reading taken before the
reinstall (0.97 per 100 when this plan finished) measures the old text, because template, agents, skills and hooks are
embedded in the binary. Expect the guard to stay silent in a debug build on a repository of this size (see
[Knowledge Retrieval Reach](../concerns/knowledge-retrieval-reach.md)).

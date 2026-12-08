# Knowledge Retrieval Reach

> Workers, reviewers, Explore get no loom knowledge context / loom map rule

## Workers, reviewers and Explore are never told to retrieve context through loom

**Rule wanted.** Every agent, not only planners, leads and orchestrators, uses loom's retrieval when the project
keeps a knowledge directory (`<docs root>/loom/knowledge/INDEX.md`, whatever the docs root is): `loom knowledge
context --query "<question>"` for recorded knowledge and `loom map --outline|--find-all|--impact` to locate code,
before `rg`, Glob or a whole-file Read; `rg` stays for literal text the graph does not model. The rule is general
agent behaviour, so it belongs on every agent's own surface, not in `loom-orchestration` or `loom-plan-writer`.

**Where it is missing.**

- `agents/loom-software-developer.md`, `agents/loom-software-engineer.md`,
  `agents/loom-senior-software-engineer.md` and `agents/loom-advisor.md` name neither command.
- `agents/loom-code-reviewer.md` names neither, and its tools are Read, Glob and Grep only, so it cannot run
  `loom map` or `loom knowledge context` at all. Giving it a way to (Bash, or a narrower read-only route) is a
  design decision for the follow-up plan, since its read-only guarantee rests on having no Bash.
- `loom-hooks/_subagent-preamble.txt` line 1 says the knowledge a subagent needs is quoted in its brief and not to
  open `doc/loom/knowledge/` unless a pull came back empty; it never offers a pull. The preamble is pinned by the
  doctrine tests under `loom/src/orchestrator/signals/` and mirrored in `fs/permissions/constants.rs`, and the
  native Codex `WORKER_PREAMBLE` (`native_worker/prompt.rs`) is pinned by SHA-256.
- `Explore` is a built-in agent type with its own Grep/Glob prompt, so only the brief that spawns it can ask it to
  use loom's retrieval; no surface tells a spawner to say so.

**Where it is present.** `CLAUDE.md.template` (KNOWLEDGE-FIRST), `skills/loom-orchestration/SKILL.md`,
`skills/loom-plan-writer/SKILL.md`, `loom/src/planning/guidance/text/common_brief.md`,
`agents/loom-lead-engineer.md`, `agents/loom-logic-prober.md`, the stage signal header and the native Codex signal.

**Effect.** Workers and reviewers orient with `rg`, Glob and whole-file reads, and the integration-verify run of
`PLAN-delegation-doctrine-and-agent-tree` showed its orchestrator and every subagent doing the same.

**Follow-up.** A separate plan states the rule once on every agent surface (agent files, the subagent preamble, the
Codex worker preamble, and the Explore brief guidance), conditioned on the knowledge directory existing under the
resolved docs root, and settles how a read-only reviewer reaches `loom map` and `loom knowledge context`.

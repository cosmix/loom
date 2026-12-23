---
name: loom-distill
description: Distills durable session insights into doc/loom/knowledge. Use only when the user asks to distill the session.
---

Add any information that is deemed important for a future agent or human engineer working on this project to `doc/loom/knowledge`, focusing on architectural insights, conventions, and mistakes made (and their resolution if available).

In a stage, start from the grouped worklist. Run `loom memory pending --group` and work the groups in order: corrections (text starting `stale-knowledge:`, target printed as `<file>#<heading>`), then mistakes (`mistake:`), decisions, other. When a mistake is a recurrence of one already in the tree, record a proposal for a hook or a `loom plan verify` check in `concerns.md` instead of another paragraph, and resolve the memory as `merged`.

**Corrections first.** Apply EVERY `stale-knowledge:` memory BEFORE curating anything new — unapplied ones are LOST when the plan completes — confirm no heading got duplicated. Correct files IN PLACE with `loom knowledge replace-section <file> "<heading>" "<corrected body>"` (body WITHOUT its `##` heading line) — never `loom knowledge update` for an existing claim, which only adds to a file rather than fixing what is already there.

**Current truth only, outside the mistakes files.** Every knowledge file except `mistakes.md` and `mistakes/*` states how the tree works now: no dated headings, no "was", "used to", "supersedes", or "before this" narratives, no change logs. When the tree changes, rewrite the section to the new truth with `replace-section`; never append a correction below the old text. `mistakes.md` and `mistakes/*` hold historical accounts. History (what went wrong, why, what replaced it) belongs only there; a current-state entry links to the mistake instead of retelling it.

Route each new insight to the right file:

- `architecture.md` — component relationships, data flow, module/dependency graph
- `patterns.md` — reusable architectural patterns found in the codebase
- `conventions.md` — naming, structure, and coding standards
- `mistakes.md` — what went wrong, the misleading signal, root cause, prevention rule, and fix
- `concerns.md` — tech debt, warnings, known issues
- `stack.md` / `entry-points.md` — dependencies/tooling and key files to read first

If `doc/loom/knowledge/INDEX.md` exists, the layout is hierarchical. Tier-1 files in `doc/loom/knowledge/` — `architecture.md`, `entry-points.md`, `patterns.md`, `conventions.md`, `mistakes.md`, `stack.md`, `concerns.md` — are summaries plus pointers. A topic past ~40 lines moves to a tier-2 file `<category>/<slug>.md`, leaving a 2-4 line summary and link in tier-1. Every CLI write regenerates `INDEX.md`. After a direct edit run `loom knowledge sync`. End a batch with `loom knowledge check`.

Outside a stage `loom memory` has no journal, so write knowledge yourself: a subagent reports its mistakes and the main agent writes them.

1. Find the home in `INDEX.md`: the tier-2 topic whose blurb covers it, else a new `<category>/<slug>`. Tier-1 files take summaries only.
2. Write through the CLI; every write regenerates `INDEX.md`. `loom knowledge update <category>/<slug> "<entry>"` APPENDS, scaffolding a new topic. Correct a section with `loom knowledge replace-section <file> "<Heading>" "<body WITHOUT the ## line>"`, never `update`; on a non-matching heading it appends and SAYS so — read that line, or the stale text stands. Name the wrong claim in the replacement.
3. A new topic also gets `loom knowledge annotate <category>/<slug> --blurb "<80 chars max>"` and a 2-4 line summary plus link in its tier-1 file.
4. A direct edit (only outside a stage) leaves `INDEX.md` stale: run `loom knowledge sync` after it. End a batch with `loom knowledge check`.

Consumers of what you write here do not read these files end to end: each stage session gets a per-stage Knowledge Brief that `loom knowledge context` assembles by pulling in whichever sections retrieval judged relevant to that stage's task. Write to be retrieved in slices, not read start to finish — prefer one self-contained `##` section per finding, naming the concrete symbols and paths inline, because a section is the unit retrieval selects. A finding scattered across sections, or missing its own heading, may never surface to the agent that needs it.

In a knowledge-distill stage every memory ends with `loom memory resolve`; `loom memory pending` is the queue. After the `loom knowledge update`/`replace-section` call that used a Note/Decision/Question entry, run `loom memory resolve <id> --outcome promoted --target <file#heading>`; use `merged` when it folded into an existing section, `discarded --reason "..."` when it was a duplicate or wrong, `deferred --reason "..."` when it needs evidence not available now. Finish with `loom memory pending --strict` and resolve whatever it lists — this also runs standalone, any time, not only at plan end.

Only record what is non-obvious and durable. Do NOT record ephemeral task details, procedural steps, or anything already captured in the code, git history, or these files. Convert any relative dates to absolute.

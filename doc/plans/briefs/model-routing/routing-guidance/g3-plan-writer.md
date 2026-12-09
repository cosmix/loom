# G3: plan-writer skill and its references

Lane: codex, `gpt-6.2-sol`, effort high. First read `common.md` in this directory: the routing
table, the stage-type defaults and the phrases tests pin. These files have no byte ceiling.
You open no skill files beyond the ones you own; the rules that apply are quoted here and in
`common.md`.

## Files owned

- `skills/loom-plan-writer/SKILL.md`
- `skills/loom-plan-writer/references/stage-sizing.md`
- `skills/loom-plan-writer/references/parallelization.md`
- `skills/loom-plan-writer/references/authoring-detail.md`
- `skills/loom-plan-writer/references/codex-implementers.md`
- `skills/loom-plan-writer/references/bookend-stages.md`
- `skills/loom-plan-writer/references/plan-template.md`

The frozen `loom/tests/routing_guidance_contracts.rs` reads these files. It pins, word for word:
the bold leads `**Tier every row downward.**`, `**Bundle within a tier, split across tiers.**`
and `**A haiku brief settles four things.**` and the string `gpt-6.2-astra` in `SKILL.md`; the
string `gpt-6.2-astra` and the text `` `medium` for a terra unit `` in `codex-implementers.md`;
a cell exactly `haiku` in the Tier column of every worked table in `parallelization.md` (one
table) and `authoring-detail.md` (two tables); `loom-software-developer` (and not
`loom-software-engineer`) on the GOOD example's line that starts `Spawn ONE` in
`stage-sizing.md`; the review-round sentence starting `Route a review round's fixes to ONE
worker` in `SKILL.md`, and the absence there of `behavioural and multi-file findings to ONE`.
A table there is a line starting with `|` that has a `Tier` cell and is followed by a
`| --- |` separator line; the backtick-quoted `Worker | Role | Tier | ...` in prose lines is no
table. Keep those prose lines as they are.

## Why

Every worked example in these files gives its leaf workers to sonnet, and plans written from
them allocate no haiku workers. A planner copies the examples before it reads the rule.

## `skills/loom-plan-writer/SKILL.md`

Locate each anchor with `rg -n`.

1. `### Explore first`, step 2 ("Exploration past one graph lookup or one ranged read goes to
   `Explore` at `effort: high`: `model: haiku` to locate (paths, symbols, call sites), the
   default sonnet to read behaviour."): becomes "... goes to `Explore` at `effort: medium`:
   `model: haiku` to locate (paths, symbols, call sites; an omitted `model` gets haiku),
   `model: sonnet` to read behaviour, with `effort: high` only to trace concurrency or a state
   machine." The next sentence ("A planning session on opus or fable never sweeps the codebase
   itself; ...") stays word for word.
2. Section 4, the boxed paragraph that lists stage-type defaults ("`knowledge` and
   `integration-verify` default to opus, `standard` and `knowledge-distill` to sonnet; default
   effort is `high` (`standard`), `medium` (`knowledge`), `xhigh` (`integration-verify`), and
   `high` (`knowledge-distill`)"): becomes "every stage type defaults to sonnet; default effort
   is `medium` (`standard`, `knowledge`, `knowledge-distill`) and `high`
   (`integration-verify`)". The rest of the paragraph stays.
3. Section 4, after the "Sizing rubric" paragraph, add three paragraphs:
   - **Tier every row downward.** Every row of a worker table starts at `haiku`
     (`loom-software-developer`) or `codex terra`. It moves to `sonnet` or `codex sol` only
     when the plan prose names the decision the brief cannot settle or the exploration the
     piece needs, and to `opus` only when it names the cross-module invariant, concurrency or
     security risk that tests will not catch. A decision one lookup would settle is settled
     in the brief and is no reason to move up.
   - **Bundle within a tier, split across tiers.** A hard file and its mechanical companions
     (registration in a module root or CLI table, config plumbing, fixtures, contained unit
     tests, doc and doctrine sync) are two rows: the hard core on the tier it needs, with its
     public signature and visibility pinned in `Shared context`, and ALL the companions in ONE
     `haiku` or `codex terra` row. One row for the companions also keeps the table clear of
     the warning for four or more single-path rows.
   - **A haiku brief settles four things.** (1) Exact file paths, symbol names and module
     visibility (`pub`, `pub(crate)`, `pub(super)` or the language's equivalent). (2) The
     exact edit or the `file:line` pattern to copy, with no design choice left open. (3) The
     scoped check and formatter commands, written out for the project's own tools. (4) No
     multi-step stateful git, backgrounded server or browser journey inside the brief; those
     go to `sonnet`. A haiku worker that meets an open decision stops and reports. Complete
     the brief and respawn at haiku.
   Then one sentence on review rounds, which must agree with the review signal's ONE fix
   worker per round (`v2_section_review.rs:66`): "Route a review round's fixes to ONE worker
   at the tier its hardest finding needs: `loom-software-developer` when every finding is
   mechanical, lint, doc or a single assertion; `loom-software-engineer` otherwise."
4. Section 4, "Implementation lanes": after "gpt-6-luna only when the user or the plan asks"
   add "; gpt-6.2-astra likewise only on request". After "Use `--effort xhigh` only for a unit
   the plan marks as algorithmically hard, and budget twice the time for it." add "A terra
   unit of boilerplate or wiring runs at `--effort medium`."
5. Section 5, "Briefs as files": "Use `loom-software-engineer` (sonnet) for execution,
   `loom-software-developer` (haiku) for extremely simple or highly detailed pieces" becomes
   "Use `loom-software-developer` (haiku) for every row whose brief settles its decisions,
   `loom-software-engineer` (sonnet) for a row that needs exploration or test iteration". The
   Codex tier sentence becomes "Use tier `codex terra` or `codex sol`, with `codex astra` or
   `codex luna` only on request."
6. Pre-STOP checklist, the "Lanes chosen" bullet: "a highly detailed brief that settles its
   decisions goes to haiku" becomes "every row starts at haiku or codex terra and states what
   moved it up; a stage with mechanical work has a haiku or terra row".

Keep word for word: "never sweeps the codebase itself", "share a design decision", "counts as
the read", the link `../loom-orchestration/SKILL.md#rule-7--model-allocation`, "bounded
exploratory piece", "navigation kit", "open-ended exploration", "debugging".

## `references/stage-sizing.md`

- The GOOD example (near lines 56-72) pins every field, default, pattern line and dependency,
  then ends "Spawn ONE loom-software-engineer (sonnet) subagent with this same detail". That
  becomes "Spawn ONE loom-software-developer (haiku) subagent (or one codex terra unit) with
  this same detail". The lead-in that says the description holds "everything a sonnet subagent
  needs" becomes "everything a haiku subagent needs".
- After the example add a short contrast: the same task goes to `loom-software-engineer` only
  if a decision stays open that the description cannot settle, for example how the retry
  budget interacts with streaming callers.
- Near lines 38 and 84, sentences that state stage-type defaults follow `common.md`.

## `references/parallelization.md`

- Line 8: "at the cheapest adequate tier (sonnet)" becomes "at the cheapest adequate tier
  (haiku for settled per-file operations, sonnet when a unit needs exploration or test
  iteration)".
- The worked table (near lines 40-52) has rows `lead (sonnet)`, `codex terra` and `sonnet`
  only. In each territory make the mechanical row `haiku` (for example A3 and B3, the
  registration or fixture rows) and keep A4 and B4 as the `sonnet` rows that converge tests.
  Keep the header, the column count and every path.
- Keep "waves of at most three".

## `references/authoring-detail.md`

- The first table (near lines 44-57, rows W1-W3 all `sonnet`): make the row with the most
  mechanical file set `haiku` and say in the surrounding description why the others stay
  `sonnet` (one clause each).
- The second table (near lines 92-106, `lead (opus)` and one `sonnet` row): add a `haiku` row
  for a mechanical companion outside the lead's sub-system, with its own files.
- Near line 66, the agent-type sentence gets the same wording as SKILL.md item 5.
- Keep "share a design decision".

## `references/codex-implementers.md`

- The Codex lane bullet (lines 13-18): add `gpt-6.2-astra` beside `gpt-6-luna` as
  request-only, and after "at effort high" add "(`medium` for a terra unit of boilerplate or
  wiring; `xhigh` only for a unit the plan marks as algorithmically hard)", replacing the
  existing parenthesis.
- The Claude lane bullet (line 19): "`loom-software-developer` (haiku, routine work)" becomes
  "`loom-software-developer` (haiku, the default for a brief that settles its decisions)".
- "Writing codex stages" item 1 and the pre-STOP box name the tiers; add astra as
  request-only in both and the medium rule in the box.
- Keep the sentence that a stage's declared skills are for Claude workers and that applicable
  rules are quoted into the Codex brief.

## `references/bookend-stages.md`

Near lines 9, 21 and 39, sentences that state the model or effort a bookend stage runs on
follow `common.md` (knowledge sonnet / medium, integration-verify sonnet / high,
knowledge-distill sonnet / medium). Where a sentence gives opus as the reason a stage can
judge something, name what does carry opus: the first-round reviewers and the logic prober.

## Knowledge-bootstrap `Explore` spawns

An `Explore` spawn with no `model` runs on haiku once unit G1 lands. The knowledge-bootstrap
stage's `Explore` subagents read behaviour and return knowledge entries, so every text that
tells a planner or stage to spawn them names `model: sonnet`:

- `SKILL.md:136`, the knowledge-bootstrap bullet: "parallel `Explore` subagents returning
  `loom knowledge update` commands" becomes "parallel `Explore` subagents (`model: sonnet`)
  returning `loom knowledge update` commands".
- `references/bookend-stages.md:9`: the same addition where it describes the bootstrap
  `Explore` spawns.
- `references/plan-template.md:57`: "Spawn parallel Explore subagents (entry-points,
  patterns, conventions)," becomes "Spawn parallel Explore subagents (`model: sonnet`;
  entry-points, patterns, conventions),". Change nothing else in the template.

## Done

`rg -n 'haiku' skills/loom-plan-writer/references/parallelization.md skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/stage-sizing.md`
shows a `haiku` Tier cell in each worked table and the stage-sizing example.
`rg -n 'effort: high' skills/loom-plan-writer/SKILL.md` shows no line about `Explore` except
the concurrency clause. You run no tests; the stage's main agent runs
`cargo test --lib orchestrator::signals::` and `--lib planning::guidance::` after you return.
Report every file changed and any anchor you could not find.

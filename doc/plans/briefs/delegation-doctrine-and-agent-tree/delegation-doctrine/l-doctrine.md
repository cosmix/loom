# L: the delegation doctrine, on every guidance surface

Read `doc/plans/briefs/delegation-doctrine-and-agent-tree/delegation-doctrine/common.md` in full first.
Its decisions D1-D7 are final. You are a `loom-lead-engineer`: design the wording once (one meaning per
rule, reused on every surface), send the edits to at most 3 typed members, review every diff yourself,
and send your reading to `Explore` members. Locate anchors by heading or quoted text: the line numbers
below are today's, and stage `chat-guidance` merges first.

## Files you own

- `loom/src/planning/guidance/text/common_brief.md`
- `plan-plugin/skills/plan/SKILL.md`
- `skills/loom-plan-writer/SKILL.md`
- `skills/loom-plan-writer/references/authoring-detail.md`
- `skills/loom-plan-writer/references/parallelization.md`
- `skills/loom-orchestration/SKILL.md`
- `CLAUDE.md.template`
- `agents/loom-lead-engineer.md`
- `agents/loom-advisor.md`
- `README.md`
- `doc/product/feat-planner/section_09.md`
- `loom/src/orchestrator/signals/tests_doctrine_blocks.rs` (`BLOCK_B` only)
- any existing test under `loom/src/orchestrator/signals/` or `loom/src/planning/guidance/` whose pinned
  literal your edits change. For every sentence you reword, `rg -n '<old literal>'` over both directories
  and list each hit with its literal in your report. Today only `tests_doctrine_blocks.rs` pins a sentence
  D4-D6 rewrite.

Never edit `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` or
`loom/src/planning/guidance/exploration_contract_tests.rs` (frozen).

## What chat-guidance has already changed

- `common_brief.md`: a closing paragraph in `## The documents are the truth` (the `loom plan refs` check)
  and a rewritten `## Ending the chat`. Your section sits before both; edit neither.
- `plan-plugin/skills/plan/SKILL.md`: one paragraph at the end of `## Settled documents`. You edit
  `## Delegate plan authoring to loom's skill` only.
- `README.md`: one sentence beside the `loom plan check` mention. `section_09.md`: `## The common brief`
  item 2, `### loom-plan:refine`, the closing-write section and a `Finding dependents` heading change; you
  edit only the numbered list of the brief's parts.

## Frozen strings you must make pass

After collapsing whitespace runs to one space (`the-lead-rule...`, `a-lead-delegates...`, `byte-caps...`
in `delegation_doctrine_contract_tests.rs`; the other two in `exploration_contract_tests.rs`):

- `share a design decision` in `CLAUDE.md.template`, the orchestration skill, the plan-writer skill,
  `agents/loom-lead-engineer.md` and `README.md`.
- `agents/loom-lead-engineer.md`: `never sweep the codebase yourself`, `loom knowledge context --query`,
  `` `Explore` ``, `still delegates it to one typed member`. `agents/loom-advisor.md`: `effort: high`.
  The coordinator preamble block (the fence starting `CLAUDE.md is already in your context` that holds
  `COORDINATOR ROLE`): `Explore`.
- `CLAUDE.md.template` at most 20301 bytes, the skill at most 25269, and the template contains `never
  sweeps the codebase itself`.
- The rendered brief: a line `## Finding out how the code works` after `## Questions and background work`
  and before `## The documents are the truth`; its body (up to the next level-2 heading) contains
  `loom knowledge context --query`, `loom map`, the word `Explore` in backticks, `model: haiku`,
  `model: sonnet`, `Never sweep the codebase yourself`.
- `skills/loom-plan-writer/SKILL.md` between `### Explore first` and the next level-3 heading:
  `loom knowledge context --query`, `loom map`, `model: haiku`, `effort: high`,
  `never sweeps the codebase itself`.
  `plan-plugin/skills/plan/SKILL.md` contains `Finding out how the code works`.
- `skills/loom-plan-writer/SKILL.md` from the heading `## 1. Ground Every Claim (READ THE SEAM)` to the next
  level-2 heading: the phrase `read the complete relevant behavior` is gone and `counts as the read` is present.
- None of `design and integration need one owner`, `one design and integration owner`, `needing one
  design owner` on `CLAUDE.md.template`, both skills, `authoring-detail.md`, the lead file or `README.md`.

## Where each rule lives today

- `common_brief.md:16-30` (`## Questions and background work`, ends "do not press for an answer."). No
  sentence says how to learn the code; the nearest is `:87` ("- Read code, mocks and documents to learn
  how the product behaves today, and write what you"), a product-level bullet that stays. Insert D1's
  section after `:31`, before `## The documents are the truth` (`:32`). Skip `{{DOCS}}` unless needed.
- `plan-plugin/skills/plan/SKILL.md:117-127`: "After establishing these conventions, load loom's
  `loom-plan-writer` skill. Let it own every part of plan authoring...". Add D2's sentence. `:129-133`
  ("You may give each plan to its own subagent...") takes "a subagent that authors a plan follows it too".
- `skills/loom-plan-writer/SKILL.md:60` (Section 1, heading `## 1. Ground Every Claim (READ THE SEAM)`):
  the opening sentence "...locate it with the source graph and read the complete relevant behavior,
  including callers and failure paths." Reword it so `read the complete relevant behavior` is gone and the
  meaning stays: learn the complete relevant behavior, callers and failure paths included, from targeted
  ranges or the `Explore` reports of Section 2. Keep checklist `:63-74`; D3's added statement contains the
  exact phrase `counts as the read` (an `Explore` report that quotes `file:line` evidence counts as the
  read; the planner opens the cited range for every claim the plan states as fact).
- Same file `:81-89` (`### Explore first`): "1. Read `doc/loom/knowledge/INDEX.md` and the relevant
  sections; query the source graph..." and "2. Group independent exploration into as few `Explore`
  assignments as useful; a bounded seam needs no exploration fan-out." Rewrite per D3.
- Same file `:208` (`**Lead engineer.**`): "...whose design and integration need one owner, and whose work
  splits into 2-3 narrow pieces..." and "pieces that share no design decision go to workers directly."
  Restate D4. `:235` names the lead for a sub-system row; keep.
- `references/authoring-detail.md:66` ("`loom-lead-engineer` for a self-contained sub-system (below)") and
  `:68-86` (`### Lead engineer rows`): the three bullets `:72-76` become D4's conditions; `:78` ("Do not
  use one for a small change, a single-file fix, or one hard piece...") becomes D4's not-for list. Keep
  the heading, `:80-81`, the YAML example and the line-wrapped phrase "behind interfaces the plan can
  state" (`:72-73`; the lead's outer interface, common.md D4).
- `references/parallelization.md:5`: "Each coordinator is a `loom-lead-engineer` (opus; `model: sonnet` when
  its territory's integration needs no judgment)...". Add D6: a territory of more than three workers runs
  in waves of at most three. `:28` stays.
- `skills/loom-orchestration/SKILL.md:70` (Rule 6 row `**Lead engineer**`): "One self-contained sub-system
  needing one design and integration owner, split into 2-3 narrow pieces; NOT for small changes or a
  single-file fix". Restate D4 in cell length. `:107-109` (coordinators spawned as `loom-lead-engineer`,
  `model: sonnet` unless integration needs judgment) is D4's second use; keep.
- Same file `:129` (coordinator preamble): "Spawn workers via the Task tool BY AGENT TYPE
  (loom-software-developer = haiku; loom-software-engineer = sonnet) and never pass `name`...". D6: add
  `Explore` (`model: haiku` to locate, sonnet to read behaviour, `effort: high`) and the other tiers as
  `name = tier` pairs only: `loom-software-developer = haiku; loom-software-engineer = sonnet;
  loom-senior-software-engineer = opus`, never a bare `loom-` agent name (D6: `agent_type` in
  `commands/usage/sections/agents.rs` skips only the `name = tier` form, so a bare name would mislabel
  coordinators in `loom usage`). Keep the opening line `COORDINATOR ROLE - YOU ARE A SUBAGENT COORDINATING WORKERS (ONE LEVEL
  ONLY):` (`commands/usage/sections/lifecycle.rs:172`, `agents_tests.rs:76` match it).
- Same file `:206-211` (Rule 7 point 3, mirrored by `BLOCK_B`): "LEAD (loom-lead-engineer, opus, effort
  medium) owns one self-contained sub-system whose design and integration need one owner and whose work
  splits into 2-3 narrow pieces: it designs it, briefs at most 3 typed subagents and validates their work;
  never a small change or a single-file fix." Restate D4 here and in `BLOCK_B`.
  `:41-44` and `:176-179` already carry the no-sweep rule.
- `CLAUDE.md.template:116` (Rule 7 row): "| `loom-lead-engineer` | Opus (effort medium) | One
  self-contained sub-system split into 2-3 narrow pieces: designs it, leads at most 3 typed subagents,
  verifies their work; never a small or single-file change |". Restate D4 in the cell. `:126`: its last
  sentence ("A sub-system needing one design owner goes to `loom-lead-engineer`; one hard piece, to
  `loom-senior-software-engineer`.") repeats rows `:115-116` and holds a banned old wording: cut it. The
  template has no no-sweep rule: put it as a clause in the `Explore` row `:118` ("Codebase exploration past
  one lookup"; a main session on opus or fable never sweeps the codebase itself), or as a sentence under the
  table when the bytes allow. The template must contain `never sweeps the codebase itself`.
- `agents/loom-lead-engineer.md`: `:3` frontmatter `description` (one line, "Owns one self-contained
  sub-component... Not for small changes or a single-file fix."), `:16-27` `## When to Use` ("Versus the
  stage's main agent spawning workers directly: when the pieces share no design decision beyond what the
  main agent's briefs settle..."), `:45` ("**At most 3 subagents out at once.**"), `:70-73` (Workflow 1:
  "Past one graph lookup or one ranged read, send an `Explore` member..."). D4 into `When to Use`; D5 into
  Team and Workflow: never sweep, all reading to `Explore`, all implementation beyond the small-change test
  to typed members, a lead handed a single piece delegates it to one typed member and says in its report
  the work needed no lead, and 3-at-once is a concurrency limit (larger teams run in waves).
- `agents/loom-advisor.md:39`: "Spawn only `Explore`, by agent type: `model: sonnet` when the answer
  requires reading behavior, `model: haiku` for locate-only sweeps..." Add `effort: high`.
- `README.md:1378` (agent table row: "Owns one self-contained sub-system whose work splits into 2-3 narrow
  pieces: designs it with a team of at most 3 typed subagents... never small changes or a single-file
  fix") and `:1387` ("`loom-lead-engineer` is the one implementer type that spawns subagents. It fits a
  stage that holds a self-contained sub-system whose design and integration need one owner..."): restate
  D4 in both. `:549` (Rule 7 summary bullet) has the no-sweep clause and never names the lead: leave it.
  No other README sentence covers either rule.
- `doc/product/feat-planner/section_09.md:110-128` (`## The common brief`, "The body states, in this
  order:", six items): add an item for the new section directly before "**The documents are the truth, and
  the next session starts cold.**" and renumber. Leave the `loom plan is ending this session` block alone.
  Also correct the sentence near `:94-95` that says the subagent tool takes no effort parameter: the spawn
  accepts `effort` (`loom-hooks/spawn-guard.sh` sets it on the spawn input) and the frontmatter sets the
  default.

## Pinned text you must not break

- `tests_doctrine.rs` + `tests_doctrine_blocks.rs`: `ORCHESTRATION_SKILL.contains(BLOCK_B)` byte for byte,
  indentation and line breaks included; the plan-writer skill must not contain `BLOCK_B`. `BLOCK_B`
  (`tests_doctrine_blocks.rs:26-106`) is Rule 7 points 1-5. D4 touches one sentence, "LEAD (loom-lead-engineer,
  opus, effort medium) owns one self-contained sub-system ... never a small change or a single-file fix."
  (`BLOCK_B:80-85`, skill `:206-211`). Reword the Explore sentence (`BLOCK_B:50-53`, skill `:176-179`) only in
  both copies. `BLOCK_B` keeps the terra, sol and luna model constants and `CODEX (effort high)`. It is a
  raw string: never write `"#` in it. `no_guidance_surface_still_tells_a_subagent_to_verify` scans the
  template, both skills and every `agents/*.md` for `RETIRED_PHRASES` (`tests_doctrine_blocks.rs:132-217`,
  e.g. backticked `effort: xhigh`, "take the work over", "THE MAIN AGENT NEVER IMPLEMENTS"). `BLOCK_C`
  (`tests_doctrine_waiting.rs`, skill `:96-105`) and `BLOCK_E` (`tests_doctrine_v2.rs:37`, skill `:278`)
  are byte-pinned too.
- `allocation_contract_tests.rs`: the lead file keeps frontmatter `model: opus`, `effort: medium`,
  `maxTurns: 1000`, `Agent` in `tools:`, and the strings `Skill(skill="loom-orchestration")`,
  `At most 3 subagents out at once`, "Never** spawn", then the name `loom-lead-engineer` in backticks and
  "(no recursion)", and "Never run", then `loom subagents watch` in backticks. The template, the
  orchestration skill and the plan-writer skill contain the backticked name `loom-lead-engineer`; the
  template contains the row prefix "| `loom-lead-engineer` | Opus (effort medium) |"; the skill keeps
  `OPUS (loom-senior-software-engineer, effort medium)`.
- `session_start_doctrine_contract_tests.rs` (`## Session start` of the skill, whitespace collapsed):
  "knowledge `INDEX.md`", "unless the project configures another docs root",
  `loom knowledge context --query`, `loom map --outline|--find-all|--impact`, "`Explore` subagent",
  "`model: haiku`", `sonnet`, "`effort: high`", `never sweeps the codebase itself`; the knowledge
  `INDEX.md` before `.loom/work/signals/`.
- `exploration_doctrine_contract_tests.rs` (`BLOCK_B`, skill, plan-writer skill, `codex-implementers.md`;
  lowercased): each contains `bounded explor`, `owned` or `it owns`, `open-ended exploration`,
  `debugging`, and none the `OLD_WORDING` phrases ("claude fits exploration,", "codex may take
  debugging"). Leave the codex-lane sentences (skill `:179-192`, plan-writer `:179`) alone.
- `tests_guidance_manifest.rs`: 40 frozen whole template lines. In your regions: `### 6. SUBAGENTS` with
  its four bullets, `### 7. SKILLS, AGENTS, AND MODEL CHOICE`, hard stop `6. **DELEGATION** — a cost
  decision, tokens times model tier: beyond a small change, the main agent delegates. (Rule 7)`, and the
  relocation needle `Fable-tier work has no pinned agent type` (`:122`). Rule 12 items `1.`-`4.`
  (`:167-170`) and the Rule 14 bullet are frozen too.
- `tests_size.rs` (`.len()` bytes): `wc -c` today is `CLAUDE.md.template` 20301 against
  `CLAUDE_MD_TEMPLATE_MAX_BYTES` 20_301, and `skills/loom-orchestration/SKILL.md` 25269 against
  `ORCHESTRATION_SKILL_MAX_BYTES` 25_269. Never edit the caps or the file.
- Template, others: the `## KNOWLEDGE-FIRST` body equals `KNOWLEDGE_CONSUMPTION_CONTRACT`
  (`tests_doctrine_prefixes.rs:109`): do not edit it. `tests_commit_timing.rs:44,77-92`: `When to commit —
  at exit.`, `never mid-stage`, the filing exception, exactly one `commits happen ONLY as the final step of
  the stage`. `codex/limits_contract_tests.rs` needs the exact `1500 s deadline` in the template row containing
  `--model <tier>` and in `skills/loom-orchestration/SKILL.md` (it starts line 112 at HEAD): a reflow that
  splits it breaks that test. `loom/src/assets/tests.rs` reads `skills/loom-plan-writer/SKILL.md`. `tests_doctrine_gate.rs`: the skill keeps `loom check`, `--criterion`,
  "no `loom check` runs between the last review round and it", `models.code_reviewer_model` and the
  reviewer-brief sentence.
- `loom/src/planning/guidance/tests.rs` (reads `brief::common_brief`): the heading-order test at `:156`
  pins the `##` headings in order; the new heading sits between two and breaks nothing. Newline pins, all
  in sections you leave alone: `:189` ("Do not ask", newline, two spaces, "a waiting question again"),
  `:236` ("...notice if it", newline, "changed?"), `:201` ("...summaries the turn", newline, "made out of
  date"). The brief must not contain `loom-plan:summary`, `loom-plan:overview`
  or `summary status` (`:202`), nor a surviving `{{DOCS}}` (`:329`). `:132` compares the closing message
  with `section_09.md`. `:389` requires `plan-plugin/skills/plan/SKILL.md` to keep `loom plan check` and
  `Do not rebuild summaries` and never name `summary status`; `:374` requires `Implements:` and
  `loom-plan-writer`.
- `loom/tests/planning_guidance_contracts.rs`: renders the plugin's skills (the `SKILLS` list at its top)
  and reads `plan-template.md`; it pins no plan-skill text. `loom/tests/token_optimization_contracts.rs:153-201`: the four agent files keep an
  integer `maxTurns` of at least 150. `loom/tests/integration/hooks_spawn_guard_cases.rs:42` needs
  `loom-lead-engineer (opus` in the guard's stderr; it comes from `loom-hooks/spawn-guard.sh:120`, not yours.

## Byte budget

Both capped files sit on their caps, so each added byte is paid for in the same file.

- Template, measured with `wc -c` (re-measure before and after): the lead row about +220; the no-sweep
  rule +110 as a sentence or about +65 as a clause in the `Explore` row (`:118`). Usable cuts: `:126` last
  sentence 120 B; `:124` "Pick the lane per piece ... quota allows." 114 B (repeats the Codex row `:120`);
  `:196` "Reading too little and guessing is a defect (Discipline A)." 60 B (restates `:43`); the bold lead-in
  sentence of `:165` (about 74 B, repeated by row `:178`), provided "a subagent reports its mistakes and the
  main agent writes them" stays and still reads as an outside-a-stage rule. Refused: `:88` is the only
  place the template bans `git add -A` and `git commit`. With the clause in the `Explore` row the sum is
  under the cap without `:165`.
- Skill: the Rule 6 row about +90, `BLOCK_B`'s lead sentence +150 (the same bytes in
  `tests_doctrine_blocks.rs`), the preamble +140. Candidates outside `BLOCK_B`, `BLOCK_C`, `BLOCK_E`:
  `:321-328` (`## Reference`: lifecycle line, handoff format, "cite code as `src/auth.ts:45-120`")
  restates `loom handoff`'s output and the brief rule at `:238` (-380); `:289-310` (the eight-step "What
  `loom stage complete` checks" list) is output `loom stage complete` prints itself, and no test under
  `loom/src/orchestrator/signals/` pins it (run `rg -n 'goal-backward' loom/tests loom/src` first;
  shorten, do not delete, about -1000); `:112-113` "The lane is chosen per piece, never per stage; the
  coordinator still does not verify." repeats Rule 7 point 3 (-60); `:234-235` (the `Routing:` sentence)
  repeats template `:124` (-190, cut from one file only).

## Constraints

- `CLAUDE.md.template` Rule 19 (the writing-style table) governs every sentence in every file.
- Current truth only: no dated wording, no "previously", "used to", "replaces".
- `never sweep the codebase yourself` (the lead file) and `loom knowledge context --query` (the D1 section
  of `common_brief.md`) each stay on one line: the plan's wiring checks match the literal with single
  spaces and no line break (`loom/src/verify/goal_backward/wiring_v2.rs` uses `regex::escape`).
- Team note: the skill text and `BLOCK_B` in `tests_doctrine_blocks.rs` go to one member (byte equality);
  the template with its frozen lines and cap goes to one member.
- Do not edit `doc/loom/knowledge/`, the project `CLAUDE.md`, anything under `~/.claude` (installed copies
  update when the operator reinstalls), `tests_size.rs`, or `loom-hooks/spawn-guard.sh`.
- Every fenced block names its language; repo-relative paths only; no user names or home paths.
- `section_09.md`: the list of the brief's parts gains the new section.
- Record mistakes and decisions with `loom memory`, never `loom knowledge`.
- Report only: `skills/loom-plan-writer/references/codex-implementers.md:20` also describes the lead; it
  is not yours.

## Acceptance

From the repository root. All five frozen tests and every pinned test above pass, and:

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::
cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts
cargo test --manifest-path loom/Cargo.toml --test token_optimization_contracts
cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib assets::
web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/parallelization.md agents/loom-lead-engineer.md agents/loom-advisor.md plan-plugin/skills/plan/SKILL.md loom/src/planning/guidance/text/common_brief.md doc/product/feat-planner/section_09.md README.md
```

The template is not markdown-linted: MD046 fails on it at HEAD (Rule 4's fenced block, which is frozen);
do not fix that. Never the whole suite, `loom check` or git.

## Report

Files changed by member; both capped files' bytes before and after (`wc -c`); the tightening candidates
you took and those you refused, with the pin that stopped you; each test file you edited with its
literal; each command with its result and counts; anything unresolved; and that a read-only
`loom-code-reviewer` pass is warranted.

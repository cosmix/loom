# routing-guidance: shared context

Read this before your own brief. Paths are relative to the repository root. Line numbers were
read at the plan's base commit; locate by text (`rg -n`) when a line has moved.

## The routing this stage writes down

| Work | Agent | Model and effort |
| --- | --- | --- |
| Locate: paths, symbols, call sites, where a string occurs | `Explore` | haiku, `effort: medium`. An `Explore` spawn with no `model` now resolves to haiku |
| Read behaviour across files | `Explore` | `model: sonnet`, `effort: medium`; `effort: high` only to trace concurrency or a state machine |
| A piece whose brief settles every decision: wiring, registration, boilerplate, fixtures, renames, doc sync, contained unit tests, mechanical review fixes | `loom-software-developer` | haiku; frontmatter stays `effort: high`; the caller passes `effort: medium` for mechanical edits |
| Work needing exploration, test iteration, stateful verification, behavioural review fixes | `loom-software-engineer` | sonnet, frontmatter `effort: medium`; the caller passes `effort: high` to debug or to converge failing tests |
| Architecture, concurrency, security, unknown-cause bugs | `loom-senior-software-engineer` | opus, `effort: medium` (unchanged) |
| Codex units | native worker | `gpt-6.1-terra` (`--effort medium` for boilerplate and wiring, else high), `gpt-6.2-sol` at high for substantial units, `gpt-6.2-astra` or `gpt-6-luna` only on explicit request |

Never haiku: an open decision (module visibility, a trait or API choice), a bug of unknown
cause, concurrency, security-sensitive code, a data-loss path, multi-step stateful git, a
backgrounded server or a browser journey.

Stage-type defaults the texts must state after this plan (the `routing-runtime` stage changes
the code): `standard` sonnet / medium, `knowledge` sonnet / medium, `knowledge-distill` sonnet /
medium, `integration-verify` sonnet / high; first-round reviewer opus / medium; contract writer
sonnet / medium.

## Text rules that tests enforce

- Byte ceilings, checked by `orchestrator::signals::tests_size` and
  `orchestrator::signals::delegation_doctrine_contract_tests`: `CLAUDE.md.template` at most
  21,000 bytes, `skills/loom-orchestration/SKILL.md` at most 25,600,
  `agents/loom-software-developer.md` under 2,000. Never raise a ceiling. Measure with
  `wc -c` before and after.
- Retired phrases (`RETIRED_PHRASES` in
  `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`) must appear in no guidance file,
  among them: "`effort: xhigh`" in backticks, "haiku stays rare and trivial", "luna-tier work
  to haiku", "150,000", "600,000". Read the list before writing new sentences.
- Phrases that must stay: "never sweeps the codebase itself" in `CLAUDE.md.template`, the
  orchestration skill's Session start and the plan-writer's `### Explore first`;
  "share a design decision" wherever it stands; the template's lead row prefix
  ``| `loom-lead-engineer` | Opus (effort medium) |``; "1500 s deadline" and `--model <tier>`
  on the template's Codex row; "CODEX (effort high)", "bounded explor", "open-ended
  exploration", "unknown-cause debugging", "failing-test convergence" in Rule 7 of the
  orchestration skill; "waves of at most three" in
  `skills/loom-plan-writer/references/parallelization.md`; "counts as the read" in the
  plan-writer's Section 1; "navigation kit" in `references/codex-implementers.md`.
- Every `loom ...` command a guidance file names must be a real subcommand
  (`tests_doctrine_commands`).
- Writing style (the template's Rule 19): short declarative sentences; no "not X, but Y"
  contrast, no trailing "..., not Y", none of: robust, seamless, crucial, leverage,
  first-class, load-bearing, honestly. State the rule and stop.
- Markdown: every fenced block names a language; tables keep their column count.

## Rules for every worker

- Touch only the files your brief lists as owned.
- No git commands that write, no `.loom/` paths. The stage's main agent commits.
- Rust edition is 2021; format only your own files with `rustfmt --edition 2021 <files>`.
- Report: files changed, the commands you ran with their results, byte counts where a ceiling
  applies, anything unresolved.

## Explore callers

After unit G1 an `Explore` spawn with no `model` runs on haiku. Every text that spawns
`Explore` to read behaviour names `model: sonnet`: the knowledge-bootstrap prompt
(`loom/src/commands/knowledge/bootstrap/prompt.rs:35`, unit G2) and the plan-writer's
knowledge-bootstrap bullets (`skills/loom-plan-writer/SKILL.md:136`,
`references/bookend-stages.md:9`, `references/plan-template.md:57`, unit G3).

## Codex signal text

The stage signal and the spawn guard are what a stage's main agent reads, so they state the
same Codex rules as Rule 7 and the plan-writer:

- Native section (`loom/src/orchestrator/signals/format/codex_native.rs:38-50`, unit G2): the
  START line keeps `--effort {EFFORT}` (high). After the hard-unit sentence add "Pass
  `--effort medium` for a terra unit that is boilerplate or scaffolding." Beside the luna tier
  line add "`--model gpt-6.2-astra` only when the user or plan asks."
- Mixed-lane paragraph (`format/codex.rs:45-50`, unit G2): "luna: only when the user or plan
  asks" becomes "luna and astra: only when the user or plan asks".
- `effort_doctrine_contract_tests.rs` is not edited and must still pass: it requires
  `--effort high` and no `xhigh` outside the hard-unit sentence.
- `signal_sections_keep_their_bytes` (`format/sections_contract_tests.rs`, implementers codex
  and claude at `:85`) pins the length and SHA-256 of each section; unit G2 updates only the
  rows whose text the Codex edits changed (an expected `TI-edit` event).
- The guard's native-lane refusal (`loom-hooks/_spawn_policy.sh:121-126`, unit G1) gains one
  line after the command: "Use --effort medium for a terra boilerplate unit; gpt-6.2-astra
  only on request." The command line itself is pinned by
  `loom/tests/integration/hooks_spawn_guard_codex.rs:5` and stays.
- The frozen `loom/src/orchestrator/signals/routing_signal_contract_tests.rs` (contract
  `codex-signal-states-the-terra-and-astra-rules`) checks the native and mixed sections; unit
  G2 declares it in `loom/src/orchestrator/signals/mod.rs` beside
  `mod effort_doctrine_contract_tests;` as `#[cfg(test)] mod routing_signal_contract_tests;`.

## Frozen file

`loom/tests/routing_guidance_contracts.rs` is written and frozen before implementation starts.
Read it, never edit it. It pins the haiku resolution, the escalation rules, the engineer
frontmatter, the haiku rows of the worked tables, the three plan-writer rule leads and the
astra and terra-medium text (see `g3-plan-writer.md`).

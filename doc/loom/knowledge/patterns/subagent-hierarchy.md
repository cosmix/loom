# Subagent Hierarchy

>

## Subagent Hierarchy + Ultracode Guidance

Loom teaches a 2-level subagent hierarchy (main agent → coordinator subagents → worker subagents) for large well-defined fan-out, and a per-stage `ultracode: bool` flag that licenses Workflow orchestration. The guidance is mirrored across multiple surfaces that MUST stay consistent.

**Capability facts:**

- Nested subagents are supported since Claude Code 2.1.172 (changelog: "Sub-agents can now spawn their own sub-agents (up to 5 levels deep)"); confirmed on 2.1.175 (a subagent spawned a nested Explore agent, no flags needed). On older versions the Task tool is absent one level down; the coordinator does the work itself.
- The platform allows 5 levels; **loom caps trees at 2 by policy** (auditable file-exclusivity, bounded cost/failure blast radius), enforced via the WORKER PREAMBLE prose, not code.
- The `tools:` frontmatter in `agents/*.md` governs capability. Two agent types list `Agent` in `tools:`: `loom-advisor` (it spawns `Explore`, `agents/loom-advisor.md:4`) and `loom-lead-engineer` (it builds one sub-system with a team of at most 3 typed subagents out at once, `agents/loom-lead-engineer.md:4`). `loom-software-engineer`, `loom-senior-software-engineer` and `loom-logic-prober` are leaves. Rule 6 (`skills/loom-orchestration/SKILL.md`, "2-level cap") spawns each coordinator as `loom-lead-engineer`, with `model: sonnet` unless its territory's integration needs judgment. The spawn guard has no caller check, so a lead's typed spawns pass the gate like the main agent's (`tests/integration/hooks_spawn_guard_cases.rs::lead_engineer_spawns_a_typed_worker_inside_a_stage`). A lead waits on its team with foreground spawns: `loom subagents watch` holds one lease per parent Claude session (`commands/subagents/wait/lease.rs::acquire`) and the main agent's watch already holds it, so a lead's watch exits 4 (`Busy`). When a change declares an agent a leaf, `rg -n 'coordinat|fan-out|spawn'` the WHOLE agent file: coordinator prose left anywhere in it contradicts its `tools:` line.
- **Model-inheritance trap:** an untyped spawn defaults to the spawning session's model — on an `opus` session that silently makes every worker opus. Hence "spawn workers BY AGENT TYPE" on every surface. Inside a gated stage the spawn guard denies an untyped spawn; outside one it denies a spawn that names no `model` and warns on one that names it, and rewrites neither ([hook-system.md](../architecture/hook-system.md#spawn-guard-untyped-spawns-loom-hooksspawn-guardsh)). [Mistake](../mistakes/plan-authoring.md).
- **Ultracode licensing:** Claude Code's Workflow tool requires explicit opt-in; the documented trigger is the literal keyword `ultracode` in the session's prompt. Loom controls every spawned session's initial prompt, so `stage.ultracode` injects the keyword at spawn (`orchestrator/terminal/launch/prepare.rs::initial_prompt`, the `SessionType::Stage` arm).
- **Ultracode fan-out is Claude-only.** The stage's main agent starts native Codex workers (`loom subagents start --provider codex`) and agy workers (`loom subagents start --provider agy`) outside the Workflow; the lane's own signal section holds the launch rules ([agy worker lane](../architecture/agy-worker-lane.md)).
- **Plan-authoring preference:** one ultracode stage is preferred over three or more parallel sibling stages performing the same operation across disjoint file sets — fewer worktrees, fewer merges. The tradeoff is cost, roughly 15x the tokens of a single session with up to ~16 agents concurrent; full guidance lives in `/loom-plan-writer`.
- **Codex takes well-specified first implementations.** The `implementers` list licenses the native lane by membership. The main agent starts each unit with `loom subagents start --provider codex --unit-id <unit-id> --brief <absolute brief path> --model <tier> --effort high`. Use `xhigh` for a unit the plan marks algorithmically hard, and `medium` for a terra boilerplate or scaffolding unit. Terra takes routine implementation, integration tests, boilerplate, scaffolding and simple unit tests. Sol takes substantial well-specified units, or first implementations where a Terra attempt produced no usable work. Astra and Luna run on user or plan request. Keep open-ended exploration, fixes, verification and review with Claude. See [Native Codex Workers](../architecture/codex-concurrency.md).
- **Codex availability.** `codex::codex_lane()` checks CLI discovery and boundary qualification. An unavailable lane sends Terra and Sol work to Sonnet and simple units to Haiku. `loom run` reports the reason.
- **Lanes are a PER-SUBAGENT choice, not a per-stage mode.** `implementers` is a list of licensed lanes; listing one makes it available, not mandatory. One stage — and one fan-out wave — may hold codex and sonnet workers side by side. File exclusivity is enforced ACROSS lanes: a codex worker and a sonnet worker writing one file is lost work exactly as two same-lane workers would be, so keep ONE file-ownership table covering every worker in every lane, with each row's lane noted.
- **One owned `loom subagents` wait, not deadlines.** Checking on subagents goes through the `loom subagents` CLI, never a hand-rolled poll loop. Spawn every worker first and capture each worker ID — the Claude agent ID from the spawn result, or the Codex unit ID assigned by `loom subagents start --unit-id` — then run exactly ONE `loom subagents watch --worker claude:<agent-id> --worker codex:<unit-id> --timeout 3600` (one `--worker` per worker; `--session` names only the Claude parent UUID, to disambiguate) through the Bash tool's `run_in_background`: it binds that worker set once, holds one lease for the parent session, prints one initial and one terminal record (human mode also prints one progress line per active native Codex worker between them, at most once per `PROGRESS_EVENT_INTERVAL_SECS`; the JSON stream stays exactly the two records), then exits — the harness re-invokes the session when it exits, and no request is made while it waits. The bare `--timeout <secs>`-only form with no `--worker` is REJECTED (`loom/src/commands/subagents/mod.rs`). Do not re-arm a foreground watch every few minutes, and do not poll with `git status`, `wc -l`, `ls`, or similar. `loom subagents list`/`harvest` give a one-shot look at per-subagent state (`done`, `tool-wait`, `generating`, `unknown`) and remain one-shot diagnostics only, never a wait substitute. Exit codes: 0 every bound worker has fresh correlated success evidence; 2 the wait deadline passed (NOT proof any worker died); 3 a bound worker failed or was cancelled; 4 a wait for this parent session already exists (`AlreadyWaiting` same set, `Busy` different set); 5 worker identity or terminal evidence is unknown (never success); 6 a bound worker is hung (stalled past the budget). Three death-judgment cases, not one: (1) `done` but silent — harvest from disk and proceed immediately, a missing notification is not a missing result; (2) `tool-wait`/`generating` — genuinely alive, KEEP WAITING ON THE BACKGROUND WATCH (do not re-arm), slow is not dead; (3) idle past the budget with no transcript growth — the only case with positive evidence of death, `TaskStop` it, confirm it stopped, then RE-DELEGATE the remainder to a fresh subagent, never absorb the work into yourself (hard stop 6). `--timeout` (3600 normal) and per-stage `subagent_timeout_secs` (default 300) are DIFFERENT numbers for different purposes: `--timeout` is how long the one background watch itself blocks; `subagent_timeout_secs` is the idle budget for a stall and is never passed as `--timeout`. A silent stage session is warned after one budget, killed and re-queued after `STALL_ESCALATION_MULTIPLIER` budgets, and parked after `MAX_STALL_RECOVERIES`; holds (a running subagent among them) keep the kill back. A recorded `SubagentHandback` is terminal evidence for `watch`, `list` and `harvest` (`agent_state/handback.rs`). Canonical text: `skills/loom-orchestration/SKILL.md` Rule 6, BLOCK-C, pinned by `tests_doctrine_waiting.rs` (`block_c_lives_in_the_orchestration_skill`, `block_c_absent_from_every_stable_prefix`, `block_c_pins_the_owned_wait_contract`); `CLAUDE.md.template` Rule 6 keeps a one-bullet summary of the wait and points at the skill. **Named workers and stage-only scope:** the watch binds inside a loom stage session; interactively it exits 5 with `LOOM_STAGE_ID is required`, so the harness completion notification is the only signal there. A named spawn id (`<name>@session-<hex>`) is refused by `wait/model.rs`. Spawn without `name` or use the Agent tool's completion notice. A stalled Codex invocation is cancelled through `loom subagents cancel`.

**Canonical keyword table (wording changes must update ALL listed surfaces):**

| Exact phrase                                                                                  | Must appear in                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `2-LEVEL CAP` (lower-case "2-level cap" in the skill)                                         | `skills/loom-orchestration/SKILL.md` (Rule 6), `skills/loom-plan-writer/references/parallelization.md`, `agents/loom-senior-software-engineer.md`, `agents/loom-lead-engineer.md`                                                                                                                                                                                                                                                                                                                                                            |
| `Workers NEVER spawn subagents`                                                               | `skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/SKILL.md`, `skills/loom-plan-writer/references/parallelization.md` and `authoring-detail.md`, `agents/loom-lead-engineer.md`                                                                                                                                                                                                                                                                                                                                                |
| `DISJOINT` (phrasing may vary: territories / file territory / worker file sets)               | all hierarchy surfaces                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `compact summary` (any case)                                                                  | `skills/loom-orchestration/SKILL.md` (the coordinator preamble)                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `BY AGENT TYPE`                                                                               | `skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/SKILL.md` and its references, `tests_doctrine_blocks.rs` (`BLOCK_B`)                                                                                                                                                                                                                                                                                                                                                                          |
| `ultracode`                                                                                   | `skills/loom-plan-writer/SKILL.md` and `references/parallelization.md`, `plan/schema/types.rs`, `models/stage/types.rs`, `signals/format/sections/semi_stable.rs`, `signals/generate.rs`, `signals/tests_cache.rs`                                                                                                                                                                                                                                                                                                       |
| Native Codex | `CLAUDE.md.template` Rule 7, `skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/references/codex-implementers.md`, `orchestrator/signals/format/codex_native.rs` and `effort_doctrine_contract_tests.rs` |
| Threshold                                                                                     | `more than ~6 independent worker tasks` → hierarchy; `~6 or fewer` → flat (all decision surfaces)                                                                                                                                                                                                                                                                                                                                                                                                            |

**Surface inventory:**

1. `skills/loom-orchestration/SKILL.md` — the canonical home of the orchestrator doctrine beyond the template: Rule 4 commit timing, Rule 6 (shapes table, file-ownership table, coordinator/worker preambles, `2-level cap`, BLOCK-C waiting protocol), Rule 7 model allocation (BLOCK-B) and the plan-version-2 stages section (BLOCK-E). BLOCK-F (stage exits) is not in the skill; it lives in the three stable prefixes. Rule 5's subagent preamble text lives only in `CLAUDE.md.template` Rule 5 and `loom-hooks/_subagent-preamble.txt`, which `subagent-start.sh` delivers to every typed subagent as SubagentStart context; the skill's coordinator and worker preambles open with it by reference. `CLAUDE.md.template` carries the hard stops and a body for every rule 1-19, 3b and 9b included (Rule 6's four binding bullets, Rule 12's four steps, Rule 14's bullets, Rule 7's agent table with the native Codex and agy launch rows and a one-paragraph allocation summary). `loom/src/orchestrator/signals/tests_size.rs` caps the template at `CLAUDE_MD_TEMPLATE_MAX_BYTES` and the skill at its own `ORCHESTRATION_SKILL_MAX_BYTES` (read the values there); both are set to the measured sizes, so any growth needs a trim or an operator's raise (see [doctrine-cross-surface.md](doctrine-cross-surface.md)); `tests_guidance_manifest.rs` is the relocation manifest that keeps every item moved out of either file findable in its new home
2. `skills/loom-plan-writer/SKILL.md` — §4 criteria-keyed strategies block (1/2/2a/2b/3 — deliberately NOT a ranking), decision table `>~6 worker tasks?` column, HIERARCHICAL EXECUTION PLAN BLOCKS subsection, ULTRACODE STAGES subsection, §5 description requirements, Example 5 (flat-12 vs 3×4 honest cost comparison), the codex install/scope subsection
3. `orchestrator/signals/cache.rs` + `cache/blocks.rs` — for the hierarchy, the stable prefixes carry only the `LOAD_ORCHESTRATION_SKILL` pointer (`cache/blocks.rs::LOAD_ORCHESTRATION_SKILL`) and the subagent ceiling block, and no hierarchy block. Its forward reference to the codex block must spell the section name WITHOUT `##` (see pinning tests)
4. `orchestrator/signals/format/sections/semi_stable.rs` — the semi-stable section carries no delegation section (see [signal-generation.md](../architecture/signal-generation.md)); the gated "## Ultracode Mode" lives here and the gated "## Codex Implementers" (`format_codex_implementers_section`) in `format/codex.rs::format_codex_implementers_section`
5. `orchestrator/signals/recovery_format.rs` — the recovery signal embeds ONLY the stable prefix, so every GATED section must be re-emitted here explicitly (the codex and subagent-budget sections) or a recovered stage silently loses it
6. `orchestrator/terminal/launch/prepare.rs` (`initial_prompt`) — spawn-prompt ultracode keyword (Stage sessions only; merge/knowledge spawns don't need it)
7. `agents/loom-lead-engineer.md` is the typed coordinator: it loads `loom-orchestration` before its first spawn, keeps at most 3 subagents out at once, never spawns another lead, a reviewer, the prober or the advisor, starts no codex unit, and leaves git and `loom check` to the stage's main agent. `agents/loom-software-engineer.md` and `agents/loom-senior-software-engineer.md` are both leaves (no `Task` in `tools:`); `## Delegation` in the engineer file names the worker role; the senior file's Delegation section makes the senior engineer implement its own work and, when more than about 6 well-defined parallel tasks remain, report that and propose a split into 2-4 disjoint coordinator territories for its caller to spawn
8. `orchestrator/signals/tests_doctrine_blocks.rs` (`BLOCK_A`, `BLOCK_B`, `BLOCK_D`, `RETIRED_PHRASES`) and `tests_doctrine_waiting.rs` (`BLOCK_C`) — VERBATIM Rust consts pinning the doctrine text across surfaces, consumed by `tests_doctrine.rs`; `BLOCK_B` additionally asserts it contains `CODEX_IMPLEMENTER_MODEL_TERRA`/`_SOL`/`_LUNA`/`_ASTRA`/`CODEX_IMPLEMENTER_EFFORT` (`tests_doctrine.rs::block_b_agrees_across_every_surface`). These consts live in NO subagent's file territory, so a fan-out plan that edits the prose surfaces will orphan them — assign them explicitly

**Pinning tests:** `signals/cache/tests.rs::test_generate_stable_prefix_contains_required_sections`, `tests_cache.rs::test_signal_ultracode_section_gated`, `test_signal_codex_implementers_section_gated` and `test_recovery_signal_carries_codex_implementers_section` (the last two assert the MIXED case — codex licensed but not preferred — still gets the doctrine, on the normal and recovery paths), `tests_doctrine.rs::block_a_agrees_across_every_surface` / `block_b_…` / `block_d_…`, `tests_doctrine_waiting.rs::block_c_*`, `tests_doctrine_prefixes.rs`, `tests_size.rs` (byte ceilings), `plan/schema/tests/ultracode_tests.rs` and `implementer_tests.rs` (parse/default/order/empty/duplicate/advisory), `commands/init/tests.rs` (definition→stage propagation incl. listed order), `tests/integration/implementer_defaults.rs` (plan + stage-file defaults and mixed round-trip).

**Gated-section trap:** a gated section's test is a NEGATIVE assert on its exact header (e.g. `!content.contains("## Codex Implementers")`). Any pointer to that section written into the ALWAYS-emitted stable prefix must therefore NOT spell the header with its `##` marks, or the negative assert can never pass.

**Consistency greps (run after any wording change):**

```bash
rg -n "2-LEVEL CAP|2-level cap" skills/loom-orchestration/SKILL.md skills/loom-plan-writer/ agents/
rg -n "Workers NEVER spawn subagents" skills/loom-orchestration/SKILL.md skills/loom-plan-writer/
rg -n "BY AGENT TYPE" skills/ loom/src/orchestrator/signals/tests_doctrine_blocks.rs
rg -n "ultracode" skills/loom-plan-writer/ loom/src/plan/schema/types.rs loom/src/orchestrator/signals/
rg -n 'subagents start --provider codex' CLAUDE.md.template skills/ loom/src/orchestrator/signals/
rg -n "HIERARCHY SECOND" skills/   # must be ZERO hits (criteria-keyed, not ranked)
```

**Watch item:** whether Claude Code hooks (PreToolUse etc.) fire identically for depth-2 subagents is undocumented upstream. Loom's `commit-filter` detection walks the process tree (nearest claude ancestor vs `LOOM_MAIN_AGENT_PID`) and is depth-agnostic by construction, and a lead's team members, depth-2 subagents, carry their own `agent_type` in every hook payload, which classifies them as subagents at any depth (`hooks/guard/identity.rs::payload_verdict`, `loom-hooks/_identity.sh::loom_payload_agent_verdict`); re-verify on major Claude Code upgrades. Separately, PreToolUse hooks do NOT see commands codex runs internally — codex is handed `workspace-write` with approval `never`, so never give it a `.loom/work/` path.

## Model Playbook: Orchestration Model Is Per Stage Type, Configurable

Every stage's main agent runs the model and reasoning effort configured for its stage type
(`models/stage/defaults.rs::default_model` / `default_reasoning_effort`): `knowledge` and
`integration-verify` default to opus, `standard` and `knowledge-distill` to sonnet; default effort
is `medium` (`standard`, `knowledge`, `knowledge-distill`) and `high` (`integration-verify`). The operator can change either per stage
type via `[models]` in `~/.loom/config.toml` (user tier) or `<repo>/.loom/work/config.toml`
(project tier, resolved per key — see conventions/model-and-effort-config.md); a plan stage's
`model` / `reasoning_effort` field overrides both config tiers for that stage. Reviewer, contract-writer,
adjudication and merge slots have their own keys
([defaults](../conventions/model-and-effort-config.md#models-keys-and-defaults)).

Savings come from **delegation, not downgrade**, and delegation is a cost decision (tokens times
model tier; BLOCK-B point 1 in `skills/loom-orchestration/SKILL.md`): the main agent makes a change
itself only when it is at most 20 lines in at most 2 files it has already read, needs no further
exploration and one command proves it (a fable main session delegates even those;
`_loom_main_edit_advisory` in `loom-hooks/post-tool-use.sh` gives a stage's main session a one-time
advisory past that size; see [hook-system.md](../architecture/hook-system.md)). Everything larger goes to subagents
spawned by agent type across these tiers (BLOCK-B point 3). The doctrine lives in
`skills/loom-orchestration/SKILL.md` Rule 7, `CLAUDE.md.template` Rule 7, `format/codex.rs`, the
agent files and the plan-writer skill; the README restates the tiers and effort.

- haiku (`loom-software-developer`, `agents/loom-software-developer.md`: `model: haiku`,
  `effort: high`, `medium` passed for mechanical edits; has the `Skill` tool and loads the skills
  its brief names): the default for a piece whose brief settles every decision (files, visibility,
  exact change, check command). It takes no open decisions, bugs of unknown cause, concurrency,
  security-sensitive code, data-loss paths, or stateful git or server verification. `Explore`
  spawns at `effort: medium` (`high` only to trace concurrency or a state machine): an omitted
  `model` gets haiku, for locate-only sweeps, and `model: sonnet` reads behaviour.
- sonnet (`loom-software-engineer`, agent-file `effort: medium`, `high` passed to debug or
  converge failing tests): pieces that need open-ended exploration or the initial iteration on
  failing tests, or are too large to brief in that detail. A piece that seems to sit between
  sonnet and opus goes to sonnet. Fixes for review findings in code a cheaper tier wrote return to
  the tier that wrote the piece and escalate only on a failed fix; a fix for codex-written code goes
  to this tier, then up the ladder.
- opus (`loom-senior-software-engineer`, agent-file `effort: medium`): architecture across
  modules, new algorithms, concurrency and distributed systems, security-sensitive code, and
  bugs of unknown cause. It implements its own work as a leaf. It takes no visual or CSS fixes,
  no mainstream feature code, and no fixes for review findings in code a cheaper tier wrote.
  Orchestrators pass no `effort` on a first attempt; a failed attempt is respawned at
  `effort: high` with every attempt and its evidence in the brief. `effort: xhigh` is no
  subagent setting; `loom-advisor`'s own frontmatter (`effort: xhigh`) is the one exception.
- opus lead (`loom-lead-engineer`, `effort: medium`): one self-contained sub-system whose 2-3
  narrow pieces across more than one file share a design decision not yet settled. Never a small or
  single-file change, one hard piece (the senior engineer), pieces whose interfaces the plan or the
  orchestrator already pinned (workers directly), or reading alone (`Explore`). It sends its reading
  to `Explore` and its implementation to typed members, at most 3 out at once (a larger team runs in
  waves), and validates their work; a failed attempt goes to `high`. Every surface that states the
  rule carries the phrase `share a design decision`
  ([doctrine surfaces](doctrine-cross-surface.md#delegation-doctrine-contracts)).
- fable: visual/UI design and extremely challenging algorithmic design; no agent type pins it,
  so the model override is explicit at spawn. Fable implements no bug fix.
- codex (effort `high`, `medium` for a terra boilerplate or wiring unit, `xhigh` only for a unit
  the plan marks algorithmically hard): first implementations only; terra, sol, and the
  request-only astra and luna, as described under
  [Subagent Hierarchy](#subagent-hierarchy--ultracode-guidance); chosen per piece by its nature and
  by quota, never first or default.

Escalation on a failed attempt moves one tier: haiku to sonnet, sonnet to opus at medium, opus
at medium to opus at `effort: high`; a codex job with no usable work goes terra to sol, then Claude. A codex-code fix goes to `loom-software-engineer`, then the ladder (`commands/subagents/fix_lane.rs` refuses a codex start after an unscoped review round).
After an opus failure at high, `loom-advisor` (fable by default, a `model` the caller may
override, read-only) diagnoses and an opus implementer at `effort: high` applies the diagnosis;
that is rare.
The codex tiers are licensed only on stages listing codex in `implementers` and require the
`codex` CLI and a qualified native boundary. If either is unavailable, Terra and Sol work goes to Sonnet and
boilerplate and simple unit tests to haiku, and `loom run` warns at startup (never aborts) — see
[Native Codex Workers](../architecture/codex-concurrency.md#codex-lane-availability). Plan authors list codex on a standard stage
with straightforward, well-specified pieces and write `["claude"]` otherwise.

## Routing, Briefs and Measurement

**Quota-aware routing.** A stage signal's `## Model Budget` section carries each provider's fresh
windows and at most one `Routing:` line: Claude under pressure sends codex-fit pieces to codex
(where licensed and available) and fully briefed pieces to haiku, codex under pressure sends them
to the matching Claude tier, and routing never moves a piece below the tier Rule 7 names or
overrides `implementers` ([signal-generation.md](../architecture/signal-generation.md#model-budget-section-formatbudgetrs)).
`loom usage --quota` prints the same section for plan authors.

**Reading by range.** A brief to an opus or fable worker names `file:line` ranges. Agents read a
plan file by range: its Overview, any Decisions section and their own stage's section.

**Frontend changes.** Implementers check for an existing message, control, component or helper before adding one, and the project's own UI conventions win; a departure is a review finding whose `rule` cites the convention (`agents/loom-code-reviewer.md`, `skills/loom-code-review/SKILL.md`, the sonnet and haiku agent files, `AGENTS.md.template`; the opus agent file carries no frontend text).

**Measurement.** `loom usage` attributes every transcript to its stage and every subagent to its
requested model without a hook ledger ([usage-evidence.md](../architecture/usage-evidence.md#attribution-without-a-hook-ledger)),
which is how a misrouting is found ([mistake](../mistakes/plan-authoring.md)).

A knowledge stage runs on its configured default (opus at medium effort unless overridden) and
delegates its code spot-reads to sonnet; the two facts are easy to conflate.

## Logic Prober (`loom-logic-prober`)

`agents/loom-logic-prober.md` (opus, `effort: high`, tools exactly Read, Glob, Grep, Bash) proves the
invariants of changed logic informally and runs at most 12 concrete probes against the steps it cannot
prove. It writes only under `$LOOM_SCRATCH_DIR/probe/` (outside a stage `${TMPDIR:-/tmp}/loom-probe/`),
plus the gitignored output of the project's build and test commands, and returns a `## Probe Report`
(Confirmed, Unconfirmed, Discharged, Unexamined). It emits no `loom-review` block, so only
`loom-code-reviewer` rounds are recorded; the reviewer stays read-only and files each confirmed probe
as a finding unless the code refutes it. A fix worker given a finding with a concrete input confirms a
failing regression test first.

**When it runs:** once per stage, when the description carries an `INVARIANTS:` line or the change
touches a logic-risk area (parsing and formats; state machines and lifecycle; trust and authorization;
check-then-use; numeric width, boundary and unit rules; concurrency, retry and partial failure; a rule
applied to a sibling case). Procedure: [review gate](../architecture/verification-v2-gates.md#logic-probe-step-0-of-the-review-loop).

**It exists only in a reinstalled loom.** Agent files are embedded at build time (`CLAUDE_AGENTS`,
`loom/build/assets.rs`) and written to `~/.claude/agents/` by `loom install-assets`; stage sandboxes
deny writes there. A plan that adds an agent type cannot spawn it in the stage that writes it, and a
later stage needs the operator to reinstall (`./dev-install.sh`) while that stage is held. The stage
signal is likewise generated by the installed binary.

**Adding a read-only agent type** also touches `KNOWN_AGENT_TYPES` (`commands/usage/sections/agents.rs`),
`READ_ONLY_TYPES` (`commands/usage/sections/lifecycle_orientation.rs`), `TYPED_AGENTS`
(`loom-hooks/spawn-guard.sh`), the embed assertion in `loom/src/assets/mod.rs` and
`loom/tests/integration/install_assets.rs`.

**No `CLAUDE.md.template` row.** Nobody picks the prober by tier (its frontmatter fixes it) and the
template's Rule 7 points are pinned as `BLOCK_B`. The orchestration skill
carries a step 0 pointer and the procedure lives in `skills/loom-orchestration/references/logic-probe.md`
(skill `references/` directories ship with the skill); `ORCHESTRATION_SKILL_MAX_BYTES` is a budget with
headroom over the skill; an addition past it needs a trim or an operator-authorized raise.

## Context Comes From Knowledge and the Graph; Exploration Is Delegated

The orchestration skill's session-start rule names, in order: the Knowledge Brief; the project's knowledge `INDEX.md` when it has one (`doc/loom/knowledge/INDEX.md` unless another docs root is configured); `loom knowledge context --query` for a specific question; `loom map` to locate code before opening a file. Exploration beyond one graph lookup or one ranged read goes to an `Explore` subagent with a concrete question and a bounded report, at effort medium (`high` only to trace concurrency or a state machine): haiku, the tier an omitted `model` gets, for locating and an explicit `model: sonnet` for reading behaviour. A main session on opus or fable never sweeps the codebase itself: it reads conclusions with `file:line` evidence. Typed subagents get the same lookup block from `loom-hooks/_subagent-preamble.txt` (delivered by `subagent-start.sh` as SubagentStart context), and the hooks answer at search time instead of naming a command ([Hooks Deliver the Answer](hooks-deliver-the-answer.md); gaps in [Knowledge Retrieval Reach](../concerns/knowledge-retrieval-reach.md)).

## Worker Rows Start at the Cheapest Tier

Every row of a worker table starts at `haiku` (`loom-software-developer`) or `codex terra`. It
moves to `sonnet` or `codex sol` only when the plan prose names the open decision or the
exploration the piece needs, and to `opus` only when it names a cross-module invariant,
concurrency or security risk that tests will not catch. A hard file and its mechanical
companions (registration, config plumbing, fixtures, contained tests, doc sync) are two rows:
the core on the tier it needs with its signature and visibility pinned, all companions in one
cheap row (`skills/loom-plan-writer/SKILL.md`).

A haiku brief settles four things: (1) exact paths, symbol names and module visibility; (2) the
exact edit, or the `file:line` pattern to copy, with no design choice left; (3) the scoped check
and formatter commands written out; (4) a self-contained task.

**Why:** haiku stops or goes wrong on an open decision (module visibility, a trait or API
choice), on multi-step stateful git, and on a backgrounded server or browser journey. The brief
removes the first and the other two go to sonnet. A haiku worker that meets an open decision
reports it; fill in the brief and respawn at haiku.

# Model And Effort Config

>

## Two Configurable Sections

`[pressure]` (`~/.loom/config.toml` / `.loom/work/config.toml`) sets the model and effort for
the three `loom pressure` steps. `[models]` sets the model and effort each stage type's
main-agent session launches with. Both are opt-in: `loom init` never writes either section into
a project config. A third pair of slots, the plan summary models, is configured through `[plan]`
(user tier) and `[planning]` (project tier); see `[plan]` Keys and Defaults below.

## Precedence Chain (per key, model and effort resolve independently)

1. Explicit per-invocation value — a plan stage's `model` / `reasoning_effort` field for stage
   sessions, a CLI flag (`--claude-model`, `--claude-effort`, etc.) for `loom pressure`.
2. Project config `<repo>/.loom/work/config.toml`.
3. User config `~/.loom/config.toml`.
4. Built-in default.

## `[pressure]` Keys and Defaults

`pressure.claude_model` opus, `pressure.claude_effort` high, `pressure.codex_model`
gpt-6.2-sol (in-family fallback, see Codex Model Fallback below),
`pressure.codex_effort` high, `pressure.address_model` opus, `pressure.address_effort` high.
`pressure.rounds` (Number, at least 1, default 1) sets the round count absent `--rounds`; a zero is
rejected on write and dropped from a project file. Precedence: flag, project, user, built-in.

`pressure.step_timeout_secs` (default 1800, zero refused) bounds how long a foreground Claude, Codex or
planner pressure step may show no progress; it also covers `loom knowledge bootstrap`
(`claude/session/bound.rs`, `pressure/models.rs::step_timeout_for`).

## `[models]` Keys and Defaults

Stage main agents (`models/stage/defaults.rs`):

| Stage type | Keys | Built-in |
| --- | --- | --- |
| `standard` | `models.standard_model` / `_effort` | sonnet / medium |
| `knowledge` | `models.knowledge_model` / `_effort` | opus / medium |
| `knowledge-distill` | `models.knowledge_distill_model` / `_effort` | sonnet / medium |
| `integration-verify` | `models.integration_verify_model` / `_effort` | opus / high |

Other sessions and subagents (built-ins in `claude.rs`):

| Slot | Keys | Built-in |
| --- | --- | --- |
| first-round reviewer | `models.code_reviewer_model` / `_effort` | opus / high |
| standard-stage first round | `models.standard_code_reviewer_model` | unset: `code_reviewer_model` |
| follow-up review | `models.code_reviewer_followup_model` | sonnet, same effort |
| contract writer | `models.contract_writer_model` / `_effort` | opus / high |
| adjudication | `models.adjudication_model` / `_effort` | opus / high |
| assertion-edit adjudication | `models.adjudication_edit_model` / `_effort` | sonnet / medium |
| merge resolver | `models.merge_model` / `_effort` | sonnet / medium |

Operator decision: the quality-gate slots (integration-verify, contract writer, first-round
reviewer) and the knowledge bootstrap stay on opus; no measurement in the tree supports
downgrading them.

Every key resolves per key, project then user then built-in. `[adjudication] model` in
`.loom/work/config.toml` is read by nothing.

- **Adjudication slot.** `DisputeKind::adjudication_slot` (`models/dispute_slot.rs`) picks
  `AssertionEdit` only for an integrity dispute with non-empty evidence whose every event is an
  assertion edit. Every other dispute is `General`. Each slot reads only its own pair: an unset
  `adjudication_edit_model` never falls through to `adjudication_model`.
- **Merge escalation.** Attempt 1 runs the configured pair. From attempt 2 the pair is raised to
  at least opus / high (`resolve_merge_from`, `fs/work_dir/config_sections/routing.rs`); a higher
  configured model or effort is kept. The attempt is the resolver counter
  ([merge resolver spawn loop](../patterns/merge-and-recovery.md#merge-resolver-spawn-loop)).
- **Reviewer.** The spawn guard compares the `model` and `effort` of every `loom-code-reviewer` spawn with the printed pair
  and denies a difference, naming the values to re-issue with; an empty configured effort is not compared, and a failing hook only warns.
  `loom stage review status <stage-id>` prints the pair the next spawn must carry as `Next reviewer: model=<m> effort=<e>` (or `Next reviewer: unavailable (<error>)`). The hidden `loom hook reviewer-model` calls
  `resolve_first_round_reviewer_model_effort`, which uses `standard_code_reviewer_model` only for
  a `standard` stage; a stage file it cannot load counts as non-standard. A config parse error
  exits non-zero. Once the stage holds a well-formed review round the hook prints the follow-up
  model; a round store it cannot read keeps the first-round model. `loom config --list`,
  `--print` and the dashboard show an unset `standard_code_reviewer_model` with the inherited
  `code_reviewer_model` value and source (`user_config/workspace.rs`).
- **Contract writer.** Its slot is independent of the stage type it writes for, and a plan
  stage's `model` / `reasoning_effort` never reaches it: a weak contract turns into disputes and
  delay. A malformed project section falls through, as for stage sessions.

## KEY-Level vs SECTION-Level Fallback

All four project-backed sections (`[pressure]`, `[models]`, `[context]` and `[planning]`) resolve **per key**: a project section that omits a key lets that key fall through to the user config, then the built-in. A keyless section changes nothing (`fs/work_dir/config_sections.rs::remove_key` drops a section once its last key goes). The runtime readers are `read_context_config` and `read_plan_config` in `fs/work_dir/`, and the web `/api/config` resolves through the same predicate.

One qualification: a project `[context]` that sets `model_window_tokens` supplies
`ceiling_tokens` (derived from that window) even when it omits `ceiling_tokens`, so a user
ceiling sized for a 1M window cannot override a plan's smaller window. The raw-layer merge in
`ContextConfig::resolve_with_user_ceiling` (`fs/work_dir/context_config.rs`) is the one place that
predicate is decided. `subagent_ceiling_tokens` and `model_window_tokens` have no user-tier key.
`loom init` writes only the `[context]` keys a plan sets.

## Resolution Code

Stage sessions resolve through `crate::fs::work_dir::resolve_stage_model_effort`. The routing
slots resolve in `fs/work_dir/config_sections/routing.rs`: `resolve_merge_model_effort(work_dir,
attempt)`, `resolve_adjudication_model_effort(work_dir, slot)` and
`resolve_first_round_reviewer_model_effort(work_dir, stage_type)`. The first two are lenient on a
malformed config, as `resolve_contract_writer_model_effort` is; the reviewer resolver is strict.
`terminal/launch/prepare.rs::model_and_effort` picks the resolver by session type. The three
`loom pressure` slots resolve through `pressure::models::resolve_for` (`PressureModels::resolve`).
The user tier for all of them goes through `crate::user_config`.

## Plan Doctrine

A plan stage omits `model` and `reasoning_effort` by default, so the stage type's configured
default applies. Set either field only as a deliberate override, and state why in the stage
description.

Subagent effort is not a `[models]` key. Agent-file frontmatter sets `loom-software-developer`
`effort: high` (callers pass `medium` for mechanical edits), `loom-software-engineer`
`effort: medium` (callers pass `high` to debug or converge failing tests),
`loom-senior-software-engineer` and `loom-lead-engineer` `effort: medium` (`high` only to respawn a
failed opus attempt) and `loom-advisor` `effort: xhigh`
([Model Playbook](../patterns/subagent-hierarchy.md#model-playbook-orchestration-model-is-per-stage-type-configurable)).

## Value Types Are a Separate Concern

This file's `[pressure]`/`[models]` keys are string-valued (model names, effort levels) and
resolved through the precedence chain above. The registry's typed read path — `ConfigValue`,
`ValueKind`, per-surface threading through CLI/TUI/web/TS/React — is a cross-cutting seam documented
separately: see [Typed Config Values](../architecture/core-abstractions.md).

## Codex Model Fallback

`loom pressure` retries an unavailable codex model within its family. `codex_model_candidates`
(`codex.rs`) parses each `CODEX_MODELS` id as `gpt-<version>-<family>`, compares versions
segment-wise (missing segment = 0, so 6 < 6.1), and orders the chain: the requested id, then
same-family newer versions ascending, then same-family older versions descending.
Every `CODEX_MODELS` family (astra, sol, terra, luna) has one member, so each chain is the
requested id alone until a second version of a family is listed. Tiers (astra / sol / terra /
luna) are never swapped. The ordering lives in `candidates_in(models, requested)`, which takes the
model list as a parameter so tests exercise multi-member chains against a synthetic list.

A run counts as unavailable only on a non-zero exit whose log has one codex error line (it
starts with `ERROR`) naming the model id and, case-insensitively, `model is not supported`,
`model not found`, `model_not_found` or `does not exist` (`unavailable_line` in
`pressure/codex_run.rs`). The `ERROR` prefix is required because the log also carries
codex's tool output and prose: a review that prints plan text or `codex_run.rs` itself quotes
these phrases next to model ids, and an unrelated failure would otherwise rerun the whole review
on the next model. The 404 form arrives as
`ERROR: unexpected status 404 Not Found: Model not found <id>`. Codex also prints a
non-fatal `Model metadata for <id> not found` warning; it matches none of those phrases and never
triggers a retry. The first attempt spawns on the caller's thread, so a spawn failure errors
before Claude starts; the runner thread then retries silently while the Claude TUI owns the
terminal, carrying each failed attempt's matched error line into a note because every attempt
recreates the log. The terminal driver prints the notes after Claude ends and names the model
that wrote the review. When the candidates are exhausted, one-model families included, it
prints the models tried and says the round has no Codex review (`commands/pressure/terminal.rs::fallback_lines`);
the round then has no report, so `/address` is skipped. The app shows an unavailable model only
through the log tail.

Model-family fallback applies to `loom pressure`. Stage Codex workers launch the requested model. Lane availability checks cover CLI discovery and boundary qualification.

Codex "Ultrafast" (for example GPT-6.2 Sol Ultrafast) is a speed mode for the same model, like
Claude Code `/fast`; it is not a model id and never belongs in `CODEX_MODELS`.

## `[plan]` Keys and Defaults

Eleven string keys pick the model, reasoning effort and backend of planning sessions, one bool key, `plan.sandbox` (default `true`), switches their OS sandbox, and `plan.findings_sort` decides when findings are sorted ([Planning Session Sandbox](../architecture/planning-session-sandbox.md#the-plansandbox-switch)). Summary keys (`planning/summary/config.rs`,
`SummaryModels::resolve`; defaults `DEFAULT_PLAN_*` in `user_config/plan.rs`): `plan.document_summary_model` haiku and
`plan.document_summary_effort` high for a document summary; `plan.overview_model` haiku (`DEFAULT_PLAN_OVERVIEW_MODEL`, `user_config/plan.rs`) and `plan.overview_effort` high for an
overview and the summary session that rebuilds them. `plan.summary_backend` (`claude` default, or `codex`) picks the agent that
builds summaries; `plan.summary_codex_model` (`gpt-6.1-terra`) and `plan.summary_codex_effort` (`high`) apply only to the `codex`
backend (the key list is `user_config/keys.rs`; backend rules in [Summary Rebuilds and Cost](../architecture/summary-store.md#rebuilds-and-cost)).
Haiku accepts `--effort high`: `claude --help` lists the levels with no per-model restriction. Authoring keys (`planning/guidance/models.rs`,
`GuidanceModels::resolve`; `user_config/plan_authoring.rs`): `plan.spec_authoring_model` opus and `plan.spec_authoring_effort`
medium for steps that write the product spec; `plan.plan_authoring_model` opus and `plan.plan_authoring_effort` medium for steps
that write metaplans and plans. `step_class` (`planning/guidance/start.rs`) sorts each authoring start into the spec or plan class
(the rules are in [Planning Session Guidance](../architecture/planning-document-model.md#plan-authoring-keys-and-step-classes)). The user
tier is the `[plan]` table of `~/.loom/config.toml` (`user_config/plan.rs`, values validated as model and effort enums); the project
tier is the `[planning]` table of `.loom/work/config.toml` (`fs/work_dir/config_sections/plan_config.rs`, `read_plan_config`,
`deny_unknown_fields`). The tables differ because the project `[plan]` table already holds the run identity (`plan_id`,
`source_path`, ...), so the keys sit in `[planning]` there. A project table holding one unknown or malformed key is dropped whole
without a log line, so every project override reverts to the user tier; this mirrors `read_pressure_config`. The README
configuration table lists every row, and the web Settings dialog shows eight `plan` rows: six model/effort pairs, `plan.sandbox` and `plan.findings_sort` (`auto`, `manual` or `off`, default `auto`; [the sort](../architecture/planner-findings-selection-and-import.md#the-sort-queue)) (`web/src/components/settings-model.ts`,
pinned by `settings-model.test.ts`; the Codex pair is `plan.summary_codex`). The server resolves the keys once at start (see
[follow-ups](../concerns/planner-follow-ups-followups.md#planning-guidance-follow-ups)). The allowed backends are one constant, `SUMMARY_BACKENDS` (`user_config/plan.rs`), shared by the key list, the user tier and the project tier.

## Planner Execution Worker Allocation

For planner plans 06–11 and their linked briefs, substantial Codex execution units use `gpt-6.2-sol` with `--effort high`; routine types, fixtures, documentation and mechanical wiring may use `gpt-6.1-terra` at high effort. The planner UI redesign plan and its briefs use `gpt-6.2-sol` with `--effort high` for substantial first implementations in its standard stages. The integration-verification stage is explicitly pinned to opus; code reviewers use opus. Knowledge distillation remains single-agent. This user-selected allocation applies to execution subagents, not verification judgment. Visual stages run on Claude only (haiku, sonnet, opus; implementers load `frontend-design:frontend-design`); Codex takes only non-visual units such as Rust payloads and configuration keys, in file-sized units through `loom subagents start --provider codex`. Contract tests always come from loom's Claude contract session.

## Exploration Is Delegated to Haiku or Sonnet

A main session on opus or fable does not sweep the codebase itself. High-volume reading (searching many files, tracing a flow across modules, grounding a plan's claims) goes to an `Explore` subagent at effort medium (`high` only to trace concurrency or a state machine), with a concrete question and a bounded report; the expensive tier reads the conclusions and their file:line evidence. An `Explore` spawn with no `model` resolves to haiku (`loom-hooks/_spawn_policy.sh`), which fits locating; pass `model: sonnet` to read behaviour, an explicit choice the guard does not treat as escalation. A session first takes context from the knowledge index, `loom knowledge context --query` and `loom map`; the knowledge directory sits under the project's docs root, `doc` by default.

**Why:** token-heavy I/O costs the most on the top tiers and needs none of their judgment; the cheaper tiers are also faster at it.

## Codex Implementers Run at Effort High and Never Fix

Codex implementers start at `CODEX_IMPLEMENTER_EFFORT = "high"` (`codex.rs`). `--effort medium` is allowed for a terra unit that is boilerplate or scaffolding, and `xhigh` is for a unit the plan marks algorithmically hard; the stage signal's Codex section, the spawn guard's native-lane refusal, Rule 7 and the plan-writer all say so, and name `gpt-6.3-astra` (like luna) as request-only. The job-sizing numbers in the doctrine describe effort high. Operator rule: debugging and fix work never goes to codex. The operator stated it as "it goes to opus"; the shipped doctrine starts a fix for codex-written code at `loom-software-engineer` and escalates ([open question](../concerns/stage-throughput-followups.md#codex-lane)).

## Superseded Codex Model Ids

A codex model id of a listed family whose version is not newer than the family's newest
`CODEX_MODELS` member is read as that member: `resolve_codex_model` (`codex.rs`; `resolve_in`
takes the list as a parameter for tests). An unknown family, a malformed id and a version newer
than every listed member stay rejected. Bumping a family's entry in `CODEX_MODELS` therefore
needs no alias for the id it replaces.

Every entry point resolves before validating and carries the resolved id onward:
`parse::get_codex_model` (user config read), `codex_model_value`
(`fs/work_dir/config_sections/allowed.rs`, project config read), `resolve_variant`
(`user_config/value.rs`: `loom config set`, the config TUI and the dashboard config API store
the resolved id, and only for a key whose variants list it), `CodexModelParser`
(`cli/types_pressure.rs`, `--codex-model`), `start_payload`
(`commands/subagents/native_start.rs`, `loom subagents start --model`) and `resolve_start`
(`plan_server/pressure/options.rs`, called by the start route before `validate_start`).
Native worker admission (`native_worker/admission.rs`) stays an exact membership check:
`start_payload` is the only producer of `WorkerControlPayload::Start`. No config file is
rewritten; a new entry point that accepts a codex model id calls `resolve_codex_model` too.

## An Invalid User Config Value Drops Only Its Key

The user tier (`~/.loom/config.toml`) is read per key, like the project tier. A key whose value
fails its type or value check reads as unset, so the next tier or built-in default applies, and
every other key in the file still applies. `parse_document_lenient` (`user_config/loaded.rs`)
returns the config plus one `ConfigProblem { key, message }` per dropped key; the getters in
`user_config/parse.rs` record problems on a `Doc` collector and return `Option`. Only a file that
is not valid TOML is handled whole: `UserConfig::load` yields defaults with one `tracing::warn!`,
and `load_reporting` returns `failed to parse <path>`.

Who shows the problems: `UserConfig::load` and `UserConfig::load_strict` emit one
`tracing::warn!` per dropped key. `loom config` reads through `load_reporting` and never refuses
over a key: `-k`, `--list` and `--print` print `warning: <path>: <key>: <message>; the key is
ignored` on stderr and keep stdout for the value or table, a write prints whatever is still
invalid afterwards, and the editor opens with the problems as its status line
(`problems_status`, `commands/config/tui/state/mod.rs`). The dashboard config API reports the
value loom uses and puts the reason in the entry's existing `note`
(`commands/status/web/config_api/entries.rs`).

`scoped::load_strict(base, spec)` stays an error for an invalid value of the one key it reads:
its plan-server callers fail closed on purpose (an unreadable `plan.findings_sort` sorts
nothing, an invalid web-fetch mode is refused). The mistake behind this rule is
[Replacing a Codex Model Id](../mistakes/typed-config-values-process.md#replacing-a-codex-model-id-in-codex_models-broke-every-config-that-named-the-old-id).

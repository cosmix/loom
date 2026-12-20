# agy-lane-guidance / w3-planwriter-readme

Read `doc/plans/briefs/agy-support/common.md` first; this brief repeats nothing it says.

## Goal

Teach the plan-writer skill, the lead-engineer agent and README.md about the agy lane. Every
edit below is exact text: apply it as written, then run the checks.

## Files owned

skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/agy-implementers.md (new),
skills/loom-plan-writer/references/codex-implementers.md,
skills/loom-plan-writer/references/authoring-detail.md,
skills/loom-plan-writer/references/parallelization.md,
skills/loom-plan-writer/references/stage-sizing.md, agents/loom-lead-engineer.md, README.md.

## Read-only

The frozen contract files `loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs` and
`loom/src/orchestrator/signals/agy_lane_contract_tests.rs`; `loom/tests/routing_guidance_contracts.rs`
(pins plan-writer needles you must keep: "Tier every row downward.", "Bundle within a tier,
split across tiers.", "A haiku brief settles four things.", "gpt-6.3-astra", and in
codex-implementers.md "`medium` for a terra unit"; it also reads the tier columns of the
worked-example tables in parallelization.md (a haiku row must stay) and the GOOD example's
"Spawn ONE" line in stage-sizing.md, which must keep loom-software-developer; step 7 touches
neither); `loom/src/assets/tests/skill_references.rs`
(every `references/*.md` the plan-writer SKILL.md names must exist). Sibling workers own
CLAUDE.md.template, skills/loom-orchestration/ and loom/src/: never edit them.

## Steps

Each anchor is quoted text; find it with `rg -nF`. Every replaced text occurs once.

### 1. New file skills/loom-plan-writer/references/agy-implementers.md

Write exactly:

```markdown
# Agy Implementers

Agy is a third implementation lane beside Claude and Codex. It follows every rule of
[Codex Implementers and Lane Choice](codex-implementers.md); this file holds only what differs.

## Availability

`loom agy status` reports whether the lane can run on this machine: the `agy` CLI is found, the
worker boundary qualifies, and loom's own agy login is signed in. The operator signs loom in once
with `loom agy login`; loom never uses the operator's own agy login. `loom agy status --live`
runs one small confined prompt to prove the login works. A stage that lists agy on a machine
where the lane is unavailable still runs: its signal sends the agy work to Claude. The lane is
measured on Linux; macOS is untested.

## Models and tier words

| Tier word | Model | Effort | Use for |
| --- | --- | --- | --- |
| `agy helium` | gemini-helium | high | implementation, integration tests, boilerplate, scaffolding, simple unit tests |
| `agy neon` | gemini-4-neon | medium | a substantial well-specified unit, or a helium unit that failed once |
| `agy carbon` | gemini-4-carbon | high | only when the user or the plan asks |

A worker-table row may start at `agy helium` wherever it could start at `codex terra`, and moves
to `agy neon` where it would move to `codex sol`. `--effort xhigh` follows the Codex rule: only
for a unit the plan marks as algorithmically hard (gemini-4-carbon accepts efforts up to high).

## Sizing

Each agy job starts near 13,000 tokens before any work. No per-change time or token rates are
measured for agy: size a helium unit like a terra unit and a neon unit like a sol unit, one
concern per job, inside the same 1500 s deadline. Codex and agy units share the 6 running
workers and 32 queued jobs of a stage.

## When to list agy

List agy in `implementers` when the stage has well-specified pieces and the operator has the
lane. Judge each piece against every licensed lane by its nature and each lane's quota. List
every lane the stage uses; order is informational and no lane is first or default. The stage
types that omit codex omit agy too.

## What an agy unit must not get

The Codex exclusions apply unchanged: no verification, review, planning, unknown-cause
debugging, open-ended exploration across modules, failing-test convergence, and no fix in code
a native worker wrote (that goes to `loom-software-engineer`). Its brief names no path under
`.loom/work/` and no git step. Agy reads loom's AGENTS.md doctrine as its rules file, never
CLAUDE.md or doc/loom/knowledge/: quote in the brief any rule the unit needs.

## Starting a unit

`loom subagents start --provider agy --unit-id <unit-id> --brief <absolute path> --model gemini-helium --effort high`.
The worker selector is `agy:<unit-id>`, and `--after` chains across lanes
(`--after codex:<unit>` or `--after agy:<unit>`).
```

### 2. skills/loom-plan-writer/SKILL.md

1. Replace

```text
| `references/codex-implementers.md` | Choosing each stage's implementation lanes (codex, Claude, or both), or a stage lists codex in `implementers` |
```

   with

```text
| `references/codex-implementers.md` | Choosing each stage's implementation lanes (codex, Claude, or both), or a stage lists codex in `implementers` |
| `references/agy-implementers.md` | Weighing the agy lane for a piece, or a stage lists agy in `implementers` |
```

2. Replace

```text
Every row of a worker table starts at `haiku`
(`loom-software-developer`) or `codex terra`. It moves to `sonnet` or `codex sol` only
```

   with

```text
Every row of a worker table starts at `haiku`
(`loom-software-developer`), `codex terra` or `agy helium`. It moves to `sonnet`, `codex sol` or `agy neon` only
```

3. Replace

```text
Put ALL the companions in ONE
`haiku` or `codex terra` row.
```

   with

```text
Put ALL the companions in ONE
`haiku`, `codex terra` or `agy helium` row.
```

4. Replace

```text
A round with a finding in code codex wrote starts at
`loom-software-engineer`.
```

   with

```text
A round with a finding in code codex or agy wrote starts at
`loom-software-engineer`.
```

5. Replace

```text
**Implementation lanes.** Judge each piece against both lanes.
```

   with

```text
**Implementation lanes.** Judge each piece against every lane; no lane is first or default.
```

6. Replace

```text
Mixed stages list both lanes (order is informational);
```

   with

```text
Mixed stages list every lane they use (order is informational);
```

7. Replace

```text
Model selection, anchors, brief-path restrictions and checks: `references/codex-implementers.md`.
```

   with

```text
Model selection, anchors, brief-path restrictions and checks: `references/codex-implementers.md`.
Agy is a second native lane under the same rules (one concern per job, the shared cap of 6, the 1500 s deadline, first implementations only, fixes to a Claude worker): gemini-helium where codex runs terra, gemini-4-neon at `--effort medium` where it runs sol, gemini-4-carbon only on request. Each agy job starts near 13,000 tokens; no per-change rates are measured, so size it like a Codex job. Availability, tier words and limits: `references/agy-implementers.md`.
```

8. Replace

```text
Use tier `codex terra` or `codex sol`, with `codex astra` or `codex luna` only on request.
```

   with

```text
Use tier `codex terra` or `codex sol`, with `codex astra` or `codex luna` only on request. Agy units start with `--provider agy`: tier `agy helium` or `agy neon`, with `agy carbon` only on request.
```

9. Replace

```text
Every row starts at haiku or codex terra and states what moved it up. A stage with mechanical work has a haiku or terra row.
```

   with

```text
Every row starts at haiku, codex terra or agy helium and states what moved it up. A stage with mechanical work has a haiku, terra or helium row.
```

### 3. skills/loom-plan-writer/references/codex-implementers.md

1. Replace

```text
spawn time.

- **Codex lane:**
```

   with

```text
spawn time. Agy is a third lane that follows every Codex rule below; `agy-implementers.md` holds only what differs.

- **Codex lane:**
```

### 4. skills/loom-plan-writer/references/authoring-detail.md

1. Replace

```text
On a stage that licenses Codex, the main agent starts its units using the commands in the stage signal. See [Codex Implementers and Lane Choice](codex-implementers.md).
```

   with

```text
On a stage that licenses Codex or agy, the main agent starts its units using the commands in the stage signal. See [Codex Implementers and Lane Choice](codex-implementers.md) and [Agy Implementers](agy-implementers.md).
```

### 5. agents/loom-lead-engineer.md

1. Replace

```text
Never start a native Codex unit; only the stage's main
  agent can.
```

   with

```text
Never start a native Codex or agy unit; only the stage's main
  agent can.
```

### 6. README.md

The names come from common.md section 4 (S4 builds the pressure and ask parts in a
parallel stage; document them as given there). The last edit corrects the implementers row,
which called the first listed lane preferred; the recorded rule is that order means nothing.

1. Replace

```text
Loom implements it with Claude Code (and optionally Codex) sessions running in parallel
```

   with

```text
Loom implements it with Claude Code (and optionally Codex or agy) sessions running in parallel
```

2. Replace

```text
implementation goes to the cheapest subagent that can do the piece, Claude or Codex.
```

   with

```text
implementation goes to the cheapest subagent that can do the piece, Claude, Codex or agy.
```

3. Replace

```text
`loom pressure doc/plans/PLAN-<name>.md` has two model families (Claude and Codex) review it adversarially and harden it. Without the `codex` CLI or its pressure skill, `loom pressure` runs the Claude review alone and says so.
```

   with

```text
`loom pressure doc/plans/PLAN-<name>.md` has Claude review it adversarially and harden it, joined by a Codex review when the `codex` CLI and its pressure skill are installed and by an agy review when agy is signed in for loom (`loom agy login`). With neither, `loom pressure` runs the Claude review alone and says so.
```

4. Replace

```text
- Delegate implementation to Claude or Codex subagent lanes, chosen per stage.
```

   with

```text
- Delegate implementation to Claude, Codex or agy lanes, chosen per piece.
```

5. Replace

```text
| `codex` CLI                | the codex implementer lane and the second review of `loom pressure` | optional                                                                                |
```

   with

```text
| `codex` CLI                | the codex implementer lane and the second review of `loom pressure` | optional                                                                                |
| `agy` (Antigravity CLI)    | the agy implementer lane, the agy review of `loom pressure`, and the agy backend of `loom ask` | optional; sign loom in once with `loom agy login` |
```

6. Replace

```text
(see [Native Codex workers](#native-codex-workers)); CI does build-only verification;
```

   with

```text
(see [Native Codex workers](#native-codex-workers)); the agy lane is measured on Linux only and untested on macOS; CI does build-only verification;
```

7. Replace

```text
[--codex-model M] [--codex-effort E] [--address-model M]
```

   with

```text
[--codex-model M] [--codex-effort E] [--agy-model M] [--agy-effort E] [--address-model M]
```

8. Replace

```text
`[pressure]` resolves per key, so a project section that sets only `claude_model` still lets `codex_effort` fall through to your user config.
```

   with

```text
`[pressure]` resolves per key, so a project section that sets only `claude_model` still lets `codex_effort` fall through to your user config. `--agy-model`/`--agy-effort` select the agy review's model (`gemini-helium`, `gemini-4-neon` or `gemini-4-carbon`) and effort (`low`, `medium`, `high` or `xhigh`; `gemini-4-carbon` stops at `high`) and resolve the same way through `pressure.agy_model` and `pressure.agy_effort`. The agy review runs read-only inside loom's worker boundary; loom saves its answer to `agy-<plan file name>` in the plan's directory, beside the Codex review's `codex-<plan file name>`, and `/address` folds in whichever review exists.
```

9. Replace

```text
| `pressure.codex_effort`   | `high`       |
```

   with

```text
| `pressure.codex_effort`   | `high`       |
| `pressure.agy_model`      | `gemini-4-carbon` |
| `pressure.agy_effort`     | `high`       |
```

10. Replace

```text
loom ask --question <Q> --paths <P>... [--backend claude|codex] [--model <M>]
```

   with

```text
loom ask --question <Q> --paths <P>... [--backend claude|codex|agy] [--model <M>]
```

11. Replace

```text
loom ask --eval <cases.json> [--backend claude|codex] [--model <M>]
```

   with

```text
loom ask --eval <cases.json> [--backend claude|codex|agy] [--model <M>]
```

12. Replace

```text
# kind is claude (spawned agent ID) or codex (the --unit-id of a native start);
```

   with

```text
# kind is claude (spawned agent ID), codex or agy (the --unit-id of a native start);
```

13. Replace

```text
no Claude transcript growth or Codex provider progress past the stall budget
```

   with

```text
no Claude transcript growth or native provider progress past the stall budget
```

14. Replace

```text
loom subagents start --provider codex --unit-id <unit> --brief <absolute path> --model <model> --effort <effort> [--after codex:<unit>]...
```

   with

```text
loom subagents start --provider codex|agy --unit-id <unit> --brief <absolute path> --model <model> --effort <effort> [--after codex:<unit>|agy:<unit>]...
```

15. Replace

```text
loom subagents message --worker codex:<unit> --invocation <id> --delivery steer|next-turn --message-id <id> (--text <text> | --file <path>)
```

   with

```text
loom subagents message --worker codex|agy:<unit> --invocation <id> --delivery steer|next-turn --message-id <id> (--text <text> | --file <path>)
```

16. Replace

```text
loom subagents cancel --worker codex:<unit> --invocation <id> --reason <text>
                                                                             # Relays a cancel
```

   with

```text
loom subagents cancel --worker codex|agy:<unit> --invocation <id> --reason <text>
                                                                             # Relays a cancel
```

17. Replace

```text
loom subagents status --worker codex:<unit> [--stage <stage>] [--json]
```

   with

```text
loom subagents status --worker codex|agy:<unit> [--stage <stage>] [--json]
```

18. Replace

```text
loom subagents result --worker codex:<unit> [--stage <stage>] [--full] [--json]
```

   with

```text
loom subagents result --worker codex|agy:<unit> [--stage <stage>] [--full] [--json]
```

19. Replace

```text
The Claude lane is the default; the Codex lane is experimental until an isolation probe passes against the real provider.
```

   with

```text
The Claude lane is the default; the Codex lane is experimental until an isolation probe passes against the real provider. `--backend agy` asks agy (`gemini-helium` at effort `low` by default) in one print-mode call inside loom's worker boundary.
```

20. Replace

```text
| `pressure.codex_effort`            | `high`       | `low`, `medium`, `high`, `xhigh`                                         | per key       |
```

   with

```text
| `pressure.codex_effort`            | `high`       | `low`, `medium`, `high`, `xhigh`                                         | per key       |
| `pressure.agy_model`               | `gemini-4-carbon` | `gemini-helium`, `gemini-4-neon`, `gemini-4-carbon`                 | per key       |
| `pressure.agy_effort`              | `high`       | `low`, `medium`, `high`, `xhigh` (`gemini-4-carbon`: up to `high`)       | per key       |
```

21. Replace

```text
Licensed agent lanes as a list, first = preferred for routine work: `["codex", "claude"]`. Default `["claude"]`.
```

   with

```text
Licensed agent lanes as a list of `claude`, `codex` and `agy`, such as `["claude", "codex"]`; list order means nothing and the lane is chosen per piece. Default `["claude"]`.
```

22. Replace

```text
It spawns Claude workers **by agent type** and starts native Codex workers with an explicit model.
```

   with

```text
It spawns Claude workers **by agent type** and starts native Codex and agy workers with an explicit model.
```

23. Replace

```text
| `loom-senior-software-engineer` | Opus (effort medium)                                                | Architecture across modules
```

   with

```text
| Native agy worker               | agy gemini-helium or gemini-4-neon (gemini-4-carbon on explicit request) | Agy lane, licensed only on stages listing agy in `implementers`, chosen per piece and run under the Codex lane's rules: helium for well-specified implementation, integration tests, boilerplate, scaffolding and simple unit tests; neon at effort medium for a substantial well-specified unit or a helium unit that failed once; carbon only when the user or plan asks |
| `loom-senior-software-engineer` | Opus (effort medium)                                                | Architecture across modules
```

24. Replace

```text
If either is unavailable, `loom run` warns and continues, and the stage signal names the fallback.
```

   with

```text
If either is unavailable, `loom run` warns and continues, and the stage signal names the fallback. The [native agy worker](#native-agy-workers) row needs the `agy` CLI, a qualified worker boundary and loom's own agy sign-in (`loom agy login`), with the same fallback.
```

25. Replace

```text
Codex Terra to Sol, then Claude.
```

   with

```text
Codex Terra to Sol or agy helium to neon, then Claude.
```

Then add this subsection directly before the line `## Sandbox Configuration` (after the end of
"### Native Codex workers"), followed by one blank line:

````markdown
### Native agy workers

A stage that lists `agy` in `implementers` may hand well-specified pieces to the Antigravity
CLI (`agy`), started by the stage's main agent with
`loom subagents start --provider agy` and watched, harvested, steered and cancelled through the
same `loom subagents` commands with the selector `agy:<unit>`. Agy units follow the Codex unit
rules: one concern per job, at most 6 running and 32 queued native workers per stage across
both lanes, the 1500 s deadline, first implementations only. The models are gemini-helium at
effort high, gemini-4-neon at effort medium for a substantial unit or a helium unit that failed
once, and gemini-4-carbon only on request. Each worker runs inside the same worker boundary as a
Codex worker, with a private agy state directory whose rules file is loom's AGENTS.md doctrine;
agy's own command sandbox adds no network isolation, so the boundary's allowlist proxy is the
only network limit.

Loom keeps its own agy login, apart from the operator's. Sign it in once:

```bash
loom agy login          # runs agy's no-browser sign-in against loom's login home
loom agy status         # CLI found, boundary qualified, login signed in
loom agy status --live  # also runs one small confined prompt
```

When the lane is unavailable, `loom run` warns and the stage signal sends the agy work to
Claude. The lane is measured on Linux; macOS is untested.
````

### 7. skills/loom-plan-writer/references/parallelization.md and stage-sizing.md

Each sentence below occurs once in its file; four edits in all.

1. In parallelization.md replace

```text
On a mixed stage, the main agent starts Codex workers outside the Workflow with `loom subagents start --provider codex`.
```

   with

```text
On a mixed stage, the main agent starts Codex or agy workers outside the Workflow with `loom subagents start --provider codex|agy`.
```

2. In parallelization.md replace

```text
In a hierarchical plan, assign Codex rows to the main agent. The worker table names their implementer as `codex`, and the stage signal carries their launch commands.
```

   with

```text
In a hierarchical plan, assign Codex and agy rows to the main agent. The worker table names their implementer as `codex` or `agy`, and the stage signal carries their launch commands.
```

3. In stage-sizing.md replace

```text
and for background spawns and Codex units run ONE background
```

   with

```text
and for background spawns and Codex or agy units run ONE background
```

4. In stage-sizing.md replace

```text
A failing test or finding in code codex wrote starts at sonnet and never returns to codex.
```

   with

```text
A failing test or finding in code codex or agy wrote starts at sonnet and never returns to that lane.
```

## Traps

- doc/loom/knowledge/mistakes/plan-authoring.md, "Doctrine Surfaces Wrote Codex as the Default
  Lane": after your edits run `rg -n -i 'preferred|default lane|first = ' README.md skills/loom-plan-writer agents/loom-lead-engineer.md`
  and confirm no line calls a lane first, preferred or default.
- doc/loom/knowledge/mistakes/pinned-literals-ledgers-and-wiring.md, "A Worker Cut Unrelated
  Guidance to Fit a Size Ceiling": cut nothing to make room; none of your files has a byte cap.
- If an anchor is not found exactly once, stop and report it; never guess a nearby line.

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib assets::tests::skill_references
cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::agy_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
```

The agy doctrine contracts also need W2's text in CLAUDE.md.template and the orchestration
skill; report which of their tests still fail and why, if W2 has not finished.

## Report

The files changed, each check's result, any anchor that did not match. Record mistakes and
decisions with `loom memory note` / `loom memory decision`; never edit doc/loom/knowledge.

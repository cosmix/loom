# agy-lane-guidance / w2-doctrine-ceilings

Read `doc/plans/briefs/agy-support/common.md` first; this brief repeats nothing it says.

## Goal

CLAUDE.md.template and skills/loom-orchestration/SKILL.md name the agy lane wherever they name
the native Codex lane, inside raised byte ceilings, with every test that pins a verbatim copy
moved in lockstep. The texts below were drafted and measured against the tree this plan was
written on: the template grows from 21,044 to 21,269 bytes, the skill from 26,144 to 26,515.
Those bases (`wc -c` of the two files) are what the operator commits before the run; if
`wc -c` reads otherwise at the start, step 3 recomputes the ceilings.

## Files owned

CLAUDE.md.template, skills/loom-orchestration/SKILL.md, CONTRIBUTING.md (one sentence, step 4),
loom/src/orchestrator/signals/tests_size.rs,
loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs,
loom/src/orchestrator/signals/tests_doctrine_blocks.rs,
loom/src/orchestrator/signals/tests_doctrine_waiting.rs,
loom/src/orchestrator/signals/tests_guidance_manifest.rs.

## Read-only

The frozen contract files `loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs` and
`agy_lane_contract_tests.rs` (same directory); every other `tests_doctrine*.rs` and
`*_doctrine_contract_tests.rs` in that directory; `loom/src/codex/limits_contract_tests.rs`
(needs the template's `--model <tier>` table row and the skill to keep "1500 s deadline": the new
row keeps it). Sibling W1 owns loom/src/orchestrator/signals/format/** and the other signal
sources; W3 owns the plan-writer skill, the lead-engineer agent and README.md.

## Steps

Each anchor is quoted text; find it with `rg -nF`. Every replaced text occurs once.

### 1. CLAUDE.md.template

1. Replace

```text
Codex workers use their own preamble.
```

   with

```text
Codex and agy workers use their own preamble.
```

2. Replace

```text
for `run_in_background` spawns and Codex workers with one background
```

   with

```text
for `run_in_background` spawns and Codex or agy workers with one background
```

3. Replace

```text
review-finding fixes in code sonnet, haiku or codex wrote
```

   with

```text
review-finding fixes in code sonnet, haiku, codex or agy wrote
```

4. Replace

```text
| Native Codex worker | gpt-6.1-terra; gpt-6.2-sol for substantial units; gpt-6.3-astra or gpt-6-luna only on explicit request | On stages listing codex in `implementers`, the main agent runs `loom subagents start --provider codex` with `--model <tier> --effort high` (`medium` for boilerplate and wiring; `xhigh` only for a unit the plan marks algorithmically hard); one concern per job within the 1500 s deadline; brief by absolute path; re-split overruns against the partial tree; codex writes first implementations only, so fixes go to a Claude worker |
```

   with

```text
| Native Codex or agy worker | codex: gpt-6.1-terra; gpt-6.2-sol for substantial units; gpt-6.3-astra or gpt-6-luna only on explicit request. agy: gemini-helium; gemini-4-neon at `--effort medium` for substantial units; gemini-4-carbon only on explicit request | On stages listing codex or agy in `implementers`, the main agent runs `loom subagents start --provider codex|agy` with `--model <tier> --effort high` (codex `medium` for boilerplate and wiring; `xhigh` only for a unit the plan marks algorithmically hard); one concern per job within the 1500 s deadline; brief by absolute path; re-split overruns against the partial tree; native workers write first implementations only, so fixes go to a Claude worker |
```

5. Replace

```text
delegate codex work to `codex:codex-rescue` or `/codex:rescue`.
```

   with

```text
delegate codex work to `codex:codex-rescue` or `/codex:rescue`; agy runs only as a native worker inside a stage.
```

6. Replace

```text
never overriding `implementers`, the codex-unavailable instruction or this rule
```

   with

```text
never overriding `implementers`, a lane-unavailable instruction or this rule
```

### 2. skills/loom-orchestration/SKILL.md

1. Replace

```text
For Codex, quote applicable rules in briefs; it does not open skills.
```

   with

```text
For Codex and agy, quote applicable rules in briefs; they do not open skills.
```

2. Replace

```text
For `run_in_background` spawns and Codex units, spawn every worker first and capture each worker ID: the Claude agent ID from the spawn result, or the Codex unit ID you assigned with `--unit-id`. Then run ONE `loom subagents watch --worker claude:<agent-id> --worker codex:<unit-id> --timeout 3600`
```

   with

```text
For `run_in_background` spawns and Codex or agy units, spawn every worker first and capture each worker ID: the Claude agent ID from the spawn result, or the unit ID you assigned with `--unit-id`. Then run ONE `loom subagents watch --worker claude:<agent-id> --worker codex:<unit-id> --worker agy:<unit-id> --timeout 3600`
```

3. Replace

```text
or provider progress (native codex) past
```

   with

```text
or provider progress (native unit) past
```

4. Replace

```text
On a stage listing codex in `implementers`, the
main agent alone runs `loom subagents start --provider codex` as shown in the signal. Each worker has a
1500 s deadline. A unit's later jobs add `--after codex:<earlier unit>` once that one is admitted;
```

   with

```text
On a stage listing codex or agy in `implementers`, the
main agent alone runs `loom subagents start --provider codex|agy` as shown in the signal. Each worker has a
1500 s deadline. A unit's later jobs add `--after codex:<earlier unit>` or `--after agy:<earlier unit>` once that one is admitted;
```

5. Replace

```text
feeds the re-split. Codex tiers: Rule 7 point 3.
```

   with

```text
feeds the re-split. Native tiers: Rule 7 point 3.
```

6. Replace

```text
   asks. Otherwise
   terra- and sol-tier work goes to sonnet, and boilerplate and simple unit
   tests to haiku. SONNET
```

   with

```text
   asks. AGY (effort high) takes the same pieces under the same rules when
   the stage lists agy: gemini-helium where codex runs terra, gemini-4-neon
   at effort medium where it runs sol, gemini-4-carbon only on request.
   Otherwise terra-, sol-, helium- and neon-tier work goes to sonnet, and
   boilerplate and simple unit tests to haiku. SONNET
```

7. Replace

```text
   haiku or codex wrote (those return to sonnet or haiku, whichever wrote the
   piece, and escalate only on a failed fix; code codex wrote goes to
   `loom-software-engineer` and never back to codex), and no mainstream feature
```

   with

```text
   haiku, codex or agy wrote (those return to sonnet or haiku, whichever wrote
   the piece, and escalate only on a failed fix; code a native worker wrote
   goes to `loom-software-engineer` and never back to its lane), and no
   mainstream feature
```

8. Replace

```text
sonnet, opus at effort medium, opus at `effort: high`. Codex writes first
   implementations only: a failing test, failed criterion or finding in code
   codex wrote starts at sonnet and never returns to codex. Codex terra, sol,
   then Claude at the tier the piece needs applies only to a job that returned
   no usable work.
```

   with

```text
sonnet, opus at effort medium, opus at `effort: high`. Native workers write
   first implementations only: a failing test, failed criterion or finding in
   code codex or agy wrote starts at sonnet and never returns to that lane.
   Codex terra then sol, or agy helium then neon, then Claude at the tier the
   piece needs applies only to a job that returned no usable work.
```

9. Replace

```text
it never overrides `implementers`,
the codex-unavailable instruction or the tier this rule names.
```

   with

```text
it never overrides `implementers`,
a lane-unavailable instruction or the tier this rule names.
```

### 3. Ceilings

Measure both files with `wc -c` before your edits and after them. Set `CLAUDE_MD_TEMPLATE_MAX_BYTES` in tests_size.rs and
`CLAUDE_MD_TEMPLATE_CAP` in delegation_doctrine_contract_tests.rs to 21_300, and
`ORCHESTRATION_SKILL_MAX_BYTES` and `ORCHESTRATION_SKILL_CAP` to 26_550. If a measured size
differs from 21,269 or 26,515 (the base moved), use the smallest multiple of 50 at or above the
measured base plus the agy text (+225 bytes for the template, +371 for the skill), never above
21_600 for the template or 27_600 for the skill, and report the numbers: the operator then
updates Decision 10 of the plan to match. Over those
limits, shorten your new text; never cut existing guidance. Update the doc comment beside each
constant if it states the old number.

### 4. CONTRIBUTING.md

The line that describes the template cap reads "capped at <N> bytes by `tests_size.rs`" with a
byte count. Replace it with "capped by `tests_size.rs`", with no number, so the file does not
quote a ceiling this plan changes.

### 5. Lockstep copies

- `tests_doctrine_blocks.rs`: `BLOCK_B` is the skill's Rule 7 block byte for byte; apply the
  same BLOCK_B replacements from step 2 to it. Check the new text against `RETIRED_PHRASES` in
  the same file.
- `tests_doctrine_waiting.rs`: `BLOCK_C` is the skill's Rule 6 waiting block; apply the
  waiting replacements, and the fragment assertion that quotes
  "`run_in_background` spawns and Codex units" moves to the new wording.
- `tests_guidance_manifest.rs`: the pinned template wait line ("...and for
  `run_in_background` spawns and Codex workers with one background `loom subagents watch`...")
  moves to the new wording.

Change no other assertion. If another test fails, find the needle it pins and make your new
text keep it; report any needle you could not keep.

## Traps

- doc/loom/knowledge/mistakes/plan-authoring.md, "Doctrine Surfaces Wrote Codex as the Default
  Lane": after the edits run `rg -n -i 'preferred|default lane|first = ' CLAUDE.md.template skills/loom-orchestration/SKILL.md`
  and confirm no new line calls a lane first, preferred or default.
- doc/loom/knowledge/mistakes/pinned-literals-ledgers-and-wiring.md, "A Worker Cut Unrelated
  Guidance to Fit a Size Ceiling" and "A Skill Wording Fix Verified Only by the Doctrine Tests
  Broke the Skill's Size Ceiling": run the whole signals module, never only the doctrine tests.
- doc/loom/knowledge/patterns/doctrine-cross-surface.md, "Doctrine Block Cross-Surface Pinning",
  explains which copies are pinned; its ceiling numbers are out of date, the constants in
  tests_size.rs are the truth.

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals
cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests
```

W1 changes signal sources in the same module at the same time: a failure inside
`format/`, `agy_lane_contract_tests` or `sections_contract_tests` is W1's; report it, do not fix
it. `agy_doctrine_contract_tests` also needs W3's plan-writer and README text.

## Report

The measured sizes and the ceilings you set, each lockstep edit, each check's result. Record
mistakes and decisions with `loom memory note` / `loom memory decision`; never edit
doc/loom/knowledge.

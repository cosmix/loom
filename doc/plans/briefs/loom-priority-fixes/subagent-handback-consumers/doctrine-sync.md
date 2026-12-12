# Brief: doctrine-sync

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `subagent-handback-consumers` of PLAN-loom-priority-fixes. Worker: codex terra (gpt-6.1-terra, effort medium). Runs beside `liveness-and-holdoff`; no code dependency. The behaviour these sentences describe (a recorded `SubagentHandback` ends the watch with success) was built by the earlier stage `subagent-handback`; stages `retry-bounds` and `minor-findings-and-check-timing` edited the capped skill before this stage; no earlier stage edits the template. Why Codex: text edits with the new text given; the pin tests are updated by you and run by the main agent.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files under "Files you own". Run no git command, never touch `.loom/`.
- Plain declarative prose: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage). Every fenced block in markdown has a language tag.
- Change only the passages named below. Other stages edit other lines of `README.md`, `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md` at the same time: never realign a table, never reflow a paragraph you were not told to edit.
- A test function stays under 50 lines. Finish inside 1500 seconds.

## Files you own (write)

- `CLAUDE.md.template`
- `skills/loom-orchestration/SKILL.md`
- `skills/loom-orchestration/references/logic-probe.md`
- `skills/loom-plan-writer/references/stage-sizing.md`
- `skills/loom-plan-writer/references/codex-implementers.md`
- `loom/src/orchestrator/signals/tests_doctrine_waiting.rs`
- `loom/src/orchestrator/signals/tests_guidance_manifest.rs`
- `loom/src/orchestrator/signals/tests_size.rs`
- `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`

## Read-only

Everything else. Do not touch `loom/src/orchestrator/signals/format/helpers.rs` (the budget copy; `signal-defects` and the next stage own it), `agents/*.md`, `AGENTS.md.template`.

## Interfaces pinned

The doctrine: a Claude-only wave is spawned as foreground parallel `Agent` calls in one message, without `run_in_background`; `loom subagents watch` is for `run_in_background: true` spawns and Codex workers; watch exit 0 counts a worker whose transcript records its `SubagentHandback` call even when its `SubagentStop` never arrived.

Pins that hold the old text byte for byte: `tests_guidance_manifest.rs` `FROZEN_LINES` (the Rule 6 bullet, near line 34) and `tests_doctrine_waiting.rs` const `BLOCK_C` (near line 18, equals the skill's "Checking on subagents" block).

## Steps

1. `CLAUDE.md.template`, Rule 6, the bullet that starts `- Inside a loom stage, wait with one background`. Replace the whole bullet line with exactly:

```text
- Inside a loom stage, wait for a Claude-only wave with foreground parallel `Agent` calls, and for `run_in_background` spawns and Codex workers with one background `loom subagents watch`; never poll. Outside a stage the watch exits 5 (no `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`) and a background Agent-tool subagent reports its own completion.
```

2. `tests_guidance_manifest.rs`: in `FROZEN_LINES` replace the one raw-string entry that holds the old bullet (find it with `rg -n 'wait with one background' loom/src/orchestrator/signals/tests_guidance_manifest.rs`) with the same text as step 1, byte for byte. The array length (40) stays.
3. `skills/loom-orchestration/SKILL.md`: replace the block that starts `**Checking on subagents: use one owned` and ends with the sentence `Never complete the stage while any subagent is still out (Rule 4).` (the paragraph, the six numbered exit lines, the closing paragraph) with exactly the text in the next fenced block. Leave a blank line before and after it as today.

```text
**Checking on subagents: foreground `Agent` calls for a Claude-only wave, one owned `loom subagents` wait otherwise, never a poll loop.** Put a Claude-only wave's `Agent` spawns in ONE message without `run_in_background`; the results return together, with no watch. For `run_in_background` spawns and Codex units, spawn every worker first and capture each worker ID: the Claude agent ID from the spawn result, or the Codex unit ID you assigned with `--unit-id`. Then run ONE `loom subagents watch --worker claude:<agent-id> --worker codex:<unit-id> --timeout 3600` through the Bash tool's `run_in_background`, one `--worker` per worker. It binds them once, holds one lease for the parent session, prints an initial and a terminal record, then exits. Treat its exit distinctly:

1. **Exit 0** — every bound worker has fresh, correlated success evidence; a recorded `SubagentHandback` counts without its `SubagentStop`.
2. **Exit 2** — the deadline passed. No proof any worker died.
3. **Exit 3** — a bound worker failed or was cancelled.
4. **Exit 4** — a wait for this parent session already exists (`AlreadyWaiting` for the same worker set, `Busy` for another). No second monitor started.
5. **Exit 5** — worker identity or terminal evidence is unknown. Never success.
6. **Exit 6** — a bound worker hung: no transcript growth (Claude) or provider progress (native codex) past the stall budget (`--stall-secs`, default the stage's `subagent_timeout_secs`, else 600 s). `TaskStop` the Claude worker, confirm it stopped, then RE-DELEGATE the rest in a smaller brief.

Harvest each worker's terminal report exactly once. Never re-arm the watch and never poll with `loom subagents list`, `loom subagents harvest`, `git status`, `wc`, or `ls`; `list` and `harvest` remain one-shot diagnostics. Only exact authoritative terminal evidence permits completion. An exit 6 stall is no proof of termination. Never absorb the work into yourself — the orchestrator decomposes, delegates, owns the gate, and commits; it does not implement (hard stop 6). Re-read the tree before writing the new brief: a stale brief is worse than no brief. Never complete the stage while any subagent is still out (Rule 4).
```

   Before replacing, read the CURRENT block in the file (`rg -n 'Checking on subagents' skills/loom-orchestration/SKILL.md`, then Read the range). If another stage already changed a sentence of it that this text drops, keep that stage's wording and apply only these three changes: the new opening heading and first two sentences, the exit-0 line, and nothing else.
4. `tests_doctrine_waiting.rs`: replace the const `BLOCK_C` string with the exact new block of step 3 (same Rust string literal style the constant uses today, including its `\n` handling; copy the form of the old literal). Add one test to the file's existing test list: `block_c_names_the_foreground_default_and_the_handback`: assert `ORCHESTRATION_SKILL` contains the three fragments `without \`run_in_background\``, `` `run_in_background` spawns and Codex units ``, and `a recorded \`SubagentHandback\` counts`.
5. Size caps. Two tests cap each file. In `loom/src/orchestrator/signals/tests_size.rs`: `CLAUDE_MD_TEMPLATE_MAX_BYTES` and `ORCHESTRATION_SKILL_MAX_BYTES`. In `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`: `CLAUDE_MD_TEMPLATE_CAP` and `ORCHESTRATION_SKILL_CAP`. After steps 1 and 3, run `wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md` and set the two template constants to exactly the template's byte count and the two skill constants to exactly the skill's byte count, each written with an underscore thousands separator (`21_004` style). Expected: the template about 21,062 (20,995 at the base, about 67 longer after step 1); the skill about 26,214 (the size `retry-bounds` left, which is also the value its two constants hold now, plus about 214). A template above 21,100 bytes or a skill more than 300 bytes above the value the skill constants hold when you start means a step went wrong: stop and report. Edit the comment above a constant only where it quotes the old number; change nothing else in either test file.
6. `skills/loom-orchestration/references/logic-probe.md`, the sentence `Spawn it by agent type, without `name`, and wait with `loom subagents watch`.` becomes: `Spawn it by agent type, without `name`, as a foreground call (no `run_in_background`); a prober started in the background is waited on with `loom subagents watch`.`
7. `skills/loom-plan-writer/references/stage-sizing.md`, the paragraph that begins `Checking on subagents is the` (about lines 21 to 28): change the quoted heading to `Checking on subagents: foreground `Agent` calls for a Claude-only wave, one owned `loom subagents` wait otherwise, never a poll loop`, and change `run ONE background `loom subagents watch --worker <kind>:<id> [--worker ...] --timeout 3600`` to `spawn a Claude-only wave as foreground parallel `Agent` calls, and for background spawns and Codex units run ONE background `loom subagents watch --worker <kind>:<id> [--worker ...] --timeout 3600``. Keep the rest of the sentence (exit codes, harvest once, no poll loop).
8. `skills/loom-plan-writer/references/codex-implementers.md`, the lane table row `| Parallelism |`, Claude column: `Background spawns waited on by one `loom subagents watch`;` becomes `Foreground parallel `Agent` calls in one message, or background spawns waited on by one `loom subagents watch`;`. Change nothing else in the row.
9. `README.md` (README hand-over: do not edit; report these two sentences for `knowledge-distill`): (a) the bullet that starts `- **One watch per worker set.**`: replace its first two sentences `The orchestrator starts the workers, then runs one background `loom subagents watch` with a `--worker` selector per Claude agent or Codex unit.` with `A Claude-only wave runs as foreground parallel `Agent` calls and needs no watch. For `run_in_background` spawns and Codex units the orchestrator starts the workers, then runs one background `loom subagents watch` with a `--worker` selector per Claude agent or Codex unit; a worker whose transcript records its `SubagentHandback` call counts as finished even when its stop record never arrived.` Keep the rest of the bullet. (b) in the `loom subagents watch` command comment, after `exit 0 all bound workers have fresh correlated success` insert ` (a recorded `SubagentHandback` counts)`. Do not touch the column padding of the comment lines.

## Patterns

The existing byte-exact pin style: `tests_doctrine_waiting.rs::block_c_lives_in_the_orchestration_skill` reads the real skill file through `ORCHESTRATION_SKILL`; the template pin reads the real template. Edit the pin to the new text; never weaken it to a substring check.

## Traps

- A pin and its file must change together: after step 1 the template bullet and the `FROZEN_LINES` entry must match byte for byte, including the trailing period and the backticks.
- `tests_doctrine_waiting.rs` also asserts BLOCK-C is absent from every stable prefix; the new text must stay out of the signal (do not copy it into `format/` files).
- `README.md` is shared with other stages: edit by exact old-text match, one passage at a time.
- Do not use the character sequence of three backticks inside a Rust string; the constant holds single-backtick spans only.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

Run no test; the main agent runs `orchestrator::signals::tests_doctrine`, `tests_guidance_manifest`, `tests_size` and `delegation_doctrine_contract_tests`.

## Report

Under 150 words: the measured sizes and the four constants you set, the README sentences of step 9 (old and new text), and any sentence you could not find.

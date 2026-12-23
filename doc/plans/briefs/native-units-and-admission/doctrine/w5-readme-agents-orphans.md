# doctrine / w5-readme-agents-orphans

Read `doc/plans/briefs/native-units-and-admission/common.md` (stage `doctrine`, items DOC1 to DOC4, and "Leaves for later plans") first. The tree was read at 62beb743c. Plans 1 to 3 and this plan's other stages have edited the README and the settings list before this stage runs: read every range again at the stage base, anchor by sentinel with `rg -F`, never by line number.

Lane: agy helium, effort high; common.md rule 13 binds you. Facts settled, mechanical for the README and the agent file; the orphan list is a table of searches the worker runs and reads. About 30 minutes. Wave 2: starts when w1 to w4 have returned (the template's size feeds one README figure and the orphan table reads the tree they leave); runs beside w6 and writes none of its files.


Before you reword any sentence, read item DOC5 of `common.md`: the needles of the verification plan's frozen contract that your surface must keep.

## Goal

DOC2 for `README.md` and `agents/loom-lead-engineer.md`; the README sections that describe the fixed caps, the native start commands, the Model Budget routing and the settings keys; DOC4, the orphan list.

## Files owned

- `README.md`
- `agents/loom-lead-engineer.md`
- `doc/evidence/execution-rebuild/cleanup/plan4-orphans.md` (new; the directory may not exist: create it; the stage's main agent adds the file to the commit)

## Sentinels (rg -nF README.md) and replacements

`--provider codex|agy` must stay somewhere in the README (`agy_doctrine_contract_tests.rs::readme_documents_agy_without_a_default_lane`, edited by w6, still requires it): the new `loom subagents probe --provider codex|agy` line holds it. The same test needs `loom agy login`, `--agy-model`, `pressure.agy_model`, `--backend claude|codex|agy` and `list order means nothing`: do not touch a sentence that holds one.

1. The Model Allocation bullet that starts `**Delegation is a cost decision, tokens times model tier.**`:
   - `A Claude fix worker handles review fixes on code Codex wrote.` becomes `A Claude fix worker handles review fixes on code a native worker wrote.`
   - Replace the span from `Codex is a lane chosen per piece, never a default or first choice:` to `` xhigh` only for a unit the plan marks as algorithmically hard. `` by the text below. Keep any plan 1 sentence about the floor lanes that sits in the span.

```text
Codex and agy are lanes a plan names per unit, never a default or first choice: Claude keeps open-ended exploration across modules, unknown-cause debugging, failing-test convergence, verification, review and planning, and a native lane takes straightforward, well-specified implementation, including a bounded exploratory piece: one that explores an unfamiliar path inside the files it owns, using the navigation kit, with pinned interfaces, an equivalent sandbox and mechanical acceptance. GPT-6.1 Terra takes implementation, integration tests, boilerplate, scaffolding and simple unit tests; GPT-6.2 Sol takes a substantial well-specified unit; GPT-6 Luna takes mechanical work only; GPT-6.3 Astra runs when the lower tiers fail the piece, or when the user or the plan asks. The daemon starts every unit on its lane; the stage's main agent never starts a native worker.
```

   - `The stage signal routes Terra- and Sol-tier work to Sonnet and boilerplate and simple unit tests to Haiku.` becomes `The daemon places the units of an unavailable lane on another licensed provider with room.`
   - Replace the sentence that starts `` A stage signal's `## Model Budget` section shows each provider's fresh quota windows; when Claude is at 75% or more, `` through `` (`loom usage --quota` prints the same section). `` by: `` A stage signal's `## Model Budget` section shows each provider's fresh quota windows and directs nothing (`loom usage --quota` prints the same section); the daemon moves new eligible units to another licensed provider when a window passes `ceilings.shift_percent` (see [Admission and ceilings](#admission-and-ceilings)). ``
   - Delete the sentence `` Units run at effort `high`, a Terra boilerplate or wiring unit at `medium`, and `xhigh` only for a unit the plan marks as algorithmically hard. `` (the ladder never gives xhigh; a lane carries its effort).
2. `**The orchestrator's rulebook loads when it is needed.**` bullet: replace the figure `21 KB` by the template's size after w2: run `wc -c CLAUDE.md.template` and write the number of whole kilobytes it rounds up to. Keep the rest.
3. `**One watch per worker set.**` bullet: replace `` For `run_in_background` spawns and Codex units the orchestrator starts the workers, then runs one background `loom subagents watch` with a `--worker` selector per Claude agent or Codex unit; `` by `` In a stage whose signal lists units the session runs `loom subagents watch --queue`, spawns the Claude units it names exactly as named in one message, and runs it again until it exits 7 (drained); for other `run_in_background` spawns the orchestrator runs one background `loom subagents watch` with a `--worker claude:<agent-id>` selector per agent; ``. Keep the rest of the bullet.
4. CLI reference, `loom usage --quota` line: delete `and at most one routing line`.
5. CLI reference, the `loom subagents watch` and `loom subagents start` entries: add above the `--worker` watch entry, and replace the start entry (its two lines) by:

```text
loom subagents watch --queue [--timeout <secs>] [--json]
                                                                             # The stage session's wait on its unit queue, inside a loom stage only: exit 0 units are admitted (each is printed with the exact spawn values); 2 deadline; 4 another wait of the session exists; 5 no readable queue; 7 queue drained; 8 an entry needs a decision (a unit that is exhausted, undecided, cannot be started or is held)
loom subagents start --unit-id <unit> --brief <absolute path> [--mechanical] [--check <command>]...
                                                                             # Stage main agent only. Asks for a fix on Claude; the id of an exhausted, undecided or cannot-start unit takes that unit over. Read the verdict with loom request status <id> --wait 90.
loom subagents probe --provider codex|agy                                    # The daemon runs it by itself at a provider's first unit; by hand it runs it again: starts one short native worker with subagents enabled and records whether the provider reports what its children did and cost
```

   In the `--worker` watch entry change `codex or agy (the --unit-id of a native start)` to `codex or agy (a native unit id)`.
6. `### Native Codex workers`: replace the first paragraph's first two sentences (`` The stage's main agent starts each worker with `loom subagents start --provider codex`. Loom's daemon admits the request, runs one supervisor per worker, ``) by `Loom's daemon starts each worker from the stage's unit queue on the lane its unit names, runs one supervisor per worker,` (a stage session never starts one). In the same paragraph delete `Each stage can run up to six workers at once, each with a 1500 s deadline.` and write `Each worker has a 1500 s deadline; no count of running workers is bounded by default.` and delete `` Pass an absolute brief path inside the worktree and use `--effort high` (`medium` for a Terra boilerplate or wiring unit) unless the plan marks the unit algorithmically hard. ``. Replace the code block under it by:

```text
loom subagents watch --queue
loom subagents status --worker codex:<unit>
loom subagents result --worker codex:<unit>
loom subagents message --worker codex:<unit> --invocation <id> --delivery steer|next-turn --message-id <id> --text <text>
loom subagents cancel --worker codex:<unit> --invocation <id> --reason <text>
loom subagents start --unit-id <unit> --brief <absolute path>
```

   and the paragraph under it: `Only the stage's main agent can start, message or cancel a worker` becomes `Only the stage's main agent can request a fix, message or cancel a worker`. After that paragraph add:

```text
A worker's own subagents are switched on only after a probe of the provider has passed on this installation. The daemon runs the probe by itself, once per provider and program version, in the background beside the first unit it admits for that provider (the unit starts without subagents and never waits for it); a probe that could not run is tried again after 6 hours, and `loom subagents probe --provider codex` runs one by hand (refused while the provider's key is false). A probe starts one short worker with children enabled and records whether the provider's stream reports each child's identity, start, end and tokens. For Codex, off means the worker has no subagent tools. For agy, a version whose program holds no subagent reporting fails the automatic probe without a paid run; agy cannot switch its subagents off, so it may still use them, and their tokens are in the unit's total. `native.codex_subagents` and `native.agy_subagents` (default true) turn a passing provider off and never turn a failing one on. `loom status` and `loom subagents status` show each provider as on, off by the key, or off with the reason. A Claude reviewer reviews what a worker's subagents wrote together with the unit, and their tokens are counted with the unit's in `loom usage`; subagents that reported no token figures are counted in a note of the provider's report, never a silent zero.
```

7. `### Native agy workers`: replace `` started by the stage's main agent with `loom subagents start --provider agy` and watched, harvested, steered and cancelled through the same `loom subagents` commands with the selector `agy:<unit>` `` by `` started by the daemon from the stage's unit queue on the lane a unit names, and inspected, steered and cancelled through the same `loom subagents` commands with the selector `agy:<unit>` ``; replace the clause that at HEAD reads `one concern per job, at most 32 queued native workers per stage across both lanes, the 1500 s deadline, a failed unit moves up its own provider's ladder; fixes of returned work go to a Claude worker` by `one concern per unit, the 1500 s deadline, a failed unit moves up its own provider's ladder, fixes of returned work go to a Claude worker, and no count of running workers bounded by default` (anchor on `at most 32 queued native workers`, which wraps over two lines; `rg -nF "provider's ladder" README.md` lists every sentence on the ladder, and each is brought in line with the Admission and ceilings section); add the sentence `` Its subagents follow the Codex rules above, with `loom subagents probe --provider agy` and `native.agy_subagents`. `` at the end of the paragraph.
8. The sentence in the Model Allocation section that starts `A failure against clear acceptance moves the work up one tier:` already states the per-provider ladder: replace its clause `and at the top rung is an exception for the main agent` by `and at the top rung is an exception the daemon queues (see [Admission and ceilings](#admission-and-ceilings))`.
9. Configuration: add this subsection immediately before `### Docs root` (if plan 2 listed its keys in a table of its own, add the rows there and keep the subsection's text). Check each key's default against the registry (`rg -n "claude_workers|shift_percent|max_parallel|codex_subagents" loom/src/user_config`) and change the table to what the registry holds:

```text
### Admission and ceilings

The daemon applies the ladder. It starts every unit on its lane, and no provider has a count bound by default: every ready unit starts. A unit whose own attempt fails its check is queued again one rung up on its own provider (Claude: haiku, sonnet, opus; Codex: luna, terra, sol, astra; agy: helium, neon, carbon), with every attempt and its evidence in the new brief. A unit moves to another licensed provider only when its own provider has no room, shows the shift signal or is unavailable, and then at the equivalent rung, never at codex astra. A failure at the top rung becomes an exception that the daemon queues. A fix of returned work goes to Claude. The daemon holds work back only on a signal of the provider itself: a rate-limit, quota or overload response backs that provider off, and it grows back as workers end cleanly; A unit whose attempt a provider throttle ended is started again after 60 s, and after 120 s when a throttle ends it a second time. A quota window past `ceilings.shift_percent` (default 75) moves new eligible units to another licensed provider with headroom and stops nothing. A ceiling on a provider's running workers is the user's to set (`ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`; 0 is none). Loom sets no bound for the machine.

| Key | Default | Meaning |
| --- | --- | --- |
| `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` | `0` | The most workers of that provider running at once over the stages one daemon runs. `0` is no ceiling. |
| `ceilings.shift_percent` | `75` | The used share of a quota window past which new eligible units move to another licensed provider with headroom (1 to 100). |
| `native.codex_subagents` | `true` | Lets Codex workers use subagents of their own once the probe passed. It never turns a failing provider on. Set to `false`, loom also stops probing it. |
| `native.agy_subagents` | `true` | The same for agy. While the installed agy has no subagent reporting the state reads `off: not reported separately; agy may still use subagents, counted in the unit's total`: agy cannot switch them off. |

The three worker ceilings, `ceilings.shift_percent` and `ceilings.max_parallel` have a project tier, and the daemon reads them again on every tick, so a change applies to a running plan within one tick; `ceilings.max_parallel` has no effect on a run started with `loom run -p`. The two `native.*` keys are set in the user file only. Next to each ceiling the settings screen shows the seconds ready workers waited in recent runs and whether a back-off or the ceiling held them; next to `ceilings.shift_percent` it shows the units shifted to another provider and why.
```

   In the existing row of `ceilings.max_parallel` (default 6; DP11 adds no second key for stages at once) replace `Changes apply on the next run. ` by `The daemon reads it again on every tick, so a change applies to a running plan within one tick. ` and keep its last sentence on `loom run -p N`. The sentence on `loom config --list` that names `ceilings.check_commands` as the key with a waiting figure names the five keys of this section too, and the dashboard paragraph's list of keys gains the six new ones and the `native` section.
10. The count of keys: `Forty-seven of the forty-nine keys have a project tier` (with `forty-nine base configuration keys` in the dashboard paragraph above it) is a count of the registry: recount it from the registry at the stage base and write the new numbers. Say in the report how you counted.
11. Search the README afterwards for `start --provider`, `--after`, `32 queued`, `six workers`, `up to six`, `Routing`, `xhigh`, `75% or more`: no hit may remain except in a sentence that is about another subject (list those).

## `agents/loom-lead-engineer.md`

Replace `Never start a native Codex or agy unit; only the stage's main agent can.` (the text wraps over two lines at 62beb743c: find it with `rg -n "Never start a native Codex"`) by `Never start a native Codex or agy unit; the daemon starts them.` The pin `agy_doctrine_contract_tests.rs` needs the substring `Never start a native Codex or agy unit`. Touch nothing else in the file: `At most 3 subagents out at once` and `` Never run `loom subagents watch` `` are pinned.

## DOC4: `doc/evidence/execution-rebuild/cleanup/plan4-orphans.md`

Write it from the tree the wave 1 workers left (w1 to w4 have returned when you start). One heading, one sentence saying what the file is (items this plan leaves unread, for the cleanup plan's inventory, read at the stage base), then one table with the columns `What`, `Where it lives`, `Search that proves it unread`, `Result`. One row per item. Run each search, write the command exactly as run and the result in words (the hits that remain, with file and symbol, or "no hit"). Start with these rows; add a row for every symbol or text your search of the merged tree finds unread that this plan made unread:

- The rest of the `## Model Budget` section (one usage line per provider). Where: `loom/src/orchestrator/signals/format/budget.rs`. Search: `rg -n -F "Model Budget" skills CLAUDE.md.template README.md loom/src` and read who acts on it.
- The session-side lane fallback text. Where: `loom/src/orchestrator/signals/format/native_doctrine.rs`. Search: `rg -n -F -e "reroutes" -e "Route {light}" -e "goes to sonnet, and boilerplate" loom/src skills README.md`. Expected: no hit (w3 replaced it).
- `loom_native_lane_refusal` and `loom_native_lane_spawn`. Where: `loom-hooks/_spawn_policy.sh`, called from `loom-hooks/spawn-guard.sh`. Search: `rg -n "loom_native_lane" loom-hooks loom/src loom/tests`. Note the refusal text names `--provider`.
- The watch with selectors, its leases and exit codes, for a standard stage. Where: `loom/src/commands/subagents/wait/**` and the orchestration skill. Search: `rg -n -F "watch --worker" skills CLAUDE.md.template README.md loom/src/orchestrator/signals`. Integration-verify and knowledge sessions still use it.
- The brief handoff for a same-type wave. Where: `loom-hooks/_spawn_policy.sh`, `loom-hooks/subagent-start.sh`. Search: read the handoff functions and `rg -n "handoff" loom-hooks/_spawn_policy.sh`.
- `spawns.jsonl`. Where: written by `loom-hooks/spawn-guard.sh`. Search: `rg -n "spawns.jsonl" loom/src loom-hooks`; name the readers in `loom/src/commands/usage`.
- Knowledge pages that state the fixed cap, the native queue, `--after` chains or the routing sentence. Where: `doc/loom/knowledge/architecture/codex-concurrency.md`, `doc/loom/knowledge/architecture/orchestrator-loop.md`, `doc/loom/knowledge/conventions/model-and-effort-config.md`. Search: `rg -n -F -e "32 queued" -e "at most 6" -e "six active workers" -e "fewer than six" -e "--after" -e "Routing" -e "start --provider" doc/loom/knowledge` (the pages spell the cap in words at 30ecfcef1, after the agy plan's knowledge stage rewrote them). This plan's knowledge stage rewrites them; list what remains.
- `agents/loom-lead-engineer.md`: stays; the daemon queues a lead entry (DP9). Search: `rg -n "lead" loom/src/units`.
- `ActiveProgress.queued_after`: always empty once the native queue is gone. Search: `loom map --impact queued_after` and `rg -n queued_after loom/src`.
- `NativeUnitState.startable_since`: always the creation time. Search: `rg -n startable_since loom/src`.
- The `queued` phase of the web token schema and its job helper. Search: `rg -n -w queued web/src`, reading the token schema and its helper.
- The watch's selector form for a standard stage (`--worker` selectors). Search: as the watch row above; only integration-verify and knowledge sessions use it.
- The deadline constant. Where: `loom/src/codex/limits.rs` (`UNIT_DEADLINE_MS`). Search: `loom map --impact UNIT_DEADLINE_MS`.
- `Implementers::is_mixed`. Where: `loom/src/models/stage/implementers.rs`. Search: `loom map --impact is_mixed`; its callers are tests and one init test.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
rg -n -F -e 'start --provider' -e '32 queued' -e 'six workers' README.md
wc -l doc/evidence/execution-rebuild/cleanup/plan4-orphans.md
```

The README pins that w6 edits (`agy_doctrine_contract_tests`) may fail until w6 returns: say which.

## Traps

- The README is user documentation for projects in any language: the new text names no toolchain.
- Do not add a README sentence that promises a bound for the machine; the ceilings are per provider, over the stages one daemon runs.
- No emphasis marker next to a code-span path. The orphan file holds no user name, host name or home path.

## Report

Files changed; each README sentinel with hits before and after; the recounted key figures and how you counted; the rows of the orphan table with their results; lines added and deleted.

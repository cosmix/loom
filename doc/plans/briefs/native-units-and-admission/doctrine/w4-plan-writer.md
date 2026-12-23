# doctrine / w4-plan-writer

Read `doc/plans/briefs/native-units-and-admission/common.md` (stage `doctrine`, items DOC2 and DOC3, and "Needs from earlier plans") first. The tree was read at 62beb743c. Plan 1 (floor lanes, ladders, one worker per independent piece) and plan 3 (units replace worker tables) rewrite this skill and these references before this stage runs: read each file again at the stage base, anchor every edit by sentinel with `rg -F`, never by line number, and where plan 3 already replaced a table or sentence by a unit form, apply the intent to the unit form and say so.

Lane: agy neon, effort high; common.md rule 13 binds you. Why: six prose files rewritten against a base that plans 1 and 3 changed, with pinned phrases that must survive and a table-shape test; the worker decides sentence by sentence what a daemon-run stage still needs. About 30 minutes. Wave 1, beside w1, w2 and w3.

## Goal

DOC2 and item (e) of the plan owner: for plan authors a unit's lane is where it starts, the daemon decides when, `after` is the only order, no waves, no sizing of native jobs by a cap, no `--after` chains, no start commands in stage descriptions.

## Files owned

- `skills/loom-plan-writer/SKILL.md`
- `skills/loom-plan-writer/references/codex-implementers.md`
- `skills/loom-plan-writer/references/agy-implementers.md`
- `skills/loom-plan-writer/references/parallelization.md`
- `skills/loom-plan-writer/references/stage-sizing.md`
- `skills/loom-plan-writer/references/authoring-detail.md`
- `loom/tests/routing_guidance_contracts.rs`

## Pins that must keep passing (read before editing)

- `routing_guidance_contracts.rs`: the plan-writer carries `Tier every row downward.`, `Bundle within a tier, split across tiers.`, `A haiku brief settles four things.`, `gpt-6.3-astra`, `Route a review round's fixes to ONE worker`; `codex-implementers.md` carries `gpt-6.3-astra` and `` `medium` for a terra unit ``; `parallelization.md` holds one table whose Tier column has a `haiku` row; the stage-sizing GOOD example has a `Spawn ONE` line naming `loom-software-developer`.
- `agy_doctrine_contract_tests.rs::plan_writer_teaches_agy_tiers` (w6 edits that file, not these needles): plan-writer carries `references/agy-implementers.md`, `` `agy helium` ``, `` `agy neon` ``, `no lane is first or default`; `agy-implementers.md` carries `loom agy status`, `loom agy login`.
- `exploration_doctrine_contract_tests.rs` (w6): the plan-writer and `codex-implementers.md` keep the bounded-exploration sentence (`bounded explor`, files it owns, `open-ended exploration`, `debugging`, and for the reference `navigation kit` and the full reserved list).
- `delegation_doctrine_contract_tests.rs`: `parallelization.md` keeps `waves of at most three` (the lead's own team limit; it is not a wave of units).
- Plan 1's contract file: `gpt-6-luna for mechanical work only`, `luna, terra, sol, astra` and `one rung up` stay where plan 1 put them.

## State at HEAD (read before the sentinels)

- `routing_guidance_contracts.rs` changed: the plan-writer needles are `Start every unit on the floor lane.`, `Bundle within a tier, split across tiers.`, `A haiku brief settles four things.`, `gpt-6.3-astra` and `Route a review round's fixes to ONE worker`; `parallelization.md` and `authoring-detail.md` carry `units:` yaml blocks, each with a `lane: haiku` unit, and a Tier-column table is forbidden. `Tier every row downward.` is gone.
- `tail_shape_doctrine_contract_tests.rs` requires on `SKILL.md` `ONE WORKER PER INDEPENDENT PIECE`, `PLAN FOR THE SHORTEST CRITICAL PATH`, `skeleton stage` and `dependency_why`, and retires `AS FEW SUBAGENTS`: never write it back.
- `references/authoring-detail.md` (line 29) holds `The stage session staffs from the units section of its signal: one worker per unit`, which this plan makes false; its section below replaces it.

## Sentinels (rg -nF in the file named) and what replaces each hit

### `SKILL.md` (Section 4 and Section 5)

- `**Implementation lanes.**`: replace the whole paragraph, from that opening to the end of the agy paragraph that ends at `references/agy-implementers.md`, by the text below. If plan 1 or 3 reworded sentences of it, keep their ladder, floor-lane and unit sentences and delete only what this list names: `Up to 6 jobs run at once`, `waves follow real dependencies`, `--after codex:`, `Each job starts near 23,000 tokens`, `--effort xhigh`, `Descriptions say "start N codex units"`, `The stage signal carries the launch commands`, `the shared cap of 6`, `4 jobs of 6 changes cost about 1.8 times`.

```text
**Implementation lanes.** A unit's lane is where it starts; the daemon decides when, and which provider runs it when its own has no room or is unavailable. Judge each piece against every lane; no lane is first or default, and list order means nothing. Codex takes straightforward, well-specified pieces when the stage licenses it: gpt-6.1-terra for implementation, integration tests, boilerplate, scaffolding and simple unit tests; gpt-6.2-sol for a substantial well-specified unit; gpt-6-luna for mechanical work only; gpt-6.3-astra when the lower tiers fail the piece, or when the user or the plan asks. Agy takes the same pieces under the same rules: gemini-helium where codex runs terra, gemini-4-neon where it runs sol, gemini-4-carbon under the condition of astra. Claude takes the rest. A well-specified concern is code, consumers and tests together in dependency order in one brief, possibly across several files; two units never write one file. Keep peak context at most about 250,000 tokens and finish inside the 1500 s unit deadline; a unit that times out or fails its check is queued again one rung up on its own provider's ladder (luna, terra, sol, astra for Codex; helium, neon, carbon for agy) with its partial tree, so write each brief to be continued from a partial tree. A fix of returned work goes to a Claude worker: a failing test, failed criterion or review finding in code a native unit wrote never returns to that lane. Codex also fits a bounded exploratory piece inside the files it owns, using the navigation kit; Claude fits open-ended exploration, fixture-backed test convergence, UI design and debugging. `after` is the only order: a unit that needs another unit's result on disk names it there. A stage description carries no waves, no start commands, no `--after` chains and no job counts, and no native unit is sized by a cap on running workers: no provider has a count bound by default. A native lane runs only units: a stage without units has no native lane. Mixed stages list every lane they use; list codex on a stage with a straightforward, well-specified piece, `["claude"]` otherwise. Run `loom usage --quota` and `loom agy status` to see which lanes are available and ask the user ONCE to confirm a per-stage lane recommendation with one-line reasons; when a lane is unavailable, say so and plan on Claude. Model selection, anchors, brief-path restrictions and checks: `references/codex-implementers.md`; agy tier words and availability: `references/agy-implementers.md`.
```

- `**Sizing rubric — one worker per independent piece.**`: keep. It sizes a Claude worker by tokens and cost, with no cap and no wave, and it is how a plan author decides what goes into one unit. Delete only a sentence in it that names a count of running workers or a wave. Say in the report that you kept it and why.
- `Units that run together are DISJOINT and workers NEVER spawn subagents.` (Section 5, Briefs as files): replace that sentence and the sentences after it, through the sentence that ends `` `agy carbon` when the lower tiers fail the piece, or when the user or the plan asks). ``, by:

```text
Territories are DISJOINT. Workers NEVER spawn subagents. The daemon starts every unit on its lane, and the stage session spawns the Claude units the queue names, as named, each with a short fixed prompt plus `Your brief: <path>. Read it in full before anything else.` Use `loom-software-developer` (haiku) for every row whose brief settles its decisions, `loom-software-engineer` (sonnet) for a row that needs exploration or test iteration, `loom-senior-software-engineer` for judgment, and `loom-lead-engineer` for a sub-system row (Section 5, Lead engineer). Name a native unit's tier `codex terra` or `codex sol`, with `codex luna` for mechanical work only and `codex astra` when the lower tiers fail the piece, or when the user or the plan asks; `agy helium` or `agy neon`, with `agy carbon` under the condition of astra.
```

- Section 5 table and the paragraph under it: delete the `2-level hierarchy` wording of the `NO | NO | YES` row and the column `More than about 6 workers?`; the first row's Solution becomes `` Same stage: one unit per independent piece, ordered by `after` ``. Keep the `Agent team`, `ultracode` and `Separate stages` rows byte for byte, and add one sentence under the table: `` A stage whose plan entry carries units is run from the daemon's queue: there an agent team or a Workflow fan-out may read and review, every writer is a unit, and a teammate or fan-out worker that writes is refused by the spawn guard; use a team or ultracode for writers only in a stage with no units. `` Keep the pointer to `references/parallelization.md` while that file holds the teams, ultracode and hierarchical topics.
- `**Lead engineer.**` paragraph: replace `` the description tells the stage agent to spawn ONE `loom-lead-engineer` for it `` by `` the unit's facts mark `risk: open-design`, and the daemon queues it as a lead entry from its first attempt; the stage session spawns it as the queue names it ``; keep the rest, including the lead's team of at most 3 typed subagents. If plan 3 named the facts differently, use its spelling.
- Search the skill afterwards for `start --provider`, `--after`, `wave`, `cap of 6`, `6 jobs`, `start N`: no hit may remain except `wave` in a sentence about Claude-only fan-out; list what stays.

### `references/codex-implementers.md` (196 lines at 62beb743c)

- Opening paragraph: `the stage's orchestrator picks the lane per piece at spawn time` becomes `the plan names each unit's lane and the daemon starts it`. Keep the bounded-exploration sentence.
- The Codex lane bullet: replace `` Run at effort high (`medium` for a terra unit of boilerplate or wiring, `xhigh` only for a unit the plan marks as algorithmically hard). Use `codex` as the implementer in the plan. The stage signal carries the launch commands. `` by `` Effort follows the lane: high, and `medium` for a terra unit of boilerplate or wiring. Use `codex` as the implementer in the plan; the daemon starts every unit. ``
- Lane comparison table, `Parallelism` row, Codex cell: replace by `` No bound by default: the daemon starts every ready unit over disjoint files. A ceiling is the user's to set (`ceilings.codex_workers`; 0 is none). Not addressable from an ultracode Workflow ``.
- `Escalation` row, Codex cell: replace `A timed-out unit is re-split, never restarted as is;` by `A unit whose own attempt fails is queued again one rung up on codex (luna, terra, sol, astra) with its partial tree in its attempt brief; a failure at the top rung is an exception;`. Keep the rest of the cell.
- `Heartbeat` row, Codex cell: `The daemon tracks provider progress`.
- `Availability` row, Codex cell: replace `the signal reroutes terra-, luna- and sol-tier work to sonnet, and boilerplate and simple unit tests to haiku` by `the daemon starts the unit on another licensed provider with room, at the equivalent rung, and on Claude at the equivalent rung when none can take it`.
- Step 3 of `Availability and the one question`: replace `With Claude under pressure, recommend licensing codex wherever a stage has a straightforward, well-specified piece, and say so in the one-line reasons.` by `` Quota never decides a list: the daemon moves new eligible units to another licensed provider when a window passes `ceilings.shift_percent`, so license each lane for the fit of its pieces alone. ``
- The line that starts `Listing codex is safe`: replace the clause `the stage signal reroutes terra-, luna- and sol-tier work to sonnet, and boilerplate and simple unit tests to haiku` by `the daemon places the unit on another licensed provider with room`.
- `Writing codex stages` item 1: replace its first paragraph (from `In each codex stage's description, name the implementer and the fan-out explicitly` to `lost work exactly as two agents in one lane would be.`) by: `` Name each unit's lane in the plan. The description says which work goes to which lane and gives each unit a DISJOINT file set; it carries no start command, no wave, no job count and no `--after` chain. When a stage mixes lanes, put EVERY unit, both lanes, in ONE file-ownership table. File exclusivity is enforced across lanes: a codex unit and a sonnet worker writing the same file is lost work exactly as two agents in one lane would be. ``
- `**Size each job as one concern.**`: delete `Each job starts near 23,000 tokens. Use xhigh only for a unit the plan marks as algorithmically hard, and budget twice the time for it.` and the sentence from `Each later job of a unit takes` to `One watch covers the chain.`; after `what a successor must know.` write `` The daemon queues the unit again one rung up with that partial tree in its attempt brief. A unit that needs another unit's result on disk names it in `after`. `` and delete `Re-split a timed-out job against its partial tree and that report; never restart it as is.`
- The two-line paragraph that starts `Order work inside a job first.`: replace it by `` Order work inside a job first; `after` is the only order between units. ``
- `hand the unit its absolute path, keeping the orchestrator prompt short. Without a committed brief, the orchestrator writes one under the worktree scratch directory first.` becomes `name the brief's absolute path in the unit; a native unit's brief is a file inside the stage worktree, committed with the plan.`
- Item 3: replace `` Have the orchestrator check `git status --short` after each unit for edits outside the assigned files. `` by `When a unit ends the daemon lists changed paths that no unit of the stage owns; they are reviewed and reported.`
- Item 4: `have the orchestrator's gate after each unit or wave catch them` becomes `have the unit's check and the gate catch them`.
- `## Native worker requirements`: replace the sentence `` The stage's main agent starts each unit with `loom subagents start --provider codex`. The daemon owns the worker. `` by `The daemon starts each unit from its queue and owns the worker; the stage session starts none.` Delete the bullet `Assign Codex units directly to the stage's main agent` and the bullet `At most 6 units run at once`; add the bullet `Each unit has a 1500000 ms deadline. No count of running units is bounded by default.` In the qualification bullet replace `routes the work to Claude` by `the daemon places the work on another licensed provider`. Add this bullet: `` A native worker's subagents are switched on only for a provider whose probe passed (the daemon runs the probe; `loom subagents probe --provider <codex|agy>` runs it by hand). A program that cannot switch them off may still use them, counted in the unit's total. What they wrote is reviewed with the unit and their tokens are counted with it. A brief states the unit's owned paths for the worker and its subagents together: a write outside them is a stray path. ``
- `## Codex pre-STOP checks`: line 3 of the block, delete `an xhigh unit (only one the plan marks as algorithmically hard) budgets twice the high-effort time.`; line 4, delete `effort high by default, medium for terra boilerplate or wiring, xhigh only for a unit the plan marks as algorithmically hard;` and replace `an overrun of the 1500000 ms deadline is re-split against its partial tree` by `a unit that overruns the 1500000 ms deadline is queued again one rung up with its partial tree`; the line `` The plan names `codex` as the implementer and leaves launch commands to the stage signal `` ends `` and writes no start command, wave or `--after` chain ``; replace the line that starts `No wave exists only to respect the cap of 6` by `` No wave, job count or `--after` chain appears in a stage description; `after` is the only order ``; in the last line replace `no codex unit sits under a coordinator, because only the stage's main agent can start one; at most 6 units run at once` by `no brief tells a worker to start another worker`.
- `xhigh`: after the edits `rg -n xhigh` finds nothing in this file (the ladder never gives xhigh).

### `references/agy-implementers.md`

- `its signal sends the agy work to Claude` becomes `the daemon places the agy units on another licensed provider with room`.
- `A worker-table row may start at` becomes `A unit may start at`; delete `` `--effort xhigh` follows the Codex rule: only for a unit the plan marks as algorithmically hard (gemini-4-carbon accepts efforts up to high). ``
- Sizing: delete `Codex and agy units share the 6 running workers and 32 queued jobs of a stage.`
- Replace the section `## Starting a unit` (its heading and both paragraphs) by `## Lane and rung` with the text: `` A unit starts on the agy lane its plan names, and the daemon starts it. The selector `agy:<unit-id>` names it in `loom subagents status`, `result`, `message` and `cancel`. A unit whose own attempt fails is queued again one rung up (helium, neon, carbon); a fix of its work goes to a Claude worker. ``

### `references/parallelization.md`

- The `**Claude-only.**` bullet: replace the second sentence by `On a mixed stage the daemon starts Codex or agy units from its queue, and a Workflow script never addresses them.`
- The paragraph `**Codex waves follow dependencies.**` (five lines): replace by `` **Order comes from `after`.** Order code, consumers and tests inside one concern's unit first. A unit that needs another unit's result on disk names it in `after`; nothing else orders units. Two units never write one file. Size by the measured rates and limits in `codex-implementers.md`. ``
- The hierarchical example is a `units:` yaml block; keep it with its `lane: haiku` unit.
- The last paragraph `In a hierarchical plan, assign Codex and agy units to the main agent.`: replace by `` In a hierarchical plan a native unit's `lane` names its implementer; the daemon starts it. ``
- Keep `waves of at most three` and the rest. Report whether the hierarchical example still fits a daemon-run stage: the spawn guard of stage `claude-units` denies a spawn the queue does not name, so a coordinator that is not a queue entry is denied. Do not remove the example; the owner decides.

### `references/stage-sizing.md`

- In the waiting-protocol sentence replace `` and for background spawns and Codex or agy units run ONE background `loom subagents watch --worker <kind>:<id> [--worker ...] --timeout 3600` `` by `` and for background spawns run ONE background `loom subagents watch --worker claude:<agent-id> --timeout 3600`; in a stage whose signal lists units, spawn what the queue names, as named (the orchestration skill, Rule 6) ``.
- `(or one codex terra unit)` in the GOOD example stays. The line still names `loom-software-developer` and not `loom-software-engineer`.
- `` Codex job sizing uses the measured model rates, context and deadline in `codex-implementers.md`. ``: replace `Codex job` by `Native unit`.
- `Past about six workers in one stage, add a stage beside it behind the skeleton; a stage that must hold more uses a hierarchy` (the sentence ends `so their reports do not crowd the stage agent's context`): keep its first clause, which `SKILL.md` Section 5 states too (it shapes stages and bounds no running worker), end the sentence after `behind the skeleton`, and delete the rest, the clause on a hierarchy.

### `references/authoring-detail.md`

Keep both `units:` yaml blocks (`routing_guidance_contracts.rs` and `compiled_plans_doctrine_contract_tests.rs` need one with `lane: haiku`) and the lead rule `share a design decision that is not yet settled` (`delegation_doctrine_contract_tests.rs`).

- Under `### Briefs as files`: replace the sentence that starts `The stage session staffs from the units section of its signal` and ends `Read it in full before anything else.` with its closing backtick by: `` The daemon starts each unit on its lane once the units its `after` names have passed; the stage session spawns the Claude units the queue names, as named, each with a short fixed prompt plus the line `Your brief: <path>. Read it in full before anything else.` ``
- Replace `For each Codex job, hand the unit its absolute brief path; nobody retypes the brief.` and the sentence after it, which ends `under the worktree scratch directory.`, by `` A native unit's `brief` is a file inside the stage worktree, committed with the plan; nobody retypes it. ``
- Replace the sentence that starts `Waves follow dependencies` and ends `by the cap of 6.` (it wraps over two lines) by `` A unit that needs another unit's result on disk names it in `after`; nothing else orders units. ``
- Replace `On a stage that licenses Codex or agy, the main agent starts its units using the commands in the stage signal.` by `On a stage that licenses Codex or agy, the daemon starts those units from its queue.`
- Under `### Lead engineer units`: replace `The stage agent spawns it BY AGENT TYPE like any worker and` by `The daemon queues it as a lead entry and the stage agent spawns it as the queue names it; the stage agent`.


Plan 1's pins on this skill (its contract `floor-lanes-name-luna-and-helium-with-a-stated-reason`). The phrases `write first implementations only` and `writes first implementations only` are retired on the plan-writer skill, the orchestration skill, the template and `references/codex-implementers.md`: never write either back. The needles `luna, terra, sol, astra` and `one rung up` must stand in `SKILL.md` and in `references/codex-implementers.md`; the paragraph above carries both. At the stage base plan 1 has replaced the old sentences by `a failed unit moves up its own provider's ladder; fixes of returned work go to a Claude worker` or by its ladder paragraph: `rg -nF "provider's ladder" skills/loom-plan-writer` finds them (the agy sentence of `references/agy-implementers.md` among them), and each hit is brought in line with the paragraph above, keeping the two needles.

## Tests

- `routing_guidance_contracts.rs`: no new test. If plan 3 renamed the Tier column or the table header, follow its edit; otherwise leave the file unchanged and say so. The `plan_writer_states_the_routing_rules` needles still hold.
- Contract C6 of w6 sweeps the plan-writer files for the retired phrases and requires `a unit's lane is where it starts` and `` `after` is the only order ``; the paragraph above holds both (w6 matches case-insensitively).

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
rg -n -F -e 'start --provider' -e 'cap of 6' -e 'Up to 6' -e 'xhigh' -e '--after codex' skills/loom-plan-writer -g '!converting-worker-tables.md'
```

The last command prints nothing when the work is done. `exploration_doctrine_contract_tests` still lists the orchestration skill and the native signal as surfaces until w6 edits it: a failure naming those two surfaces is expected.

## Traps

- `SKILL.md` is the plan authors' skill: any example is given for at least three ecosystems or names none. Do not add a toolchain.
- Do not delete `no lane is first or default`: two pins need it in this file.
- Do not touch `references/v2-contracts.md`, `bookend-stages.md`, `plan-template.md` or `converting-worker-tables.md`: they are not yours. The search above leaves out `converting-worker-tables.md`, whose `/xhigh` note reads an old worker table; a hit in a file that is not yours goes in the report.
- No emphasis marker next to a code-span path. No mention of a vendor product beyond the lane names.

## Report

Files changed; each sentinel with hits before and after; what you kept and why (the sizing rubric, the hierarchical example, the agent team and ultracode rows); lines added and deleted.

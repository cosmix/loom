# doctrine / w1-orchestration-skill

Read `doc/plans/briefs/native-units-and-admission/common.md` (stage `doctrine`, items DOC1 to DOC3) and `queue-skeleton/shared-types.md` first. Statements about the tree were read at 62beb743c. The stage base holds this plan's six side-by-side stages and plans 1 to 3 of the program, which rewrite the same surfaces: read every file again at the stage base, anchor every edit by the sentinel phrase with `rg -F`, never by line number, and where a sentinel is already gone or reworded, apply the intent and say so in the report.

Lane: codex sol, effort high; common.md rule 13 binds you. Why: the pinned literals BLOCK_B and BLOCK_C change byte for byte in the skill and in their pin tests, against text three earlier plans edited; the worker must reconcile, not copy. About 28 minutes. Wave 1, beside w2, w3 and w4.


Before you reword any sentence, read item DOC5 of `common.md`: the needles of the verification plan's frozen contract that your surface must keep.

## Goal

Items DOC1, DOC2 and DOC3 for the orchestration skill and the signal's units section: a daemon-run stage session spawns what the queue names, as named; the wave, staffing, native start, chain and routing text goes; the ladder is stated as the code applies it.

## Files owned

- `skills/loom-orchestration/SKILL.md`
- `loom/src/orchestrator/signals/tests_doctrine_blocks.rs` (BLOCK_B literal)
- `loom/src/orchestrator/signals/tests_doctrine.rs` (the tests that pin BLOCK_B to the codex model constants and the navigation-kit test)
- `loom/src/orchestrator/signals/tests_doctrine_waiting.rs` (BLOCK_C literal and its fragment test)
- `loom/src/orchestrator/signals/units_section.rs` and its tests, only if plan 3 built it (see step 6)

## Read first

- The skill: `## Rule 6 — Subagents` (table, ownership table, the paragraph that starts `**Checking on subagents:` which is BLOCK_C, the `**2-level cap:` paragraph, `` With an `EXECUTION PLAN` block ``, `After each wave of workers returns`), `## Rule 7 — Model allocation` (points 1 to 5 are BLOCK_B, then the the paragraph `` A signal's `## Model Budget` `Routing:` line ``), `## Plan version 2 stages` (review loop steps 1 and 2, `Review order (plan v2)`).
- `tests_doctrine_blocks.rs`: `BLOCK_B` (a raw literal, Rule 7 points 1 to 5 byte for byte), `RETIRED_PHRASES`. `tests_doctrine.rs`: `block_b_agrees_across_every_surface`, `block_b_names_codex_sol`, `block_b_names_codex_astra`, `codex_navigation_kit_signal_doctrine_names_the_kit`. `tests_doctrine_waiting.rs`: `BLOCK_C` and `block_c_names_the_foreground_default_and_the_handback`.
- `loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs` cuts BLOCK_B out of `tests_doctrine_blocks.rs` by its source text (`const BLOCK_B: &str = r#"`): keep that opening and the closing `"#;` exactly.

## Sentinels at 62beb743c and what replaces each hit

Run each with `rg -nF -e '<phrase>' skills/loom-orchestration/SKILL.md loom/src/orchestrator/signals` before editing.

| Sentinel | At 62beb743c | Pin test that covers it | Action |
| --- | --- | --- | --- |
| `` Then run ONE `loom subagents watch --worker claude:<agent-id> --worker codex:<unit-id> --worker agy:<unit-id> --timeout 3600` `` | SKILL.md Rule 6, inside BLOCK_C (BLOCK_C in the test file is a byte copy) | `tests_doctrine_waiting.rs::block_c_lives_in_the_orchestration_skill`, `block_c_absent_from_every_stable_prefix` | Step 3 |
| `Codex or agy units` and `` the unit ID you assigned with `--unit-id` `` | same BLOCK_C | `block_c_names_the_foreground_default_and_the_handback` (fragment `` `run_in_background` spawns and Codex or agy units ``) | Step 3 |
| `the main agent alone runs` followed by `` `loom subagents start --provider codex\|agy` ``, `--after codex:<earlier unit>`, `one watch covers the chain` | SKILL.md Rule 6, `2-level cap` paragraph | `limits_contract_tests.rs::codex_deadline_has_one_source` needs `1500 s deadline` in the skill (owned by w2) | Step 4 |
| `CODEX (effort high)` … `boilerplate and simple unit tests to haiku` | BLOCK_B point 3 | `tests_doctrine.rs::block_b_agrees_across_every_surface`, `block_b_names_codex_sol`, `block_b_names_codex_astra`; `exploration_doctrine_contract_tests.rs` (w6) | Step 2 |
| `Native workers write first implementations only` … `Never skip a tier or rerun one on the same failure` | BLOCK_B point 4 | same | Step 2 |
| `` A signal's `## Model Budget` `Routing:` line directs lane choice `` | SKILL.md after Rule 7 point 5 | none | Step 5 |
| `Flat fan-out (default)`, `≤~6 worker tasks`, `spawn ALL in ONE message`, `After each wave of workers returns` | SKILL.md Rule 6 | `delegation_doctrine_contract_tests.rs` pins `COORDINATOR ROLE` and `share a design decision`: keep both | Step 4 |

## The change

1. **Order of work.** Do steps 2 and 3 first, in the skill and its pin file together, then run the scoped tests, then the rest.
2. **BLOCK_B (skill Rule 7 and `tests_doctrine_blocks.rs`, byte for byte the same).**
   a. Point 3: delete the span from `CODEX (effort ` to just before `SONNET (loom-software-engineer`. Keep every sentence of the span that holds `gpt-6-luna for mechanical work only` or `gemini-helium` (plan 1's contract `floor-lanes-name-luna-and-helium-with-a-stated-reason` needs them in this file); delete the rest, including the bounded-exploration sentence, the model-by-tier sentences, the `AGY (effort high)` sentences and the fallback `Otherwise terra-, sol-, helium- and neon-tier work goes to sonnet`. Put this in its place:

   ```text
   CODEX and AGY units are the daemon's: it starts each on the lane its unit
   names, and you never start one or pick its model, effort or number. No lane
   is first or default; list order means nothing.
   ```

   b. Point 4: at the stage base plan 1 has replaced the 62beb743c wording with one paragraph that starts `A native unit whose own attempt fails its checks, or that returned no usable work, is started again one rung up on its own provider` and ends `starts at sonnet and never returns to that lane.`; when it is present, that paragraph is the passage to delete. When the 62beb743c wording stands instead, delete from `Native workers write first implementations only` to `applies only to a job that returned no usable work.` Either way keep `Never skip a tier or rerun one on the same failure.` If plan 1's ladder sentences are present (`is started again one rung up on its own provider`, `goes one rung up on its own provider (luna, terra, sol, astra)`, `a failed unit moves up its own provider's ladder; fixes of returned work go to a Claude worker`), delete them too: the paragraph below replaces them and keeps the phrases `one rung up` and `luna, terra, sol, astra` that plan 1's contract requires. Append after `Never skip a tier or rerun one on the same failure.`:

   ```text
   The daemon applies the ladder. It starts every unit on its lane, and no
   provider has a count bound by default: every ready unit starts. A unit
   whose own attempt fails its check is queued again one rung up on its own
   provider (Claude: haiku, sonnet, opus; Codex: luna, terra, sol, astra; agy:
   helium, neon, carbon), with every attempt and its evidence in the new
   brief. A unit moves to another licensed provider only when its own provider
   has no room, shows the shift signal or is unavailable, and then at the
   equivalent rung, never at codex astra. A failure at the top rung becomes an
   exception that the daemon queues. A fix of returned work goes to Claude.
   The daemon holds work back only on a signal of the provider itself: a
   rate-limit, quota or overload response backs that provider off, and it
   grows back as workers end cleanly; a quota window past
   `ceilings.shift_percent` (default 75) moves new eligible units to another
   licensed provider with headroom and stops nothing. A ceiling on a
   provider's running workers is the user's to set (`ceilings.claude_workers`,
   `ceilings.codex_workers`, `ceilings.agy_workers`; 0 is none). Loom sets no
   bound for the machine.
   ```

   c. Delete from `tests_doctrine.rs`: `block_b_names_codex_sol`, `block_b_names_codex_astra`, the `CODEX_IMPLEMENTER_MODEL_TERRA`, `CODEX_IMPLEMENTER_MODEL_LUNA` and `CODEX (effort ` asserts of `block_b_agrees_across_every_surface` (keep its first three asserts), and `codex_navigation_kit_signal_doctrine_names_the_kit` with the imports only it used. Reason, one line each in the report: BLOCK_B no longer names a model id or a native effort, so a pin of the prose to the constants has nothing to pin; the kit test pinned a section this plan reduces (w3). The ladder phrases are pinned by w6's contract file.
3. **BLOCK_C (skill and `tests_doctrine_waiting.rs`).** Replace the whole paragraph, its six exits and the closing paragraph by this text, in both places, byte for byte:

   ```text
**Checking on subagents: foreground `Agent` calls for a Claude-only wave, one owned `loom subagents` wait otherwise, never a poll loop.** Put a Claude-only wave's `Agent` spawns in ONE message without `run_in_background`; the results return together, with no watch. For `run_in_background` spawns, spawn every worker first and capture each agent ID from the spawn result. Then run ONE `loom subagents watch --worker claude:<agent-id> --timeout 3600` through the Bash tool's `run_in_background`, one `--worker` per worker. It binds them once, holds one lease for the parent session, prints an initial and a terminal record, then exits. Treat its exit distinctly:

1. **Exit 0** — every bound worker has fresh, correlated success evidence; a recorded `SubagentHandback` counts without its `SubagentStop`.
2. **Exit 2** — the wait deadline passed. This is not proof that any worker died.
3. **Exit 3** — a bound worker failed or was cancelled.
4. **Exit 4** — a wait for this parent session already exists: `AlreadyWaiting` for the same worker set or `Busy` for a different set. No second monitor was started.
5. **Exit 5** — worker identity or terminal evidence is unknown. This is never success.
6. **Exit 6** — a bound worker hung: no transcript growth past the stall budget (`--stall-secs`, default the stage's `subagent_timeout_secs`, else 600 s). `TaskStop` the Claude worker, confirm it stopped, then RE-DELEGATE the rest in a smaller brief.

Harvest each worker's terminal report exactly once. Never re-arm the watch and never poll with `loom subagents list`, `loom subagents harvest`, `git status`, `wc`, or `ls`; `list` and `harvest` remain one-shot diagnostics. Only exact authoritative terminal evidence permits completion. An exit 6 stall is no proof of termination. Never absorb the work into yourself — the orchestrator decomposes, delegates, owns the gate, and commits; it does not implement (hard stop 6). Re-read the tree before writing the new brief: a stale brief is worse than no brief. Never complete the stage while any subagent is still out (Rule 4).
   ```

   In `block_c_names_the_foreground_default_and_the_handback` replace the fragment `` `run_in_background` spawns and Codex or agy units `` by `` `run_in_background` spawns ``. Update the module doc of the file (`Codex or agy` is not named there; check). A knowledge or integration-verify session still spawns its own Claude workers and uses this watch.
4. **Rule 6 prose (skill only).**
   - Insert this paragraph after the `Team lead:` paragraph and before `Two subagents never write one file`:

   ```text
**A daemon-run stage: spawn what the queue names, as named.** When the stage signal lists units, the daemon owns a queue of them and decides which unit starts, when, on which provider and tier, and how many run at once. You never pick a tier, a provider or a number of workers, and you never start a native Codex or agy unit. Run `loom subagents watch --queue --timeout 540` in the foreground, with a shell-call timeout above the wait. Treat its exit distinctly:

1. **Exit 0** — units are admitted. Each is printed on one line with the exact `subagent_type`, `model`, `effort`, description prefix and first prompt line. Spawn each one as named, with the Agent tool, in the background, all in ONE message, then run the watch again. A spawn that differs from its line is denied.
2. **Exit 2** — the deadline passed with nothing for you to do. Run the watch again.
3. **Exit 4** — another wait of this session exists. Wait for it; start no second one.
4. **Exit 5** — the queue is unreadable, the stage has none, or the wait was interrupted by a restart. Run the watch once more; a second exit 5 means stop spawning and report it.
5. **Exit 7** — the queue is drained: every unit passed and its reviews are done. Go on to the stage's tail (Rule 4).
6. **Exit 8** — an entry needs a decision: a unit that failed at the top of its ladder (`exhausted`), a unit whose check failed while other units wrote and could not be confirmed in three quiet runs (`undecided`; the line names the file with both outputs, and the unit was charged nothing), or a unit held by the stage-start check. Write a brief and take an exhausted or undecided unit over with `loom subagents start --unit-id <its id> --brief <path>`; release a held unit with `loom stage units amend`.

The queue watch is the one watch you run again; the `--worker` watch below is never re-armed.

To have a review finding or a gate failure fixed, write one brief and run `loom subagents start --unit-id <id> --brief <absolute path>`, alone in its own Bash call; add `--mechanical` when every finding is mechanical, and `--check <command>` once for each command that proves the fix. The daemon queues the fix on Claude and the watch names it. A new id adds a fix, the id of an exhausted unit takes that unit over, and an id that names any other unit is refused. `Explore`, `loom-logic-prober` and `loom-advisor` spawns need no queue entry. Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents.
   ```

   - `Flat fan-out (default)` row, When cell: append `; in a stage with no unit queue`. Leave the other rows and both preambles untouched.
   - In the `**2-level cap:**` paragraph delete the sentences from `` On a stage listing codex or agy in `implementers` `` through `feeds the re-split.` and write in their place: `A native Codex or agy unit is the daemon's: it starts one from the queue. A native unit has a 1500 s deadline; one that passes it ends timed out and is queued again one rung up with its partial tree.` Keep `Native tiers: Rule 7 point 3.` only if point 3 still names the native tiers; otherwise delete it. `1500 s deadline` must remain in the skill (`limits_contract_tests.rs`).
   - `` With an `EXECUTION PLAN` block, parse ALL assignments ``: prefix `In a stage with no unit queue, `. 
   - `After each wave of workers returns, the main agent compiles the tree once before the next wave or the gate.` becomes `After each wave of workers returns (in a daemon-run stage, when the watch reports the queue drained), the main agent compiles the tree once before the gate.`
5. **Rule 7 tail.** Replace the paragraph `` A signal's `## Model Budget` `Routing:` line directs lane choice; it never overrides `implementers`, a lane-unavailable instruction or the tier this rule names. `` by:

   ```text
A signal's `## Model Budget` section shows each provider's fresh quota windows and directs nothing: the daemon moves new eligible units to another licensed provider when a window passes `ceilings.shift_percent`.
   ```

6. **Plan version 2 review loop (skill, inside the sentences that stand).** Step 1, after `the guard refuses a mismatch.` add `In a daemon-run stage the daemon queues each review (its scope is the unit's due files) and the watch names it: spawn it as named.` Step 2, after `Send all findings of a round to ONE fix worker before ONE re-review on the follow-up model.` add `In a daemon-run stage the fix worker is a fix request: `loom subagents start --unit-id <id> --brief <path>`.` In `**Review order (plan v2):**`, after `One fix worker handles all findings and failed criteria` add `(a fix request in a daemon-run stage)`.
7. **The signal's units section (only when `loom/src/orchestrator/signals/units_section.rs` exists at the stage base; `rg -n append_units_section loom/src`).** Plan 3's text tells the session to staff from the section, one worker per unit on the unit's lane. In a daemon-run stage the section lists the units for orientation and the queue decides when each starts. Replace that staffing sentence (find it with `rg -nF 'one worker per unit' loom/src/orchestrator/signals`) by:

   ```text
The units below are listed for orientation. The daemon's queue decides when each one starts, on which provider and rung: spawn what the queue names, as named (`loom subagents watch --queue`; Rule 6 of the loom-orchestration skill has the exits). You never pick a tier, a provider or a number of workers.
   ```

   Keep the per-unit lines (id, lane, owned paths, `after`). Add to the section's tests one assertion that the rendered section contains `spawn what the queue names, as named` and none of `start it`, `one worker per unit`. If the file is absent at the stage base, skip this step and say so: w6's contract C1 then renders the phrase from the template and the skill only.
8. **Dead text.** After the edits search the skill for `--provider`, `--after`, `codex:`, `agy:`, `6 workers`, `Routing`, `wave`. Each remaining hit is either a Claude-only use (`wave` for foreground Claude spawns is allowed in Rule 6 text kept for integration-verify) or an edit you missed; list the hits left in the report.

## Tests

No new test file. The edited pins above must pass: `tests_doctrine_waiting`, `tests_doctrine` (`block_a`, `block_b`, `block_d`), `exploration_doctrine_contract_tests` will fail until w6 edits its surface list (expected, say so).

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_waiting
rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_doctrine.rs loom/src/orchestrator/signals/tests_doctrine_blocks.rs loom/src/orchestrator/signals/tests_doctrine_waiting.rs
wc -c skills/loom-orchestration/SKILL.md
```

## Traps

- `BLOCK_B` is cut out of the source text by `exploration_doctrine_contract_tests.rs`; a different literal opening breaks that test.
- `tests_doctrine_waiting.rs` keeps the rule that BLOCK_C is absent from every stable prefix: do not add the queue paragraph to any signal prefix.
- The queue paragraph says "Run the watch again" and BLOCK_C says "Never re-arm the watch": the sentence `The queue watch is the one watch you run again` in the paragraph resolves it. Keep it.
- Plan 2 changed the worker preamble block to `loom test` and plan 1 set the gate text (`The gate runs itself`): leave both.
- `tests_size.rs` and `delegation_doctrine_contract_tests.rs` hold byte ceilings of the skill; they are w6's. Do not edit them; report `wc -c`.
- No emphasis marker next to a code-span path in any file you write. No mention of a vendor product.

## Report

Files changed; each sentinel with hits before and after; assumptions; sentences you made false elsewhere (the guard denial text, a README sentence); `wc -c` of the skill; lines added and deleted outside tests.

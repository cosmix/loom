Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

In the replacement texts below, `<slug>` inside a brief path stands for the word `orders`: write `orders` in the file. The placeholder keeps this brief from naming a brief path that does not exist.

Stage `doctrine`, worker `w1-skill`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: 26 rows in one 395-line file with a limit of 397, with literals pinned by tests that must survive). Builds decisions D1 (units replace worker tables), D2 (contract writer beside the implementers), D3 (claims and waive), D4 (regenerated paths), D5 (one standard stage needs no integration-verify) of the stage design, in one file.

## Files you own

- `skills/loom-plan-writer/SKILL.md` (alone in that file; 395 lines at d1f0d20c6, read at 3d7d3271f for the inventory)

Files you read only: `doc/plans/briefs/compiled-plans/common.md` (sections "The unit schema", "Stage `plan-claims`", "Stage `regenerated-merge`", "Stage `single-stage`", "Stage `contract-beside`"). You never edit references/, README, tests or Rust.

## Code map (read at 3d7d3271f; a sentinel is searched again at the stage base)

Every step below is a sentinel found with `rg -F '<sentinel>' skills/loom-plan-writer/SKILL.md`, then replaced. Line numbers are hints at 3d7d3271f. Plan 1's doctrine stage and the agy plan edit this file before you run: read the map again at the stage base, anchor by sentinel never by line, and report a sentinel that moved or vanished. A sentinel that is gone because plan 1 deleted its sentence needs no edit (the row says so).

Sections: 2 workflow (verify list, self-review), 3 plan structure (structure block, bookend bullets, wiring stages), 4 model selection (tier paragraphs, lanes), 5 parallelization (table, lead engineer, exclusivity, briefs as files), 6 verification fields (field table), pre-STOP checklist.

## Pinned literals (never lose; rg -F each after your edits)

"Bundle within a tier, split across tiers.", "A haiku brief settles four things.", "gpt-6.3-astra", "Route a review round's fixes to ONE worker", "share a design decision", "loom project detect", "references/v2-contracts.md", the heading "### Explore first", the link "../loom-orchestration/SKILL.md#rule-7--model-allocation". The needle "Tier every row downward." is retired: row 4 below replaces it with "Start every unit on the floor lane." (worker w6-pins updates the test; see Report back).

New literals the contract tests of this stage look for in this file: "units:" with "lane: haiku" inside a yaml fence; "above the floor"; "codex luna" with "mechanical"; "waive"; "loom stage units amend"; "regenerated" with "web/dist" and "uv.lock" and "go generate"; "exactly one standard stage". Retired literals that must be absent: "Every row of a worker table", "TABLE naming every worker", "Files owned | Shared context", "Worker-table example:", "is a FOUNDATION STEP", "assign it to a FOUNDATION", "integration-verify   (ALWAYS", "Bookends ordered", "Every row starts at haiku", "Contract session: write the", "frozen before implementation".

## Steps: table of sentinels and replacements

Write each replacement paragraph as ONE line (the file's paragraphs outside Section 4's wrapped ones are single lines): that is where the line budget comes from. Replacement text is pasted word for word; `<...>` placeholders in a yaml fence stay as written.

### Row 1. Structure block (Section 3)

Sentinel: `integration-verify   (ALWAYS`. Plan 1: no. Replace the whole line `SECOND-TO-LAST: integration-verify   (ALWAYS — reviews AND verifies)` with:

```text
SECOND-TO-LAST: integration-verify   (two or more standard stages; none for exactly one)
```

### Row 2. integration-verify bullet (Section 3)

Sentinel: `after all feature stages`. Plan 1: no. In that bullet replace `Runs after all feature stages: full build and test` with:

```text
Runs second to last when the plan has two or more standard stages: full build and test
```

and append to the end of the same bullet:

```text
A plan with exactly one standard stage has no integration-verify: that stage lists the whole-suite command in its acceptance (`cargo test`, `uv run pytest`, `go test ./...`, `bun test`) and carries `code_review.dimensions` (the bookend's dimensions without test coverage); its completion is the confirming run, and the whole-suite warning skips it.
```

### Row 3. Wiring stages bullet (Section 3)

Sentinel: `exclusively owns every pre-existing`. Plan 1 (row P11) appends a parenthesis to this sentence: keep it. Replace the span `add ONE serial wiring stage that exclusively owns every pre-existing seam` with:

```text
add ONE serial wiring stage, or one unit the others wait for with `after`, that owns every pre-existing seam
```

### Row 4. Tier paragraph (Section 4)

Sentinel: `Every row of a worker table` (the paragraph starts `**Tier every row downward.**`). Plan 1 (rows P5, P6) edits this paragraph (floor list with luna, the R-WHY sentence appended) and the next one: yes, the same sentence. At the base, replace the WHOLE paragraph, whatever plan 1 left in it (its R-WHY text included), with this single line:

```text
**Start every unit on the floor lane.** The floor lanes are `haiku` (`loom-software-developer`), `codex terra`, `codex luna` (mechanical work only) and `agy helium`. A unit moves above the floor, to `sonnet`, `codex sol` or `agy neon`, only when its `why` names the decision the brief cannot settle or the exploration the piece needs, and to `opus` only when `why` names the cross-module invariant, concurrency or security risk that tests will not catch; a unit above the floor has a non-empty `why`. Settle a decision that one lookup can answer in the brief. `facts.mechanical: true` marks scaffolding, very small tests and boilerplate, and `codex luna` requires it. A unit's `check` is scoped to the unit: a failing test is its proof, the whole suite is not.
```

### Row 5. Companion paragraph (Section 4)

Sentinel: `keeps the table clear of` (plan 1, row P25, deletes that sentence and edits the floor list of the paragraph in row P6; if the sentence is gone keep plan 1's other edits). The paragraph starts `**Bundle within a tier, split across tiers.**` (pinned). Replace the paragraph with these lines, keeping the pinned sentence word for word:

```text
**Bundle within a tier, split across tiers.** A hard file and its mechanical companions
(registration in a module root or CLI table, config plumbing, fixtures, contained unit
tests, doc and doctrine sync) are two units. Put the hard core on the lane it needs and
pin its public signature and visibility in its `creates` entry and its brief. Put ALL the companions in ONE
`haiku`, `codex terra`, `codex luna` or `agy helium` unit.
```

### Row 6. Q1 of the Stage Necessity Test (Section 5)

Sentinel: `is a FOUNDATION STEP`. Plan 1 (row P3) deletes the whole subsection: if the sentinel is absent, no edit. If present, replace `A COMPILE-ORDER dependency (subagent B needs a type A writes) is a FOUNDATION STEP inside ONE stage, never a second stage.` with:

```text
A COMPILE-ORDER dependency (worker B needs a type A writes) is an `after` edge between two units of ONE stage, never a second stage.
```

### Row 7. File exclusivity, type dependencies (Section 5)

Sentinel: `assign it to a FOUNDATION`. Plan 1: no. Replace the whole bullet `**Check TYPE/import dependencies too.** ...` with:

```text
- **Check TYPE/import dependencies too.** If A's file DEFINES a contract B's file imports, B's unit lists A's unit in `after`, or A's signature is pinned in B's brief so B starts beside A. The main agent writes the definition itself only when it passes orchestration Rule 7's small-change test.
```

### Row 8. File exclusivity, parallel chain (Section 5)

Sentinel: `beside the foundation worker`. Plan 1: no. Replace the span `so consumers start beside the foundation worker instead of after it` with:

```text
so consumers start beside the unit that defines it instead of after it
```

### Rows 9 to 12. Briefs as files (Section 5), one block

Sentinels: `TABLE naming every worker` (paragraph), `Files owned | Shared context` (the code line under it), `Files owned` cell holds (paragraph), `Worker-table example:` (line). Plan 1: row P25 edits the `Files owned` paragraph (its Tier-column sentence): it goes with the block. Replace everything from the paragraph starting `Each worker's brief is written to` through the line `Worker-table example: ...` (four paragraphs and the code line between; keep the two paragraphs after it) with the following block. The lines "Territories are DISJOINT" and the staffing paragraph are rewritten inside it.

````text
Each worker's brief is written to `doc/plans/briefs/<plan-slug>/<stage-id>/<unit-id>.md` and committed alongside the plan. The stage lists its workers as a `units:` block in its YAML, one unit per independent piece, and `loom plan verify` reads it (an example for a Python service with a Go client; each unit's `check` is one command scoped to the unit):

```yaml
units:
  - {id: w1-store, owns: [src/orders/store.py, tests/orders/test_store.py], creates: [orders.store.OrderStore], brief: doc/plans/briefs/<slug>/w1-store.md, lane: haiku, facts: {settled: true, mechanical: false, risk: none}, check: ["pytest tests/orders/test_store.py"]}
  - {id: w2-api, owns: [src/orders/api.py, tests/orders/test_api.py], creates: [orders.api.create_order], changes: [orders.router.register_routes], brief: doc/plans/briefs/<slug>/w2-api.md, after: [w1-store], lane: sonnet, why: "open decision: error mapping across the store and the HTTP layer", facts: {settled: false, mechanical: false, risk: open-design}, check: ["pytest tests/orders/test_api.py"]}
  - {id: w3-client, owns: [clients/go/orders/client.go, clients/go/orders/client_test.go], creates: [orders.NewClient], brief: doc/plans/briefs/<slug>/w3-client.md, lane: codex luna, facts: {settled: true, mechanical: true, risk: none}, check: ["go test ./clients/go/orders/..."]}
waive:
  - {path: docs/changelog.md, reason: "history entry; the old route name is correct there"}
```

Keys: `id` names the unit and its brief file; `owns` lists the paths only this unit writes (one owner per path; `loom plan verify` rejects a path two units own); `creates` and `changes` list the symbols it adds (new in the tree) and edits (present in the tree), qualified (`store.load_store`, `store::load_store`, `Store#load`); `brief` is the committed brief path; `after` lists the units whose finished work it needs; `lane` is the floor lane or above it with a `why`; `facts` records `settled`, `mechanical` and `risk` (`none`, `open-design`, `concurrency`, `security`); `check` lists the scoped commands. A JavaScript unit reads `check: ["bun test web/src/cart.test.ts"]` and a Rust unit `check: ["cargo test --lib cart::"]`.

Units are DISJOINT and workers NEVER spawn subagents. The stage session staffs from the units section of its signal: one worker per unit on the unit's lane, the units with an empty `after` together in ONE message, each with a short fixed prompt plus `Your brief: <path>. Read it in full before anything else.` Use `loom-software-developer` (haiku) for a unit whose brief settles its decisions, `loom-software-engineer` (sonnet) for one that needs exploration or test iteration, `loom-senior-software-engineer` for judgment, and `loom-lead-engineer` for a sub-system unit (Section 5, Lead engineer). The main agent starts Codex units with `loom subagents start --provider codex` (lane `codex luna` for mechanical work, `codex terra` or `codex sol` otherwise, `codex astra` only after a lower tier failed or on request) and agy units with `--provider agy` (`agy helium` or `agy neon`, `agy carbon` only on request).
````

### Row 13. Contract session line (Section 5)

Sentinel: `Contract session: write the`. Plan 1: no. Replace the whole paragraph starting `A stage whose `contracts` span two or more files` with this single line. The agent-team form stays: it governs how the writer session works.

```text
A stage whose `contracts` span two or more files also includes the line **`The contract writer, a companion session, writes the contracts as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.`** The daemon starts the writer beside the stage session in the stage worktree: no implementer waits for the freeze, the writer ends at the freeze, and the stage session never edits a contract file or a path under the stage's `harness` globs. Contracts lean on one another (shared fixtures, call order, one surface seen from several sides), so the writers work as a team that messages, not as isolated subagents. Contracts in one file keep a single writer.
```

### Row 14. Verify description (Section 2, step 1 of "After writing")

Sentinel: `checks every brief/input`. Plan 1: no. Replace the span `and checks every brief/input reference the run preflight follows (invalid or missing ones are errors; uncommitted ones are a note)` with:

```text
checks every brief/input reference the run preflight follows (invalid or missing ones are errors; uncommitted ones are a note), and checks the plan's CLAIMS against the tree: a backticked token holding a `/` must be a path that exists at the base or sits under a unit's `owns`; `creates` symbols are new and `changes` symbols exist; every tracked file holding a changed symbol is owned by a unit or listed under the stage's `waive` with a reason. A consumer warning names a caller no unit owns: give the file to the unit that changes the symbol, or waive it when it is correct as it stands (a changelog, an archived doc, a fixture of the old name). Write a short common name qualified (`store.load_store`, `store::load_store`, `Store#load`). At stage start the daemon checks the claims again, and a held unit is amended with `loom stage units amend`
```

### Row 15. Ownership sweep (Section 2, self-review)

Sentinel: `appears in exactly ONE owner's`. Plan 1: no. Replace the bullet with:

```text
   - **Ownership completeness sweep.** Every file and task mentioned ANYWHERE in the prose is in exactly ONE unit's `owns`, including test files a unit only adds assertions to; `loom plan verify` reports a path two units own and a changed symbol's consumer no unit owns or waives.
```

### Row 16. Contracts row of the field table (Section 6)

Sentinel: `frozen before implementation`. Plan 1: no. Replace the Proves cell text `Behaviour: named tests, written and frozen before implementation, that fail on a named wrong implementation` with:

```text
Behaviour: named tests, written and frozen by the contract writer, a companion session beside the implementers that ends at the freeze, that fail on a named wrong implementation (red at the base: a contract for a stage that depends on a standard stage builds and fails)
```

### Row 17. New rows in the field table (Section 6)

Sentinel: ``ratchet_files` (v2, plan` (the row stays). Insert three rows directly after it, before the blank line that follows the table:

```text
| `units` | One worker per independent piece, with its own paths, lane and check | `units: [{id, owns, creates, changes, brief, after, lane, why, facts, check}]` (Section 5) |
| `waive` | A changed symbol's consumer file no unit owns is correct as it stands | `waive: [{path: "docs/changelog.md", reason: "history entry"}]` |
| `regenerated` (v2, `loom.regenerated`) | Paths a command rebuilds force no stage edge: no unit lists them in `owns:` (a stage that builds and commits the output lists it in `files:`), and a merge conflict confined to them is resolved by running the command in a scratch checkout; any other conflict keeps the resolver session | `regenerated: [{paths: ["web/dist/**"], command: "bun run build", working_dir: web}, {paths: ["clients/python/**"], command: "<openapi generator command>"}, {paths: ["uv.lock"], command: "uv lock"}]` (a web bundle, a generated API client, a lockfile; `go generate ./...` and `cargo generate-lockfile` fit the same shape) |
```

Confirm the key names against the section "Stage `regenerated-merge`" of common.md and the worktree's `loom plan verify` schema; report any difference and use the schema's spelling.

### Row 18. Full-suite bullet (Section 6)

Sentinel: `proves its own code (` then `cargo`; search `The full suite runs once`. Plan 1 (row P28) rewrites this bullet to its scoped-acceptance text with four ecosystems: keep that text and replace only the heading clause and add the last sentence. If plan 1 left the original, replace the bullet with:

```text
- **The full suite runs once: in integration-verify, or in the single standard stage of a plan with exactly one.** A standard stage's acceptance proves its own code (`cargo test --lib <module>::`, `pytest tests/store/`, `go test ./store/...`, `bun test store/`), plus build and lint; `loom plan verify` warns on an unfiltered run in any other stage.
```

### Row 19. Section 10 (canonical template)

Sentinel: `complete prose layout and`. Plan 1: no. Replace `It contains the complete prose layout and bookend stages, with ONE implementation stage by default.` with:

```text
It contains the complete prose layout and the knowledge bookends for ONE implementation stage with a `units:` block: no integration-verify, the whole-suite command in the stage's acceptance and `code_review.dimensions` on the stage.
```

### Row 20. Checklist, bookends

Sentinel: `Bookends ordered`. Plan 1 (row P10) rewrites the neighbouring bullet "Smallest complete scope chosen": leave it. Replace `Bookends ordered;` with:

```text
Bookend stages in order (integration-verify second to last when the plan has two or more standard stages, none for exactly one, whose stage then lists the whole-suite command and `code_review.dimensions`);
```

### Row 21. Checklist, lanes

Sentinel: `Every row starts at haiku`. Plan 1 (row P10, R-CHECK2) replaces this bullet: if its text stands instead, rewrite that text to the same meaning. Replace the two sentences `Every row starts at haiku, codex terra or agy helium and states what moved it up. A stage with mechanical work has a haiku, terra or helium row.` with:

```text
Every unit starts on a floor lane (`haiku`, `codex terra`, `codex luna` for mechanical work, `agy helium`), and a unit above the floor carries a `why`. A stage with mechanical work has a floor-lane unit with `facts.mechanical: true`.
```

### Row 22. Checklist, v2 line

Sentinel: `IV runs the full suite`. Plan 1: no. Replace `IV runs the full suite.` with:

```text
the full suite runs in integration-verify or, in a one-stage plan, in the stage's acceptance; the plan's `regenerated` paths are declared, no unit owns them, and the last verifying stage rebuilds each one and checks that nothing changed.
```

### Row 23. Lanes paragraph

Sentinel: `wave tables say `codex``. Plan 1 (row P7) edits the same paragraph (luna and astra wording): keep its text. Replace the sentence `Descriptions say "start N codex units" and wave tables say `codex`.` with:

```text
Descriptions say "start N codex units" and a unit's `lane` says `codex terra`.
```

### Row 24 (extra, same words). Lead engineer paragraph and hierarchy pointer

Sentinels: `In the worker table the lead is one row` and `a hierarchical worker-table example`. Replace `In the worker table the lead is one row with tier `lead (opus)`, every file of the sub-system in `Files owned`,` with `In the units block the lead is one unit with `lane: opus`, `risk: open-design` in its `facts` and a `why` that names the open decision, every file of the sub-system in `owns`,`, and `its team members get no rows` with `its team members get no units`. Replace `a hierarchical worker-table example` with `a hierarchical units example`. Keep `share a design decision` untouched.

### Row 25. Reference table (the conversion reference)

Sentinel: `` `references/v2-contracts.md` | Writing a `version: 2` plan`` (a row of the table under "**References**", near the top of the file; the row stays). Plan 1: no. Insert one row directly after it:

```text
| `references/converting-worker-tables.md` | A plan written with worker tables must become units: `loom plan verify` names a standard stage that needs at least one unit |
```

Worker w3-refs-rest writes the file. The verify error of stage `units-verify` and a contract of this stage name it by this path: write the path exactly.

## Size

The file must not exceed 397 lines after your edits (`wc -l`). It has 395 at d1f0d20c6, and rows 1 to 25 applied to that text give 400: row 4 takes 4 off (a wrapped paragraph becomes one line), row 5 adds 1, rows 9 to 12 add 5, row 17 adds 2, row 25 adds 1; the other rows are neutral or cancel out. Row 26 takes 10 off, so the file ends near 390. The cuts an older count relied on (the banners, the Stage Necessity Test) were made by plan 1 and give no room.

### Row 26. Join the Implementation lanes paragraph

Sentinel: `**Implementation lanes.**`. The paragraph is hard-wrapped over 11 lines, up to the line that ends "The stage signal carries the launch commands.". Make it one line: replace each line break inside it by one space. Change no word except row 23's sentence, which stands in it. The next line (`Model selection, anchors`...) stays a line of its own. Apply this row whatever the count says. If the count is still over 397, shorten the claims text of row 14; touch no pinned literal.

## Tests

None in this worker. After your edits run, from the repository root, and report counts: `rg -F -c -e 'Every row of a worker table' -e 'TABLE naming every worker' -e 'Files owned | Shared context' -e 'Worker-table example:' -e 'is a FOUNDATION STEP' -e 'assign it to a FOUNDATION' -e 'integration-verify   (ALWAYS' -e 'Bookends ordered' -e 'Every row starts at haiku' -e 'Contract session: write the' -e 'frozen before implementation' skills/loom-plan-writer/SKILL.md` (expect no match) and `rg -F -c -e 'Bundle within a tier, split across tiers.' -e 'A haiku brief settles four things.' -e 'gpt-6.3-astra' -e 'share a design decision' -e 'loom project detect' -e 'references/v2-contracts.md' -e '### Explore first' -e '../loom-orchestration/SKILL.md#rule-7--model-allocation' -e 'above the floor' -e 'loom stage units amend' -e 'exactly one standard stage' skills/loom-plan-writer/SKILL.md` (expect at least 11). "above the floor" must appear: if no row left it, add it to row 4 as "a unit above the floor". The frozen tests below read this file and change in worker w6-pins.

Tests that read this file (searched with rg over loom/src and loom/tests at 62beb743c; owner w6-pins unless noted):

```text
loom/tests/routing_guidance_contracts.rs
loom/tests/fixtures/ask_eval/docs/token-optim-metaplan.md
loom/src/plan/schema/validation_suite.rs
loom/src/planning/guidance/exploration_contract_tests.rs
loom/src/assets/tests.rs
loom/src/assets/tests/placement.rs
loom/src/assets/mod.rs
loom/src/commands/knowledge/check.rs
loom/src/orchestrator/signals/allocation_contract_tests.rs
loom/src/orchestrator/signals/tests_doctrine_v2.rs
loom/src/orchestrator/signals/tests_doctrine.rs
loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs
loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs
loom/src/orchestrator/signals/test_prose.rs
loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
```

Files holding a retired literal of this file (same search):

```text
loom/tests/routing_guidance_contracts.rs
loom/tests/fixtures/dependency_findings/token-core--tui-tokens.json
loom/tests/fixtures/dependency_findings/token-core--web-tokens.json
loom/tests/fixtures/ask_eval/docs/token-optim-metaplan.md
loom/tests/fixtures/dependency_findings/guard-core--guard-integration.json
loom/tests/fixtures/signal_replay/plan.md
```

## Checks to run

```bash
wc -l skills/loom-plan-writer/SKILL.md
rg -n '^\| |^```' skills/loom-plan-writer/SKILL.md | head -80
```

Check by eye that every fence opens and closes (`rg -c '^```' skills/loom-plan-writer/SKILL.md` is even), that the field table rows have the same column count as the header, and that each fence names its language. No build or test run.

## Traps

- Section 5 of this file reads, at the stage base, plan 1's R-SHAPE, R-WORKERS and R-TABLE paragraphs in place of the banners: they use the words "worker" and "row". Where they say "row" for a worker, leave them; they belong to plan 1's stage and the main agent reconciles (report each occurrence of "worker table" or "Tier cell" you find after your edits).
- The old paragraph at "Contract session: write the" may be pinned by a lint or a signal that quotes it: run `rg -F 'Contract session: write the' loom/src README.md skills` and report each hit outside this file (the owner is w2-refs-plan, w4-runtime-doc or w5-signal-text).
- Every example in new text names three ecosystems or is a single shape explained once (units example Python and Go; lockfile uv.lock, Cargo.lock; bundle web/dist). Generic text names no tool only some projects have.
- No path under another plan's briefs; no emphasis marker next to a code-span path; every fence names a language.
- Plan 1's sentinels: if the base text of a row was rewritten and the sentinel no longer matches, search the first words of the replaced sentence, apply the same meaning, and report it.

## Report back

Files changed. Sentences made false elsewhere: the worker-table needle "Tier every row downward." now reads "Start every unit on the floor lane." Worker w6-pins updates `plan_writer_states_the_routing_rules` in `loom/tests/routing_guidance_contracts.rs` (the needle becomes "Start every unit on the floor lane.") and the test that counts haiku Tier rows; the plan 1 contract file for the shape doctrine asserts plan 1's R-SHAPE and R-WORKERS text and any "Tier" needle: report any needle you broke. Anything for plan 5: a README or reference sentence that still says "worker table". Sentinels that moved, line count, and the two rg results of Tests.

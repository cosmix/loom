# Codex Implementers and Lane Choice

Read when: choosing each stage's implementation lanes, or a stage lists codex in `implementers`.

Two lanes implement a stage's work. Codex takes implementation that is straightforward and well
specified, when the stage licenses it, codex is available and the subscription has quota room. Codex
also takes a bounded exploratory piece inside the files it owns, using the navigation kit. Claude
takes the rest: open-ended exploration across modules, unknown-cause debugging, failing-test
convergence, verification, review and planning. No lane is first or default: judge each piece by its
nature, and license accordingly; the plan names each unit's lane and the daemon starts it. Agy is a third lane that follows every Codex rule below; `agy-implementers.md` holds only what differs.

- **Codex lane:** one codex unit per job, running gpt-6-luna for mechanical work only (scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes), gpt-6.1-terra (implementation, integration
  tests, boilerplate, scaffolding, simple unit tests), gpt-6.2-sol (a substantial well-specified unit
  (about 4 to 6 file-sized changes) or a terra unit that failed once), or `gpt-6.3-astra` when the
  lower tiers fail the piece or the user or the plan asks for it. A `codex luna` unit not marked
  `facts.mechanical` starts on terra. Effort follows the lane: high, except `medium` for every luna
  unit, and `medium` for a terra unit that is mechanical (boilerplate or wiring). The `lanes.codex_*_effort`
  config keys change a lane's effort, and a unit's own `effort` key comes before both. Use `codex` as the implementer in the
  plan; the daemon starts every unit.
- **Claude lane:** `loom-software-engineer` (sonnet), `loom-software-developer` (haiku, the default for a brief that settles its decisions),
  `loom-senior-software-engineer` (opus, effort medium; respawned at `effort: high` after a failed attempt), `loom-lead-engineer` (opus, effort medium; owns a sub-system with a team of at most 3 Claude subagents and never starts a codex unit), and fable by an explicit model override.

## Lane comparison

| Concern | Codex lane | Claude lane |
| --- | --- | --- |
| Claude-side cost | A few orchestrator calls per job. The implementation tokens run on Codex | Every spawn pays the same boot, and every implementation token bills at the tier's rate, rising from haiku through sonnet and opus to fable |
| Work per spawn | One concern covering code, consumers and tests in dependency order. Keep peak context at most about 250,000 tokens and finish within the 1500 s deadline | About 400,000 tokens is a ceiling; measured sonnet workers peak at a median of 86,000. Put independent pieces in separate workers (`SKILL.md` Section 4) |
| Parallelism | No bound by default: the daemon starts every ready unit over disjoint files. A ceiling is the user's to set (`ceilings.codex_workers`; 0 is none). Not addressable from an ultracode Workflow | The queue admits ready Claude units. For work outside a daemon-run stage, see orchestration Rule 6 |
| Context | A shell plus the navigation kit (`loom map --find-all`, `--outline`, `--impact`, `loom knowledge context`), each sub-second, so briefs name anchors. In a worktree the kit answers from the BASE layer and misses earlier units' edits. Doctrine comes from AGENTS.md and the worker prompt | Read, Grep, and Glob on the live tree, CLAUDE.md, the subagent preamble, and loom skills through the Skill tool; fits exploring an unread seam |
| Checks it can run | A compile check, and the tests of the code it wrote through `loom test -- <command>`, never the whole suite; the daemon runs the unit's `check` when it ends | The tests of the code it wrote through `loom test -- <command>`, fixture-backed tests included, never the whole suite |
| Guardrails | The worker boundary keeps `.git`, `.loom` and `.claude` read-only. The daemon lists changed paths no unit owns as stray paths | Loom's hooks guard every Bash call |
| Escalation | A unit whose own attempt fails is queued again one rung up on codex (luna, terra, sol, astra) with its partial tree in its attempt brief. Only a first attempt leaves the provider for room (ceiling, throttle, quota); a later one waits for room, and goes straight to Claude if the lane is unavailable. A top-rung failure is queued by the daemon as an exception on Claude opus, and only if that fails does the watch report it exhausted. Work that cannot fit the job limits, or needs architectural judgment, moves to Claude | Haiku, sonnet, opus at medium, opus at high, then `loom-advisor` (fable) after the opus failure at high |
| Heartbeat | The daemon tracks provider progress | SubagentStop refreshes the parent's heartbeat |
| Availability | Requires the Codex CLI and a host that passes the worker boundary probes. If unavailable, the daemon starts a first attempt on another licensed provider with room, at the equivalent rung, else on Claude; a retried unit goes straight to Claude | Always available |

Sources: BLOCK-A (subagent preamble), orchestration Rule 7, and knowledge
`architecture/codex-concurrency.md`, `architecture/orchestrator-loop.md` (unit deadline, unit verification
limit), `architecture/codex-plugin.md`, `concerns/native-codex-qualification.md`,
`mistakes/codex-navigation.md`, `mistakes/codex-worker-briefing.md`.

## Per-stage lane rule

For each standard stage with implementation work, split the work into pieces and judge every piece
against both lanes.

**Codex** when all of these hold:

- each job covers one concern, including code, consumers and tests in dependency order, sized by the measured rates below;
- every interface a unit shares with another unit is pinned in the plan;
- its acceptance is mechanical: the unit's `check`, which the daemon runs when the unit ends,
  compiles it and runs the module's tests;
- it needs no `.loom/` path and no git.

Well-specified implementation, integration tests, boilerplate, scaffolding, and simple unit tests
usually pass, and they make up a large share of implementation work.

**Claude** when any of these holds:

- the work is a fix: A unit whose own attempt fails its checks goes one rung up on its own provider (luna, terra, sol, astra) with its partial work, its report and the failing output. A failing test, failed criterion or review finding in code codex wrote, found after its unit returned, goes to a Claude fix request (starts on sonnet, or on haiku with `--mechanical`; then the ladder), never back to codex;
- the change needs open-ended exploration across modules, or the design is unsettled (a bounded
  exploratory piece inside the files a unit owns, using the navigation kit, stays with codex);
- the piece converges only by running fixture-backed tests, which a codex unit cannot run;
- visual or UI design (fable, per orchestration Rule 7);
- unknown-cause debugging;
- architecture, new algorithms, concurrency or security-sensitive code (opus, whatever the list says).

Then write the stage's list. The order carries no routing meaning:

| Stage's work | `implementers` |
| --- | --- |
| Mostly straightforward, well-specified pieces | `["codex", "claude"]` |
| Mostly Claude-fit pieces, with a straightforward slice | `["claude", "codex"]` |
| No straightforward, well-specified piece, or codex unavailable | `["claude"]` |
| knowledge, knowledge-distill, integration-verify | Omit the field; preflight warns on codex there |

List codex on a stage that has a straightforward, well-specified piece; write `["claude"]` when it
has none.

Keep `claude` in every list that licenses codex: a unit that cannot be cut to size moves to it. When codex is
available, write the list on every standard stage, `["claude"]` included, so each choice is visible;
an omitted field parses as `["claude"]`. A listed lane is AVAILABLE, never mandatory. Never write a
bare scalar (`implementers: codex`): it fails to parse, and an empty list fails validation.

## Availability and the one question

After the stage list is settled and before writing stage YAML:

1. Check for the CLI with `command -v codex`. Loom also looks in the usual install directories such
   as `~/.bun/bin` and `~/.local/bin`. Check the execution host against the boundary requirements below.
2. If Codex is unavailable, tell the user, plan every stage on
   Claude, and never write codex into `implementers`.
3. If Codex is available, run `loom usage --quota` first. Quota never decides a list: the daemon
   moves new eligible units to another licensed provider when a window passes `ceilings.shift_percent`,
   so license each lane for the fit of its pieces alone.
   Then ask ONCE with AskUserQuestion, presenting each implementation stage's recommended list
   with a one-line reason, and apply the answer:

   ```text
   Recommended implementation lanes (confirm, or name the stages to change):
   - add-parser: ["codex", "claude"] - four single-file modules behind a pinned trait
   - fix-merge-race: ["claude"] - reproduce and debug a race whose cause is unknown
   - dashboard-panel: ["claude", "codex"] - panel design on Claude; two pinned API client files on codex
   ```

Listing codex is safe even if the executing machine might lack it: `loom run` warns at startup and
the daemon places a first attempt on another licensed provider with room (else Claude) and a retried unit on Claude, so the plan needs no fallback wiring.

## Writing codex stages

1. Name each unit's lane in the plan (`codex luna`, `codex terra`, `codex sol` or `codex astra` in
   the `units:` block). The description says which work goes to which lane and gives each unit a
   DISJOINT file set; it carries no start command, no wave, no job count and no `--after` chain.
   When a stage mixes lanes, put EVERY unit — both lanes — in ONE `units:` block, each unit with its
   own `lane`. File exclusivity is enforced across lanes: a codex unit and a sonnet worker writing
   the same file is lost work exactly as two agents in one lane would be.

   **Size each job as one concern.** Keep code, consumers and tests together in dependency order
   in one brief, across several files where cohesive. Two jobs never write one file. At high effort,
   each file-sized change takes about 3 minutes and 50,000 tokens of context on gpt-6.2-sol, or
   1 minute and 20,000 tokens on gpt-6.1-terra. Keep peak context at most about 250,000 tokens and
   finish well inside the 1500 s deadline: about 4 to 6 file-sized changes on sol, about 12 on
   terra. Loom cancels a unit at the deadline after one hand-off turn; the unit's `report.md` (first
   line `TIMED OUT: partial work`) says what is finished, what remains in order and what a successor
   must know. The daemon queues the unit again one rung up with that partial tree in its attempt
   brief. A unit that needs another unit's result on disk names it in `after`.

   Fill a job only as far as this pays. Every turn re-reads the whole context, so cost grows
   with the square of its length: 4 jobs of 6 changes cost about 1.8 times the Codex tokens of
   24 jobs of one. Each job also pays its own startup reads, which justifies cohesive bundles.
   Never bundle unrelated concerns to reach a size.

   Order work inside a job first; `after` is the only order between units.

   Write each job's brief to a file inside the stage worktree and name its repository-relative
   path in the unit; a native unit's brief is a file inside the stage worktree, committed with the plan
   (only a fix request's `--brief` is absolute). The brief names files owned/read, entry symbols,
   the done condition and proof command, and traps. A stage's declared skills are for Claude
   workers: quote applicable rules in the Codex brief.

   **⚠️ CODEX UNITS NAME ANCHORS, NOT EXHAUSTIVE DETAIL.** A codex subagent is `gpt-6-luna`,
   `gpt-6.1-terra`, `gpt-6.2-sol` or `gpt-6.3-astra` with a shell, and no Read tool — but it is not blind: loom
   hands every codex prompt the source-graph navigation kit (`loom map --find-all`, `--outline`,
   `--impact`, `loom knowledge context --query`), each answering in under a second. It looks up a
   signature, a call site, or a surrounding pattern itself, so the plan does not paste them. In a
   worktree these commands cannot refresh their cache (it lives outside the worktree's sandbox), so
   they print `warning: could not refresh ...` and answer from the published BASE layer — codex
   cannot see edits made during the run. When a unit depends on a file an EARLIER unit in the same
   stage changed, name that file and say what changed rather than assume codex can look it up.

   A codex job brief names:

   - The files it owns (write) and may read.
   - Its entry points BY NAME — the symbols and files to start from, e.g. "start from `foo` in
     `path/to/bar.rs`", not the function's body.
   - What done means and the exact command that proves the slice works.
   - Constraints the graph cannot show it — invariants, an ordering that matters, a trap the
     knowledge files record, anything where the obvious reading is wrong.

   Calibration: a codex unit's spec is about as long as the sonnet equivalent. An anchored unit is
   well specified at any length; an unanchored one is not.
2. Exclude `.loom/` paths from a Codex stage's `files:` list and description. The boundary keeps
   `.loom` read-only, and `.loom/work` links to state shared with other stages.
3. Tell Codex workers to leave git operations to the orchestrator. When a unit ends the daemon lists
   changed paths that no unit of the stage owns; they are reviewed and reported.
4. Brief codex units against the lane's recorded defects, and have the unit's check and the gate
   catch them (knowledge `mistakes/codex-worker-briefing.md`,
   `mistakes/codex-navigation.md`): codex units in `web/` do not run `oxfmt`; `cargo fmt` after a
   unit can push a file past a size limit, so brief a 10% margin; TypeScript parameter properties
   break `erasableSyntaxOnly`; literal braces inside `format!` must be doubled; a CLI placeholder in
   a rustdoc comment goes in backticks; a new file lands at mode 0664, so a script needs `chmod +x`.

## Native worker requirements

The daemon starts each unit from its queue and owns the worker; the stage session starts none.

- A unit id matches `^[a-z0-9][a-z0-9-]*$` (at most 64 bytes), and `brief` is a repository-relative path to a file of at most 256 KiB.
- Each unit has a 1500000 ms deadline. No count of running units is bounded by default.
- Linux requires bubblewrap with a working PID namespace. macOS requires Seatbelt (`sandbox-exec`) and a Codex binary that honours a private `CODEX_HOME`. If qualification fails, the stage signal reports the reason and the daemon places a first attempt on another licensed provider or Claude, and a retried unit on Claude.
- Native workers run in a boundary where `.loom`, `.git` and `.claude` are read-only and no operator Codex config, rules, hooks or MCP servers load; the host refuses reset, retry, skip, commit, `loom check` and `loom stage complete` while a worker of the stage runs. The no-git and no-`.loom/` prose rules stay in every codex brief.
- A native worker's subagents are switched on only for a provider whose probe passed (the daemon runs the probe; the user runs `loom subagents probe --provider <codex|agy>` by hand, outside a stage session). A program that cannot switch them off may still use them, counted in the unit's total. What they wrote is reviewed with the unit and their tokens are counted with it. A brief states the unit's owned paths for the worker and its subagents together: a write outside them is a stray path.

## Codex pre-STOP checks

```text
□ Codex availability checked; if available, ONE AskUserQuestion confirmed a per-stage lane recommendation with a one-line reason each, and every `implementers:` list matches the answer; if unavailable, the user was told and no stage lists codex
□ Lanes follow the per-stage rule: straightforward, well-specified concerns (code, consumers and tests together, pinned interfaces, mechanical acceptance) license codex; a bounded exploratory piece inside the owned files, using the navigation kit, licenses codex; open-ended exploration across modules, fixture-backed test convergence, UI design, and debugging license Claude; codex never on bookend stages; every list is a non-empty YAML sequence with no repeated lane
□ Every codex job is one concern, possibly several files, sized by measured model rates for at most about 250,000 tokens of peak context and well inside 1500000 ms. Its brief names files owned/read, entry symbols, done condition, proof command and traps; two jobs never write one file
□ Every codex unit names a repository-relative brief path, a file of at most 256 KiB; declared skill rules are quoted in the brief; each unit states its tier — `gpt-6-luna` (mechanical pieces), `gpt-6.1-terra` (implementation, integration tests, boilerplate, scaffolding, simple unit tests), `gpt-6.2-sol` (a substantial well-specified unit or a terra unit that failed once) or `gpt-6.3-astra` after a lower tier failed or on explicit request — a unit that overruns the 1500000 ms deadline is queued again one rung up with its partial tree
□ The plan names `codex` as the implementer, leaves starting units to the daemon and writes no start command, wave or `--after` chain
□ No wave, job count or `--after` chain appears in a stage description; `after` is the only order
□ Every unit id matches `^[a-z0-9][a-z0-9-]*$` (at most 64 bytes); no brief tells a worker to start another worker
```

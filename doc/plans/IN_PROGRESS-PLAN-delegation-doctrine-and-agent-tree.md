# Plan: Delegated exploration for planners and leads, the agent tree in accounting, and planner chat guidance

Implements: none

## Overview

Three changes, in three implementation stages:

1. **Delegation doctrine.** A planning session on opus or fable, and a `loom-lead-engineer`, pick
   what to look at with `loom knowledge context` and `loom map`, send `Explore` subagents on haiku
   or sonnet concrete questions, and read the answers instead of sweeping files themselves. The
   rule for when to spawn a lead is stated once and repeated with the same meaning on every
   surface. `loom knowledge context` stops prompting in team, kickoff and hosted planning sessions.
2. **Agent tree.** Loom already counts the tokens of subagents that a subagent spawned. It does not
   record who spawned whom. The live token flow, the web dashboard, `loom usage` and
   `loom subagents list` gain the spawning agent, and `loom usage` reports each lead's team.
3. **Planner chat guidance.** The four planner fixes of the former `PLAN-planner-chat-guidance`:
   chats that end too early, chats that ask "anything else?", the dependents check with the new
   `loom plan refs` command, and the open-items pill. No file named `PLAN-planner-chat-guidance`
   remains; its stage and briefs live only here.

## Goals

- Every authoring session's brief tells it how to find out how the code works without reading it
  wholesale, and the `loom-plan-writer` skill says the same.
- The lead rule is one rule: one self-contained sub-system, pieces that share an unsettled design
  decision, 2-3 narrow pieces. A lead delegates its reading and its implementation.
- The byte caps on `CLAUDE.md.template` and the orchestration skill do not rise.
- A member of a lead's team is shown under that lead in the dashboard, and `loom usage` prints the
  team's size and cost, including `0 members` for a lead that spawned nobody. `loom subagents list`
  names each agent's parent in a `PARENT` column and in its `--json` rows.
- The planner chat fixes land as designed in their briefs.
- Non-goal: no spawn guard, preamble or spawn ledger for planning sessions.
- Non-goal: planning-session tokens stay out of the statistics totals; the statistics view gains no
  agent-type or depth dimension; the terminal ledger keeps a flat agent list.
- Non-goal: `commands/pressure.md` keeps its agent team.
- Non-goal: no change to hooks, `starts.jsonl` or `spawns.jsonl`.

## Findings that shaped the plan

Answers to the questions that started it, each confirmed in the tree:

- **Are a lead's subagents counted?** Yes. Both readers sweep every
  `<session>/subagents/agent-*.jsonl` (`loom/src/tokens/discover.rs` `session_sources`;
  `loom/src/commands/usage/discovery.rs`), and Claude Code writes a nested agent's transcript into
  the same flat directory as its parent's. Stage, agent type and model are right. No usage is
  counted twice: totals come only from each transcript's own assistant rows.
- **Do they show in the web UI?** Yes, as token lanes, indistinguishable from the main session's
  workers. `AgentFlow` (`loom/src/tokens/model.rs`) has no parent field.
- **What is missing?** The spawning agent. Claude Code records it as `parentAgentId` in the
  `agent-<id>.meta.json` sidecar; `loom/src/commands/usage/agent_sidecar/mod.rs` reads that file
  and skips the key. `loom usage`'s `parent_model` figure compares every subagent with the main
  session's model, also when a lead spawned it.
- **Planning sessions.** They launch with the user's global settings, so the global spawn guard
  gives a typed spawn its preamble and keeps an explicit `model`. Their own settings add no spawn
  ledger. Their subagents' tokens show per task in the chat's background list and nowhere else.
- **Why planners sweep.** "A main session on opus or fable never sweeps the codebase itself"
  exists only in the `loom-orchestration` skill, which no planning surface loads.
  `common_brief.md` says "Read code, mocks and documents". The plan-writer skill says "read the
  complete relevant behavior".
- **Permissions.** `Bash(loom map *)` is allowed in every authoring and pressure session.
  `Bash(loom knowledge *)` is an `ask` in team, kickoff and hosted sessions
  (`loom/src/plan_session/sandbox/permissions.rs`), so `loom knowledge context` prompts the holder
  there on every call.
- **Byte caps.** `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md` sit exactly at
  their caps (`loom/src/orchestrator/signals/tests_size.rs`).
- **Quota.** At authoring time Codex was at 80% of its weekly quota and the routing line sent
  terra- and sol-tier work to sonnet. The `chat-guidance` stage keeps both lanes and follows its
  signal's `Routing:` line.

## Decisions

Each stage's decisions are authoritative in its shared brief:

- `doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/common.md` (D1-D5)
- `doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/common.md` (A1-A11)
- `doc/plans/briefs/delegation-doctrine-and-agent-tree/delegation-doctrine/common.md` (D1-D9)

The YAML below is authoritative on file lists, commands and contracts where it differs from prose.

Decisions that bind more than one stage or that a contract pins:

- `loom plan refs` does not list `About:` lines of a findings ledger; the trace already marks a
  finding whose evidence no longer matches as stale. Its error text prints the project's configured
  docs root, never a hard-coded `doc/`.
- The planner rule (D1) and the plan-writer rule (D3) both pass `effort: high` to `Explore`.
- `loom knowledge context` writes a derived cache under `.loom/cache/` and one telemetry event,
  both best-effort, and never the knowledge tree. The per-subcommand asks leave one accepted
  residual: a quoted subcommand word or a doubled space (`loom knowledge "update" x`) matches no
  ask and reaches the permission classifier, where the broad ask caught it. It applies to
  non-hosted team and kickoff sessions only and is recorded in `section_12.md` beside the
  absolute-path residual already accepted there.
- The sidecar read costs one bounded read (64 KiB cap) per subagent transcript per scan pass.
  Accepted; revisit when a scan pass over a plan's recorded sessions takes visibly longer.
- An agent on a parent cycle has no parent in the live flow and is a member of no team in
  `loom usage`; an agent whose parent lies on such a cycle keeps that parent on both surfaces.
- A parent is valid only within the member's own session (and, in `loom usage`, its own project
  directory). `parent_model` compares a member with its parent's first model even when that
  request predates `--since`. The dashboard keeps every ancestor of a working lane unfolded.
- The live flow's checkpoint version rises with the new field and no v6 reader is written (no
  migration routines at this stage): totals of transcripts deleted before the upgrade are lost.
- On a hosted feature the suggested prompts, the pill among them, show in the room's new-chat view
  and fill the room's draft. `loom plan refs` refuses a plan slug with two copies (exit 2).

## Before `loom init`

- Commit this file and the thirteen briefs under
  `doc/plans/briefs/delegation-doctrine-and-agent-tree/`. Stage worktrees receive committed files
  only, and `loom run` refuses to start while a plan input is uncommitted
  (`loom/src/commands/run/plan_inputs.rs`).
- `IN_PROGRESS-PLAN-findings-rethink.md` must have finished and be named `DONE-`. Its
  integration-verify stage rebuilds `web/dist` and writes `plan-plugin/**`, `README.md`,
  `doc/product/feat-planner/**` and `web/src/**`, the files two stages of this plan write.
  `loom/tests/web_bundle_fresh.rs` is red until that rebuild is merged.
- `loom plan verify --strict doc/plans/PLAN-delegation-doctrine-and-agent-tree.md` reports no error
  and no warning; run it again, and its `--dry-run`, after the commit.

## Relation to other plans

Plans run one at a time. Whichever of two overlapping plans runs second re-reads the merged tree;
line numbers in the briefs are as of authoring, and workers locate text by heading or symbol.

| Plan | Shared files or seam | Order |
| --- | --- | --- |
| `IN_PROGRESS-PLAN-findings-rethink.md` | `plan-plugin/**`, `README.md`, `doc/product/feat-planner/**`, `web/src/**`, `web/dist/**` | It finishes first. The briefs describe the tree with its three implementation stages merged. |
| `PLAN-solo-multi-chat.md` | `common_brief.md`, `section_08.md`, `section_12.md`, `web/src/plan/chat/**` (here `context-prompts.tsx`, `room-content.tsx`, `room-composer.tsx`, `rooms-composer.test.tsx`), `loom/src/plan_server/chat/**` | Either order, one at a time; a blocking amendment to its `web-panel` stage, below. The second to run regenerates `web/dist`. |
| `PLAN-autonomous-recovery.md` | `CLAUDE.md.template`, `skills/loom-orchestration/SKILL.md`, the two byte caps, `skills/loom-plan-writer/**` | See below; `delegation-doctrine` has a `before_stage` check on the caps. |
| `PLAN-ignored-plan-inputs.md` | `common_brief.md`, `section_09.md`, `skills/loom-plan-writer/SKILL.md`, `references/authoring-detail.md`, `references/parallelization.md` | Either order; the hunks are disjoint. |
| `PLAN-gate-pass-reuse.md` | `web/src/api/fixtures/plan-stats-snapshot.json`, `loom/src/commands/status/web/model_tests_plan_stats.rs`, `web/src/api/schema.ts`, `loom/src/status/data/**` | Either order. `agent-tree` adds `"parent": null` to every agent row of that fixture; the second plan re-reads it. |
| `PLAN-vm-test-devices.md`, `PLAN-live-test-lane.md`, `PLAN-web-host-graft-followthrough.md`, `PLAN-loom-ui-mods.md`, `PLAN-model-router-hooks.md`, `PLAN-autonomous-recovery.md` (`spawn-recovery`) | Edit sites only: `loom/src/cli/types_ops.rs` (381 of 400 lines before W4 adds about 10), `loom/src/cli/dispatch.rs`, `loom/src/plan_session/sandbox/tests_kinds_fixture.rs` (also `live-test-lane`'s `confinement-hardening`), `loom/src/orchestrator/signals/mod.rs` (`live-test-lane`'s `live-checks` and this plan's contract scaffold line), `loom/src/commands/status/web/**`, `loom/maintainability-baseline.txt`; `vm-test-devices`' `command-boundary` declares all of `loom/src/**` | Either order, one at a time; the second re-reads the merged tree. |

- **BLOCKING amendment to `PLAN-solo-multi-chat.md` (`web-panel` stage).** Today
  `ContextPrompts` has one mount, `web/src/plan/chat/composer.tsx`, the composer of a session
  that is no room; a hosted feature's chats are rooms, and `RoomContent`
  (`web/src/plan/chat/room-content.tsx`) mounts only `RoomComposer`, so hosted section and plan
  chats show no prompts. W3 of this plan adds `<ContextPrompts room={{ feature, chat: null }} />`
  to the room's new-chat view, writing the room draft (`roomDraftsAtom`), with a wiring entry and
  the contract `the-open-items-pill-fills-the-room-composer`. `PLAN-solo-multi-chat` routes every
  solo feature chat through the room as well, so its `web-panel` stage must: keep that mount in
  whatever component draws the room's new-chat view; add a wiring entry for the literal
  `<ContextPrompts room=` on that file; keep `rooms-composer.test.tsx`'s prompt test and
  `open-items-prompt.contracts.test.tsx` passing (its INTEGRITY line names any edit to the
  latter). If that plan runs first, W3 places the mount in the room's new-chat view as that plan
  left it, by component name; if that is no longer `room-content.tsx`, re-ground the W3 row, the
  `files:` list, the wiring entry and the `after_stage` check of `chat-guidance` before
  `loom init`.
- **`PLAN-autonomous-recovery.md` and the byte caps.** Its gate-waivers W4 brief replaces the Rule
  13 parenthetical of `CLAUDE.md.template` with text about 232 bytes longer, its check-routes W5
  brief edits the orchestration skill, and its overview says the two byte caps are rewritten. Both
  files sit on their caps (20301 and 25269 bytes), and this plan's `byte_caps_hold` contract pins
  those two numbers. If that plan runs first and changes a cap, re-ground D7, the contract's two
  numbers and the byte budget of `l-doctrine.md` before `loom init`. If it runs later, it pays for
  its bytes inside the caps, or changes the two numbers in
  `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` and names that edit in its
  INTEGRITY line.
- **`PLAN-model-router-hooks.md`** plans a classifier that knows two agent types and prints an
  advisory on a mismatch. When it is built, `Explore`, `loom-lead-engineer` and
  `loom-software-developer` spawns made under this plan's rules must count as agreeing.
- **`PLAN-remove-legacy-codex-lane.md`** is merged in the tree. `chat-guidance` uses the native
  lane (`loom subagents start --provider codex`), which stands without it.

## Execution Diagram

```mermaid
graph LR
    chat-guidance --> delegation-doctrine
    agent-tree --> integration-verify
    delegation-doctrine --> integration-verify
    integration-verify --> knowledge-distill
```

`chat-guidance` and `agent-tree` run concurrently. No knowledge-bootstrap: the tier-1 and tier-2
knowledge already describe this code.

## Stages

### 1. chat-guidance

The absorbed plan, unchanged in intent. Five workers in two waves: W1 (the `loom plan refs`
command), W2a and W2b (the guidance text), W3 (the pill) start together; W4 (CLI registration,
permission rule, completions, README, spec) follows W1.

Separate from `agent-tree` under stage necessity question Q4 (the combined work would pass 500,000
tokens of context): the two together hold eight workers and twenty-two contracts, with their briefs,
reports and review rounds in one session.

Risk walk: untrusted input (`loom plan refs` takes a path and prints headings:
`refs-refuses-a-missing-heading`, terminal-safe output in review focus); reachability
(`refs-lists-every-kind-of-dependent` drives the built binary; the pill contracts mount the
component and the hosted room's new-chat view, and wiring entries pin its mounts in `composer.tsx`
and `room-content.tsx`); ambiguity (`refs-refuses-an-ambiguous-plan`: two copies of one plan slug
share a `DocId`); rule scope
(`refs-keeps-to-the-named-heading`, whose fixture has a subsection so span matching is exercised;
`every-step-skill-runs-the-dependents-check`). The stage carries an INVARIANTS line and a logic
prober checks the refs code against it.

### 2. agent-tree

Three sonnet workers: R1 (the shared sidecar reader and the live flow), R2 (`loom usage` and
`loom subagents list`), W (web schema, fixtures and lanes). R2 and W start beside R1 against the
interface pinned in the shared brief. No worker is expected past 30 minutes.

Separate from `chat-guidance` under Q4 (above); no other question applies, since neither stage
needs the other merged and they write disjoint files.

Risk walk: external data correctness (the sidecar is Claude Code's format: the contract fixture
uses the captured key set recorded in `r1-live-flow.md`); untrusted input
(`forged-parent-is-dropped`); filesystem paths and symlinks (the same contract's symlinked
sidecar); reachability (`child-lane-names-its-parent` runs a scan pass; `usage-reports-each-leads-team`
and `subagents-list-names-the-parent` run the binary; the web contract mounts `StageTokens`); rule
scope (`parent-model-compares-with-the-spawning-agent`: one rule, two kinds of parent).

### 3. delegation-doctrine

Two workers: L, one `loom-lead-engineer` that owns every guidance text and the tests mirroring it,
and P, a `loom-senior-software-engineer` that owns the permission change. The texts are one
sub-system whose pieces share a design decision (the wording of two rules under two byte caps), so
this is the lead's case; the permission change is one security-sensitive piece.

Separate from `chat-guidance` under stage necessity question Q2 (another stage writes the same
files): both write `common_brief.md`,
`plan-plugin/skills/plan/SKILL.md`, `permissions.rs`, the sandbox snapshot tests, `README.md` and
two product sections. It depends on `chat-guidance` so loom serializes them.

Risk walk: configuration propagation (the planner rule must reach the rendered brief, not only the
text file: `the-session-brief-delegates-exploration` renders it); check-then-use and rule scope
(`every-other-knowledge-subcommand-still-asks`: narrowing one ask must leave every writer
subcommand covered; `a-later-knowledge-subcommand-asks-without-an-edit`;
`the-lead-rule-agrees-on-every-surface`, which also asserts the older wordings are gone); untrusted
input does not apply. The stage carries an INVARIANTS line and a logic prober checks
`permissions.rs` against it.

### Integration Verification

Rebuilds `web/dist`, runs the full Rust and web suites, reviews the three stages, and proves each
feature from the built binary and a rendered dashboard.

### Knowledge Distillation

Records the agent tree, the delegation rules, the permission change and the planner chat changes;
corrects the knowledge sections the plan made stale.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read: ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains: ["crates.io", "index.crates.io", "static.crates.io", "registry.npmjs.org"]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: chat-guidance
      name: "Chat endings, the dependents check and the open-items pill"
      summary: "The planner agent stops ending chats with the user's items unanswered and ends finished ones without asking for more, checks the documents that depend on each change with the new loom plan refs command, and section and plan chats offer an 'Address all open items' pill."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: []
      description: |
        Fix the four planner complaints. doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/common.md holds Decisions D1 to D5 and the pinned loom plan refs interface; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        LANES: follow the signal's Routing line. Where it allows codex, start the units as codex at effort high, each with a one-line prompt naming its absolute brief path; codex runs no git and touches no .loom/ path. All units of a wave share the stage worktree, so another unit's uncommitted edits and the frozen contract files show in git status while a unit finishes: never revert per unit. After the whole wave has returned, compare git status --short with the union of the wave's owned files, the contract files and this stage's files: list; ask the owning worker's report about any path outside that union before removing anything, and revert only a change no unit owns. Re-split a timeout against the partial tree. Where the Routing line sends terra- and sol-tier work to Claude, spawn each row as loom-software-engineer with the same brief. W3 and W4 are on the codex lane for stated reasons: W3 adds one pill in the existing pill styling, with its design settled in the brief's Design section (a visual choice the brief leaves open goes to a Claude worker that loaded loom-frontend-design); W4's permission edit is one allow rule for a read-only command. WAVES: W1, W2a, W2b and W3 in ONE message; W4 after W1 returns (a codex W4 is started with --after codex:<W1 unit>).
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design language to keep is web/src/plan/ui/DESIGN.md; w3-open-items-pill.md has a Design section that is the design brief for the pill.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | loom plan refs command | codex sol | loom/src/planning/refs.rs; loom/src/planning/refs/tests.rs; loom/src/planning/mod.rs; loom/src/commands/plan/refs.rs; loom/src/commands/plan/mod.rs | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/w1-refs-command.md |
        | W2a | ending rules and ripple pass in the brief and chat skills | codex terra | loom/src/planning/guidance/text/common_brief.md; plan-plugin/skills/brainstorming/SKILL.md; plan-plugin/skills/refine/SKILL.md | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/w2a-brief-and-chat-skills.md |
        | W2b | dependents check in the step skills and the spec | codex terra | plan-plugin/skills/section/SKILL.md; plan-plugin/skills/vision/SKILL.md; plan-plugin/skills/plan/SKILL.md; plan-plugin/skills/metaplan/SKILL.md; doc/product/feat-planner/section_09.md | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/w2b-step-skills-and-spec.md |
        | W3 | open-items pill, in the solo composer and the hosted room's new-chat view | codex terra | web/src/plan/chat/context-prompts.tsx; web/src/plan/chat/context-prompts.test.tsx; web/src/plan/chat/room-content.tsx; web/src/plan/chat/room-composer.tsx; web/src/plan/chat/rooms-composer.test.tsx; web/src/plan/ui/DESIGN.md; doc/product/feat-planner/section_08.md | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/w3-open-items-pill.md |
        | W4 | CLI registration, permission rule, completions, README, spec | codex terra | loom/src/cli/types_ops.rs; loom/src/cli/dispatch.rs; loom/src/plan_session/sandbox/permissions.rs; loom/src/plan_session/sandbox/tests_scope.rs; loom/src/plan_session/sandbox/tests_kinds.rs; loom/src/plan_session/sandbox/tests_kinds_fixture.rs; loom/src/completions/dynamic/tests/tests_commands.rs; README.md; doc/product/feat-planner/section_02.md; doc/product/feat-planner/section_12.md | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/w4-cli-and-permission.md |

        W4 ALSO (the brief may predate this): doc/product/feat-planner/section_02.md lists every loom plan form in a text block and gives each a paragraph. Add the line "loom plan refs <path>[#<anchor>] [--json]" after the "loom plan check [--json]" line, and after the loom plan check paragraph one paragraph saying that loom plan refs lists the documents that link to a planning document or heading, name it in Covers: or Implements:, or hold its stub, that it reads only files and needs no running server, and that section 09 owns it.
        W1 ALSO (the brief may predate this): every plan copy with slug <s> has the DocId plan/<s>, and Project::by_id resolves it to the winning copy only (loom/src/planning/discover.rs by_id, plans by slug with home conflicts). When the queried document is a plan whose slug has more than one copy in the tree (the plans map records the conflict), loom plan refs exits 2 with empty stdout and a stderr line starting 'loom plan refs: ' that names the slug and every copy's path; it never answers with the refs of another copy. The error texts take the docs root from the project's configured DocsRoot (loom/src/fs/docs_root.rs), never a literal doc/.
        W2a ALSO (the brief may predate this): the paragraph W2a appends says "A document you may not edit stays as it is" where the brief says "A locked document stays as it is": a dependent outside this session's write scope (a team's section session meeting the feature's vision, a hosted session meeting a document outside the starter's grant) is treated like a locked one. The session still counts and reads it, records the conflict under ## Open questions of a document it may edit, and names the dependent's path in the conflicts part of the Checked line. The pinned Checked line text does not change.
        W3 ALSO (the brief may predate this): on a hosted server a feature's chats are rooms (web/src/plan/chat/panel.tsx PanelBody renders RoomContent when roomFeatureAtom is set), and RoomContent's new-chat view (view "new", no open chat) mounts RoomComposer, which keeps its draft in roomDraftsAtom (web/src/plan/chat/room-drafts.ts) and never shows ContextPrompts. ContextPrompts gains an optional prop room?: RoomTarget: without it, it behaves as today; with it, it reads emptiness from roomDraft(roomDraftsAtom, room), writes the clicked text into that draft through roomDraftsAtom, and sets focusComposerAtom. room-content.tsx mounts <ContextPrompts room={{ feature, chat: null }} /> inside the composer block, before RoomComposer, only when no chat is open and view is "new"; RoomMessageBox focuses its box when focusComposerAtom is set (it already clears the request through useClearFocusRequest; add the focus if it does not). Add one test to web/src/plan/chat/rooms-composer.test.tsx with its existing hosted-store setup: click a static section prompt in the new-chat view and assert the room's textbox holds the text, has focus, and no chat command was sent.
        AFTER THE WAVES (main agent, in order): compile once; run cargo test --manifest-path loom/Cargo.toml --test planning_refs_cli_contracts, --lib planning::refs, --lib commands::plan::, --lib plan_session::sandbox::, --lib planning::guidance:: and --lib completions::, and cd web && node_modules/.bin/vitest run src/plan/chat. Send every failure from that run, with its output, to ONE loom-software-engineer fix worker; a second failure of the same test goes to loom-senior-software-engineer briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom-logic-prober over loom/src/planning/refs.rs and loom/src/commands/plan/refs.rs with the INVARIANTS line (it may start as soon as W1 has returned); then one loom check beside the final review round. Do NOT rebuild web/dist: a concurrent stage also changes web sources, and integration-verify rebuilds it once on the merged tree. loom/tests/web_bundle_fresh.rs compares web/ inputs with the committed bundle and fails until then; it is not among this stage's criteria, and if the impact-selected tests name it, file it with loom stage dispute-criteria --field impact-tests.
        INVARIANTS: an anchored query lists a reference only when it names no anchor, the same anchor, or a heading whose span contains or lies inside the queried heading's span; a reference anchor that resolves to no heading of the target matches only by equality; every dependent is listed once per line (a plan's backticked filename on its metaplan heading line and a vision row's link to its section are the stub, never a second link ref); every exit 2 path prints nothing on stdout; every line number printed is 1-based.
        REVIEW FOCUS (paste into the reviewer prompt): refs anchor matching (a whole-document link stays for an anchored query; another anchor is dropped; a subsection of the queried heading and its enclosing heading are kept), terminal-safe output including the user's <target> in both human lines and on stderr, exit 2 paths print nothing on stdout, the error text prints the project's configured docs root and no hard-coded doc/, and a relative target is read against the repository root, never the working directory; About: lines of a findings ledger are not listed (decided); the guidance reads as one consistent rule across the brief and the five skills, with no leftover "End when the discussion settles"; the pill hook reads traceAtom without creating one for a null feature, and no pill shows on a vision, metaplan or other page; on a hosted feature the room's new-chat view shows the prompts and a click fills the room draft, never draftAtom, and sends nothing; a plan slug with two copies gets exit 2 naming both, never the winner's refs; a dependent outside the session's write scope is reported as a conflict, never edited; D5a: no document under doc/ gained the literal "(My call" (for each of section_02, section_08, section_09 and section_12 compare rg -oiF '(my call' <file> | wc -l with the same count on git show <stage base>:<file>).
        INTEGRITY: the only expected edits to existing test files are additions to loom/src/plan_session/sandbox/tests_scope.rs, web/src/plan/chat/context-prompts.test.tsx and web/src/plan/chat/rooms-composer.test.tsx, the new allow rule in the whole-JSON snapshots of tests_kinds.rs and tests_kinds_fixture.rs, and refs added to the pinned list of test_complete_subcommands_plan in loom/src/completions/dynamic/tests/tests_commands.rs; an edit to any *contract_tests.rs or *.contracts.test.tsx from an earlier plan is a defect. The tests_commands.rs edit changes an existing assert_eq! statement, which raises a TI-edit event on that file: before completing, run loom stage review integrity chat-guidance and file ONE loom stage dispute-integrity chat-guidance --event <id> --reason "test_complete_subcommands_plan pins the plan subcommand list and the new subcommand refs joins it" for exactly that event (and for any event on the snapshot files that only adds the new allow rule); an event on any other file is a defect to revert.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/tests/planning_refs_cli_contracts.rs drives the built binary in a temp git repository with no commit, with the fixtures of loom/tests/planning_check_cli_contracts.rs (copy its tmp, put and repo helpers and its vision table, section, metaplan and plan fixture shapes, never from memory; that file has no helper named command, its spawn helpers are check and run_check). SPAWNING: the file never writes env!("CARGO_BIN_EXE_loom"). loom/tests/integration/binary_spawn_guard.rs fails every file under loom/tests/ that names that handle unless the file is in its SANCTIONED_SPAWNERS list, and that guard file is outside this stage. Declare the shared helper module the way loom/tests/usage_accounting_contracts.rs:1-3 does (#[path = "integration/helpers.rs"] #[allow(dead_code)] mod helpers;) and build every command from helpers::loom_cmd(), which removes every inherited LOOM_* variable and sets a scratch LOOM_HOME; then set current_dir and the arguments. The fixture is feature alpha: a vision doc/product/alpha/index.md whose section table lists 01 and 02; doc/product/alpha/section_01.md with the headings "## Retention", "### Window" directly under it, and "## Other"; doc/product/alpha/section_02.md linking [r](section_01.md#retention), [d](section_01.md#window), [o](section_01.md#other) and [w](section_01.md), each link on its own line; a metaplan doc/plans/alpha/index.md with entry 1 naming `PLAN-alpha.md` and "Covers: section_01#retention" and entry 2 naming `PLAN-beta.md` and "Covers: section_01#other"; doc/plans/alpha/PLAN-alpha.md with "Implements: section_01#retention" and doc/plans/alpha/PLAN-beta.md with "Implements: section_01#other". The command is loom plan refs <target> --json run from the repository root; its JSON is {"target", "anchor", "refs": [{"path", "line", "kind", "text", "anchor", "locked"}]}, kind one of link, covers, implements, stub, and line 1-based.
        - loom/src/planning/guidance/ending_contract_tests.rs reads include_str!("text/common_brief.md") and crate::assets::PLAN_PLUGIN entries "skills/<name>/SKILL.md", and compares after collapsing every whitespace run to one space.
        - web/src/plan/chat/open-items-prompt.contracts.test.tsx mounts ContextPrompts in a jotai Provider as web/src/plan/chat/context-prompts.test.tsx does, with viewedDocumentAtom set to { kind, path, name }; open questions come from openQuestionsAtom (web/src/plan/review/live.ts) keyed by the repo-relative path; My calls come from traceAtom("alpha") (web/src/plan/trace/state.ts) set to { trace, error: null } where trace is web/src/plan/api/fixtures/trace.json parsed with traceViewSchema and its documents replaced by one document copied from the fixture with path, my_calls and open_questions overridden. Its room case mounts RoomContent for feature alpha with the hosted store of web/src/plan/chat/rooms-composer.test.tsx (copy its setup: serverInfoAtom hosted, the screen on feature alpha, a role that may edit, roomViewAtom "new", no open room) and records outgoing chat commands the way that file does.
        - The ambiguous-plan case of loom/tests/planning_refs_cli_contracts.rs adds a second copy of the plan, doc/plans/PLAN-alpha.md (a standalone home) beside doc/plans/alpha/PLAN-alpha.md, in its own fixture.
        The contracts are red at freeze: no refs command, no ending text, no open-items pill exist (a build or import failure counts as red).
      files:
        - "loom/src/planning/refs.rs"
        - "loom/src/planning/refs/**"
        - "loom/src/planning/mod.rs"
        - "loom/src/commands/plan/refs.rs"
        - "loom/src/commands/plan/mod.rs"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/dispatch.rs"
        - "loom/src/plan_session/sandbox/permissions.rs"
        - "loom/src/plan_session/sandbox/tests_scope.rs"
        - "loom/src/plan_session/sandbox/tests_kinds.rs"
        - "loom/src/plan_session/sandbox/tests_kinds_fixture.rs"
        - "loom/src/completions/dynamic/tests/tests_commands.rs"
        - "loom/src/planning/guidance/mod.rs"
        - "loom/src/planning/guidance/ending_contract_tests.rs"
        - "loom/src/planning/guidance/text/common_brief.md"
        - "loom/tests/planning_refs_cli_contracts.rs"
        - "plan-plugin/skills/**"
        - "web/src/plan/chat/context-prompts.tsx"
        - "web/src/plan/chat/context-prompts.test.tsx"
        - "web/src/plan/chat/room-content.tsx"
        - "web/src/plan/chat/room-composer.tsx"
        - "web/src/plan/chat/rooms-composer.test.tsx"
        - "web/src/plan/chat/open-items-prompt.contracts.test.tsx"
        - "web/src/plan/ui/DESIGN.md"
        - "doc/product/feat-planner/section_02.md"
        - "doc/product/feat-planner/section_08.md"
        - "doc/product/feat-planner/section_09.md"
        - "doc/product/feat-planner/section_12.md"
        - "README.md"
      before_stage:
        - command: "test ! -e loom/src/planning/refs.rs && rg -qF 'RoomComposer' web/src/plan/chat/room-content.tsx"
          description: "no refs module exists yet, and the room's new-chat view is still drawn in room-content.tsx (otherwise re-ground W3's room mount; see Relation to other plans)"
      after_stage:
        - command: "rg -qF 'PlanCommands::Refs' loom/src/cli/dispatch.rs && rg -qF '<ContextPrompts />' web/src/plan/chat/composer.tsx && rg -qF '<ContextPrompts room=' web/src/plan/chat/room-content.tsx && rg -qF 'loom plan refs' loom/src/planning/guidance/text/common_brief.md"
          description: "the refs command is dispatched, the prompts are mounted in the solo composer and the room's new-chat view, and the brief asks for the dependents check"
      artifacts:
        - "loom/src/planning/refs.rs"
        - "loom/src/commands/plan/refs.rs"
        - "loom/src/planning/guidance/text/common_brief.md"
        - "plan-plugin/skills/refine/SKILL.md"
        - "web/src/plan/chat/context-prompts.tsx"
        - "web/src/plan/chat/room-content.tsx"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration binary_spawn_guard"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::refs::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::plan::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib completions::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_refs_cli_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_check_cli_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/chat"
          timeout_secs: 1200
        - "web/node_modules/.bin/markdownlint-cli2 loom/src/planning/guidance/text/common_brief.md plan-plugin/skills/brainstorming/SKILL.md plan-plugin/skills/refine/SKILL.md plan-plugin/skills/section/SKILL.md plan-plugin/skills/vision/SKILL.md plan-plugin/skills/plan/SKILL.md plan-plugin/skills/metaplan/SKILL.md doc/product/feat-planner/section_02.md doc/product/feat-planner/section_08.md doc/product/feat-planner/section_09.md doc/product/feat-planner/section_12.md web/src/plan/ui/DESIGN.md README.md"
        - "rg -qF 'loom plan refs' plan-plugin/skills/refine/SKILL.md"
        - "rg -qF 'Address all open items in this section' doc/product/feat-planner/section_08.md"
        - "rg -qF 'loom plan refs' README.md"
        - "rg -qF 'loom plan refs <path>[#<anchor>] [--json]' doc/product/feat-planner/section_02.md"
        - "rg -qF 'loom plan refs' doc/product/feat-planner/section_12.md"
      wiring:
        - source: "web/src/plan/chat/composer.tsx"
          pattern: "<ContextPrompts />"
          literal: true
          description: "the solo chat composer still mounts the suggested prompts"
        - source: "web/src/plan/chat/room-content.tsx"
          pattern: "<ContextPrompts room="
          literal: true
          description: "a hosted feature's room shows the suggested prompts in its new-chat view"
        - source: "loom/src/cli/dispatch.rs"
          pattern: "PlanCommands::Refs"
          literal: true
          description: "the CLI dispatches loom plan refs"
        - source: "loom/src/plan_session/sandbox/permissions.rs"
          pattern: "Bash(loom plan refs*)"
          literal: true
          description: "planning sessions may run loom plan refs without a prompt"
        - source: "web/src/plan/chat/context-prompts.tsx"
          pattern: "openItemsPromptOf(kind)"
          literal: true
          description: "ContextPrompts renders the open-items pill"
        - source: "loom/src/planning/guidance/text/common_brief.md"
          pattern: "loom plan refs <path>#<anchor>"
          literal: true
          description: "the session brief asks for the dependents check"
      contracts:
        - id: refs-lists-every-kind-of-dependent
          file: loom/tests/planning_refs_cli_contracts.rs
          test: refs_lists_links_covers_implements_and_the_stub
          scenario: "in the alpha fixture, loom plan refs doc/product/alpha/section_01.md#retention --json exits 0 and its refs hold a link from doc/product/alpha/section_02.md with anchor retention at the 1-based line of the [r] link, a covers ref from doc/plans/alpha/index.md at the 1-based line of entry 1's heading, an implements ref from doc/plans/alpha/PLAN-alpha.md with text section_01#retention at the 1-based line of its Implements: line, and a stub ref from doc/product/alpha/index.md at the 1-based line of the section table row for 01; the test computes each expected line from the fixture text it wrote"
          rejects: "a refs that reports only Markdown links (the reverse of each document's references) and misses the Covers:, Implements: and vision-row dependents, or one that prints the document model's 0-based line numbers"
        - id: refs-keeps-to-the-named-heading
          file: loom/tests/planning_refs_cli_contracts.rs
          test: refs_keeps_to_the_named_heading
          scenario: "same fixture and query as above: no ref names anchor other, PLAN-beta.md appears in no ref, the whole-document link [w](section_01.md) from section_02.md is listed with anchor null, and the [d] link is listed with anchor window (a subsection of the queried heading); loom plan refs doc/product/alpha/section_01.md#window --json lists the [r] link with anchor retention (the enclosing heading) and no ref with anchor other; the #retention command without the anchor lists PLAN-beta.md and the other-anchor link too"
          rejects: "a refs that ignores the query anchor and lists every reference to the document, one that drops whole-document links from an anchored query, or one that matches anchors by equality alone and so misses a reference to a subsection or to the enclosing heading"
        - id: refs-refuses-a-missing-heading
          file: loom/tests/planning_refs_cli_contracts.rs
          test: refs_refuses_a_heading_the_document_lacks
          scenario: "loom plan refs doc/product/alpha/section_01.md#nope exits 2 with empty stdout and a stderr line starting 'loom plan refs: ' that contains nope; loom plan refs doc/product/alpha/missing.md also exits 2 with empty stdout; run from a temp directory that is no git repository (as plan_check_outside_repo in loom/tests/planning_check_cli_contracts.rs does), loom plan refs doc/product/alpha/section_01.md exits 2 with empty stdout"
          rejects: "a refs that prints an empty list and exits 0 for a heading or document that does not exist, or outside a repository, so a typo reads as a document nothing depends on"
        - id: refs-refuses-an-ambiguous-plan
          file: loom/tests/planning_refs_cli_contracts.rs
          test: refs_refuses_a_plan_with_two_copies
          scenario: "the alpha fixture plus doc/plans/PLAN-alpha.md, a second copy of slug alpha, and a line in section_02.md linking [p](../../plans/PLAN-alpha.md): loom plan refs doc/plans/PLAN-alpha.md --json and loom plan refs doc/plans/alpha/PLAN-alpha.md --json each exit 2 with empty stdout and a stderr line starting 'loom plan refs: ' that contains both paths"
          rejects: "a refs that resolves the queried path to its DocId alone, so querying one copy prints the refs of whichever copy won the slug"
        - id: a-named-set-stays-open-until-each-item-is-settled
          file: loom/src/planning/guidance/ending_contract_tests.rs
          test: planning::guidance::ending_contract_tests::a_named_set_stays_open_until_each_item_is_settled
          scenario: "the text of common_brief.md between the line '## Ending the chat' and the next line starting '## ' contains 'is done when every item in the set is settled with the user or the user chose to leave it open', 'Never move an item to `## Open questions`, or leave it there, on your own judgment and then end the chat' and 'Do not ask whether there is anything else', and does not contain 'every point still open under'"
          rejects: "an Ending the chat section that still lets the agent end once it has filed the remaining items under Open questions, or that lets a finished chat stay open with an 'anything else?' question"
        - id: brainstorming-leaves-the-end-to-the-brief
          file: loom/src/planning/guidance/ending_contract_tests.rs
          test: planning::guidance::ending_contract_tests::brainstorming_leaves_the_end_to_the_brief
          scenario: "skills/brainstorming/SKILL.md does not contain 'End when the discussion settles' and contains 'Ending the chat'; skills/refine/SKILL.md contains 'When the user asks you to address the open items of a document'"
          rejects: "a brainstorming skill that still tells the agent to end once remaining questions are filed, overriding the brief's ending rule, or a refine skill with no one-item-at-a-time procedure for open items"
        - id: every-step-skill-runs-the-dependents-check
          file: loom/src/planning/guidance/ending_contract_tests.rs
          test: planning::guidance::ending_contract_tests::every_step_skill_runs_the_dependents_check
          scenario: "common_brief.md and each of skills/refine, skills/section, skills/vision, skills/plan and skills/metaplan SKILL.md contain 'loom plan refs'; common_brief.md contains 'Checked <n> documents; changed: <paths or none>; conflicts recorded: <paths or none>.'"
          rejects: "a dependents check stated only in the brief or only in refine, so a section, vision, plan or metaplan session never runs it, or a check with no reported line"
        - id: the-open-items-pill-leads-when-items-are-open
          file: web/src/plan/chat/open-items-prompt.contracts.test.tsx
          test: "the open-items pill leads a section's prompts while it has open questions"
          scenario: "viewed { kind: 'section', path: 'doc/product/alpha/section_01.md' } with openQuestionsAtom { 'doc/product/alpha/section_01.md': 2 } and no trace: the first button of the 'Suggested prompts' list reads 'Address all open items in this section'; clicking it puts exactly that text in draftAtom and sets focusComposerAtom; the plan case { kind: 'plan', path: 'doc/plans/alpha/PLAN-alpha.md' } with 1 open question leads with 'Address all open items in this plan'"
          rejects: "a pill that is missing, placed after the static prompts, or sends a message instead of filling the composer"
        - id: the-open-items-pill-counts-my-calls-and-hides-without-items
          file: web/src/plan/chat/open-items-prompt.contracts.test.tsx
          test: "the open-items pill counts My calls and is absent when nothing is open"
          scenario: "section_01 with openQuestionsAtom empty and traceAtom('alpha') holding its document with my_calls 1 and open_questions 0: the pill leads; with my_calls 0 as well: no button reads 'Address all open items in this section' and the first button reads 'What does this section decide?'; viewed { kind: 'vision', path: 'doc/product/alpha/index.md' } with openQuestionsAtom { 'doc/product/alpha/index.md': 2 }: no button's text starts with 'Address all open items'"
          rejects: "a pill shown on every section whatever its state, one that counts only Open questions list items and misses (My call markers, or one offered on a page that is neither a section nor a plan"
        - id: the-open-items-pill-fills-the-room-composer
          file: web/src/plan/chat/open-items-prompt.contracts.test.tsx
          test: "a hosted feature's new-chat view leads with the open-items pill and fills the room's box"
          scenario: "the hosted store on feature alpha with the new-chat view and no open room, viewed { kind: 'section', path: 'doc/product/alpha/section_01.md' } with openQuestionsAtom { 'doc/product/alpha/section_01.md': 2 }: RoomContent renders a 'Suggested prompts' list whose first button reads 'Address all open items in this section'; after clicking it the room's textbox has the value 'Address all open items in this section' and has focus, and no chat command was sent"
          rejects: "a pill mounted only in the solo composer, so a hosted feature's chats never offer it, or a room pill that writes draftAtom, which the room's box never reads"
        - id: a-dependent-outside-the-write-scope-is-a-conflict
          file: loom/src/planning/guidance/ending_contract_tests.rs
          test: planning::guidance::ending_contract_tests::a_dependent_outside_the_write_scope_is_a_conflict
          scenario: "common_brief.md, after collapsing whitespace, contains 'A document you may not edit stays as it is' and does not contain 'A locked document stays as it is'"
          rejects: "a dependents check that tells a team or hosted session to correct every unlocked dependent, so it edits, or is refused on, a vision or a document outside its grant"

    - id: agent-tree
      name: "The spawning agent in the token flow, the dashboard and loom usage"
      summary: "A lead engineer's subagents are shown under that lead in the dashboard's token lanes, loom usage reports each lead's team size and cost and compares a member's model with the agent that spawned it, and loom subagents list names each agent's parent."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: []
      description: |
        Record which agent spawned each subagent, from the parentAgentId key of Claude Code's agent-<id>.meta.json sidecar, and show it. doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/common.md holds Decisions A1 to A11 and the pinned Sidecar interface; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design language to keep is the dashboard's existing token lanes (web/src/components/stage-token-lanes.tsx: the earlier-agents fold's border-l border-hairline pl-3 indent, text-muted-foreground, font-mono tabular-nums); w-lanes.md carries the design brief. Verify the rendered lanes at the skill's viewport widths if this session can render the dashboard; integration-verify repeats it.
        WORKERS: spawn all three in ONE message BY AGENT TYPE (loom-software-engineer), each with a short prompt plus its brief path. R2 and W code against the Sidecar interface and the JSON key pinned in common.md while R1 builds them. R1 and R2 edit one crate at once and share the cargo target-directory lock: say in both prompts that R1 writes provider_data/claude_sidecar.rs and its mod.rs line first, that until the other worker has reported a build error in the other's paths is expected and not theirs to fix, and that each checks its own files with cargo check --manifest-path loom/Cargo.toml --lib and reads only errors in files it owns. The first full compile is yours, after both return.
        DECIDED HERE (these override a brief that says otherwise): (1) loom subagents list reads the sidecar in its own list path only (loom/src/commands/subagents/render.rs gather_transcripts, after the classifier call, setting summary.parent); the shared classifier analyze_with_evidence_at_ceiling stays free of it, because loom/src/commands/subagents/wait/stall.rs calls it on every watch poll. (2) One cycle rule on both surfaces: an agent that lies on a parent cycle (following parents from it returns to its own id; a self-parent is a cycle of one) has no parent in the live flow and no effective parent in loom usage, so it is a member of no team and its model is compared with the main session's; an agent whose parent lies on a cycle keeps that parent. R2 computes effective parents first and walks only those. (3) The live flow's tree order and effective parents are computed iteratively in O(n), never by recursion: the ids come from an untrusted file. (4) A parent learned on a later scan pass (the sidecar can appear after the first lines were read) sets the parent, moves the lane and changes no total; a sidecar that later becomes unreadable keeps the learned parent. R1 tests this over three passes. (5) Every li with data-testid="earlier-agent" carries data-agent-id, as every token-lane does. (6) The other sidecar readers stay as they are: read_agent_meta in loom/src/plan_session/bridge/agents.rs and the bounded meta reader in loom/src/plan_server/chat/background/groups.rs. (7) The CHECKPOINT_VERSION bump makes the first scan pass after an upgrade reread every transcript, and the totals of transcripts already deleted from disk are lost from the live flow (the tracker otherwise keeps them, tracker_tests.rs deleted_transcript_keeps_its_agent_totals). Accepted: the project adds no migration or backwards-compatibility routine at this stage, so no v6 reader is written. (8) A parent is valid only within the member's own session: the spawning agent's transcript lies in the same <session>/subagents/ directory as the member's (Claude Code writes a nested agent there). The live flow resolves parentAgentId against the agent ids of that session's subagent files, never against the stage's whole agent map (a stage can hold several sessions); loom usage keys its index on (project directory, session id, agent id), the project being the one discovery read the transcript from. (9) parent_model compares a member with its effective parent's first non-synthetic model, captured as transcript metadata while every row is read, before the --since/--until filter drops rows (loom/src/commands/usage/transcript.rs add_row records only had_prior_request today); the window still bounds the member requests counted and every token sum. A parent with no known first model counts as unknown. (10) Team membership ignores the window (as r2-usage-and-list.md says); a team row is listed when the lead or any member has at least one request in the window. The text report renders the Teams block whenever that list is non-empty, also when the Subagents section returns early for want of selected subagent requests, so the text and the JSON list the same leads. (11) The lanes' fold keeps every ancestor of a lane that is not idle: walk parent links upward from each non-idle row with a visited set (no recursion; a dangling parent ends the walk), and show a row when it is not idle or is such an ancestor. This replaces the one-level rule of w-lanes.md step 9.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | R1 | shared sidecar reader and the live token flow | sonnet | loom/src/provider_data/claude_sidecar.rs; loom/src/provider_data/claude_sidecar_tests.rs; loom/src/provider_data/mod.rs; loom/src/tokens/**; loom/src/status/data/sanitize_token_flow.rs; loom/src/status/data/sanitize_token_flow_tests.rs; loom/src/commands/status/**; loom/src/plan_server/chat/background/** | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/r1-live-flow.md |
        | R2 | loom usage teams and parent_model, loom subagents list | sonnet | loom/src/commands/usage/**; loom/src/commands/subagents/** | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/r2-usage-and-list.md |
        | W | web schema, fixtures and lanes | sonnet | web/src/api/**; web/src/components/**; web/src/lib/** | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/w-lanes.md |

        AFTER THE WORKERS (main agent, in order): compile once; cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom-logic-prober over the changed files of loom/src/tokens and loom/src/commands/usage with the INVARIANTS line; then one loom check beside the final review round. Send every finding and failed criterion to ONE loom-software-engineer fix worker. Do NOT rebuild web/dist: a concurrent stage also changes web sources, and integration-verify rebuilds it once on the merged tree. loom/tests/web_bundle_fresh.rs compares web/ inputs with the committed bundle and fails until then; it is not among this stage's criteria, and if the impact-selected tests name it, file it with loom stage dispute-criteria --field impact-tests.
        INVARIANTS: a stage's token total and every agent's own total are the same with and without sidecars, and the same before and after a parent is learned on a later pass; no agent is published twice or dropped by the new lane order; a published parent always names an agent of the same session of the same stage, and loom usage never pairs a member with an agent of another session or project; a parent chain with a cycle or a self-parent terminates, no agent on a cycle has a parent or is a member of any team, and an agent whose parent lies on a cycle keeps that parent in the live flow and in loom usage alike; a lead's team usage excludes the lead's own requests and counts each member once.
        REVIEW FOCUS (paste into the reviewer prompt): the sidecar parent id is validated before it is stored, compared or printed; a sidecar that is missing, corrupt, oversize or a symlink changes nothing but the parent; the checkpoint version rose with the AgentState change; the sanitizer flattens the new string; the web never reorders flow.agents, so series stay index-aligned, and it draws a parent that names no lane as an ordinary top-level lane; an idle lead with a visible member, and every idle ancestor above it, is not folded away; TeamRow counts indirect members once; the eleven items under DECIDED HERE hold, in particular no sidecar read in the classifier the watch polls, no recursion over parent ids, and one bounded sidecar read per subagent per scan pass with none for main or codex rows; loom/src/commands/usage/agent_sidecar/ is gone and nothing else copies the reader.
        INTEGRITY: the expected edits to existing test files are one added field (parent: None, parent_agent_id: None or "parent": null) in AgentFlow, Transcript, Source and SubagentSummary literals and fixtures, including literals in *contract* test files of earlier plans (loom/src/commands/status/ui/tui/ledger/tests_models_contracts.rs and tests_tokens_contracts.rs beside it, and loom/src/plan_server/chat/background/contract_tests.rs), the moved sidecar tests, and three existing tests that the new field extends: parent_models_skips_a_synthetic_first_request (loom usage), every_string_is_flattened (the sanitizer, which gains the parent string) and restart_forgets_the_file_but_keeps_the_agent_type (AgentState::restart, which also keeps the parent). No existing test pins the text of the loom subagents list table; the PARENT column gets a new header test in table.rs's tests. A changed or removed assertion anywhere else is a defect. Changed assertion statements in those three tests and assertions that moved with the sidecar tests raise TI-edit events: before completing, run loom stage review integrity agent-tree and file ONE loom stage dispute-integrity agent-tree --event <id> ... --reason "<the field each test now covers>" naming exactly the events on those files; an event on any other file is a defect to revert.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/tests/agent_tree_contracts.rs is its own test target with helpers under loom/tests/agent_tree_contracts/, declared as loom/tests/token_flow_contracts.rs:3-4 does: #[path = "agent_tree_contracts/support.rs"] mod support; (a plain mod support; in this crate root would look for loom/tests/support.rs). The contract tests themselves stay in agent_tree_contracts.rs. Before freezing, the contract session runs cargo test --manifest-path loom/Cargo.toml --test agent_tree_contracts --no-run with the helpers present, so a helper problem cannot freeze as an accepted build failure: the target compiles except for the symbols the implementation adds, which the contract session lists in its report. Copy the fixture helpers it needs, never from memory: for the live flow from loom/tests/token_flow_contracts/support.rs (Fx: new, add_stage, add_subagent, add_start_row, scan, status_tokens, agents_of), for loom usage from loom/tests/usage_accounting_contracts/support.rs (Scratch, write_lines, assistant, subagent, write_session_record, the HOME and LOOM_HOME redirection of run_usage) and the project layout of write_spawn_ledger and write_section_transcripts in loom/tests/usage_accounting_contracts.rs. The copies need three things those helpers lack: a model parameter on assistant and subagent (the originals hard-code claude-opus-5-5 and claude-sonnet-5-5, and the parent_model contract needs a main transcript on claude-fable-5-2 with subagents on claude-opus-5-5), a write_sidecar(dir, agent_id, json) helper, and a helper that makes a sidecar a symlink to another file. Copy only helpers the contracts call. SPAWNING: no file of this target writes env!("CARGO_BIN_EXE_loom"); loom/tests/integration/binary_spawn_guard.rs fails a file under loom/tests/ that names that handle unless it is in the guard's SANCTIONED_SPAWNERS list, and the guard file is outside this stage. Declare the shared helper module as loom/tests/usage_accounting_contracts.rs:1-3 does (#[path = "integration/helpers.rs"] #[allow(dead_code)] mod helpers;, the allow included, or clippy --all-targets fails on its unused functions) and build loom usage and loom subagents list commands from helpers::loom_cmd(), as run_usage does. loom subagents list is run as loom subagents list --dir <the fixture's subagents directory> --json --debounce 100000 (loom/tests/worker_evidence/support.rs list_json shows the call).
        - A sidecar is the file agent-<id>.meta.json beside subagents/agent-<id>.jsonl. Its key set is in doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/r1-live-flow.md under "## Sidecar shape", captured from Claude Code's own files: a first-level sidecar holds agentType, model, toolUseId and spawnDepth 1; a member's sidecar also holds parentAgentId (the spawning agent's id, the <id> of its agent-<id>.jsonl) and spawnDepth 2. Fixtures use made-up ids such as a0000000000000001.
        - The live flow publishes each agent row as JSON with the key parent: the spawning agent's id as a string, or null. loom usage --json publishes agents.teams, an array of {lead_agent_id, lead_agent_type, stage_id, members, member_types, lead, team}, where lead and team are usage summaries with the same keys an agents.by_agent_model row flattens, and agents.parent_model keeps {same, different, unknown, same_share_of_known}. The text report (the same command without --json) prints a Teams heading and one line per team row holding "<lead agent id>: <n> members". loom subagents list --json gives each row a parent key holding the spawning agent's id, and omits the key when the agent has no parent.
        - web/src/components/stage-token-tree.contracts.test.tsx mounts StageTokens as renderTokens in web/src/components/stage-tokens.test.tsx does (a jotai store, applySnapshot of snapshotSchema.parse of a structuredClone of web/src/api/fixtures/snapshot.json, mutated to add agents). Every lane is an li with data-testid="token-lane" and data-agent-id="<agent id>"; a member's lane also carries data-parent="<parent id>" and the classes border-l and pl-3; a lane whose agent has members contains an element with data-testid="lane-team" whose text is "team of <n>". Folded agents are li elements with data-testid="earlier-agent" and data-agent-id, inside the element with data-testid="earlier-agents"; they render only after its toggle button is clicked, so a contract that reads them clicks it first, and that element is absent when no agent is folded. agentFlowSchema is exported from web/src/api/token-schema.ts. TYPES: the implementation adds "parent": null to every fixture row, which types the key as null in typeof fixtureJson; build the added agent rows through a cast (for example Object.assign on a structuredClone of an existing row, typed as the row type with parent: string | null) so the file typechecks both now and once the key exists. Run cd web && node_modules/.bin/tsc -b --noEmit at freeze: vitest does not typecheck, and the frozen file cannot be edited later.
        The contracts are red at freeze: no parent key, no teams array and no data-parent attribute exist (a build failure counts as red).
      files:
        - "loom/src/provider_data/**"
        - "loom/src/tokens/**"
        - "loom/src/status/data/sanitize_token_flow.rs"
        - "loom/src/status/data/sanitize_token_flow_tests.rs"
        - "loom/src/commands/status/**"
        - "loom/src/plan_server/chat/background/**"
        - "loom/src/commands/usage/**"
        - "loom/src/commands/subagents/**"
        - "loom/tests/agent_tree_contracts.rs"
        - "loom/tests/agent_tree_contracts/**"
        - "web/src/api/**"
        - "web/src/components/**"
        - "web/src/lib/**"
      harness: ["loom/tests/agent_tree_contracts/**"]
      artifacts:
        - "loom/src/provider_data/claude_sidecar.rs"
        - "loom/src/commands/usage/sections/agent_tree.rs"
        - "loom/src/commands/subagents/table.rs"
        - "web/src/api/token-schema.ts"
        - "web/src/components/stage-token-lanes.tsx"
      before_stage:
        - command: "test -d loom/src/commands/usage/agent_sidecar && test ! -e loom/src/provider_data/claude_sidecar.rs"
          description: "the usage-only sidecar reader is still the only one"
      after_stage:
        - command: "test ! -e loom/src/commands/usage/agent_sidecar && rg -qF 'parent_agent_id: Option<String>' loom/src/provider_data/claude_sidecar.rs"
          description: "one shared sidecar reader, which reads the spawning agent"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "test ! -e loom/src/commands/usage/agent_sidecar"
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration binary_spawn_guard"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib provider_data::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::usage::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib status::data::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::background::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test agent_tree_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test token_flow_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test usage_accounting_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/api src/components src/lib src/routes src/token-flow.contracts.test.tsx src/token-insights.contracts.test.tsx src/tmux-only.contract.test.tsx"
          timeout_secs: 1800
      wiring:
        - source: "loom/src/commands/subagents/table.rs"
          pattern: "PARENT"
          literal: true
          description: "loom subagents list prints the spawning agent in a PARENT column"
        - source: "loom/src/commands/subagents/render.rs"
          pattern: "read_sidecar("
          literal: true
          description: "the list path reads each transcript's sidecar"
        - source: "loom/src/tokens/discover.rs"
          pattern: "read_sidecar("
          literal: true
          description: "the live flow reads the sidecar of each subagent transcript"
        - source: "loom/src/commands/usage/parent_spawns.rs"
          pattern: "provider_data::claude_sidecar"
          literal: true
          description: "loom usage reads the sidecar through the shared reader"
        - source: "web/src/components/stage-token-lanes.tsx"
          pattern: "data-parent"
          literal: true
          description: "a member lane names its parent in the rendered lanes"
      contracts:
        - id: child-lane-names-its-parent
          file: loom/tests/agent_tree_contracts.rs
          test: child_lane_names_its_parent
          scenario: "one stage whose session has a main transcript and three subagent transcripts with start rows: L (loom-lead-engineer, first seen at t1), S (loom-software-engineer, first seen at t2) and C (loom-software-engineer, first seen at t3, its sidecar holding parentAgentId L); L and S have sidecars without parentAgentId. After one scan pass the stage's agents list C with parent equal to L's id, L and S with parent null, and C at the index directly after L, before S"
          rejects: "a flow that never reads the sidecar, so every parent is null, or one that keeps ordering lanes by first-seen time alone, so a member is separated from its lead by an unrelated worker"
        - id: forged-parent-is-dropped
          file: loom/tests/agent_tree_contracts.rs
          test: forged_parent_is_dropped
          scenario: "one stage with lead L and five members: M1 whose sidecar names L, M2 whose parentAgentId names an agent id absent from the stage, M3 whose parentAgentId is '../x', M4 whose parentAgentId holds a newline, and M5 whose sidecar file is a symlink to a file naming L. After one scan pass M1's parent is L's id; M2, M3, M4 and M5 publish parent null; the stage total equals the sum of all seven transcripts' usage"
          rejects: "a flow that publishes the sidecar's parentAgentId verbatim, follows a symlinked sidecar, or drops the tokens of an agent whose sidecar is unusable"
        - id: usage-reports-each-leads-team
          file: loom/tests/agent_tree_contracts.rs
          test: usage_reports_each_leads_team
          scenario: "a Claude project with one session holding a main transcript and five subagent transcripts with start rows: lead L1 (loom-lead-engineer) with members E (loom-software-engineer) and X (Explore) named by their sidecars, a second lead L2 (loom-lead-engineer) with no member, and a level-1 loom-software-engineer W. loom usage --json reports agents.teams with exactly two rows: L1 with members 2, member_types ['Explore', 'loom-software-engineer'] and team output tokens equal to E's plus X's; L2 with members 0. W appears in no team. The same command without --json prints a line holding Teams, a line holding '<L1 id>: 2 members' and a line holding '<L2 id>: 0 members'"
          rejects: "a usage report that still groups subagents by agent type alone and has no teams, one that counts the level-1 worker as a member of a lead, one that omits a lead that spawned nobody, or one whose text report leaves the teams out"
        - id: subagents-list-names-the-parent
          file: loom/tests/agent_tree_contracts.rs
          test: subagents_list_names_the_parent
          scenario: "a subagents directory holding transcripts and sidecars for a lead L and a member C whose sidecar holds parentAgentId L, plus a member F whose parentAgentId is '../x'. loom subagents list --dir <that directory> --json --debounce 100000 exits 0; C's row has parent equal to L's id; L's row and F's row have no parent key. The same command without --json prints a header line holding PARENT and, on C's line, L's id"
          rejects: "a list that never reads the sidecar and stays flat, or one that prints an unvalidated parent id from the sidecar"
        - id: parent-model-compares-with-the-spawning-agent
          file: loom/tests/agent_tree_contracts.rs
          test: parent_model_compares_with_the_spawning_agent
          scenario: "one session whose main transcript uses model claude-fable-5-2, lead L uses claude-opus-5-5 with 1 request, member C (sidecar parentAgentId L) uses claude-opus-5-5 with 2 requests, and level-1 worker W uses claude-opus-5-5 with 3 requests. loom usage --json reports agents.parent_model with same 2 and different 4 (L's request and W's three compared with the main session, C's two compared with L)"
          rejects: "a parent_model that compares every subagent with the main session's model, which reports same 0 and different 6"
        - id: a-parent-stays-within-its-session
          file: loom/tests/agent_tree_contracts.rs
          test: a_parent_stays_within_its_session
          scenario: "one stage with two session records (add_stage twice with the same stage id and two session uuids, as a handed-off stage has): session A holds lead L, session B holds member M whose sidecar names L's id and member N whose sidecar names K, a lead in session B. After one scan pass M publishes parent null, N publishes parent K, and the stage total equals the sum of all transcripts' usage"
          rejects: "a flow that validates a parent against every agent of the stage, so a member is drawn under an agent of another session that never spawned it"
        - id: a-lead-before-the-window-still-leads
          file: loom/tests/agent_tree_contracts.rs
          test: a_lead_before_the_window_still_leads
          scenario: "one session: lead L (loom-lead-engineer) whose only request, on claude-opus-5-5, is two days old, and member C (sidecar parentAgentId L) with 2 requests on claude-opus-5-5 within the last hour; the main transcript on claude-fable-5-2. loom usage --since 1d --json reports agents.parent_model with same 2 and different 0, and agents.teams with one row for L with members 1; the text report of the same command prints a line holding '<L id>: 1 members'"
          rejects: "a parent_model that looks up the lead's model only among requests inside the window and reports C's requests as unknown, or a text report that hides the Teams block because no lead request falls in the window"
        - id: a-member-lane-sits-under-its-lead
          file: web/src/components/stage-token-tree.contracts.test.tsx
          test: "a member lane names its lead and the lead shows its team"
          scenario: "the snapshot fixture's first stage with two agents appended after the existing subagent row: a lead (kind subagent, agent_type loom-lead-engineer, parent null, a non-zero series) followed by two members (parent set to the lead's id, non-zero series). Both member lanes carry data-parent equal to the lead's id, their own data-agent-id, and the classes border-l and pl-3; the lead's lane contains data-testid lane-team reading 'team of 2'; the lead's lane and the fixture's original subagent lane have no data-parent attribute and neither class, and the original subagent lane has no lane-team element"
          rejects: "lanes that ignore the parent key and render members as ordinary top-level lanes, lanes that carry data-parent with no indent, or a team label on every subagent"
        - id: an-idle-lead-stays-above-its-working-members
          file: web/src/components/stage-token-tree.contracts.test.tsx
          test: "an idle lead stays visible while a member is working"
          scenario: "the same stage with the lead's series all zero and inactive while one member has a non-zero series: the lead's id is among the data-agent-id values of the rendered token-lane items, and after the earlier-agents toggle is clicked (when that element exists) it is not among those of the earlier-agent items; with both members' series also all zero, the lead's id is not among the token-lane items and, after the toggle is clicked, is among the earlier-agent items"
          rejects: "a fold that moves every all-zero lane into the earlier-agents list, which hides the lead while its team is the only thing working"
        - id: a-working-grandchild-keeps-every-ancestor
          file: web/src/components/stage-token-tree.contracts.test.tsx
          test: "a working grandchild keeps its parent and grandparent visible"
          scenario: "the fixture's first stage with three agents appended: A (parent null), B (parent A) and C (parent B); A's and B's series all zero and inactive, C's series non-zero. The token-lane items' data-agent-id values hold A, B and C in that order, with B's and C's lanes carrying data-parent; after the earlier-agents toggle is clicked (when that element exists) none of A, B or C is among the earlier-agent items"
          rejects: "a fold that keeps only the immediate parent of a working lane, which shows B indented under an A the reader cannot see"
        - id: the-schema-requires-the-parent-key
          file: web/src/components/stage-token-tree.contracts.test.tsx
          test: "agentFlowSchema parses a parent and rejects a row without the key"
          scenario: "agentFlowSchema.safeParse of the fixture's subagent row with parent 'a0000000000000001' succeeds, with parent null succeeds, and with the parent key deleted fails"
          rejects: "a schema that leaves the frame without the key, so a server that never sends parent passes unnoticed, or a strict schema that rejects the new key"

    - id: delegation-doctrine
      name: "Delegated exploration for planners and leads"
      summary: "Planning sessions and lead engineers are told to pick targets with loom knowledge context and loom map and send cheap Explore subagents instead of reading the codebase themselves, the rule for when to use a lead engineer reads the same everywhere, and loom knowledge context no longer prompts in team, kickoff and hosted planning sessions."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["chat-guidance"]
      description: |
        State the delegation rules on every guidance surface and let loom knowledge context run without a prompt in every authoring scope. doc/plans/briefs/delegation-doctrine-and-agent-tree/delegation-doctrine/common.md holds Decisions D1 to D9 and the table of surfaces; every worker reads it first. The chat-guidance stage has merged: locate text in common_brief.md, the plan skill, permissions.rs and the sandbox tests by heading or symbol.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml.
        WORKERS: spawn both in ONE message BY AGENT TYPE. L is ONE loom-lead-engineer: the guidance texts are one sub-system whose pieces share a design decision (the wording of two rules under two byte caps); it settles the wording, delegates the edits to its own team of at most 3 typed members and reviews them. P is ONE loom-senior-software-engineer: the permission rules are security-sensitive.
        DECIDED HERE (these override a brief that says otherwise). For L: (1) the planner rule (D1) passes effort: high to Explore as well as the model, like D3 and D5. (2) The coordinator preamble names the tiers the lead's agent file allows only as "name = tier" pairs (the form of today's "loom-software-developer = haiku; loom-software-engineer = sonnet"), never a bare loom- agent name: loom usage infers a transcript's agent type from agent names in its prompt and skips only that form (loom/src/commands/usage/sections/agents.rs agent_type), so a bare name in every coordinator prompt would mislabel coordinators. (3) "never sweep the codebase yourself" in agents/loom-lead-engineer.md and "loom knowledge context --query" in the new section of common_brief.md each stay on one line: the wiring checks below match a literal with single spaces and no line break. The advisor's effort goes on its existing line that starts "- Spawn only `Explore`", which keeps that start: the contract reads that line. (4) Section 1 of skills/loom-plan-writer/SKILL.md loses the phrase "read the complete relevant behavior" (its opening sentence is reworded to learning that behavior from targeted ranges or Explore reports) and gains a sentence holding "counts as the read". (5) CLAUDE.md.template byte budget, measured: the lead row costs about 220 bytes and the no-sweep rule about 110 as a sentence or about 65 as a clause in the Explore row of the Rule 7 table; the cuts that drop no rule are the last sentence of the paragraph under the table (120), "Pick the lane per piece ... quota allows." (114), "Reading too little and guessing is a defect (Discipline A)." (60) and the bold lead-in of the "Outside a stage, write knowledge yourself" paragraph (about 74, keeping its second sentence readable on its own). The line "Stage git add <specific-files> only, never -A or .; never run git commit." is the only statement of that ban and stays whole. (6) CLAUDE.md.template is not markdown-linted: MD046 fails on its Rule 4 fenced block at HEAD and that block is frozen. (7) doc/product/feat-planner/section_09.md says the subagent tool takes no effort parameter; the spawn accepts effort (loom-hooks/spawn-guard.sh sets it on the spawn input), so L corrects that sentence. (8) The exact text "1500 s deadline" stays unbroken in the skill and in the template row holding "--model <tier>" (loom/src/codex/limits_contract_tests.rs). For P: (9) the asks come from fn knowledge_asks(cmd: &clap::Command) -> Vec<String> in permissions.rs, callable from the sandbox module's tests, which returns "Bash(loom knowledge <name>*)" for every subcommand of cmd except context; production passes the knowledge subcommand of the CLI's clap command. (10) KICKOFF_ASKS in loom/tests/plan_redesign_contracts.rs becomes a literal array of twelve: the nine knowledge asks in clap order (update, replace-section, delete-section, annotate, eval, telemetry, sync, bootstrap, check), then the three summary rules already there; its loop is unchanged and the file gains no clap import. (11) Accepted residual, which P records in section_12.md beside the absolute-path residual: a quoted subcommand word or a doubled space matches no per-subcommand ask and reaches the permission classifier; loom knowledge help does too and only prints help. Claude Code matches an ask past a leading variable assignment and past timeout, time, nice, nohup and stdbuf, and applies an ask when any part of a compound command matches, so those forms still prompt. (12) Two spec texts are pinned by acceptance greps: L's new item in the list of the brief's parts in section_09.md names the section by its heading, Finding out how the code works, and P's text in section_12.md names the allow rule literally as Bash(loom knowledge context *).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | L | every guidance text and the tests that mirror it | lead (opus) | loom/src/planning/guidance/text/common_brief.md; plan-plugin/skills/plan/SKILL.md; skills/loom-plan-writer/SKILL.md; skills/loom-plan-writer/references/authoring-detail.md; skills/loom-plan-writer/references/parallelization.md; skills/loom-orchestration/SKILL.md; CLAUDE.md.template; agents/loom-lead-engineer.md; agents/loom-advisor.md; README.md; doc/product/feat-planner/section_09.md; loom/src/orchestrator/signals/tests_doctrine_blocks.rs | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/delegation-doctrine/l-doctrine.md |
        | P | loom knowledge context without a prompt | opus | loom/src/plan_session/sandbox/permissions.rs; loom/src/plan_session/sandbox/mod.rs; loom/src/plan_session/sandbox/tests_scope.rs; loom/src/plan_session/sandbox/tests_kinds.rs; loom/src/plan_session/sandbox/tests_hosted.rs; loom/src/plan_session/sandbox/tests_kinds_fixture.rs; loom/tests/plan_redesign_contracts.rs; doc/product/feat-planner/section_12.md | common.md | doc/plans/briefs/delegation-doctrine-and-agent-tree/delegation-doctrine/p-knowledge-context-permission.md |

        AFTER THE WORKERS (main agent, in order): compile once; cargo fmt --manifest-path loom/Cargo.toml --all; one loom-logic-prober over loom/src/plan_session/sandbox/permissions.rs with the INVARIANTS line (it may start as soon as P has returned); one loom check beside the final review round. Send every finding and failed criterion to ONE fix worker of the tier that wrote the piece.
        INVARIANTS: in team, unconfirmed kickoff, confirmed kickoff and hosted scopes allow holds Bash(loom knowledge context *) and ask holds exactly one rule per knowledge subcommand other than context; no ask rule in any scope prefix-matches a loom knowledge context command; open-scope, pressure and summary sessions keep the rules they have today; no knowledge subcommand that asks today is allowed in any scope.
        REVIEW FOCUS (paste into the reviewer prompt): the lead rule means the same on every surface listed in common.md, including skills/loom-plan-writer/references/authoring-detail.md, and no surface keeps an older condition; no rule was dropped from CLAUDE.md.template or the orchestration skill to pay for the added bytes (compare the diff sentence by sentence); BLOCK_B still equals the skill text; the coordinator preamble names agent types only in "name = tier" form; the planner section reads as instructions a session can follow with the tools it has; every loom knowledge subcommand except context still asks in team, kickoff and hosted scopes, and no knowledge subcommand has an alias and the CLI has no global flag that could carry a writer past its ask (a contract pins both); the new allow grants a command that writes only a derived cache and telemetry under .loom, never the knowledge tree; the accepted residual of item 11 is recorded in section_12.md; the writing-style table of CLAUDE.md.template Rule 19 holds in every new sentence.
        INTEGRITY: the expected edits to existing test files are the BLOCK_B text in loom/src/orchestrator/signals/tests_doctrine_blocks.rs changing with the skill sentences it mirrors, and the assertions and whole-JSON snapshots on "Bash(loom knowledge *)" in loom/src/plan_session/sandbox/tests_scope.rs, tests_kinds_fixture.rs and tests_hosted.rs changing to the per-subcommand asks and the new allow, with the same replacement in the KICKOFF_ASKS constant of loom/tests/plan_redesign_contracts.rs (a contract test of an earlier plan; nothing else in it changes). The byte caps in tests_size.rs and the frozen lines in tests_guidance_manifest.rs do not change; an edit to either is a defect. The changed assertion statements raise TI-edit events on those sandbox test files: before completing, run loom stage review integrity delegation-doctrine and file ONE loom stage dispute-integrity delegation-doctrine --event <id> ... --reason "the broad knowledge ask became per-subcommand asks plus an allow for context" naming exactly the events on those files; an event on any other file is a defect to revert.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any text or code changes; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt-clean):
        - loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs reads the guidance files the way loom/src/orchestrator/signals/allocation_contract_tests.rs does (copy its include_str! paths for CLAUDE.md.template, skills/loom-orchestration/SKILL.md, skills/loom-plan-writer/SKILL.md and agents/loom-lead-engineer.md; README.md, agents/loom-advisor.md, skills/loom-plan-writer/references/authoring-detail.md and skills/loom-plan-writer/references/parallelization.md by the same relative-path form) and compares after collapsing every whitespace run to one space. The coordinator preamble is the fenced text block of the orchestration skill that starts "CLAUDE.md is already in your context" and contains "COORDINATOR ROLE". Byte sizes are the len() of the included strings.
        - loom/src/planning/guidance/exploration_contract_tests.rs renders the brief as common_brief() in loom/src/planning/guidance/tests.rs does (copy that helper's call to brief::common_brief with its empty fixture project) and reads plugin skills as crate::assets::PLAN_PLUGIN entries "skills/<name>/SKILL.md"; the plan-writer skill by include_str!. Section 1 of the plan-writer skill is the text from the line "## 1. Ground Every Claim (READ THE SEAM)" to the next line starting "## ".
        - loom/src/plan_session/sandbox/knowledge_context_contract_tests.rs builds the session permissions for each scope exactly as loom/src/plan_session/sandbox/tests_scope.rs and tests_hosted.rs do (copy their builders for team scope, unconfirmed and confirmed kickoff scope, and a hosted session), reads the allow and ask arrays of the resulting JSON, and takes the knowledge subcommand names from the clap definition of the loom knowledge command (clap::CommandFactory on the CLI root, crate::cli::Cli::command(), then the knowledge subcommand's get_subcommands names; never call build() on it, which would add the help pseudo-subcommand). It also calls super::permissions::knowledge_asks(cmd: &clap::Command) -> Vec<String>, which the implementation adds (a missing function is a red build at freeze).
        The contracts are red at freeze: no surface says "share a design decision" in the positive form, the brief has no "Finding out how the code works" section, "Bash(loom knowledge *)" is still an ask, and knowledge_asks does not exist (a build failure counts as red).
      files:
        - "loom/src/planning/guidance/**"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
        - "loom/src/plan_session/sandbox/**"
        - "loom/tests/plan_redesign_contracts.rs"
        - "plan-plugin/skills/plan/SKILL.md"
        - "skills/loom-plan-writer/**"
        - "skills/loom-orchestration/SKILL.md"
        - "CLAUDE.md.template"
        - "agents/loom-lead-engineer.md"
        - "agents/loom-advisor.md"
        - "README.md"
        - "doc/product/feat-planner/section_09.md"
        - "doc/product/feat-planner/section_12.md"
      before_stage:
        - command: "rg -qF 'CLAUDE_MD_TEMPLATE_MAX_BYTES: usize = 20_301' loom/src/orchestrator/signals/tests_size.rs && rg -qF 'ORCHESTRATION_SKILL_MAX_BYTES: usize = 25_269' loom/src/orchestrator/signals/tests_size.rs"
          description: "the two byte caps are the ones this stage's contract and byte budget were written against; another plan changed one otherwise (see Relation to other plans)"
      artifacts:
        - "agents/loom-lead-engineer.md"
        - "agents/loom-advisor.md"
        - "skills/loom-plan-writer/references/parallelization.md"
        - "loom/src/plan_session/sandbox/permissions.rs"
      after_stage:
        - command: "rg -qF 'CLAUDE_MD_TEMPLATE_MAX_BYTES: usize = 20_301' loom/src/orchestrator/signals/tests_size.rs && rg -qF 'ORCHESTRATION_SKILL_MAX_BYTES: usize = 25_269' loom/src/orchestrator/signals/tests_size.rs && test \"$(wc -c < CLAUDE.md.template)\" -le 20301 && test \"$(wc -c < skills/loom-orchestration/SKILL.md)\" -le 25269"
          description: "neither byte cap rose and both files fit under them"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib assets::"
          timeout_secs: 1200
        - "rg -qF 'Finding out how the code works' doc/product/feat-planner/section_09.md"
        - "rg -qF 'Bash(loom knowledge context *)' doc/product/feat-planner/section_12.md"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test token_optimization_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_redesign_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "web/node_modules/.bin/markdownlint-cli2 loom/src/planning/guidance/text/common_brief.md plan-plugin/skills/plan/SKILL.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/parallelization.md skills/loom-orchestration/SKILL.md agents/loom-lead-engineer.md agents/loom-advisor.md README.md doc/product/feat-planner/section_09.md doc/product/feat-planner/section_12.md"
      wiring:
        - source: "loom/src/planning/guidance/text/common_brief.md"
          pattern: "loom knowledge context --query"
          literal: true
          description: "the session brief tells a planning session to pull knowledge by question"
        - source: "agents/loom-lead-engineer.md"
          pattern: "never sweep the codebase yourself"
          literal: true
          description: "the lead's agent file forbids sweeping the codebase"
        - source: "loom/src/plan_session/sandbox/permissions.rs"
          pattern: "loom knowledge context"
          literal: true
          description: "the permission rules name loom knowledge context"
      contracts:
        - id: the-lead-rule-agrees-on-every-surface
          file: loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
          test: orchestrator::signals::delegation_doctrine_contract_tests::the_lead_rule_agrees_on_every_surface
          scenario: "after collapsing whitespace, each of CLAUDE.md.template, skills/loom-orchestration/SKILL.md, skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/authoring-detail.md, agents/loom-lead-engineer.md and README.md contains 'share a design decision', none of the six contains 'design and integration need one owner', 'one design and integration owner' or 'needing one design owner', and in each of the six at least one occurrence of 'share a design decision' has none of the words not, never, no or don't in the 40 characters before it"
          rejects: "a lead rule rewritten in the agent file alone, leaving the template row, the orchestration skill, the plan-writer skill, its authoring reference or the README with the older conditions, or a surface that gains the phrase only in a negated or not-for clause"
        - id: a-lead-delegates-its-reading
          file: loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
          test: orchestrator::signals::delegation_doctrine_contract_tests::a_lead_delegates_its_reading
          scenario: "after collapsing whitespace, agents/loom-lead-engineer.md contains 'never sweep the codebase yourself', 'loom knowledge context --query', '`Explore`' and 'still delegates it to one typed member'; the line of agents/loom-advisor.md that starts '- Spawn only `Explore`' contains 'effort: high'; the coordinator preamble block of skills/loom-orchestration/SKILL.md contains 'Explore' and its line 'COORDINATOR ROLE - YOU ARE A SUBAGENT COORDINATING WORKERS (ONE LEVEL ONLY):', and every occurrence in that block of 'loom-software-developer', 'loom-software-engineer', 'loom-senior-software-engineer' or 'loom-lead-engineer' is followed, after optional spaces, by '='; skills/loom-plan-writer/references/parallelization.md contains 'waves of at most three'"
          rejects: "a lead file that still only suggests sending Explore members and lets the lead read the sub-system itself, an advisor that spawns Explore without an effort, a coordinator preamble that names only the developer and engineer tiers or names an agent type bare so that loom usage takes every coordinator for that type, or a territory rule that still lets more than three workers run at once"
        - id: byte-caps-hold
          file: loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
          test: orchestrator::signals::delegation_doctrine_contract_tests::byte_caps_hold
          scenario: "CLAUDE.md.template is at most 20301 bytes and contains, after collapsing whitespace, 'never sweeps the codebase itself'; skills/loom-orchestration/SKILL.md is at most 25269 bytes and contains 'share a design decision'"
          rejects: "a change that fits the new rules by raising a byte cap, or that keeps the caps by leaving the no-sweep rule out of the template"
        - id: the-session-brief-delegates-exploration
          file: loom/src/planning/guidance/exploration_contract_tests.rs
          test: planning::guidance::exploration_contract_tests::the_session_brief_delegates_exploration
          scenario: "the rendered common brief holds the heading line '## Finding out how the code works' after '## Questions and background work' and before '## The documents are the truth'; the text from that heading to the next line starting '## ' contains, after collapsing whitespace, 'loom knowledge context --query', 'loom map', '`Explore`', 'model: haiku', 'model: sonnet', 'effort: high' and 'Never sweep the codebase yourself'"
          rejects: "a rule added to the text file under a heading the renderer drops or reorders, or a section that tells the session to delegate without naming the two commands that pick targets or the model to pass"
        - id: the-plan-writer-states-the-same-rule
          file: loom/src/planning/guidance/exploration_contract_tests.rs
          test: planning::guidance::exploration_contract_tests::the_plan_writer_states_the_same_rule
          scenario: "the text of skills/loom-plan-writer/SKILL.md from the line '### Explore first' to the next line starting '### ' contains, after collapsing whitespace, 'loom knowledge context --query', 'loom map', 'model: haiku', 'effort: high' and 'never sweeps the codebase itself'; Section 1 of that skill contains 'counts as the read' and does not contain 'read the complete relevant behavior'; the plugin entry skills/plan/SKILL.md contains 'Finding out how the code works'"
          rejects: "a plan-writer skill that still tells the planner to read the complete relevant behavior itself, or a plan step skill that never points at the brief's rule"
        - id: knowledge-context-needs-no-prompt-in-any-authoring-scope
          file: loom/src/plan_session/sandbox/knowledge_context_contract_tests.rs
          test: plan_session::sandbox::knowledge_context_contract_tests::knowledge_context_needs_no_prompt_in_any_authoring_scope
          scenario: "for team scope, unconfirmed kickoff scope, confirmed kickoff scope and a hosted session, the built permissions hold 'Bash(loom knowledge context *)' in allow and do not hold 'Bash(loom knowledge *)' in ask, and no ask rule prefix-matches the command 'loom knowledge context --query q' (for each ask rule starting 'Bash(loom knowledge', strip 'Bash(' and the closing ')' and one trailing '*', and assert the command does not start with the rest)"
          rejects: "an allow rule added beside the broad ask, or a per-subcommand ask generated for context itself or for a name that is a prefix of context, either of which keeps the prompt because an ask outranks an allow"
        - id: every-other-knowledge-subcommand-still-asks
          file: loom/src/plan_session/sandbox/knowledge_context_contract_tests.rs
          test: plan_session::sandbox::knowledge_context_contract_tests::every_other_knowledge_subcommand_still_asks
          scenario: "for the same four scopes, and for every subcommand name the loom knowledge clap command defines other than context, ask holds 'Bash(loom knowledge <name>*)'; the list of names is read from the clap definition and holds at least update, replace-section and sync; every knowledge subcommand's get_all_aliases() is empty, and the root clap command has no argument with is_global_set()"
          rejects: "a narrowing that removes the broad ask and lists only the writer subcommands its author remembered, so a knowledge write runs without a prompt in a team, kickoff or hosted session, or a later alias or global flag that lets a writer be spelled past its ask unnoticed"
        - id: a-later-knowledge-subcommand-asks-without-an-edit
          file: loom/src/plan_session/sandbox/knowledge_context_contract_tests.rs
          test: plan_session::sandbox::knowledge_context_contract_tests::a_later_knowledge_subcommand_asks_without_an_edit
          scenario: "knowledge_asks(&clap::Command::new(\"knowledge\").subcommand(clap::Command::new(\"context\")).subcommand(clap::Command::new(\"future-sub\"))) returns exactly [\"Bash(loom knowledge future-sub*)\"]"
          rejects: "asks built from a hard-coded list of today's subcommands, which passes every check that reads the same clap tree as production and leaves a subcommand added later without a prompt"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites, reviews the three stages, and proves from the built binary and a rendered dashboard that a lead's team shows under it, loom plan refs answers, and the guidance texts agree."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-security-audit", "loom-frontend-design"]
      working_dir: "."
      dependencies: ["agent-tree", "delegation-doctrine"]
      description: |
        Final verification of the plan (doc/plans/IN_PROGRESS-PLAN-delegation-doctrine-and-agent-tree.md). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan's Findings and Decisions sections by line range, the three common.md files under doc/plans/briefs/delegation-doctrine-and-agent-tree/, loom memory show --all, doc/loom/knowledge/INDEX.md and only the sections it points to for token accounting, the planner and the subagent hierarchy.
        FIRST: cd web && bun run build, so web/dist matches the merged sources; rebuild again (cd web && bun run build) after every later change under web/ that is not a test or markdown file, and run cargo build --manifest-path loom/Cargo.toml after the last web build, because the binary embeds web/dist: loom/tests/web_bundle_fresh.rs fails the full suite when web/dist/.source-hash does not match the web inputs, and an untracked, non-ignored file left under web/ changes that hash. Then the LOGIC PROBE: one loom-logic-prober over the plan's changed files in loom/src/tokens, loom/src/commands/usage, loom/src/planning/refs.rs with loom/src/commands/plan/refs.rs, and loom/src/plan_session/sandbox/permissions.rs (review-loop step 0), given the INVARIANTS lines of the three stages, its Probe Report pasted into the reviewer covering those files; then run loom check integration-verify once. Zero tolerance; nothing is pre-existing.
        NOT RUN HERE, by decision: CI's browser regression scripts (cd web && bun run test:browser, which needs Chrome) and scripts/hosted-journeys.sh. CI runs both on the pushed branch; say in memory that they were left to CI.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: security (the sidecar parent id from an untrusted file, loom plan refs path handling and terminal output, the per-subcommand knowledge asks, and the new allows grant only loom plan refs, which reads files, and loom knowledge context, which writes a derived cache and telemetry under .loom and never the knowledge tree), architecture (one sidecar reader with no copy left under commands/usage; refs reads Project only; the lead rule and the planner rule each read as one rule across their surfaces), test coverage, and UI (the member lanes and the pill). Fix every finding with an engineer agent of the tier that wrote the piece; every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. Keep the design language the stages used (web/src/plan/ui/DESIGN.md for the planner; the existing token lanes for the dashboard).
        FUNCTIONAL (from this session's shell, after the last web build and the cargo build that follows it):
        - Agent tree: build a scratch Claude project under $LOOM_SCRATCH_DIR with one session, a lead and two members with sidecars (the layout of loom/tests/agent_tree_contracts.rs). Run loom/target/debug/loom usage against it with and without --json, pointed at the scratch tree with --claude-root <scratch projects root> and --project <scratch project dir> (or with HOME and LOOM_HOME redirected as the contract's run_usage does), and confirm the Teams rows and the "<n> members" lines; run loom/target/debug/loom subagents list --dir <its subagents directory> and confirm the PARENT column. The dashboard lanes: scripts/smoke-web-dashboard.sh <binary> is a curl and jq check of loom status --web from an empty workspace, so it shows that the server answers and never that a member lane renders; run it if this sandbox allows a loopback bind (the plan's sandbox sets allow_local_binding false, so expect a refusal) and record the outcome. The rendered proof of the lanes is web/src/components/stage-token-tree.contracts.test.tsx in the full vitest run; do not claim a rendered check that did not happen.
        - Doctrine: confirm with rg that 'share a design decision' appears on each surface common.md lists, that wc -c of CLAUDE.md.template and skills/loom-orchestration/SKILL.md is at or under 20301 and 25269, and read the rendered brief section once as a planning session would.
        - Planner chat: run loom/target/debug/loom plan refs doc/product/feat-planner/section_09.md, with --json, and on one heading of it, and open two of the listed dependents; run it with #nope and confirm exit 2. The pill on a real page: scripts/plan-screens.sh --worktree-doc loom/target/debug/loom "$LOOM_SCRATCH_DIR/screens" /f/feat-planner/product/section_08 (read the script's header for the route form; it needs a loopback bind and an installed Playwright browser, and downloads nothing), then confirm the section, which has open items, shows 'Address all open items in this section' first among the suggested prompts. Run scripts/plan-journeys.sh without --strict and report which journeys print PENDING. If this sandbox refuses the loopback bind or has no browser, record that with loom memory note and rely on the pill contracts and the composer.tsx wiring entry; never report the rendered check as done.
        README: confirm the loom usage section describes the Teams block and that parent_model compares a member with the agent that spawned it, and the loom subagents list text names the PARENT column; write both if they are missing (README.md is in this stage's files).
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>". The plan already knows of these: patterns/subagent-hierarchy.md and architecture/token-accounting-and-receipts.md describe subagents without a parent; architecture/usage-evidence.md gives CHECKPOINT_VERSION as 4 (it is 6 before this plan and 7 after); architecture/planning-session-sandbox.md says the team scope asks on KNOWLEDGE_BASH; CONTRIBUTING.md gives the template cap as 20,480 (it is 20,301); doc/product/feat-planner/section_04.md says the subagent tool takes no effort parameter (it does; record this one as a concern, the file belongs to no stage of this plan).
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml && loom/target/debug/loom --version"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/planner-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST="$d" node scripts/bundle-check.mjs && diff -r -x .source-hash "$d" dist'
          timeout_secs: 900
        - "git ls-files '*.md' | rg -v '^doc/plans/' | rg -v '^loom/tests/fixtures/' | xargs web/node_modules/.bin/markdownlint-cli2"
        - "rg -qF 'PARENT' README.md"
      wiring_tests:
        - name: "loom plan refs is registered"
          command: "loom/target/debug/loom plan --help"
          success_criteria:
            exit_code: 0
            stdout_contains: ["refs"]
      files:
        - "web/dist/**"
        - "loom/**"
        - "web/src/**"
        - "plan-plugin/**"
        - "skills/**"
        - "agents/**"
        - "CLAUDE.md.template"
        - "doc/product/feat-planner/**"
        - "README.md"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records the agent tree, the delegation rules for planners and leads, the knowledge-context permission change and the planner chat changes in the knowledge base, and corrects the sections this plan made stale."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; lean on them and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Findings and Decisions sections and the knowledge sections they touch: patterns/subagent-hierarchy.md (the capability facts, the model playbook and the lead rule), architecture/token-accounting-and-receipts.md and architecture/usage-evidence.md (the sidecar reader, the parent, teams and parent_model), architecture/status-data-model.md and architecture/web-dashboard.md (the AgentFlow parent and the lanes), architecture/planning-session-sandbox.md (the knowledge asks), architecture/planner-web-shell.md and architecture/planning-session-bridge.md (the chat ending and the prompts), the planning document model topic (add loom plan refs beside loom plan check), patterns/doctrine-cross-surface.md (the new contract tests and the surfaces they pin) and concerns/planner-follow-ups-followups.md.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated. Every knowledge file except the mistakes files states how the tree works now, with no history.
        Then curate mistakes (prevention rules), patterns, decisions and conventions via loom knowledge update. Record as concerns, each with the condition that would justify it: planning sessions have no spawn ledger and their tokens are absent from the statistics totals; the statistics view has no agent-type or depth dimension; the terminal ledger lists agents flat; spawn_join still pairs spawns to starts without the caller; the planner bridge keeps its own sidecar reader (read_agent_meta in plan_session/bridge/agents.rs) and plan_server/chat/background/groups.rs a bounded meta reader beside the shared one; the live flow reads every subagent's sidecar on every scan pass; a quoted or double-spaced loom knowledge subcommand reaches the permission classifier where the broad ask caught it; the web lanes count a lead's direct members while loom usage counts indirect ones too; PLAN-solo-multi-chat must keep ContextPrompts mounted in the room's new-chat view; the live flow's checkpoint version bump drops the totals of transcripts deleted before the upgrade; commands/pressure.md still explores with an agent team; the declined bridge refusal of the loom-done fence and the left-out Covers/Implements agreement check of the chat-guidance decisions. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link.
        Update README sections for changed behaviour if integration-verify left a gap; if nothing user-facing changed elsewhere, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-08: Claude fable, Codex gpt-6.2-astra; 1 round, review addressed

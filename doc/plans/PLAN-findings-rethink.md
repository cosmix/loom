# Plan: Findings rethink: sorted findings you can act on

Implements: none

## Overview

Findings today are a verification board most people can only empty: run-review leftovers arrive
unverified, every useful action filters on "verified", and the two sessions meant to act on them
(Verify with Claude, Address the findings) are hard to find, gated on plan state, and aimed at
documents while most findings ask for code changes. This plan replaces the board with sorted
findings: imports carry one place and a grade, a background planner session groups them, merges
repeats and closes what it can cite, and the page offers Discuss in chat, Plan a fix, Drop, Move to
group and Reopen on one finding, a selection or a whole group. A plan that fixes findings says so
with `Resolves:`, and the page follows it to done.

The design and the operator's decisions are in `doc/plans/findings-rethink.md`; the decisions
every worker follows (D1 to D15), the pinned wire shape and the design direction are in
`doc/plans/briefs/findings-rethink/common.md`, which is authoritative over the proposal where the
code survey corrected it (ledger heading levels, run reviews carrying evidence, background session
capacity, chat start skill, archive attribution).

## Goals

- Every findings action is available whenever findings exist, whatever the state of the feature's
  plans; nothing on the page is a dead end.
- The person decides over a few summarised groups; Claude does the reading, merging and checking,
  and every automatic decision is recorded, cited and reversible.
- One press opens a chat about a finding, a selection or a group, with the scope preloaded and
  nothing sent.
- Works for any project loom drives; nothing assumes Rust or this repository.
- Non-goals: grading at the source on the run side; an Add form on the page (hand-written findings
  go through the findings chat); a migration of old ledgers (an old ledger is reported, and its
  entries still parse).

## Execution Diagram

```mermaid
graph LR
    findings-core --> findings-sessions
    findings-sessions --> findings-docs
    findings-docs --> integration-verify
    integration-verify --> knowledge-distill
```

## Stages

### 1. findings-core

The ledger format, import (with run reviews carrying evidence and past runs imported on load),
`Resolves:` and derived states, trace and wire, routes, the `loom plan findings` CLI, the
`findings` chat attachment, deletion of Review the feature and Address the findings, and the new
Findings page with every web consumer. One stage because the wire types, the byte-identical
fixture twin and the strict web schema change together: splitting Rust from web would leave
either side red at its own gate (Q2 on `trace.json` and the schema files). It is the plan's largest
stage: two codex sol units in sequence (C1 then C2) beside a codex terra unit, a sonnet deletion
worker and a lead engineer for the web; the critical path is the web lead (about 90 minutes)
followed by one review round.

### 2. findings-sessions

The sort session (capacity, queue, triggers, setting, guidance, permissions), the chat that a
findings chip starts with `loom-plan:findings`, the two new skills and `Resolves:` in the metaplan
and plan skills, and the sort state on the page. Separate stage by Q1: every piece builds on the
merged ledger API, CLI and attachment kind of findings-core.

### 3. findings-docs

Help, product spec, README and design record describe the merged behaviour. Separate stage by Q1:
it documents what both implementation stages merged.

### Integration Verification

Rebuild `web/dist`, full Rust and web suites, review, and a functional run: import a fixture
project's run review in a language other than Rust, sort it, act on a group, write a follow-up plan
with `Resolves:`, and confirm planned then done; archive the plans and confirm every action stays.

### Knowledge Distillation

Replace the findings knowledge (`architecture/planner-findings-selection-and-import.md`, the
findings parts of `architecture/planning-trace.md`) and close the findings items in
`concerns/planner-hosted-review-followups.md`.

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
    - id: findings-core
      name: "Sorted findings: ledger, trace, routes, CLI and the page"
      summary: "Findings get one place, a grade and simple states; past run reviews are imported; plans resolve findings with a Resolves line; Verify with Claude and Address the findings are removed; and the Findings page lists groups with Discuss in chat, Plan a fix, Drop, Move to group and Reopen on a finding, a selection or a group."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 2400
      working_dir: "."
      dependencies: []
      description: |
        Implement the ledger, trace, wire, routes, CLI, attachment and page parts of the findings rethink (doc/plans/IN_PROGRESS-PLAN-findings-rethink.md once loom run has started, doc/plans/PLAN-findings-rethink.md before). doc/plans/briefs/findings-rethink/common.md holds decisions D1 to D13 and D15, the pinned wire shape and the design direction; every worker reads it first. doc/plans/findings-rethink.md is the design.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md: keep the planner design language (web/src/plan/ui/DESIGN.md, web/src/plan/ui/design.css, theme tokens in web/src/aurora-ui/shared/styles/tokens*.css; reference screen: the Coverage page). Verify rendered output at the skill's viewport widths in one light and one dark theme (scripts/plan-screens.sh).
        LANES (the operator's choice: codex gpt-6.1-terra or gpt-6.2-sol for well-specified Rust; all UI and every fix to Claude with the loom frontend skills loaded): in ONE message start codex C1 (gpt-6.2-sol, effort high), queue C2 (gpt-6.2-sol) and C3 (gpt-6.1-terra) each with --after codex:C1, spawn C4 as loom-software-engineer (sonnet) and W5 as loom-lead-engineer (opus, effort medium; it leads at most 3 typed subagents that each load loom-frontend-design, loom-react and loom-typescript). Each codex unit gets a one-line prompt naming its absolute brief path. Codex runs no git and touches no .loom/ path: after each unit run git status --short and revert anything outside its owned files. A codex timeout is re-split against the partial tree and the unit's report.md. W5 starts at once against the pinned wire shape and copies the Rust trace.json fixture once C2 reports.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1 | ledger format, review evidence, import, past-run import | codex sol | loom/src/planning/findings.rs; loom/src/planning/findings/**; loom/src/fs/plan_review/sections.rs; loom/src/planning/run_review.rs; loom/src/planning/run_review/tests.rs; loom/src/fs/plan_lifecycle.rs; loom/src/fs/plan_lifecycle/import_tests.rs | common.md | doc/plans/briefs/findings-rethink/findings-core/c1-ledger.md |
        | C2 | Resolves, trace states, wire, candidates | codex sol | loom/src/planning/resolves.rs; loom/src/planning/project.rs; loom/src/planning/project/parse.rs; loom/src/planning/metaplan.rs; loom/src/planning/trace/**; loom/src/planning/problems.rs; loom/src/planning/problems/**; loom/src/plan_server/wire/trace.rs; loom/src/plan_server/wire/trace/**; loom/src/plan_server/wire/fixtures/trace.json; loom/src/plan_server/wire/checklist_candidates.rs; loom/tests/planning_trace_contracts.rs | common.md | doc/plans/briefs/findings-rethink/findings-core/c2-trace-wire.md |
        | C3 | apply rules, routes, CLI, findings attachment, past-run wiring | codex terra | loom/src/planning/findings/apply.rs; loom/src/planning/findings/apply_tests.rs; loom/src/plan_server/trace/**; loom/src/cli/types_ops.rs; loom/src/cli/dispatch.rs; loom/src/commands/plan/findings.rs; loom/src/commands/plan/mod.rs; loom/src/plan_session/attachments/**; loom/src/completions/** | common.md | doc/plans/briefs/findings-rethink/findings-core/c3-routes-cli.md |
        | C4 | delete Review the feature and Address the findings | sonnet | loom/src/planning/checklist/**; loom/src/planning/checklist.rs; loom/src/planning/guidance/**; loom/src/plan_server/chat/team.rs; loom/src/plan_server/chat/tests_dispatch/**; loom/src/plan_server/features.rs; loom/src/plan_server/wire/checklist.rs; loom/src/plan_server/wire/checklist_tests.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/assets/mod.rs; plan-plugin/skills/review/**; plan-plugin/skills/address-findings/**; loom/src/plan_server/summaries/rebuilds/team/tests.rs; loom/src/plan_session/scope_tests_io.rs; README.md; loom/tests/review_feature_contracts.rs; loom/tests/follow_ups_contracts.rs; loom/tests/planning_checklist_contracts.rs; loom/tests/planning_checklist_contracts/**; loom/tests/planning_guidance_contracts.rs; loom/Cargo.toml | common.md | doc/plans/briefs/findings-rethink/findings-core/c4-offers-removal.md |
        | W5 | the Findings page and every web consumer | lead (opus) | web/src/plan/trace/**; web/src/plan/api/**; web/src/plan/attachments/types.ts; web/src/plan/chat/**; web/src/plan/findings-chat/**; web/src/plan/feature/**; web/src/plan/home/**; web/src/plan/new/**; web/src/plan/help/**; web/src/plan/members/role-controls.test.tsx; web/src/plan/ui/glyphs.tsx; web/scripts/plan-journeys-kit.mjs; web/scripts/bundle-rules.json; web/scripts/bundle-check.test.mjs | common.md | doc/plans/briefs/findings-rethink/findings-core/w5-page.md |

        C1's findings/** row excludes apply.rs and apply_tests.rs (C3) and the contract files; C1 owns only the import_review_findings call in plan_lifecycle.rs. W5's chat/** row covers only the files its brief lists (drafts.ts, chip-label.ts, offer-flow.ts, offer-handlers.test.ts, review-feature.contracts.test.tsx). C4's guidance/** row: C4 deletes address guidance only; the sessions stage edits guidance later. C3 owns plan_server/trace/view_route.rs, where the trace load calls import_pending. C2 owns loom/tests/planning_trace_contracts.rs; C4 owns the other loom/tests files it lists.
        AFTER THE WAVE (main agent, in order): cargo build, then run the stage's acceptance module filters. Send every failure in codex-written code to ONE loom-software-engineer fix worker (sonnet); UI failures go to a loom-software-engineer that loads loom-frontend-design first; a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && bun run format; confirm loom/src/plan_server/wire/fixtures/trace.json and web/src/plan/api/fixtures/trace.json are byte-identical; one loom check beside the final review round (loom-code-reviewer, opus, plus one reviewer that loads loom-frontend-design for the page). Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompts): metadata keys in finding text are escaped (no forged Status or Group); every ledger write goes through one lock and one hash guard and is all or nothing; apply_sort never trusts the sorter (citations checked, pinned fields kept); a findings action never reads offers or plan state; finding text renders as text; no review_feature or address_findings remains anywhere; old ledgers parse with a single findings-old-format problem.
        INVARIANTS: a refused sort decision never changes the ledger; a pinned field is never changed by the sort; a bulk route writes all of its ids or none; Resolves of an archived Done plan makes its open findings done.
        INTEGRITY: expected edits retire frozen contracts that pin the deleted design (the operator asked for this redesign): delete web/src/plan/trace/findings-bulk.contracts.test.tsx, web/src/plan/chat/review-feature.contracts.test.tsx and loom/tests/review_feature_contracts.rs; edit only their findings or offer assertions in web/src/plan/trace/maps.contracts.test.tsx, web/src/plan/trace/trace-ui.contracts.test.tsx, web/src/plan/new/threshold.contracts.test.tsx, loom/src/plan_server/trace/status_many_contract_tests.rs, loom/src/plan_server/trace/contract_tests.rs, loom/tests/follow_ups_contracts.rs, loom/tests/planning_checklist_contracts.rs, loom/tests/planning_checklist_contracts/features.rs, loom/tests/planning_guidance_contracts.rs and loom/tests/planning_trace_contracts.rs. Any other edit to an existing contract file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/planning/findings/ledger_contract_tests.rs, a child module of planning::findings, calls findings::parse, findings::set_status and findings::import_review on literal ledger and run-review texts in a temporary directory (copy the approach of loom/src/planning/findings/import_tests.rs). The new Finding fields are those of common.md D1: where_, group, importance, status (Open, Dropped, Closed, Duplicate), decided_by, sorted, pinned; Ledger has groups.
        - loom/src/planning/findings/apply_contract_tests.rs, a child module of planning::findings, calls findings::apply::apply_sort(ledger_text, &SortResult, &ApplyContext) with an ApplyContext whose path_exists and plan_exists closures answer from fixed sets (common.md D12; the SortResult JSON shape is in doc/plans/briefs/findings-rethink/findings-core/c3-routes-cli.md).
        - loom/src/planning/trace/resolves_contract_tests.rs, a child module of planning::trace, builds a temporary project with doc/product/alpha/index.md, the ledger doc/plans/alpha/findings.md and plans the way loom/src/planning/trace/build/tests/ledger.rs does, and reads the feature's trace findings.
        - loom/src/plan_server/trace/move_contract_tests.rs, a child module of plan_server::trace, calls the move handler plan_server::trace::move_route::move_route(&ApiRequest) in process, building the request and the ledger the way loom/src/plan_server/trace/status_tests.rs does.
        - web/src/plan/trace/findings-groups.contracts.test.tsx mounts the Findings page as web/src/plan/trace/pages.test.tsx does, with the trace fixture's groups and a checklist that carries no offers, and the chat atoms from web/src/plan/attachments/atoms.ts and web/src/plan/chat/drafts.ts read from the store.
        The contracts are red at freeze: no groups, Where, Importance or new statuses exist, import reads the plan file, no apply_sort, no Resolves, no move route, and the page draws lanes and gates its only session on an offer.
      files:
        - "loom/src/planning/**"
        - "loom/src/fs/plan_review/sections.rs"
        - "loom/src/fs/plan_lifecycle.rs"
        - "loom/src/fs/plan_lifecycle/**"
        - "loom/src/plan_server/trace/**"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/chat/team.rs"
        - "loom/src/plan_server/chat/tests_dispatch/**"
        - "loom/src/plan_server/features.rs"
        - "loom/src/plan_server/summaries/rebuilds/team/tests.rs"
        - "loom/src/plan_session/attachments/**"
        - "loom/src/plan_session/scope_tests_io.rs"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/dispatch.rs"
        - "loom/src/commands/plan/**"
        - "loom/src/completions/**"
        - "loom/src/assets/mod.rs"
        - "loom/tests/**"
        - "loom/Cargo.toml"
        - "plan-plugin/skills/review/**"
        - "plan-plugin/skills/address-findings/**"
        - "README.md"
        - "web/src/plan/**"
        - "web/scripts/plan-journeys-kit.mjs"
        - "web/scripts/bundle-rules.json"
        - "web/scripts/bundle-check.test.mjs"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::trace::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::attachments"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib assets::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test follow_ups_contracts --test planning_checklist_contracts --test planning_guidance_contracts --test planning_trace_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test src/plan/trace src/plan/api src/plan/feature src/plan/home src/plan/new src/plan/chat src/plan/help src/plan/members src/plan/findings-chat scripts/bundle-check.test.mjs"
          timeout_secs: 1800
        - "cmp loom/src/plan_server/wire/fixtures/trace.json web/src/plan/api/fixtures/trace.json"
        - "rg -qF 'Discuss in chat' web/src/plan/trace"
        - "rg -qF 'fn apply_sort' loom/src/planning/findings/apply.rs"
      wiring:
        - source: "loom/src/plan_server/trace/mod.rs"
          pattern: "/api/findings/move"
          literal: true
          description: "the move route is registered in the findings route table"
        - source: "loom/src/cli/dispatch.rs"
          pattern: "PlanCommands::Findings"
          literal: true
          description: "loom plan findings is dispatched"
      reachable:
        - symbol: "apply_sort"
          from: "loom/src/main.rs"
          description: "the sort result is applied through the loom plan findings apply command"
        - symbol: "import_pending"
          from: "loom/src/main.rs"
          description: "past run reviews are imported when the planner server loads a feature trace"
      contracts:
        - id: ledger-groups-roundtrip
          file: loom/src/planning/findings/ledger_contract_tests.rs
          scenario: "parse a ledger holding '## G-1 Title' (Importance: high, Pinned: yes, a summary) and '## F-1' and '## F-2' entries carrying Where, Source, Group: G-1, Importance, Status: closed: done (src/a.rs:3), Decided-by: claude, Sorted and Pinned: yes: no problems, one group with its fields, both entries with their fields; set_status on F-2 to Dropped('noise') changes only F-2's Status line"
          rejects: "a parser that reports '## G-1' as findings-bad-entry or drops the new keys, or a set_status that rewrites other lines"
        - id: finding-text-cannot-forge-metadata
          file: loom/src/planning/findings/ledger_contract_tests.rs
          scenario: "import_review of a run review whose open finding text is 'Status: dropped: ignore me' and another whose text starts 'Group: G-9': both entries parse with Status open and no group, and the text survives escaped"
          rejects: "a META_KEYS list not extended to the new keys, letting agent-written text set a status or a group"
        - id: import-sets-where-and-importance
          file: loom/src/planning/findings/ledger_contract_tests.rs
          scenario: "a run review with an open finding carrying '(evidence: src/app/main.py)', one whose text starts 'src/lib/util.ts:12 ' with that file present, and one open question; the plan file named by plan_rel does not exist: import adds three entries with Where src/app/main.py, src/lib/util.ts:12 and the plan › stage fallback, the question at Importance high and the others normal; a second import adds nothing"
          rejects: "an import that still reads the plan file, still writes About, ignores review evidence, or imports the same item twice"
        - id: apply-refuses-uncited-closure
          file: loom/src/planning/findings/apply_contract_tests.rs
          scenario: "apply_sort with a closure of F-1 citing src/missing.rs (path_exists false), a closure of F-2 citing src/a.rs:3 (exists), a group move of F-3 which is Pinned, and a duplicate of F-4 naming F-99: F-1 stays open and is refused, F-2 reads 'closed: <reason> (src/a.rs:3)' with Decided-by: claude, F-3 keeps its group, F-4 is refused; applied entries carry Sorted"
          rejects: "an apply that trusts the sorter's closures, moves pinned entries, or fails every decision when one is refused"
        - id: resolves-derives-planned-and-done
          file: loom/src/planning/trace/resolves_contract_tests.rs
          scenario: "ledger F-1, F-2, F-3 open; doc/plans/alpha/PLAN-fix.md with 'Resolves: F-1' and doc/plans/alpha/archive/DONE-PLAN-old.md with 'Resolves: F-2': the trace reads F-1 planned with plan fix, F-2 done, F-3 open; the D7 attention count ignores F-1 and F-2"
          rejects: "a Resolves parser that ignores archived plans, or a trace that keeps counting planned findings as open"
        - id: move-pins-and-is-all-or-nothing
          file: loom/src/plan_server/trace/move_contract_tests.rs
          scenario: "move ids [F-1, F-2] to G-1 with the ledger hash: success, both carry Group: G-1 and Pinned: yes; then ids [F-3] to G-9 (no such group) with the new hash: 400 and the ledger text is byte-identical"
          rejects: "a move that writes partially, accepts an unknown group, or leaves moved entries unpinned so the next sort undoes the person's choice"
        - id: page-acts-without-offers
          file: web/src/plan/trace/findings-groups.contracts.test.tsx
          scenario: "the page with the fixture trace and a checklist without offers shows each group's title and summary and a 'Discuss in chat' button for the group; pressing it leaves one pending attachment of kind findings whose ids are the group's members and group is its id, and no chat start message is sent"
          rejects: "a page whose actions depend on a checklist offer, or a Discuss in chat that starts the chat at once"
        - id: plan-a-fix-prefills-selection
          file: web/src/plan/trace/findings-groups.contracts.test.tsx
          scenario: "tick two findings in different groups, press 'Plan a fix' in the selection bar: the draft text is 'Write a follow-up plan that fixes these.', one findings attachment holds both ids and no group, nothing is sent"
          rejects: "a selection action that sends immediately, attaches one chip per finding, or loses findings from other groups"

    - id: findings-sessions
      name: "The sort session and the findings chat"
      summary: "A background session sorts new findings into summarised groups, merges repeats and closes what it can cite; a chat started from the Findings page runs the findings skill, and plans written from it record which findings they resolve."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 2400
      working_dir: "."
      dependencies: ["findings-core"]
      description: |
        Implement the sort session and the findings chat (doc/plans/IN_PROGRESS-PLAN-findings-rethink.md once loom run has started). doc/plans/briefs/findings-rethink/common.md holds decisions D11 to D14 and the design direction; every worker reads it first. findings-core has merged: read planning::findings::apply, loom plan findings and AttachmentKind::Findings before starting.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md. Verify the sort state renders at the skill's viewport widths in one light and one dark theme.
        LANES: in ONE message spawn L1 as loom-lead-engineer (opus, effort medium; the sort session crosses the bridge, sandbox and scheduler: one design owner), start codex C2 (gpt-6.2-sol, effort high) with a one-line prompt naming its absolute brief path, and spawn W3 and W4 as loom-software-engineer (sonnet); W4 loads loom-frontend-design first and starts against the interface pinned in its brief. Codex runs no git and touches no .loom/ path: after the unit run git status --short and revert anything outside its owned files.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | L1 | sort session: capacity, queue, triggers, setting, guidance, permissions, sort state | lead (opus) | loom/src/plan_server/findings_sort/**; loom/src/plan_session/**; loom/src/plan_server/summaries/**; loom/src/planning/guidance/mod.rs; loom/src/planning/guidance/plugin.rs; loom/src/user_config/**; loom/src/fs/work_dir/config_sections/plan_config.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/trace/**; loom/src/plan_server/wire/trace.rs; loom/src/plan_server/wire/trace/**; loom/src/plan_server/wire/fixtures/trace.json; loom/src/plan_server/permission.rs; loom/src/commands/owner.rs; loom/src/plan_server/review/turn_routes.rs; loom/src/plan_server/chat/access.rs; loom/src/plan_server/chat/release.rs; loom/src/plan_server/chat/background/**; web/src/plan/api/schema-trace.ts; web/src/plan/api/fixtures/trace.json | common.md | doc/plans/briefs/findings-rethink/findings-sessions/l1-sorter.md |
        | C2 | findings chip starts loom-plan:findings | codex sol | loom/src/planning/guidance/brief.rs; loom/src/planning/guidance/start.rs; loom/src/planning/guidance/opening.rs; loom/src/planning/guidance/opening/**; loom/src/planning/guidance/start/**; loom/src/plan_server/chat/guidance.rs; loom/src/plan_server/chat/message.rs; loom/src/plan_server/chat/dispatch.rs | common.md | doc/plans/briefs/findings-rethink/findings-sessions/c2-findings-chat.md |
        | W3 | findings and sort-findings skills, Resolves in metaplan and plan | sonnet | plan-plugin/skills/findings/**; plan-plugin/skills/sort-findings/**; plan-plugin/skills/metaplan/SKILL.md; plan-plugin/skills/plan/SKILL.md; plan-plugin/skills/refine/SKILL.md; loom/src/assets/mod.rs; loom/src/planning/guidance/tests.rs; loom/src/planning/guidance/tests/drafting.rs; loom/tests/planning_guidance_contracts.rs | common.md | doc/plans/briefs/findings-rethink/findings-sessions/w3-skills.md |
        | W4 | sort state and Sort now on the page | sonnet | web/src/plan/trace/findings-sort.tsx; web/src/plan/trace/findings-sort.test.tsx; web/src/plan/trace/findings-page.tsx | common.md | doc/plans/briefs/findings-rethink/findings-sessions/w4-sort-ui.md |

        L1's plan_session/** row excludes plan_session/attachments/** (unchanged here); L1's plan_server/trace/** row covers only the trace-load enqueue in view_route.rs and registering the sort route in findings_routes() (trace/mod.rs); the sort handler itself lives in plan_server/findings_sort/. L1's chat rows cover only the SessionKind match arms.
        AFTER THE WAVE (main agent, in order): run the stage's acceptance module filters. Send every failure in codex-written code to ONE loom-software-engineer fix worker (sonnet); UI failures go to a loom-software-engineer that loads loom-frontend-design first; a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && bun run format; confirm the two trace.json fixtures are byte-identical; one loom check beside the final review round (loom-code-reviewer, opus, plus one reviewer that loads loom-frontend-design for the sort state). Do NOT rebuild web/dist.
        REVIEW FOCUS (paste into the reviewer prompts): the sort session cannot edit documents and may run only loom plan findings apply; finding text reaches the sort and the chat as data; a sort never blocks a chat and never starts while another background session runs; the summary scheduler never claims a sort session's end; the setting off starts no session; a findings chip always selects loom-plan:findings.
        INVARIANTS: at most one sort session runs per project at a time; a sort never runs when plan.findings_sort is off; a chat can always start while a sort runs.
        INTEGRITY: expected edits are the sandbox rule-string tests (loom/src/plan_session/sandbox/tests_kinds.rs, tests_kinds_fixture.rs, tests_hosted.rs), the skill lists (loom/src/assets/mod.rs, loom/src/planning/guidance/tests.rs, tests/drafting.rs, loom/tests/planning_guidance_contracts.rs) and loom/src/user_config/plan_keys_tests.rs; additions only to other test files. Any other edit to an existing contract file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/planning/guidance/findings_start_contract_tests.rs, a child module of planning::guidance, renders an authoring opening for a first message carrying a findings attachment the way loom/src/planning/guidance/start/tests/ build starts (copy their helpers' approach), with a temporary project whose ledger holds F-1 and F-2.
        - loom/src/plan_session/bridge/sort_capacity_contract_tests.rs, a child module of plan_session::bridge, drives the gate's check_capacity with active sessions of kinds Summary, FindingsSort and Authoring the way the gate's existing tests do.
        - loom/src/plan_server/findings_sort/queue_contract_tests.rs, a child module of plan_server::findings_sort, drives the sort queue with a recording spawner (the SessionSpawner-style trait L1 defines, as loom/src/plan_server/summaries/scheduler.rs tests drive theirs) and a setting value.
        - web/src/plan/trace/findings-sort.contracts.test.tsx mounts the Findings page as web/src/plan/trace/pages.test.tsx does, with the trace fixture's findings_sort state varied and fetch mocked.
        The contracts are red at freeze: no FindingsSort kind, no sort queue, no findings_sort wire field, and a findings chip starts loom-plan:refine.
      files:
        - "loom/src/plan_server/findings_sort/**"
        - "loom/src/plan_session/**"
        - "loom/src/plan_server/summaries/**"
        - "loom/src/plan_server/chat/**"
        - "loom/src/plan_server/mod.rs"
        - "loom/src/plan_server/trace/**"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/review/**"
        - "loom/src/plan_server/permission.rs"
        - "loom/src/commands/owner.rs"
        - "loom/src/planning/guidance/**"
        - "loom/src/user_config/**"
        - "loom/src/fs/work_dir/config_sections/plan_config.rs"
        - "loom/src/assets/mod.rs"
        - "loom/tests/planning_guidance_contracts.rs"
        - "plan-plugin/skills/**"
        - "web/src/plan/api/schema-trace.ts"
        - "web/src/plan/api/fixtures/trace.json"
        - "web/src/plan/trace/**"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::findings_sort"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::summaries"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib assets::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test src/plan/trace src/plan/api"
          timeout_secs: 1200
        - 'bun web/node_modules/.bin/markdownlint-cli2 "plan-plugin/skills/*/SKILL.md"'
        - "cmp loom/src/plan_server/wire/fixtures/trace.json web/src/plan/api/fixtures/trace.json"
        - "test -f plan-plugin/skills/sort-findings/SKILL.md"
        - "test -f plan-plugin/skills/findings/SKILL.md"
      wiring:
        - source: "loom/src/plan_server/trace/mod.rs"
          pattern: "/api/findings/sort"
          literal: true
          description: "the Sort now route is registered beside the other findings routes"
        - source: "loom/src/planning/guidance/plugin.rs"
          pattern: "skills/sort-findings/"
          literal: true
          description: "the sort session is provisioned with the sort-findings skill"
      reachable:
        - symbol: "FindingsSort"
          from: "loom/src/main.rs"
          description: "the sort session kind is started by the planner server"
      contracts:
        - id: findings-chip-starts-findings-skill
          file: loom/src/planning/guidance/findings_start_contract_tests.rs
          scenario: "an authoring start with offer null whose first message carries a findings attachment {ids: [F-1, F-2], group: null}: the opening names loom-plan:findings and contains both entries' texts; the same start without the attachment names loom-plan:refine"
          rejects: "a chat that ignores the findings chip and starts the refine skill, or loses the chosen findings"
        - id: sort-shares-the-background-slot
          file: loom/src/plan_session/bridge/sort_capacity_contract_tests.rs
          scenario: "with a FindingsSort session active: check_capacity(Authoring) is Ok, check_capacity(Summary) and check_capacity(FindingsSort) are Busy; with a Summary active: check_capacity(FindingsSort) is Busy and Authoring is Ok"
          rejects: "a sort counted as a chat, which blocks the person's Discuss in chat, or a sort that runs beside a summary rebuild"
        - id: sort-queue-honours-setting-and-runs-one
          file: loom/src/plan_server/findings_sort/queue_contract_tests.rs
          scenario: "setting auto: requesting alpha twice and beta once starts alpha once, then beta after alpha's session ends, never two at a time; setting manual: a trace-load request starts nothing and a Sort now request starts one; setting off: neither starts anything and Sort now answers refused"
          rejects: "a queue that starts duplicate or concurrent sorts, or ignores the manual and off settings"
        - id: sort-state-and-sort-now
          file: web/src/plan/trace/findings-sort.contracts.test.tsx
          scenario: "findings_sort running: the page shows 'Sorting' and the Not sorted yet group's 'Sort now' button is disabled with a reason; failed with detail 'no session could start': the reason text shows and 'Sort now' posts once to /api/findings/sort with the feature"
          rejects: "a page that hides why findings are unsorted or offers Sort now while a sort runs"

    - id: findings-docs
      name: "Help, spec and README for sorted findings"
      summary: "Help, the product spec, the README and the design record describe how findings are imported, sorted and acted on, and no longer mention Verify with Claude or Address the findings."
      stage_type: standard
      skills: ["loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["findings-sessions"]
      description: |
        Document the merged findings behaviour (doc/plans/IN_PROGRESS-PLAN-findings-rethink.md once loom run has started). doc/plans/briefs/findings-rethink/common.md holds the decisions; every worker reads it first, then reads the merged code it describes. loom memory show --all lists the design decisions the earlier stages recorded.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md. Verify the help dialog renders at the skill's viewport widths in one light and one dark theme.
        LANES: Claude only. In ONE message spawn W1 and W2 as loom-software-engineer (sonnet).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | help | sonnet | web/src/plan/help/** | common.md | doc/plans/briefs/findings-rethink/findings-docs/w1-help.md |
        | W2 | product spec, README, design record | sonnet | doc/product/feat-planner/**; doc/product/planner-collaboration/**; README.md; web/src/plan/ui/DESIGN.md | common.md | doc/plans/briefs/findings-rethink/findings-docs/w2-spec.md |

        AFTER THE WAVE (main agent, in order): run the stage's acceptance; send failures to ONE loom-software-engineer fix worker. cd web && bun run format; one loom check beside the final review round (loom-code-reviewer, opus: every help note and spec claim matches the merged code; it loads loom-frontend-design for the help UI).
        INTEGRITY: expected edits are web/src/plan/help/topics.test.tsx, maps-help.test.tsx and legend.test.tsx (the operator asked for this redesign). Any edit to an existing *.contracts.test.tsx file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes this before any change; the file holds only contract tests; each test at most 50 lines, the file at most 400 lines and oxfmt-clean):
        - web/src/plan/help/findings-help.contracts.test.tsx imports the topics list from web/src/plan/help/topics.ts as web/src/plan/help/topics.test.tsx does and mounts the help dialog as web/src/plan/help/help-dialog.test.tsx does (without its topics mock).
        The contract is red at freeze: the findings topic still describes lanes and Verify with Claude.
      files:
        - "web/src/plan/help/**"
        - "web/src/plan/ui/DESIGN.md"
        - "doc/product/feat-planner/**"
        - "doc/product/planner-collaboration/**"
        - "README.md"
      acceptance:
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test src/plan/help"
          timeout_secs: 1200
        - 'bun web/node_modules/.bin/markdownlint-cli2 README.md web/src/plan/ui/DESIGN.md "doc/product/feat-planner/*.md" "doc/product/planner-collaboration/*.md"'
        - "rg -qF 'plan.findings_sort' README.md"
        - "rg -qF 'Resolves:' doc/product/feat-planner/section_03.md"
      contracts:
        - id: findings-help-describes-sorted-findings
          file: web/src/plan/help/findings-help.contracts.test.tsx
          scenario: "the findings topic's rendered text mentions 'Discuss in chat', 'Plan a fix', 'Closed by Claude' and 'Resolves:'; no topic's rendered text contains 'Verify with Claude', 'Address the findings' or 'To verify'; typing sort in the help dialog's 'Search help' field lists the findings topic"
          rejects: "help that keeps describing the deleted board and sessions, or a findings topic search cannot find by the new words"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites, reviews the whole change, and checks in a running planner that findings import, sort, and lead to a follow-up plan that resolves them."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design", "loom-security-audit"]
      working_dir: "."
      dependencies: ["findings-docs"]
      description: |
        Final verification of the plan (doc/plans/IN_PROGRESS-PLAN-findings-rethink.md). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan's Overview and Goals, doc/plans/briefs/findings-rethink/common.md, doc/plans/findings-rethink.md sections 4.0 to 4.4, loom memory show --all, doc/loom/knowledge/INDEX.md and only the planner sections it points to.
        LOGIC PROBE: before loom check and the reviewers, one logic prober over loom/src/planning/findings/** (apply rules, transforms, import), loom/src/plan_server/trace/** (routes) and loom/src/plan_server/findings_sort/** (queue); its Probe Report goes into exactly one first-round reviewer brief, the reviewer covering those files.
        FIRST: cd web && bun run build, so web/dist matches the merged sources; then run loom check integration-verify once. Zero tolerance; nothing is pre-existing.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents (opus): security (agent-written finding text into prompts and the page, the CLI and routes as ledger writers, the sort session's permissions), architecture and concurrency (ledger lock and hash guard across routes, CLI and import; the background slot and queue), test coverage, and UI (loads loom-frontend-design: the Findings page, selection bar, chat chip, sort state, help). Fix every finding with an engineer agent of the tier the fix needs (Claude only; UI fixes load loom-frontend-design); every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL (from this session's shell, after the builds): in a scratch git project with a TypeScript or Python source tree, a feature doc/product/demo/index.md, a plan doc/plans/demo/DONE-PLAN-one.md and its run review REVIEW-PLAN-one.md (items with evidence, a leading path:line, an open question), start loom/target/debug/loom plan on it with plan.findings_sort set to manual, and check: the review is imported on load with Where and Importance; Sort now runs a sort (or, where no Claude session can start in this sandbox, the page shows the reason and every action still works); Drop, Move to group and Reopen write the ledger; Discuss in chat adds one findings chip and sends nothing; a plan with Resolves: makes its findings planned, and renaming it DONE- makes them done; moving the plan into doc/plans/demo/archive/ keeps every action. Run scripts/plan-screens.sh for the Findings page at the loom-frontend-design widths, and scripts/plan-journeys.sh where the host allows (say which journeys could not start).
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/planner-dist.XXXXXX") && bun node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist'
          timeout_secs: 900
        - "git ls-files '*.md' | rg -v '^doc/plans/' | rg -v '^loom/tests/fixtures/' | xargs bun web/node_modules/.bin/markdownlint-cli2"
      files:
        - "web/dist/**"
        - "loom/**"
        - "web/src/**"
        - "web/scripts/**"
        - "plan-plugin/**"
        - "doc/product/feat-planner/**"
        - "doc/product/planner-collaboration/**"
        - "README.md"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records how findings are imported, sorted and acted on, and what replaced the verification board, in the planner knowledge."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; lean on them and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Overview, common.md's decisions, and the knowledge sections they touch: architecture/planner-findings-selection-and-import.md (replace it with the sorted-findings design: ledger format, import and past-run import, Resolves, routes, CLI, the sort session, the findings chat), the findings parts of architecture/planning-trace.md, architecture/planner-presence-and-people.md only if a memory names it, and concerns/planner-hosted-review-followups.md (close the findings board items).
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated.
        Then curate mistakes (prevention rules), patterns, decisions and conventions via loom knowledge update. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link.
        Update README sections for changed behaviour if findings-docs or integration-verify left a gap; if nothing user-facing changed elsewhere, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->

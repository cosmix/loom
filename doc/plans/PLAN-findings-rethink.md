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
every worker follows (D1 to D16), the pinned wire shape and the design direction are in
`doc/plans/briefs/findings-rethink/common.md`, which is authoritative over the proposal where the
code survey corrected it (ledger heading levels, run reviews carrying evidence, background session
capacity, chat start skill, archive attribution).

## Goals

- Every findings action is available whenever findings exist, whatever the state of the feature's
  plans; nothing on the page is a dead end.
- The person decides over a few summarised groups; Claude does the reading, merging and checking.
  Every closure and duplicate Claude makes is recorded in the ledger with its reason, citation and
  `Decided-by: claude`; an entry it cannot settle keeps a `Note:`; its groupings and grades are
  recorded only by `Sorted:` and are reversed by Move to group or a regrade, which pin. The sort
  session never writes the ledger: the server applies its result under the ledger lock, refusing
  any decision on an entry that changed since the sort read it.
- One press opens a chat about a finding, a selection or a group, with the scope preloaded and
  nothing sent.
- Works for any project loom drives; nothing assumes Rust or this repository.
- Non-goals: grading at the source on the run side; an Add form on the page (hand-written findings
  go through the findings chat); a migration of old ledgers (an old ledger is reported, and its
  entries still parse). This repository's own `doc/plans/planner-collaboration/findings.md` is such
  a ledger (107 open entries): it reports one `findings-old-format` problem until someone deletes
  its `About:`, `Evidence:` and `Severity:` lines, and with `plan.findings_sort` at `auto` the first
  trace load by an editor queues about three sorts; set the key to `manual` first to avoid that.

## Sibling plans

- `PLAN-remove-legacy-codex-lane` requires that no plan is in progress and edits `user_config/**`,
  `plan_session/**`, `plan_server/**`, `cli/**`, `loom/tests/**` and
  `web/src/api/fixtures/config.json`: run it before this plan starts or after it merges.
- `PLAN-global-statistics` rebuilds `web/dist`: let it merge before this plan starts.
- `PLAN-planner-chat-guidance` edits `plan-plugin/skills/{refine,plan,metaplan}/SKILL.md`,
  `loom/src/planning/mod.rs`, `plan_session/sandbox/permissions.rs` and the CLI types, and its
  contracts (`loom/src/planning/guidance/ending_contract_tests.rs`) pin sentences in those skills:
  W3 adds the `Resolves:` text beside the existing paragraphs and keeps every sentence an existing
  `*contract_tests.rs` file pins. Its `open-items-prompt.contracts.test.tsx` parses
  `web/src/plan/api/fixtures/trace.json`: the regenerated fixture keeps a document with `my_calls`
  and `open_questions`.
- `PLAN-live-test-lane` edits `plan_session/sandbox/tests_kinds_fixture.rs`, and its H5 unit edits
  `loom/tests/plan_session_confinement.rs` and `plan_session_confinement/srt.rs`: the sessions
  stage adds only one `#[path]` module line to the former and puts its probes in the new
  `plan_session_confinement/findings.rs`; whichever plan lands second rebases that line.
- `PLAN-ignored-plan-inputs` (`copy-ignored-plan-inputs`) edits
  `doc/product/feat-planner/section_09.md` and `section_11.md`, which findings-docs (W2) also
  edits: whichever lands second re-reads the merged sections and keeps both changes.
- `PLAN-vm-test-devices` (`command-boundary`) claims `loom/src/**` and `loom/tests/**`: never run
  it beside findings-core or findings-sessions; serialise the two plans.
- `PLAN-loom-ui-mods`
  edits `loom/src/assets/mod.rs`; `PLAN-model-router-hooks`, `PLAN-web-host-graft-followthrough`
  and `PLAN-loom-ui-mods` edit `cli/types_ops.rs` and `cli/dispatch.rs`. Whichever plan runs second
  re-reads the merged tree: locate `PlanCommands`, `dispatch_plan`, `kinds()` and the skill lists
  with `rg`, never by line number.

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

The sort session (capacity, queue with batch runs, triggers, setting, guidance, permissions, the
server applying its result), the chat that a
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
        Implement the ledger, trace, wire, routes, CLI, attachment and page parts of the findings rethink (doc/plans/IN_PROGRESS-PLAN-findings-rethink.md once loom run has started, doc/plans/PLAN-findings-rethink.md before). doc/plans/briefs/findings-rethink/common.md holds decisions D1 to D13, D15 and D16, the pinned wire shape and the design direction; every worker reads it first. doc/plans/findings-rethink.md is the design.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md: keep the planner design language (web/src/plan/ui/DESIGN.md, web/src/plan/ui/design.css, theme tokens in web/src/aurora-ui/shared/styles/tokens*.css; reference screen: the Coverage page). Stage-time UI checks are jsdom tests only: scripts/plan-screens.sh renders the binary's embedded web/dist, which no implementation stage rebuilds, so the rendered check at the skill's viewport widths in one light and one dark theme runs in integration-verify.
        LANES (the operator's choice: codex gpt-6.1-terra or gpt-6.2-sol for well-specified Rust; all UI and every fix to Claude with the loom frontend skills loaded): in ONE message start codex C1 (gpt-6.2-sol, effort high), queue C2 (gpt-6.2-sol) and C3 (gpt-6.1-terra) each with --after codex:C1, spawn C4 as loom-software-engineer (sonnet) and W5 as loom-lead-engineer (opus, effort medium; it leads at most 3 typed subagents that each load loom-frontend-design, loom-react and loom-typescript). Each codex unit gets a one-line prompt naming its absolute brief path. Codex runs no git and touches no .loom/ path. Never revert by git status: the worktree is shared, so its status cannot tell a finished unit's edits from those of workers still running (W5 edits web/src while C1 runs). After each unit, compare the files its report.md lists against its Files owned row (a read-only check); an edit outside that row is judged by the main agent against the owning worker's report and fixed by a Claude worker, never reverted blindly. A codex timeout is re-split against the partial tree and the unit's report.md. C2 and C3 run side by side and compile against the Rust wire names pinned in common.md "Pinned wire shape", never against each other's half-written code; neither can run the lib tests until every Rust unit has finished (the lib test binary does not compile before), so each verifies with cargo check --manifest-path loom/Cargo.toml --lib --message-format short filtered to its own paths, and the module tests run in AFTER THE WAVE. W5 starts at once against the pinned wire shape, edits web/src/plan/api/schema-trace.ts first (C2's enum-list test reads it), and copies the Rust trace.json fixture byte for byte (cp, no formatter) once C2 reports.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | C1 | ledger format, review evidence, import, past-run import | codex sol | loom/src/planning/findings.rs; loom/src/planning/findings/**; loom/src/fs/plan_review/sections.rs; loom/src/fs/plan_review/tests.rs; loom/src/planning/run_review.rs; loom/src/planning/run_review/tests.rs; loom/src/fs/plan_lifecycle.rs; loom/src/fs/plan_lifecycle/import_tests.rs | common.md | doc/plans/briefs/findings-rethink/findings-core/c1-ledger.md |
        | C2 | Resolves, trace states, wire, candidates | codex sol | loom/src/planning/resolves.rs; loom/src/planning/mod.rs; loom/src/planning/project.rs; loom/src/planning/project/parse.rs; loom/src/planning/metaplan.rs; loom/src/planning/trace/**; loom/src/planning/problems.rs; loom/src/planning/problems/**; loom/src/plan_server/wire/trace.rs; loom/src/plan_server/wire/trace/**; loom/src/plan_server/wire/fixtures/trace.json; loom/src/plan_server/wire/checklist_candidates.rs; loom/src/plan_server/wire/checklist_candidates_tests.rs; loom/tests/planning_trace_contracts.rs | common.md | doc/plans/briefs/findings-rethink/findings-core/c2-trace-wire.md |
        | C3 | apply rules, locked ledger writers, routes, CLI, findings attachment, past-run import wiring | codex terra | loom/src/planning/findings/apply.rs; loom/src/planning/findings/apply_tests.rs; loom/src/planning/findings/write.rs; loom/src/planning/findings/write_tests.rs; loom/src/plan_server/trace/**; loom/src/cli/types_ops.rs; loom/src/cli/dispatch.rs; loom/src/commands/plan/findings.rs; loom/src/commands/plan/mod.rs; loom/src/plan_session/attachments/**; loom/src/plan_server/chat/draft_continue.rs; loom/src/plan_server/uploads/mod.rs; loom/src/plan_server/wire/tests_chat.rs; loom/src/completions/** | common.md | doc/plans/briefs/findings-rethink/findings-core/c3-routes-cli.md |
        | C4 | delete Review the feature, Address the findings and the address team | sonnet | loom/src/planning/checklist/**; loom/src/planning/checklist.rs; loom/src/planning/guidance/**; loom/src/plan_server/chat/team.rs; loom/src/plan_server/chat/tests_dispatch/**; loom/src/plan_server/features.rs; loom/src/plan_server/wire/checklist.rs; loom/src/plan_server/wire/checklist_tests.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/wire/team.rs; loom/src/plan_session/scope.rs; loom/src/assets/mod.rs; plan-plugin/skills/review/**; plan-plugin/skills/address-findings/**; plan-plugin/skills/metaplan/SKILL.md; loom/src/plan_server/summaries/rebuilds/team/tests.rs; loom/src/plan_session/scope_tests_io.rs; README.md; loom/tests/review_feature_contracts.rs; loom/tests/follow_ups_contracts.rs; loom/tests/planning_checklist_contracts.rs; loom/tests/planning_checklist_contracts/**; loom/tests/planning_guidance_contracts.rs | common.md | doc/plans/briefs/findings-rethink/findings-core/c4-offers-removal.md |
        | W5 | the Findings page and every web consumer | lead (opus) | web/src/plan/trace/**; web/src/plan/api/**; web/src/plan/attachments/types.ts; web/src/plan/attachments/atoms.ts; web/src/plan/attachments/atoms.test.ts; web/src/plan/chat/**; web/src/plan/findings-chat/**; web/src/plan/feature/**; web/src/plan/home/**; web/src/plan/new/**; web/src/plan/help/**; web/src/plan/members/role-controls.test.tsx; web/src/plan/ui/glyphs.tsx; web/scripts/plan-journeys-kit.mjs; web/scripts/bundle-rules.json; web/scripts/bundle-check.test.mjs | common.md | doc/plans/briefs/findings-rethink/findings-core/w5-page.md |

        C1's findings/** row excludes apply.rs, apply_tests.rs, write.rs and write_tests.rs (C3) and the contract files; C1 owns only the import_review_findings call in plan_lifecycle.rs and declares pub mod pending; in findings.rs. C3 adds the pub mod apply; and pub mod write; lines (and their test module lines) to C1's findings.rs after C1 has returned (C3 is queued --after codex:C1), and owns plan_server/trace/** including the new findings_import.rs (past-run import, common.md D5) and the findings assertions of the existing trace/contract_tests.rs and trace/status_many_contract_tests.rs (dismissed becomes dropped, About: lines go). C2 adds only pub mod resolves; to planning/mod.rs. W5's chat/** row covers drafts.ts, chip-label.ts, offer-flow.ts, offer-handlers.test.ts, review-feature.contracts.test.tsx (delete) and the chat files that read ChatAttachment (chips.tsx, commands.ts, composer-hooks.ts, room-send.ts, model.ts, resend-control.tsx, pending-draft.ts) with their tests. C4's guidance/** row: C4 deletes address guidance only; the sessions stage edits guidance later. C4's metaplan/SKILL.md row covers only the Covers:/About: and loom-plan:address-findings lines (about lines 127-130); W3 rewrites the rest in the sessions stage. C2 owns loom/tests/planning_trace_contracts.rs; C4 owns the other loom/tests files it lists.
        AFTER THE WAVE (main agent, in order): cargo build --manifest-path loom/Cargo.toml, then the stage's Rust lib (whole) and web test criteria through loom check findings-core --criterion <n> (never a bare runner). Send every failure in codex-written code to ONE loom-software-engineer fix worker (sonnet); UI failures go to a loom-software-engineer that loads loom-frontend-design first; a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && bun run format (it never touches web/src/plan/api/fixtures/trace.json, which web/.oxfmtrc.json ignores); regenerate the trace fixture with LOOM_WRITE_FIXTURES=1 cargo test --manifest-path loom/Cargo.toml --lib trace_fixture and cp it to web/src/plan/api/fixtures/trace.json; confirm the two copies are byte-identical; run loom map --impact set_statuses and loom map --impact import_pending and confirm dispatch_plan and loom/src/plan_server/trace/findings_import.rs appear (the reachable checks below; the source graph binds a call only when it is written fully qualified from crate:: or through a use import, never through super::x::f, a fn pointer in a route table or a trait object, so C3 writes the dispatch arm as crate::commands::plan::findings::execute(command) like the summary arm, and the set handler calls crate::planning::findings::write::set_statuses fully qualified or through a use import); one loom check beside the final review round (loom-code-reviewer, opus, plus one reviewer that loads loom-frontend-design for the page). Do NOT rebuild web/dist; integration-verify does. The INTEGRITY edits below raise test-integrity events: after the final commit and loom stage complete, file ONE loom stage dispute-integrity findings-core --event <id> ... --reason "retires frozen contracts of the deleted review/address design; INTEGRITY line of the plan" covering exactly those events.
        REVIEW FOCUS (paste into the reviewer prompts): metadata keys in finding text are escaped (no forged Status or Group, legacy keys included); every ledger write goes through one lock and one hash guard and is all or nothing (a bulk request with one unknown id writes nothing); apply_sort never trusts the sorter (ids outside the submitted batch and entries whose text changed since the batch was taken refused, citations checked, a gone citation only for the entry's own missing Where path, paths stay inside the repository, pinned fields kept, entries that are not open untouched, no group past 200 members); apply_result_file consumes its result file once; the trace GET never writes; a findings action never reads offers or plan state; finding text renders as text; no review_feature, address_findings or TeamRun::Address remains anywhere; old ledgers parse with a single findings-old-format problem and keep their statuses and sources.
        INVARIANTS: a refused sort decision never changes the ledger; a pinned field is never changed by the sort; the sort never changes an entry that is not open or whose text changed since its batch was taken; a sort result is applied at most once; no group holds more than 200 entries; a bulk route writes all of its ids or none; Resolves of an archived Done plan makes its open findings done; importing the same run review twice, or its regenerated copy, adds nothing.
        INTEGRITY: expected edits retire frozen contracts that pin the deleted design (the operator asked for this redesign): delete web/src/plan/trace/findings-bulk.contracts.test.tsx, web/src/plan/chat/review-feature.contracts.test.tsx and loom/tests/review_feature_contracts.rs; edit only their findings or offer assertions in web/src/plan/trace/maps.contracts.test.tsx, web/src/plan/trace/trace-ui.contracts.test.tsx (also the stale "plan first's revisit" comment above its frontier assertion; the assertion itself keeps passing because C2's fixture keeps three or more frontier items), web/src/plan/new/threshold.contracts.test.tsx, loom/src/plan_server/trace/status_many_contract_tests.rs, loom/src/plan_server/trace/contract_tests.rs, loom/tests/follow_ups_contracts.rs, loom/tests/planning_checklist_contracts.rs, loom/tests/planning_checklist_contracts/features.rs, loom/tests/planning_guidance_contracts.rs and loom/tests/planning_trace_contracts.rs. Any other edit to an existing contract file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/planning/findings/ledger_contract_tests.rs, a child module of planning::findings, calls findings::parse, findings::set_status(text, id, &FindingStatus, decided_by: Option<&str>), findings::import_review and crate::planning::run_review::review_items on literal ledger and run-review texts in a temporary directory (copy the approach of loom/src/planning/findings/import_tests.rs; create doc/plans/<feature>/ in the temporary project before an import, since lock_plan canonicalizes the ledger's parent). The new Finding fields are those of common.md D1: where_, group, importance, status (Open, Dropped, Closed, Duplicate), decided_by, sorted, pinned; Ledger has groups.
        - loom/src/planning/findings/apply_contract_tests.rs, a child module of planning::findings, calls findings::apply::apply_sort(ledger_text, &SortResult, &ApplyContext) with an ApplyContext holding a findings::apply::SubmittedBatch built by SubmittedBatch::of(ledger_text, ids) and path_exists and plan_exists closures that answer from fixed sets (common.md D12; the SortResult JSON shape, with note and the {gone} citation, is in doc/plans/briefs/findings-rethink/findings-core/c3-routes-cli.md).
        - loom/src/planning/findings/write_contract_tests.rs, a child module of planning::findings, calls findings::write::set_statuses(root, feature, &ids, &FindingStatus, decided_by), findings::write::add_entry(root, feature, text, where_, Importance, decided_by) and findings::write::apply_result_file(root, feature, result_path, &SubmittedBatch) on a temporary project with doc/plans/alpha/findings.md (common.md D11), then reads the ledger back with findings::parse.
        - loom/src/planning/trace/resolves_contract_tests.rs, a child module of planning::trace, builds a temporary project with doc/product/alpha/index.md, the ledger doc/plans/alpha/findings.md and plans the way loom/src/planning/trace/build/tests/ledger.rs does, and reads project.feature("alpha").trace (its findings and its gaps; the D7 attention number is the count of the GapKind::Triage gap).
        - loom/src/plan_server/trace/move_contract_tests.rs, a child module of plan_server::trace, calls the handlers plan_server::trace::move_route::move_route(&ApiRequest), plan_server::trace::group_route::group_route(&ApiRequest) and plan_server::trace::status_route::status_route(&ApiRequest) in process (signature fn(&ApiRequest<'_>) -> ApiResponse), building the PlanContext::for_test context, the ApiRequest literal and the ledger the way loom/src/plan_server/trace/status_many_contract_tests.rs does (status_tests.rs drives HTTP instead; do not copy it).
        - loom/src/plan_server/trace/import_contract_tests.rs, a child module of plan_server::trace, calls plan_server::trace::findings_import::import_feature(&PlanContext, feature: &str) -> anyhow::Result<usize> on a PlanContext::for_test project.
        - web/src/plan/trace/findings-groups.contracts.test.tsx mounts the Findings page as web/src/plan/trace/pages.test.tsx does, with the trace fixture (common.md "Pinned wire shape" pins which groups and entries it holds; read the ids from trace.finding_groups, never hard-code more than that pin) and a checklist that carries no offers, reads pendingAttachmentsAtom and draftAtom from the store (web/src/plan/attachments/atoms.ts, web/src/plan/chat/drafts.ts), and mocks fetch to record posts.
        - web/src/plan/chat/findings-send.contracts.test.tsx calls toAttachmentInput (web/src/plan/chat/commands.ts) on a FindingsDraft and drives useRoomSend (web/src/plan/chat/room-send.ts) with sendRoomPost mocked, copying the hosted store harness of web/src/plan/chat/room-send.test.ts.
        The contracts are red at freeze: no groups, Where, Importance or new statuses exist, import reads the plan file, run reviews carry no evidence, no apply_sort, no SubmittedBatch, no findings::write, no Resolves, no move route, no findings_import module, and the page draws lanes and gates its only session on an offer.
      files:
        - "loom/src/planning/**"
        - "loom/src/fs/plan_review/sections.rs"
        - "loom/src/fs/plan_review/tests.rs"
        - "loom/src/fs/plan_lifecycle.rs"
        - "loom/src/fs/plan_lifecycle/**"
        - "loom/src/plan_server/trace/**"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/chat/team.rs"
        - "loom/src/plan_server/chat/draft_continue.rs"
        - "loom/src/plan_server/chat/tests_dispatch/**"
        - "loom/src/plan_server/uploads/mod.rs"
        - "loom/src/plan_server/features.rs"
        - "loom/src/plan_server/summaries/rebuilds/team/tests.rs"
        - "loom/src/plan_session/attachments/**"
        - "loom/src/plan_session/scope.rs"
        - "loom/src/plan_session/scope_tests_io.rs"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/dispatch.rs"
        - "loom/src/commands/plan/**"
        - "loom/src/completions/**"
        - "loom/src/assets/mod.rs"
        - "loom/tests/**"
        - "plan-plugin/skills/review/**"
        - "plan-plugin/skills/address-findings/**"
        - "plan-plugin/skills/metaplan/SKILL.md"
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
        - command: "cargo test --manifest-path loom/Cargo.toml --lib"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --test follow_ups_contracts --test planning_checklist_contracts --test planning_guidance_contracts --test planning_trace_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test src/plan src/api src/components scripts"
          timeout_secs: 2400
        - "cmp loom/src/plan_server/wire/fixtures/trace.json web/src/plan/api/fixtures/trace.json"
        - "rg -qF 'Discuss in chat' web/src/plan/trace --glob '!*.test.*'"
        - "rg -q 'ReviewFeature|AddressFindings|review-feature|address-findings|review_feature|address_findings|TeamRun::Address|SessionScope::address' loom/src loom/tests plan-plugin web/src; test $? -eq 1"
      before_stage:
        - command: "test ! -e loom/src/planning/findings/write.rs"
          description: "the locked ledger writers do not exist before the stage"
      after_stage:
        - command: "rg -qF 'MAX_GROUP_MEMBERS' loom/src/planning/findings && rg -qF 'SubmittedBatch' loom/src/planning/findings/apply.rs"
          description: "the group cap and the submitted batch exist after the stage"
      artifacts:
        - "loom/src/planning/findings/apply.rs"
        - "loom/src/planning/findings/write.rs"
        - "loom/src/planning/findings/pending.rs"
        - "loom/src/planning/resolves.rs"
        - "loom/src/plan_server/trace/move_route.rs"
        - "loom/src/plan_server/trace/group_route.rs"
        - "loom/src/plan_server/trace/findings_import.rs"
        - "loom/src/commands/plan/findings.rs"
        - "web/src/plan/findings-chat/discuss.ts"
      wiring:
        - source: "loom/src/plan_server/trace/mod.rs"
          pattern: 'path: "/api/findings/move"'
          literal: true
          description: "the move route is registered in the findings route table"
        - source: "loom/src/plan_server/trace/mod.rs"
          pattern: 'path: "/api/findings/group"'
          literal: true
          description: "the group route is registered in the findings route table"
        - source: "loom/src/cli/dispatch*.rs"
          pattern: "PlanCommands::Findings"
          literal: true
          description: "loom plan findings is dispatched"
        - source: "loom/src/plan_server/trace/mod.rs"
          pattern: "findings_import::install(ctx)"
          literal: true
          description: "trace::install starts the past-run import pass and registers its batch hook"
      reachable:
        - symbol: "set_statuses"
          from: "dispatch_plan"
          description: "loom plan findings set reaches the locked ledger writer"
        - symbol: "import_pending"
          from: "findings_import.rs"
          description: "the findings import module's install pass and batch hook call import_pending (the wiring entry above proves trace::install calls findings_import::install)"
      contracts:
        - id: ledger-groups-roundtrip
          file: loom/src/planning/findings/ledger_contract_tests.rs
          scenario: "parse a ledger holding '## G-1 Title' (Importance: high, Pinned: yes, a summary) and '## F-1' and '## F-2' entries carrying Where, Source, Group: G-1, Importance, Status: closed: done (src/a.rs:3), Decided-by: claude, Sorted and Pinned: yes: no problems, one group with its fields, both entries with their fields; a round trip of the text is byte-identical; set_status(text, 'F-2', &FindingStatus::Dropped(''), Some('you')) changes only F-2's Status line (now 'Status: dropped') and its Decided-by line (now 'Decided-by: you')"
          rejects: "a parser that reports '## G-1' as findings-bad-entry or drops the new keys, a status type that refuses a drop without a reason, or a set_status that rewrites other lines"
        - id: old-ledger-still-parses
          file: loom/src/planning/findings/ledger_contract_tests.rs
          scenario: "parse an old-format entry whose lines are 'About: doc/product/alpha/section_01.md', 'Evidence: src/a.rs:3', 'Severity: high', 'Source: REVIEW-PLAN-x.md#open-findings (s1, 0123456789ab)', 'Status: dismissed: duplicate of F-1' and a text paragraph: exactly one findings-old-format problem for the file and no findings-bad-status; the entry reads status Dropped('duplicate of F-1'), its Source kept, its text the paragraph only; a second old entry with 'Status: addressed src/a.rs' reads Closed; a third entry with only 'Source: …' and 'Status: unaddressed: not reproduced' (none of the retired keys) reads Open and still yields no findings-bad-status, the file keeping exactly one findings-old-format problem; the ledger file's bytes are unchanged after the parse"
          rejects: "a META_KEYS change that ends the metadata run at About: so Status and Source of every old entry are lost, an old status read as bad or silently reopened from dismissed, or one problem per entry"
        - id: review-evidence-survives-and-dedupes
          file: loom/src/planning/findings/ledger_contract_tests.rs
          scenario: "review_items over an open-findings line ending ' (evidence: src/app/main.py, src/lib/util.ts:12)' yields evidence [src/app/main.py, src/lib/util.ts:12] and a text without the suffix; import_review of that review, then of the same review with the suffix removed (a past review), adds one entry"
          rejects: "an evidence parser that keeps the suffix in the text, or a Source hash over the suffixed line that re-imports regenerated reviews"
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
          scenario: "every entry F-1..F-6 in the SubmittedBatch; apply_sort with a closure of F-1 citing src/missing.rs (path_exists false), a closure of F-2 citing src/a.rs:3 (exists) with a 250-character reason, a group move of F-3 which is Pinned, a duplicate of F-4 naming F-99, a closure of F-5 whose Status is 'dropped: noise' with Decided-by: you, and a closure of F-6 citing ../outside.rs: F-1 stays open and is refused, F-2 reads 'closed: <reason cut to fit> (src/a.rs:3)' with Decided-by: claude (the citation survives the 200-character cap), F-3 keeps its group and is refused as pinned, F-4 is refused, F-5's lines are byte-identical and it is refused as not open, F-6 is refused; applied entries carry Sorted; the outcome lists 5 refusals"
          rejects: "an apply that trusts the sorter's closures or paths, moves pinned entries, overwrites a person's decision, cuts the citation off, or fails every decision when one is refused"
        - id: apply-checks-batch-gone-note-and-cap
          file: loom/src/planning/findings/apply_contract_tests.rs
          scenario: "a SubmittedBatch taken over F-1, F-2, F-3, F-4, F-5 and F-8 of a ledger; the ledger then changes F-2's text and loses F-4; F-7 exists but is outside the batch; F-1's Where is src/a.rs:3 (exists), F-3's Where is src/gone.rs:9 (path_exists false); G-1 holds 200 entries and F-8 is ungrouped: one apply_sort with a closure of F-1 citing {gone: src/gone.rs}, a group move of F-2, a closure of F-3 citing {gone: src/gone.rs}, a decision on F-4, a decision on F-7, F-5 left open with note 'needs a person: two readings', and F-8 assigned to G-1: F-1 is refused (the gone path is not its own Where), F-2 refused 'changed since the sort read it', F-3 reads 'closed: <reason> (src/gone.rs no longer exists)' with Decided-by: claude, F-4 refused 'unknown id', F-7 refused 'not in batch', F-8 refused 'group full' and stays ungrouped, F-5 stays open with 'Note: needs a person: two readings' and its Sorted line"
          rejects: "an apply that lands a decision on text the sort never read, acts outside its batch, accepts a gone citation for a place that exists or for a path other than the entry's own, drops the sort's note, or grows a group past 200"
        - id: resolves-derives-planned-and-done
          file: loom/src/planning/trace/resolves_contract_tests.rs
          scenario: "ledger F-1, F-2, F-3 open, ungrouped, Importance: high; doc/plans/alpha/PLAN-fix.md with 'Resolves: F-1' and doc/plans/alpha/archive/DONE-PLAN-old.md with 'Resolves: F-2': the trace reads F-1 planned with plan fix, F-2 done, F-3 open, and the GapKind::Triage gap counts 1; with PLAN-fix.md's Resolves line removed it counts 2 and F-1 reads open; a 'Resolves: F-9' line in PLAN-fix.md yields one findings-unknown-resolves problem; a second feature beta (doc/product/beta/index.md, its own ledger with F-3 open, and doc/plans/beta/PLAN-other.md with 'Resolves: F-3') leaves alpha's F-3 open and reads beta's F-3 planned with plan other"
          rejects: "a Resolves parser that ignores archived plans, a trace that keeps counting planned findings as open, an unknown id passing silently, or a global id map that lets one feature's plan resolve another feature's F-3"
        - id: move-pins-and-is-all-or-nothing
          file: loom/src/plan_server/trace/move_contract_tests.rs
          scenario: "move ids [F-1, F-2] to G-1 with the ledger hash: success, both carry Group: G-1 and Pinned: yes; then ids [F-3, F-99] to G-2 (F-99 does not exist) with the new hash: 400 and the ledger text is byte-identical (F-3 not moved); then ids [F-3] to G-9 (no such group): 400, byte-identical; then group G-2 {title: 'Renamed', importance: 'low'} with the hash: G-2 reads that title, Importance: low and Pinned: yes; then status F-3 {kind: dropped, detail: ''}: Status: dropped with Decided-by: you; then status F-3 {kind: open}: Status: open, Pinned: yes and no Decided-by line"
          rejects: "a move that writes the valid ids of a request holding an unknown one, accepts an unknown group, or leaves moved entries unpinned so the next sort undoes the person's choice; a group route that does not rename, regrade or pin; a drop that demands a reason; a reopen the next sort can undo"
        - id: past-runs-import-on-load
          file: loom/src/plan_server/trace/import_contract_tests.rs
          scenario: "a project with doc/product/alpha/index.md, doc/plans/alpha/archive/DONE-PLAN-one.md and its run review doc/plans/alpha/archive/REVIEW-PLAN-one.md holding two open findings and no ledger: import_feature(ctx, 'alpha') returns 2 and the ledger holds two open entries; a second call returns 0 and leaves the ledger byte-identical; on a read-only context it returns 0 and writes nothing"
          rejects: "an import that runs only when a plan completes, re-imports on every pass, or writes on a read-only server"
        - id: writers-are-all-or-nothing
          file: loom/src/planning/findings/write_contract_tests.rs
          scenario: "a ledger with open F-1 and F-2: set_statuses(root, 'alpha', [F-1, F-99], &Dropped('x'), 'claude (chat)') fails and the ledger bytes are unchanged; set_statuses(.., [F-1, F-2], &Closed('spec changed, section 3'), 'claude (chat)') writes both statuses with Decided-by: claude (chat); add_entry(root, 'alpha', 'Login drops the session', Some('src/auth.ts:4'), High, 'claude (chat)') returns F-3 and the parsed ledger holds F-3 open with that Where and Importance: high"
          rejects: "a CLI writer that writes the valid ids of a request holding an unknown one, loses Decided-by, or an add that never reaches the ledger"
        - id: sort-result-applies-once
          file: loom/src/planning/findings/write_contract_tests.rs
          scenario: "open F-1, F-2 and F-3 with src/a.rs present in the temporary project; a SubmittedBatch over all three; a result file whose JSON creates group new-1 'Sign-in' holding F-1 and F-2 and closes F-3 citing src/a.rs: apply_result_file returns Some with 3 applied, the result file is gone, and the parsed ledger holds one group G-1 'Sign-in' with F-1 and F-2 and F-3 closed with Decided-by: claude; a second apply_result_file with the same path and batch returns None and the ledger bytes are unchanged"
          rejects: "a sort result applied twice (a replay creating a second group), a result left on disk, or a server-side apply that never reaches the ledger"
        - id: findings-chip-sends-as-findings
          file: web/src/plan/chat/findings-send.contracts.test.tsx
          scenario: "toAttachmentInput of {kind: 'findings', feature: 'plan', ids: ['F-1', 'F-2'], group: 'G-1', label: 'G-1 · 2 findings'} returns exactly {kind: 'findings', feature: 'plan', ids: ['F-1', 'F-2'], group: 'G-1', label: 'G-1 · 2 findings'}; a hosted room send whose draft holds that chip beside typed text calls sendRoomPost once, its attachments holding that findings input and no input of kind summary or source"
          rejects: "a send path that turns the chip into a summary input through the document fallback, or drops it from the room post"
        - id: page-acts-without-offers
          file: web/src/plan/trace/findings-groups.contracts.test.tsx
          scenario: "the page with the fixture trace and a checklist without offers shows each group's title and summary and a 'Discuss in chat' button for the group; pressing it leaves one pending attachment of kind findings whose ids are the group's members and group is its id, and no chat start message is sent"
          rejects: "a page whose actions depend on a checklist offer, or a Discuss in chat that starts the chat at once"
        - id: plan-a-fix-prefills-selection
          file: web/src/plan/trace/findings-groups.contracts.test.tsx
          scenario: "tick two findings in different groups, press 'Plan a fix' in the selection bar: the draft text is 'Write a follow-up plan that fixes these.', one findings attachment holds both ids and no group, nothing is sent; with ten attachments already pending, Discuss in chat on a group adds none and shows the attachment-limit note"
          rejects: "a selection action that sends immediately, attaches one chip per finding, loses findings from other groups, or a chip silently cut by the ten-attachment cap"
        - id: drop-and-move-post-once
          file: web/src/plan/trace/findings-groups.contracts.test.tsx
          scenario: "Drop on the first group, confirmed with no reason, posts once to /api/findings/status-many with the group's member ids, the ledger hash and status kind dropped; Move to group on a ticked finding, choosing the second group, posts once to /api/findings/move with {feature, ids: [that id], hash, group: <second group id>}"
          rejects: "a Drop that posts one request per finding or omits the hash, or a Move that never reaches the move route"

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
        Implement the sort session and the findings chat (doc/plans/IN_PROGRESS-PLAN-findings-rethink.md once loom run has started). doc/plans/briefs/findings-rethink/common.md holds decisions D11 to D14 and the design direction; every worker reads it first. findings-core has merged: read planning::findings::apply (SubmittedBatch), planning::findings::write (apply_result_file), loom plan findings and AttachmentKind::Findings before starting. The server applies a sort's result (common.md D11, D14): the sort session writes only its result file and has no Bash.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md. Stage-time UI checks are jsdom tests only (web/dist is not rebuilt here); integration-verify renders the sort state at the skill's viewport widths in one light and one dark theme.
        LANES: in ONE message spawn L1 as loom-lead-engineer (opus, effort medium; the sort session crosses the bridge, sandbox and scheduler: one design owner), start codex C2 (gpt-6.2-sol, effort high) with a one-line prompt naming its absolute brief path, and spawn W3 and W4 as loom-software-engineer (sonnet); W4 loads loom-frontend-design first and starts against the interface pinned in its brief. Codex runs no git and touches no .loom/ path. Never revert by git status (the shared worktree holds L1's, W3's and W4's live edits too): compare the unit's report.md file list against its Files owned row (read-only) and hand an edit outside it to the main agent, which fixes it with a Claude worker. The sort is always a Claude bridge session (common.md D14): never a codex job, whatever plan.summary_backend says.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | L1 | sort session: capacity, queue, triggers, setting, guidance, permissions, server-side apply, sort state | lead (opus) | loom/src/plan_server/findings_sort/**; loom/src/plan_session/** (not attachments/**); loom/tests/plan_session_confinement.rs (one #[path] module line); loom/tests/plan_session_confinement/findings.rs; loom/src/plan_server/summaries/**; loom/src/planning/guidance/mod.rs; loom/src/planning/guidance/plugin.rs; loom/src/planning/guidance/sort.rs and its new test files; loom/src/user_config/**; loom/src/fs/work_dir/config_sections/plan_config.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/services.rs; loom/src/plan_server/trace/**; loom/src/plan_server/wire/trace.rs; loom/src/plan_server/wire/trace/**; loom/src/plan_server/wire/fixtures/trace.json; loom/src/plan_server/commands/owner.rs; loom/src/plan_server/review/turn_routes.rs; loom/src/plan_server/chat/access.rs; loom/src/plan_server/chat/release.rs; loom/src/plan_server/chat/background/**; loom/src/commands/status/web/config_api/**; web/src/api/fixtures/config.json; web/src/components/settings-model.ts; web/src/components/settings-plan-section.test.ts; web/src/plan/api/schema-trace.ts; web/src/plan/api/fixtures/trace.json; web/src/plan/help/sample-trace.ts | common.md | doc/plans/briefs/findings-rethink/findings-sessions/l1-sorter.md |
        | C2 | findings chip starts loom-plan:findings | codex sol | loom/src/planning/guidance/brief.rs; loom/src/planning/guidance/start.rs; loom/src/planning/guidance/opening.rs; loom/src/planning/guidance/opening/**; loom/src/planning/guidance/start/**; loom/src/plan_server/guidance/**; loom/src/plan_server/chat/guidance.rs; loom/src/plan_server/chat/message.rs; loom/src/plan_server/chat/dispatch.rs | common.md | doc/plans/briefs/findings-rethink/findings-sessions/c2-findings-chat.md |
        | W3 | findings and sort-findings skills, Resolves in metaplan and plan | sonnet | plan-plugin/skills/findings/**; plan-plugin/skills/sort-findings/**; plan-plugin/skills/metaplan/SKILL.md; plan-plugin/skills/plan/SKILL.md; plan-plugin/skills/refine/SKILL.md; loom/src/assets/mod.rs; loom/src/planning/guidance/tests.rs; loom/src/planning/guidance/tests/drafting.rs; loom/tests/planning_guidance_contracts.rs | common.md | doc/plans/briefs/findings-rethink/findings-sessions/w3-skills.md |
        | W4 | sort state and Sort now on the page | sonnet | web/src/plan/trace/findings-sort.tsx; web/src/plan/trace/findings-sort.test.tsx; web/src/plan/trace/findings-page.tsx | common.md | doc/plans/briefs/findings-rethink/findings-sessions/w4-sort-ui.md |

        L1's plan_server/trace/** row covers only the trace-load enqueue in view_route.rs (after the view is built, attaching findings_sort to it) and registering the sort route in findings_routes() (trace/mod.rs); the sort handler itself lives in plan_server/findings_sort/. L1's chat, review and commands rows cover only the SessionKind sites common.md D14 lists. L1 puts the sort guidance (brief, opening, display name, batch data) in the new loom/src/planning/guidance/sort.rs and its own new test files, never in C2's brief.rs/start.rs/opening.rs or W3's guidance/tests.rs. C2's plan_server/guidance/** row is provider.rs (authoring_start and authoring_in_feature) and its tests.
        AFTER THE WAVE (main agent, in order): cargo build --manifest-path loom/Cargo.toml, then the stage's Rust lib (whole) and web test criteria through loom check findings-sessions --criterion <n> (never a bare runner). Send every failure in codex-written code to ONE loom-software-engineer fix worker (sonnet); UI failures go to a loom-software-engineer that loads loom-frontend-design first; a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && bun run format; regenerate the trace fixture with LOOM_WRITE_FIXTURES=1 cargo test --manifest-path loom/Cargo.toml --lib trace_fixture and cp it to web/src/plan/api/fixtures/trace.json; regenerate web/src/api/fixtures/config.json the way loom/src/commands/status/web/config_api/tests.rs documents (REGEN_FIXTURE=<path>, then oxfmt); confirm the two trace.json copies are byte-identical; run loom map --impact request_sort and confirm trace_route appears, and loom map --impact apply_result_file and confirm loom/src/plan_server/findings_sort/spawner.rs appears; one loom check beside the final review round (loom-code-reviewer, opus, plus one reviewer that loads loom-frontend-design for the sort state). Do NOT rebuild web/dist. File any test-integrity events the INTEGRITY edits raise in ONE loom stage dispute-integrity findings-sessions --event <id> ... after loom stage complete.
        REVIEW FOCUS (paste into the reviewer prompts): the sort session cannot edit documents and has no Bash; its OS sandbox allows writes only to the runtime drafts; the server applies its session-private result file once, under the ledger lock, against the batch kept at start; finding text reaches the sort and the chat as data; a sort never blocks a chat and never starts while another bridge background session runs (a codex summary outside the bridge may overlap it, common.md D14); a run sends every eligible id in batches of 40 and never resends a refused id in the same run; every queue phase change broadcasts TraceChanged; every "is this a chat" site uses SessionKind::is_background, never == Summary; the summary scheduler never claims a sort session's end; the setting off starts no session; a failed or partial sort is not retried by the next trace load; a sort that hangs is ended by the queue's time limit; a findings chip always selects loom-plan:findings, over an offer too.
        INVARIANTS: at most one sort session runs per project at a time; a sort session never writes the ledger; a sort result is applied at most once; a sort never runs when plan.findings_sort is off; a chat can always start while a sort runs; a trace load by a reader who cannot triage findings never starts a sort.
        INTEGRITY: expected edits are the sandbox rule-string tests (loom/src/plan_session/sandbox/tests_kinds.rs, tests_kinds_fixture.rs, tests_hosted.rs, tests_scope.rs), the skill lists (loom/src/assets/mod.rs, loom/src/planning/guidance/tests.rs, tests/drafting.rs, loom/tests/planning_guidance_contracts.rs), loom/src/user_config/plan_keys_tests.rs, web/src/components/settings-plan-section.test.ts (the plan section gains the plan.findings_sort row) and the regenerated web/src/api/fixtures/config.json; additions only to other test files. Every sentence an existing *contract_tests.rs file pins in plan-plugin/skills/**/SKILL.md stays. Any other edit to an existing contract file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/planning/guidance/findings_start_contract_tests.rs, a child module of planning::guidance, renders the guidance for SessionGuidanceKind::Authoring(AuthoringStart::Findings { ids, group }) the way loom/src/planning/guidance/start/tests/ build starts (copy their helpers' approach), with a temporary project whose ledger doc/plans/alpha/findings.md holds F-1 and F-2.
        - loom/src/plan_server/guidance/findings_start_contract_tests.rs, a child module of plan_server::guidance, calls PlanGuidance::authoring_in_feature(ctx, dir, offer, Some(first_message), Some("alpha")) with a first message built by crate::plan_session::attachments::format_message around one findings attachment (the findings-core wire form, common.md D13), the way loom/src/plan_server/guidance/tests/ build their context and session dir.
        - loom/src/plan_session/bridge/sort_capacity_contract_tests.rs, a child module of plan_session::bridge, starts sessions through Harness::ready and bridge.start_session and matches Err(BridgeError::Busy(_)) the way loom/src/plan_session/bridge/tests.rs and rooms_contract_tests.rs do (check_capacity itself is pub(super) on the bridge's inner state; never call it directly).
        - loom/src/plan_server/findings_sort/queue_contract_tests.rs, a child module of plan_server::findings_sort, drives SortQueue (the API pinned in doc/plans/briefs/findings-rethink/findings-sessions/l1-sorter.md "Pinned queue API": SortSpawner::start_sort(feature, ids, SortMode), stop(session), finish(session) -> SortFinish and changed(feature); SortQueue::new(spawner, setting, unsorted, recheck, clock); request(feature, Trigger) -> Requested; session_ended(session); background_slot_freed(); tick(); state(feature) -> SortState) with a recording SortSpawner, closures for the setting and the unsorted and recheck ids, and a test clock.
        - web/src/plan/trace/findings-sort.contracts.test.tsx mounts the Findings page as web/src/plan/trace/pages.test.tsx does, with a clone of the trace fixture whose findings_sort field the test sets, and fetch mocked; it pushes trace_changed through a fake planSocketAtom socket the way web/src/plan/trace/state.test.ts does.
        The contracts are red at freeze: no FindingsSort kind, no sort queue, no SortSpawner::finish or changed, no findings_sort wire field, no AuthoringStart::Findings, and a findings chip starts loom-plan:refine.
      files:
        - "loom/src/plan_server/findings_sort/**"
        - "loom/src/plan_session/**"
        - "loom/src/plan_server/summaries/**"
        - "loom/src/plan_server/chat/**"
        - "loom/src/plan_server/guidance/**"
        - "loom/src/plan_server/mod.rs"
        - "loom/src/plan_server/routes.rs"
        - "loom/src/plan_server/services.rs"
        - "loom/src/plan_server/trace/**"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/review/**"
        - "loom/src/plan_server/commands/**"
        - "loom/src/commands/status/web/config_api/**"
        - "loom/src/planning/guidance/**"
        - "loom/src/user_config/**"
        - "loom/src/fs/work_dir/config_sections/plan_config.rs"
        - "loom/src/assets/mod.rs"
        - "loom/tests/planning_guidance_contracts.rs"
        - "loom/tests/plan_session_confinement.rs"
        - "loom/tests/plan_session_confinement/findings.rs"
        - "plan-plugin/skills/**"
        - "web/src/plan/api/schema-trace.ts"
        - "web/src/plan/api/fixtures/trace.json"
        - "web/src/plan/help/sample-trace.ts"
        - "web/src/plan/trace/**"
        - "web/src/api/fixtures/config.json"
        - "web/src/components/settings-model.ts"
        - "web/src/components/settings-plan-section.test.ts"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_confinement"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test src/plan src/api src/components"
          timeout_secs: 2400
        - 'bun web/node_modules/.bin/markdownlint-cli2 "plan-plugin/skills/*/SKILL.md"'
        - "cmp loom/src/plan_server/wire/fixtures/trace.json web/src/plan/api/fixtures/trace.json"
        - "test -f plan-plugin/skills/sort-findings/SKILL.md"
        - "test -f plan-plugin/skills/findings/SKILL.md"
        - "rg -qF 'Resolves:' plan-plugin/skills/metaplan/SKILL.md && rg -qF 'Resolves:' plan-plugin/skills/plan/SKILL.md"
        - "rg -q 'findings apply' plan-plugin/skills loom/src/planning/guidance loom/src/plan_session; test $? -eq 1"
      before_stage:
        - command: "test ! -e loom/src/plan_server/findings_sort"
          description: "no sort service exists before the stage"
      after_stage:
        - command: "rg -qF 'apply_result_file' loom/src/plan_server/findings_sort/spawner.rs"
          description: "the real spawner applies the sort's result in the server process"
      artifacts:
        - "loom/src/plan_server/findings_sort/mod.rs"
        - "loom/src/plan_server/findings_sort/queue.rs"
        - "loom/src/plan_server/findings_sort/spawner.rs"
        - "loom/src/plan_server/findings_sort/route.rs"
        - "loom/src/planning/guidance/sort.rs"
        - "loom/tests/plan_session_confinement/findings.rs"
        - "plan-plugin/skills/findings/SKILL.md"
        - "plan-plugin/skills/sort-findings/SKILL.md"
        - "web/src/plan/trace/findings-sort.tsx"
      wiring:
        - source: "loom/src/plan_server/trace/mod.rs"
          pattern: 'path: "/api/findings/sort"'
          literal: true
          description: "the Sort now route is registered beside the other findings routes"
        - source: "loom/src/planning/guidance/plugin.rs"
          pattern: "skills/sort-findings/"
          literal: true
          description: "the sort session is provisioned with the sort-findings skill"
        - source: "loom/src/user_config/keys.rs"
          pattern: 'name: "plan.findings_sort"'
          literal: true
          description: "the setting is a registered config key"
      reachable:
        - symbol: "request_sort"
          from: "trace_route"
          description: "the trace load (GET /api/trace/<feature>) requests a sort; trace_route imports request_sort with a use line so the source graph binds the call"
        - symbol: "apply_result_file"
          from: "loom/src/plan_server/findings_sort/spawner.rs"
          description: "the real spawner's finish applies the ended sort's result in the server process"
      contracts:
        - id: findings-start-names-the-findings-skill
          file: loom/src/planning/guidance/findings_start_contract_tests.rs
          scenario: "the guidance for AuthoringStart::Findings { ids: [F-1, F-2], group: None } names loom-plan:findings, contains both entries' texts and says statuses change only through loom plan findings set; AuthoringStart::Message names loom-plan:refine"
          rejects: "a findings start that renders the refine skill or loses the chosen findings"
        - id: findings-chip-starts-findings-skill
          file: loom/src/plan_server/guidance/findings_start_contract_tests.rs
          scenario: "authoring_in_feature with offer None and a first message carrying a findings attachment for [F-1, F-2]: the opening names loom-plan:findings and holds both entries' texts and the typed text after them; the same call with offer Some('plan-follow-ups') and the same message still names loom-plan:findings; a first message with only a document attachment names loom-plan:refine"
          rejects: "a chat whose start ignores the findings chip, lets an offer win over it, or drops the typed text"
        - id: sort-shares-the-background-slot
          file: loom/src/plan_session/bridge/sort_capacity_contract_tests.rs
          scenario: "with a FindingsSort session active: starting an Authoring session succeeds, starting a Summary or a second FindingsSort fails with BridgeError::Busy; with a Summary active: a FindingsSort start is Busy and Authoring succeeds; with a chat and a sort both active, the chat's snapshot and session id are unchanged and the sort has no chat snapshot"
          rejects: "a sort counted as a chat, which blocks the person's Discuss in chat or replaces their chat, or a sort that runs beside a summary rebuild"
        - id: sort-queue-honours-setting-and-runs-one
          file: loom/src/plan_server/findings_sort/queue_contract_tests.rs
          scenario: "setting auto: requesting alpha twice and beta once (Trigger::TraceLoad) starts alpha once, then beta after alpha's session ends, never two at a time; setting manual: a TraceLoad request is Ignored and a SortNow request starts one; setting off: neither starts anything and SortNow answers Refused; a PlanDone request starts a SortMode::Recheck over the recheck ids even when the unsorted ids are empty, and starts nothing when the recheck ids are empty too"
          rejects: "a queue that starts duplicate or concurrent sorts, or ignores the manual and off settings, or never rechecks after a plan is done"
        - id: failed-sort-is-not-retried-by-load
          file: loom/src/plan_server/findings_sort/queue_contract_tests.rs
          scenario: "auto: alpha's session ends and the recording spawner's finish answers NoResult: state failed with detail 'ended without a result'; a second TraceLoad request with the same unsorted ids is Ignored; a SortNow request starts one; a TraceLoad after a new unsorted id appears starts one; a session still running when tick() runs 20 minutes later on the test clock is stopped through SortSpawner::stop and the state reads failed 'the sort timed out'"
          rejects: "a queue that bills a new session on every page load after a failure, or lets a hung sort hold the background slot"
        - id: sort-run-covers-every-batch
          file: loom/src/plan_server/findings_sort/queue_contract_tests.rs
          scenario: "auto with 41 unsorted ids: a TraceLoad starts one sort over the first 40; finish answers Applied {applied: 39, refused: 1} and the unsorted closure now returns the refused id and the 41st: the next start holds only the 41st id; finish Applied {applied: 1, refused: 0} with the refused id still unsorted ends the run with state failed '1 decision was refused', and a following TraceLoad with that same unsorted set is Ignored; PlanDone with 45 recheck ids starts a Recheck over 40 then one over the other 5; changed(feature) is recorded for queued, running and each end"
          rejects: "a queue that stops after 40 ids, resends a refused id in the same run, retries the same refused set on every page load, or changes state without telling the page"
        - id: sort-state-and-sort-now
          file: web/src/plan/trace/findings-sort.contracts.test.tsx
          scenario: "findings_sort running: the page shows 'Sorting' and the Not sorted yet group's 'Sort now' button is disabled with a reason; failed with detail 'no session could start': the reason text shows and 'Sort now' posts once to /api/findings/sort with the feature; off: no 'Sort now' button and the reason line names the setting; a page mounted once with state idle follows a trace_changed message whose refetch answers queued, then one answering failed 'ended without a result', showing 'Sorting' then that reason without a remount"
          rejects: "a page that hides why findings are unsorted, offers Sort now while a sort runs or while sorting is off, or stays on Sorting after the queue failed"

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
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md. Stage-time checks of the help dialog are jsdom tests only (web/dist is not rebuilt here); integration-verify renders it at the skill's viewport widths in one light and one dark theme.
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
        - "rg -qF 'loom plan findings' README.md"
        - "rg -qF 'Resolves:' doc/product/feat-planner/section_03.md"
        - "rg -qF 'Discuss in chat' web/src/plan/ui/DESIGN.md"
        - "rg -q 'Verify with Claude|Address the findings|Review the feature|loom-plan:review|address-findings' doc/product README.md web/src/plan/ui/DESIGN.md; test $? -eq 1"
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
        LOGIC PROBE: before loom check and the reviewers, one logic prober over loom/src/planning/findings/** (apply rules with the submitted batch, the locked writers and result consumption, transforms, import), loom/src/plan_server/trace/** (routes) and loom/src/plan_server/findings_sort/** (queue); its Probe Report goes into exactly one first-round reviewer brief, the reviewer covering those files.
        FIRST: cd web && bun run build, so web/dist matches the merged sources; then run loom check integration-verify once. Zero tolerance; nothing is pre-existing.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents (opus): security (agent-written finding text into prompts and the page, the CLI, the routes and the server-side sort apply as ledger writers, the sort session's permissions), architecture and concurrency (ledger lock and hash guard across routes, CLI and import; the background slot and queue), test coverage, and UI (loads loom-frontend-design: the Findings page, selection bar, chat chip, sort state, help). Fix every finding with an engineer agent of the tier the fix needs (Claude only; UI fixes load loom-frontend-design); every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL (from this session's shell, after the builds; the builds are cd web && bun run build, then cargo build --manifest-path loom/Cargo.toml, in that order, because the binary embeds web/dist; then set bin="$(cargo metadata --manifest-path loom/Cargo.toml --format-version 1 --no-deps | jq -r .target_directory)/debug/loom" (CARGO_TARGET_DIR may move it; read target_directory from that JSON another way if jq is missing) and confirm "$bin" is newer than web/dist/index.html): in a scratch git project under $LOOM_SCRATCH_DIR with a TypeScript or Python source tree, a feature doc/product/demo/index.md, a plan doc/plans/demo/DONE-PLAN-one.md and its run review doc/plans/demo/REVIEW-PLAN-one.md (items with evidence, a leading path:line, an open question), run "$bin" config --project -k plan.findings_sort manual from inside the scratch project (the worktree binary: the loom on PATH does not know the key, and without --project it would write the real ~/.loom/config.toml), start that same binary's loom plan on it, and check: the review is imported on load with Where and Importance; Sort now runs a sort that groups the entries on disk and on the page (or, where no Claude session can start in this sandbox, say so, confirm the page shows the reason and every action still works, and rely on the sort-result-applies-once and sort-run-covers-every-batch contracts for the deterministic result-to-ledger path); run cargo test --manifest-path loom/Cargo.toml --test plan_session_confinement with LOOM_TEST_REQUIRE_SANDBOX_FREE=1 where srt can start here, and say so when it cannot; Drop, Move to group and Reopen write the ledger; Discuss in chat adds one findings chip and sends nothing; a plan with Resolves: makes its findings planned, and renaming it DONE- makes them done; moving the plan into doc/plans/demo/archive/ keeps every action. Rendered UI: put a temporary new-format doc/plans/<feature>/findings.md with two groups, a Not sorted yet entry and a Closed by Claude entry into this worktree's doc/ (remove it afterwards; never commit it), then run scripts/plan-screens.sh --worktree-doc --themes=ledger,graphite "$bin" "$LOOM_SCRATCH_DIR/screens" /f/<feature>/findings at the loom-frontend-design widths, and look at the sort state and the help dialog's Findings topic the same way. Run scripts/plan-journeys.sh and scripts/hosted-journeys.sh "$bin" "$LOOM_SCRATCH_DIR/hosted-journeys" where the host allows (say which journeys could not start; the hosted roles journey loads /api/trace/<feature> as each role).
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
        - command: "cd web && bun run test:browser"
          timeout_secs: 900
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/planner-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST="$d" node scripts/bundle-check.mjs && diff -r "$d" dist'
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
        START with loom memory pending --group; read the plan's Overview, common.md's decisions, and the knowledge sections they touch: architecture/planner-findings-selection-and-import.md (replace it with the sorted-findings design: ledger format, import and past-run import, Resolves, routes, CLI, the sort session, the findings chat), the findings parts of architecture/planning-trace.md, the offer and skill lists in architecture/planner-feature-screens.md and architecture/planning-document-model.md (both still name Verify with Claude, Address the findings or their skills), the findings items of concerns/planning-document-model-followups.md and concerns/planner-follow-ups-followups.md, the planner entry in entry-points.md, architecture/planner-presence-and-people.md only if a memory names it, and concerns/planner-hosted-review-followups.md (close the findings board items). Rewrite each to the merged design with replace-section; history of the deleted board goes only to a mistakes file if a memory records a mistake.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated.
        Then curate mistakes (prevention rules), patterns, decisions and conventions via loom knowledge update. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link.
        Update README sections for changed behaviour if findings-docs or integration-verify left a gap; if nothing user-facing changed elsewhere, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "rg -q -i 'Verify with Claude|Address the findings|ReviewFeature|AddressFindings' doc/loom/knowledge --glob '!mistakes.md' --glob '!mistakes/**' --glob '!INDEX.md'; test $? -eq 1"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-07: Claude opus, Codex gpt-6.2-astra; 1 round, review addressed

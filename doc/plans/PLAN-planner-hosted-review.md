# Plan: Planner hosted-mode review fixes

Implements: none

## Overview

The operator reviewed the hosted planner, which is being used to build itself, and raised sixteen
issues. They cover:

- a stale "unfinished draft" prompt for a feature that is already complete;
- a poorly ordered and poorly styled Home page;
- a findings board that reads as broken;
- confusing web fetch settings;
- unreliable shared pointers, look-alike person colours and unlabelled pointers;
- follow mode that stops when the followed person changes feature;
- a chat composer that cannot attach files from the computer;
- no visible way to ask someone for a review or to chat with a person;
- a bare inbox, and help that says nothing about hosted mode;
- poor nickname and avatar components.

Four implementation stages run in parallel on disjoint files. A fifth stage writes help, spec, README
and design-record text once their work has merged. Integration verification and knowledge
distillation close the plan.

The decisions D1 to D15, the review as numbered issues, and the exploration evidence are in
`doc/plans/briefs/planner-hosted-review/common.md`. Every worker reads it first. The YAML is
authoritative wherever it and the prose differ.

## Goals

- Every one of the sixteen issues is fixed, and the fix is visible in the running planner.
- Design pieces go to the tiers the operator named:
  - Home: opus at effort high.
  - Room composer: fable at effort medium.
  - Inbox: opus at effort medium.
  - People UI: opus at effort high.
  - Every UI worker loads `loom-frontend-design` first.
- Well-specified Rust backend pieces go to codex (gpt-6.1-terra, or gpt-6.2-sol for the
  security-sensitive upload ownership). All UI work, the presence engine and every fix go to Claude.
- Non-goals: no new collaboration features beyond what each issue needs. There is no direct
  messaging, no invite links, and no web fetch restriction per feature.

## Issue map

| Issue | Decision | Stage |
| --- | --- | --- |
| 1 stale draft prompt | D1, D2 | home-and-drafts |
| 2, 3 Home layout and styling | D3 | home-and-drafts |
| 4 findings "To verify" | D4 | findings-and-fetch |
| 5 web fetch settings | D5, D6 | findings-and-fetch |
| 6, 8 pointers | D7 | presence |
| 7 colours | D8 | presence |
| 9 follow across features | D9 | presence |
| 16 nickname, avatar, menus | D10 | presence |
| 10, 13 chat input, attach from computer | D11 | collaboration |
| 12 chatting with people | D12 (chat panel), D10 (Mention in chat) | collaboration, presence |
| 11 asking for review or comment | D13 | collaboration |
| 14 inbox empty state | D14 | collaboration |
| 15 help | D15 | help-and-docs |

## Exploration findings (summary; evidence in common.md and the briefs)

- **Issue 1.** Kickoff drafts are JSON files under the planner runtime directory.
  `Files::landed` (`loom/src/plan_server/chat/drafts/store.rs:93`) clears a feature draft only when
  its session ended through the done fence. The `planner-collaboration` draft ended some other way,
  so it never clears. "Delete for good" on it would unlink the committed
  `doc/product/planner-collaboration/index.md` (`drafts/delete.rs::remove_written`).
- **Issue 4.** The findings data path works. Every finding imported from a run review has no
  Evidence and no Severity, so it lands in "To verify". The only actions there are an agent session
  and a one-at-a-time dismiss. With 107 open entries in `doc/plans/planner-collaboration/findings.md`,
  the board looks unusable.
- **Issue 5.** `ask` is the default mode. `listed` allows listed hosts without asking but still asks
  about every other host, and no mode refuses unlisted hosts. Hosted mode silently maps an unknown
  mode to `ask`.
- **Issues 6 to 9.** The presence lead's brief lists ten root causes. The main ones:
  - a selection replaces the pointer;
  - pointers are silently gated by the chat location;
  - pointers are never replayed to someone who arrives later;
  - motion is 8 Hz with an ease-out per sample;
  - labels fade after 3 s;
  - the palette clusters in dark blue and violet;
  - follow edges are scoped to one feature on both server and web.
- **Issues 10 to 14.** The room composer filters out file attachments, and the server's room post
  accepts document attachments only. Uploads record no owner. In open mode the review request is
  hidden once someone has been asked. The inbox empty state is one sentence.
- **Issue 15.** Help has nine topics and none of them mentions hosted mode.

## Execution Diagram

```mermaid
graph LR
    home-and-drafts --> help-and-docs
    findings-and-fetch --> help-and-docs
    presence --> help-and-docs
    collaboration --> help-and-docs
    help-and-docs --> integration-verify
    integration-verify --> knowledge-distill
```

`home-and-drafts` & `findings-and-fetch` & `presence` & `collaboration` run concurrently.

The four parallel stages share no file except `loom/maintainability-baseline.txt`, which no stage
owns: the pre-commit hook lowers a shrunk row and stages it with the commit. Rows are never raised,
so a merge conflict there resolves to the lower value of each row.

## Stages

There is no knowledge-bootstrap stage. The planner's tier-1 and tier-2 knowledge
(`architecture/planner-*.md`) already describes this code, and the exploration was done for this
plan.

### 1. home-and-drafts (issues 1, 2, 3)

- **Why it is a separate stage: Q4.** Combined with the other three parallel stages, the work would
  pass 500,000 tokens of context once review rounds are counted. Its files do not overlap theirs.
- **Workers.**
  - W1 (codex terra): the server rule. A draft that is not live and whose target is committed has
    landed. "Delete for good" refuses committed work.
  - W2 (opus, effort high, operator-pinned): the Home redesign.
- **Risk checklist.**
  - Lifecycle: committed versus half-written drafts. Covered by contracts
    `committed-feature-draft-lands` and `uncommitted-draft-stays`.
  - Filesystem: the delete path. Covered by `delete-for-good-spares-committed-work`.
  - Reachability: Home order. Covered by `home-leads-with-the-invitation`.

### 2. findings-and-fetch (issues 4, 5)

- **Why it is a separate stage: Q4,** as for stage 1. Its files are disjoint from the others.
- **Workers.**
  - W1 (codex terra): the route `POST /api/findings/status-many` and word-boundary titles.
  - W2 (codex terra): the `only` fetch mode and honest configuration.
  - W3 (sonnet): the findings board and web fetch pane UI.
- **Risk checklist.**
  - Check-then-use: one hash for a batch. Covered by `bulk-dismiss-is-all-or-nothing`.
  - Untrusted input: duplicate and oversized id lists. Covered by `bulk-dismiss-refuses-bad-id-lists`.
  - Configuration propagation: `only` must have an effect, and an unknown mode must be reported.
    Covered by `only-mode-refuses-unlisted-hosts` and `hosted-check-reports-unknown-fetch-mode`.
  - Reachability: the UI sends one batch request and the pane shows the commands. Covered by
    `findings-bulk-dismiss-sends-one-request` and `hosted-fetch-pane-shows-commands`.

### 3. presence (issues 6, 7, 8, 9, 16, and "Mention in chat" for 12)

- **Why it is a separate stage: Q4.** It is the largest stage.
- **Workers.** One `loom-lead-engineer` owns the presence engine (server presence, wire, pointer and
  follow web code, palette) with a team of at most three Claude workers. W2 (opus, effort high)
  owns the people UI.
- **Risk checklist.**
  - Lifecycle: follow across features, and a late arrival seeing an existing pointer. Covered by
    `follow-moves-with-the-target` and `late-arrival-sees-last-pointer`.
  - Access: `FollowMoved` must not leak a feature the follower cannot see. Covered by
    `follow-move-respects-access`.
  - Colours: covered by `eight-people-are-distinguishable`.
  - Pointer behaviour: covered by `selection-does-not-replace-pointer` and `pointer-label-stays`.
  - Web follow: covered by `follower-navigates-to-new-feature`.
  - Reachability: the person card. Covered by `person-card-mentions-in-chat`.
- **Expected run time.** Probably 80 to 90 minutes: one lead chain of design, then two waves of
  workers, then one review round. It cannot be split further without the lead losing ownership of
  the follow protocol across server and web.

### 4. collaboration (issues 10, 11, 12, 13, 14)

- **Why it is a separate stage: Q4.**
- **Workers.**
  - W1 (codex sol): room posts take uploaded files, uploads record their uploader, and the review
    candidate cap rises to 50.
  - W2 (fable, effort medium, operator-pinned): the room composer and the chat panel's guidance.
  - W3 (opus, effort medium, operator-pinned): the inbox, the review entry point and the comment
    placeholder.
- **Risk checklist.**
  - Untrusted input and access: another person's upload id. Covered by
    `room-refuses-foreign-upload`.
  - Reachability: a file reaches the room. Covered by `room-post-carries-own-upload` and
    `room-composer-sends-dropped-file`.
  - UI reachability: covered by `inbox-empty-state-explains` and `request-review-stays-visible`.

### 5. help-and-docs (issue 15, plus the documents for every decision)

- **Why it is a separate stage: Q1.** The help text and the spec must describe the merged behaviour
  of stages 1 to 4, and their copy is settled only when those stages have merged.
- **Workers.**
  - W1 (sonnet): help.
  - W2 (sonnet): product spec, README and `web/src/plan/ui/DESIGN.md`.
- **Risk checklist.** Reachability, so that help can be found. Covered by
  `help-has-working-together-topic`.

### Integration Verification

This stage does the following:

- rebuilds `web/dist`;
- runs the full Rust and web suites, lint, format and docs;
- runs reviewers over security (upload ownership, presence access, the new route), architecture and
  UI;
- runs functional checks: screens rendered at several widths, and the hosted journeys wherever the
  host job can start them.

### Knowledge Distillation

This stage folds the stage memories into the planner knowledge. That covers drafts, findings triage,
web fetch modes, presence and follow, rooms and attachments, the inbox, and help.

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
    - id: home-and-drafts
      name: "Stale drafts and the Home page"
      summary: "A finished feature no longer shows up as an unfinished draft, Delete for good can no longer remove committed work, and Home leads with a redesigned Start a conversation band above a cleaner Unfinished list and Standalone plans table."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: []
      description: |
        Fix issues 1, 2 and 3 of the plan (doc/plans/IN_PROGRESS-PLAN-planner-hosted-review.md once loom run has started, doc/plans/PLAN-planner-hosted-review.md before). doc/plans/briefs/planner-hosted-review/common.md holds decisions D1 to D3 and the design direction; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md: keep the planner design language (web/src/plan/ui/DESIGN.md, web/src/plan/ui/design.css, theme tokens in web/src/aurora-ui/shared/styles/tokens*.css; reference screen: the /new threshold). Verify rendered output at the skill's viewport widths in one light and one dark theme (scripts/plan-screens.sh).
        LANES: start one codex unit (W1, gpt-6.1-terra, effort high) with a one-line prompt naming its absolute brief path, and in the same message spawn W2 as loom-senior-software-engineer with model opus and effort high (the operator pinned opus/high for the Home design). Codex runs no git and touches no .loom/ path: after the unit run git status --short and revert anything outside its owned files. A codex timeout is re-split against the partial tree.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | committed drafts land, delete spares committed work | codex terra | loom/src/plan_server/chat/drafts/store.rs; loom/src/plan_server/chat/drafts/delete.rs; loom/src/plan_server/chat/tests_dispatch/drafts.rs | common.md | doc/plans/briefs/planner-hosted-review/home-and-drafts/w1-draft-landed.md |
        | W2 | Home redesign | senior (opus, effort high) | web/src/plan/home/** | common.md | doc/plans/briefs/planner-hosted-review/home-and-drafts/w2-home-design.md |

        AFTER THE WAVE (main agent, in order): run the stage's acceptance module filters (cargo test --lib plan_server::chat:: and vitest src/plan/home). Send every failure in codex-written code to ONE loom-software-engineer fix worker (sonnet); UI failures go to a loom-software-engineer that loads loom-frontend-design first; a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round (loom-code-reviewer, opus, plus one reviewer that loads loom-frontend-design for the Home UI). Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompts): the committed check runs git without a shell and treats a failed git as not committed; a live draft never lands; remove_written refuses before anything is removed; Home keeps the may_create and canAuthorAtom behaviour and the "Start a conversation" link name; no colour literals.
        INVARIANTS: a draft whose target exists but is not committed stays listed; Delete for good never unlinks a file committed at HEAD.
        INTEGRITY: expected edits only to web/src/plan/home/home.test.tsx, web/src/plan/home/drafts-shelf.test.tsx and the standalone-*.test.tsx files (new structure); additions only to loom/src/plan_server/chat/tests_dispatch/drafts.rs. An edit to any *.contracts.test.tsx or *contract_tests.rs from an earlier plan is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/plan_server/chat/drafts/landed_contract_tests.rs is a child module of plan_server::chat::drafts. It builds a temporary git repository with a docs root and a PlanContext the way loom/src/plan_server/chat/tests_dispatch/drafts.rs does (copy its helpers' approach, never from memory), writes kickoff draft JSON files under the runtime kickoffs directory in the shape drafts::create writes them (size feature, target doc/product/alpha/index.md, finished false, live false), and lists drafts through the function GET /api/kickoffs calls (drafts::list). It calls drafts::delete::remove_written(root, target) for the delete case.
        - web/src/plan/home/home-order.contracts.test.tsx mounts the Home route as web/src/plan/home/home.test.tsx does, with one feature, one kickoff draft in kickoffDraftsAtom, and authoring allowed.
        The contracts are red at freeze: today a committed feature draft stays listed, remove_written deletes a committed file, and Home renders the Unfinished section before the invitation.
      files:
        - "loom/src/plan_server/chat/drafts/**"
        - "loom/src/plan_server/chat/drafts.rs"
        - "loom/src/plan_server/chat/tests_dispatch/drafts.rs"
        - "loom/src/plan_server/hosted/membership/creation.rs"
        - "web/src/plan/home/**"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/home"
          timeout_secs: 1200
        - "rg -qF 'is committed' loom/src/plan_server/chat/drafts/delete.rs"
      contracts:
        - id: committed-feature-draft-lands
          file: loom/src/plan_server/chat/drafts/landed_contract_tests.rs
          scenario: "a feature draft (finished false, live false) whose target doc/product/alpha/index.md exists and is committed at HEAD of the temporary repository; drafts::list returns no entry for its session and its draft file is gone"
          rejects: "a landed rule that still requires the done-fence finish for feature drafts, so a feature completed through other sessions keeps prompting as an unfinished draft"
        - id: uncommitted-draft-stays
          file: loom/src/plan_server/chat/drafts/landed_contract_tests.rs
          scenario: "the same draft with doc/product/alpha/index.md written but never committed, and a second draft with live true whose target is committed: drafts::list lists both sessions"
          rejects: "a rule that clears a draft whenever its target file exists, or that clears a live draft, losing half-written work"
        - id: delete-for-good-spares-committed-work
          file: loom/src/plan_server/chat/drafts/landed_contract_tests.rs
          scenario: "remove_written(root, \"doc/product/alpha/index.md\") with that file committed at HEAD returns Err whose text contains 'is committed' and the file still exists with its bytes unchanged"
          rejects: "a delete that unlinks a committed feature document because only locked plan spellings are refused"
        - id: home-leads-with-the-invitation
          file: web/src/plan/home/home-order.contracts.test.tsx
          scenario: "Home with one feature and one draft: the link named 'Start a conversation' precedes, in document order, the heading 'Unfinished', which precedes the first feature card link"
          rejects: "a Home that still renders the Unfinished section above the Start a conversation pane, or keeps the invitation inside the feature card grid after the drafts"

    - id: findings-and-fetch
      name: "Findings you can act on, and honest web fetch settings"
      summary: "The findings board explains what To verify means, offers Verify with Claude, links each unchecked finding to its passage and dismisses many at once; web fetches gain an 'only listed domains' mode, and hosted Settings shows what the operator chose and the exact commands to change it."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: []
      description: |
        Fix issues 4 and 5 of the plan (doc/plans/IN_PROGRESS-PLAN-planner-hosted-review.md once loom run has started, doc/plans/PLAN-planner-hosted-review.md before). doc/plans/briefs/planner-hosted-review/common.md holds decisions D4 to D6 and the design direction; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md: keep the planner design language (web/src/plan/ui/DESIGN.md, web/src/plan/ui/design.css, theme tokens; reference screen: the /new threshold). Verify rendered output at the skill's viewport widths in one light and one dark theme (scripts/plan-screens.sh).
        LANES: start two codex units in ONE wave (W1 and W2, gpt-6.1-terra, effort high), each with a one-line prompt naming its absolute brief path, and in the same message spawn W3 as loom-software-engineer (sonnet). W3 starts at once against the interfaces pinned in its brief. Codex runs no git and touches no .loom/ path: after each unit run git status --short and revert anything outside its owned files. A codex timeout is re-split against the partial tree.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | bulk status route, imported titles | codex terra | loom/src/plan_server/trace/status_route.rs; loom/src/plan_server/trace/status_many_route.rs; loom/src/plan_server/trace/mod.rs; loom/src/plan_server/trace/status_tests.rs; loom/src/planning/findings/import.rs; loom/src/planning/findings/import_tests.rs | common.md | doc/plans/briefs/planner-hosted-review/findings-and-fetch/w1-findings-route.md |
        | W2 | only fetch mode, config text, hosted check | codex terra | loom/src/plan_session/web_fetch.rs; loom/src/plan_session/web_fetch_tests.rs; loom/src/user_config/keys_hosted.rs; loom/src/plan_server/hosted/check.rs; loom/src/plan_server/hosted/check_tests.rs; loom/src/plan_server/web_fetch/mod.rs; loom/src/plan_server/web_fetch/tests.rs; loom/src/plan_session/bridge/fetches.rs | common.md | doc/plans/briefs/planner-hosted-review/findings-and-fetch/w2-fetch-only-mode.md |
        | W3 | findings board and web fetch pane | sonnet | web/src/plan/trace/findings-*; web/src/plan/settings/web-fetch-section.tsx; web/src/plan/settings/web-fetch-section.test.tsx; web/src/plan/settings/allowlist-panel.tsx; web/src/plan/settings/web-fetch-policy.ts; web/src/plan/settings/settings-dialog.tsx; web/src/plan/api/schema-web-fetch.ts; web/src/plan/chat/permission-fetch.tsx; web/src/plan/chat/permission-fetch.test.tsx; web/src/plan/run/hosted.contracts.test.tsx | common.md | doc/plans/briefs/planner-hosted-review/findings-and-fetch/w3-findings-and-fetch-ui.md |

        AFTER THE WAVE (main agent, in order): run the stage's acceptance module filters. Send every failure in codex-written code to ONE loom-software-engineer fix worker (sonnet); UI failures to a loom-software-engineer that loads loom-frontend-design first; a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round (loom-code-reviewer, opus, plus one reviewer that loads loom-frontend-design for the findings board and the Settings pane). Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompts): status-many checks access before reading the ledger, reads once, applies every id to that read and saves once; its messages and conflict answer match the single route; only never consults the session grant and never shows a card; every exhaustive match on FetchMode has the new arm; the hosted check reports an unknown mode instead of defaulting; the hosted pane never offers an edit.
        INVARIANTS: a batch dismissal writes all of its ids or none; an unlisted host is never fetched under only, whatever the session grant says.
        INTEGRITY: expected edits are web/src/plan/run/hosted.contracts.test.tsx (only its web fetch assertions: the old "Set by your operator" heading and hosts shown in every mode; the operator asked for the new copy in issue 5), web/src/plan/settings/web-fetch-section.test.tsx (heading and mode list), web/src/plan/trace/findings-board.test.tsx and findings-model.test.ts (new structure), web/src/plan/chat/permission-fetch.test.tsx (no Always allow in hosted mode); additions only to the Rust test files W1 and W2 own. Any other edit to an existing contract file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/plan_server/trace/status_many_contract_tests.rs, a child module of plan_server::trace, calls the new handler plan_server::trace::status_many_route::status_many_route(&ApiRequest) in process, building the request, the feature alpha and its ledger doc/plans/alpha/findings.md with entries F-1, F-2 and F-3 the way loom/src/plan_server/trace/status_tests.rs does (copy its helpers' approach). The body is {"feature": "alpha", "ids": [...], "hash": <normalized_hash of the ledger>, "status": {"kind": "dismissed", "detail": "noise"}}.
        - loom/src/plan_session/web_fetch_only_contract_tests.rs, a child module of plan_session, builds FetchPolicy::validated(FetchMode::Only, &["docs.example.org".to_owned()]) and calls settle(&fetch_view(&json), granted) with WebFetch inputs shaped as loom/src/plan_session/web_fetch_tests.rs builds them.
        - loom/src/plan_server/hosted/check_fetch_contract_tests.rs, a child module of plan_server::hosted, runs the hosted configuration check the way loom/src/plan_server/hosted/check_tests.rs does, with plan.web_fetch_mode set in the project file.
        - web/src/plan/trace/findings-bulk.contracts.test.tsx mounts the findings page as web/src/plan/trace/findings-board.test.tsx does, with a trace holding three unverified findings F-1, F-2, F-3 and fetch mocked.
        - web/src/plan/settings/web-fetch-hosted.contracts.test.tsx mounts the web fetch section as web/src/plan/settings/web-fetch-section.test.tsx does, in hosted mode, with GET /api/web-fetch mocked.
        The contracts are red at freeze: no status-many route, no Only mode, the hosted check maps an unknown mode to ask, no selection on the board, and the hosted pane shows the old heading with hosts in every mode.
      files:
        - "loom/src/plan_server/trace/**"
        - "loom/src/planning/findings/import.rs"
        - "loom/src/planning/findings/import_tests.rs"
        - "loom/src/plan_session/web_fetch.rs"
        - "loom/src/plan_session/web_fetch_tests.rs"
        - "loom/src/plan_session/web_fetch_only_contract_tests.rs"
        - "loom/src/plan_session/mod.rs"
        - "loom/src/plan_session/bridge/fetches.rs"
        - "loom/src/user_config/keys_hosted.rs"
        - "loom/src/plan_server/hosted/check.rs"
        - "loom/src/plan_server/hosted/check_tests.rs"
        - "loom/src/plan_server/hosted/check_fetch_contract_tests.rs"
        - "loom/src/plan_server/hosted/mod.rs"
        - "loom/src/plan_server/web_fetch/**"
        - "web/src/plan/trace/**"
        - "web/src/plan/settings/**"
        - "web/src/plan/api/schema-web-fetch.ts"
        - "web/src/plan/chat/permission-fetch.tsx"
        - "web/src/plan/chat/permission-fetch.test.tsx"
        - "web/src/plan/run/hosted.contracts.test.tsx"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::trace::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::findings::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::web_fetch"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::web_fetch::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::hosted::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/trace src/plan/settings src/plan/chat/permission-fetch.test.tsx src/plan/run"
          timeout_secs: 1200
        - "rg -qF 'Only' loom/src/plan_session/web_fetch.rs"
        - "rg -qF 'Chosen by whoever runs this planner' web/src/plan/settings/web-fetch-section.tsx"
      wiring:
        - source: "loom/src/plan_server/trace/mod.rs"
          pattern: "/api/findings/status-many"
          literal: true
          description: "the bulk status route is registered in the trace route table"
        - source: "web/src/plan/trace/findings-actions.ts"
          pattern: "/api/findings/status-many"
          literal: true
          description: "the findings board posts the bulk route"
      contracts:
        - id: bulk-dismiss-is-all-or-nothing
          file: loom/src/plan_server/trace/status_many_contract_tests.rs
          scenario: "ids [F-1, F-2] with the ledger hash: the answer is a success, and the ledger now reads Status: dismissed with reason noise for F-1 and F-2 and open for F-3; then ids [F-3, F-99] with the new hash: the answer is 400 and the ledger text is byte-identical to before that call"
          rejects: "a route that writes each id as it goes and stops at the unknown one, leaving F-3 dismissed after a 400"
        - id: bulk-dismiss-refuses-bad-id-lists
          file: loom/src/plan_server/trace/status_many_contract_tests.rs
          scenario: "ids [F-1, F-1], an empty ids list, and 201 distinct ids each answer 400 and leave the ledger unchanged"
          rejects: "a route that accepts duplicate, empty or unbounded id lists"
        - id: only-mode-refuses-unlisted-hosts
          file: loom/src/plan_session/web_fetch_only_contract_tests.rs
          scenario: "under Only with docs.example.org listed: a fetch of https://docs.example.org/x settles to the Listed rule; a fetch of https://other.example.com/ settles to a refusal whose message contains 'limited to the listed domains' and other.example.com, also when granted is true; with_host(\"a.example\") on that policy keeps mode Only"
          rejects: "an Only mode treated as Listed, which still shows a card (or honours the session grant) for an unlisted host"
        - id: hosted-check-reports-unknown-fetch-mode
          file: loom/src/plan_server/hosted/check_fetch_contract_tests.rs
          scenario: "plan.web_fetch_mode = \"only\" in the project file yields a hosted config whose fetch policy mode is Only; plan.web_fetch_mode = \"sometimes\" makes the check report a problem line containing plan.web_fetch_mode and sometimes"
          rejects: "a hosted check that silently maps an unknown or new mode to ask"
        - id: findings-bulk-dismiss-sends-one-request
          file: web/src/plan/trace/findings-bulk.contracts.test.tsx
          scenario: "select F-1 and F-2 with their checkboxes in the To verify lane, press the 'Dismiss 2 selected' button, type a reason and confirm: fetch is called exactly once with POST /api/findings/status-many and a JSON body whose ids are [F-1, F-2] and whose status is {kind: dismissed, detail: <reason>}"
          rejects: "a bulk action that loops the single-finding route, which conflicts on the ledger hash after the first write"
        - id: findings-lane-explains-verify
          file: web/src/plan/trace/findings-bulk.contracts.test.tsx
          scenario: "the To verify lane shows text saying nobody has checked these findings yet, a button named 'Verify with Claude' when the review offer is available, and each unverified card has a link named 'Open the passage'"
          rejects: "a lane that keeps only the old note and the bare 'Review the feature' offer, with no passage link"
        - id: hosted-fetch-pane-shows-commands
          file: web/src/plan/settings/web-fetch-hosted.contracts.test.tsx
          scenario: "hosted mode with policy {mode: ask, hosts: [a.example]}: the pane shows 'Chosen by whoever runs this planner', the text 'loom config --key plan.web_fetch_mode', no 'a.example'; with mode only and the same hosts: 'Only listed domains' and 'a.example' are shown"
          rejects: "a pane that still reads 'Set by your operator', lists hosts in a mode that ignores them, or never says how to change the setting"

    - id: presence
      name: "Pointers, colours, following and the people UI"
      summary: "Shared pointers stay put, move smoothly, show whose they are and keep working while following; people get colours that are easy to tell apart; following someone carries you to the feature they switch to; and the nickname, avatar and person menus are redesigned with Go to, Follow and Mention in chat."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      subagent_timeout_secs: 2400
      working_dir: "."
      dependencies: []
      description: |
        Fix issues 6, 7, 8, 9 and 16 and the person-card part of 12 (doc/plans/IN_PROGRESS-PLAN-planner-hosted-review.md once loom run has started, doc/plans/PLAN-planner-hosted-review.md before). doc/plans/briefs/planner-hosted-review/common.md holds decisions D7 to D10 and the design direction; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md: keep the planner design language (web/src/plan/ui/DESIGN.md, web/src/plan/ui/design.css, theme tokens; reference screen: the /new threshold). Verify rendered output at the skill's viewport widths in one light and one dark theme.
        LANES: Claude only (the operator asked that the presence engine and all UI stay on Claude). In ONE message spawn the lead as loom-lead-engineer (opus, effort medium; it leads at most 3 Claude subagents and validates their work) and W2 as loom-senior-software-engineer with model opus and effort high (the operator called these components horrible; design pieces go to the strongest designers). The lead runs past 30 minutes (design, two worker waves, validation): that is this stage's critical path. W2 works against the interfaces pinned in both briefs and starts at once.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | Lead | presence engine: pointers, colours, follow across features | lead (opus) | loom/src/plan_server/live/presence/**; loom/src/plan_server/live/frame.rs; loom/src/plan_server/ws/binary.rs; loom/src/plan_server/wire/live_presence.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/wire/fixtures/live-presence.json; loom/src/plan_server/hosted/access/frames.rs; web/src/plan/live/pointer-*; web/src/plan/live/pointers.tsx; web/src/plan/live/pointers.css; web/src/plan/live/follow*; web/src/plan/live/presence-atoms.ts; web/src/plan/live/presence-sender.ts; web/src/plan/live/palette.json; web/src/plan/live/palette.ts; web/src/plan/live/presence.css; web/src/plan/live/source-map.ts; web/src/plan/api/schema-live-presence.ts; web/src/plan/api/socket.ts; web/src/plan/api/fixtures/live-presence.json; web/scripts/hosted/journey-live-presence.mjs | common.md | doc/plans/briefs/planner-hosted-review/presence/lead-presence-engine.md |
        | W2 | people UI: avatars, person card, own menu, nickname dialog | senior (opus, effort high) | web/src/plan/live/presence-bar.tsx; web/src/plan/live/presence-card.tsx; web/src/plan/live/tree-avatars.tsx; web/src/plan/live/people.css; web/src/plan/hosted/nickname-dialog.tsx; web/src/plan/header/** | common.md | doc/plans/briefs/planner-hosted-review/presence/w2-people-ui.md |

        AFTER THE WORKERS (main agent, in order): run the stage's acceptance module filters. Send failures to ONE fix worker of the tier that wrote the code (loom-software-engineer for UI, loading loom-frontend-design first; loom-senior-software-engineer at effort medium for the follow protocol or relay); a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; LOGIC PROBE over the follow and relay changes (loom/src/plan_server/live/presence/registry.rs, follow.rs, pointer.rs, service.rs) with the INVARIANTS line; one loom check beside the final review round (loom-code-reviewer, opus: security and concurrency; plus one reviewer that loads loom-frontend-design for the people UI and pointers). Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompts): FollowMoved and the pointer replay go only to connections with SeePresence on the feature they describe; no hub send under a presence lock; turning off Share my pointer stops replay; the palette tables of server, palette.json and presence.css agree; the follow flow survives a follower whose here arrives after the FollowMoved; keyboard navigation and focus return in the person card and own menu.
        INVARIANTS: a pointer, view or presence frame reaches only connections whose person has SeePresence on its feature; FollowMoved never names a feature the recipient cannot see; lock order registry then entry; a person who stops sharing is never replayed.
        INTEGRITY: expected edits, each for a behaviour the operator asked to change: web/src/plan/live/pointers.test.tsx (the label no longer fades after 3 s), web/src/plan/live/pointer-frames.test.ts (50 ms interval), web/src/plan/live/follow.test.tsx (a feature change no longer always stops following), web/src/plan/live/palette.test.ts and the colour tests in loom/src/plan_server/live/presence/colours.rs (new palette and minimum), web/src/plan/live/presence-bar.test.tsx, web/src/plan/header/person-menu.test.tsx and web/src/plan/hosted/nickname-dialog.test.tsx (redesigned UI). If loom/src/plan_server/live/presence/contract_tests.rs pins the old palette values or the 0.10 minimum, change only those assertions and file the integrity event with that reason. Any other edit to an existing contract file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/plan_server/live/presence/review_contract_tests.rs, a child module of plan_server::live::presence, drives the presence service the way loom/src/plan_server/live/presence/tests_follow.rs and tests_pointer.rs do (copy their helpers' approach): two people A and B with SeePresence on features alpha and beta (and a third case where A has no grant on beta), A follows B in alpha, then B's connection sends here for beta. The new server message is LivePresenceMessage::FollowMoved { feature: String, target: String, to_feature: String } in loom/src/plan_server/wire/live_presence.rs. It also uses colours::assign and the module's distance function for the palette case, and the pointer relay of tests_pointer.rs for the replay case.
        - web/src/plan/live/pointer-review.contracts.test.tsx drives trackPointer (web/src/plan/live/pointer-input.ts) and the pointer overlay (web/src/plan/live/pointers.tsx) the way web/src/plan/live/pointers.test.tsx and pointer-frames.test.ts do, with fake timers.
        - web/src/plan/live/follow-feature.contracts.test.tsx mounts the follow controller as web/src/plan/live/follow.test.tsx does and feeds it a live_presence follow_moved message through the socket dispatch the way web/src/plan/api/socket-live-presence.test.ts does.
        - web/src/plan/live/people.contracts.test.tsx mounts the presence bar (web/src/plan/live/presence-bar.tsx) as web/src/plan/live/presence-bar.test.tsx does with two people present in feature alpha and an open room chat in roomDraftsAtom (web/src/plan/chat/room-drafts.ts).
        The contracts are red at freeze: no FollowMoved exists, assign is first-fit with a 0.10 minimum, no replay exists, a selection replaces the pointer, the label fades at 3 s, and the person card has no Mention in chat.
      files:
        - "loom/src/plan_server/live/presence/**"
        - "loom/src/plan_server/live/frame.rs"
        - "loom/src/plan_server/ws/binary.rs"
        - "loom/src/plan_server/wire/live_presence.rs"
        - "loom/src/plan_server/wire/tests_schema.rs"
        - "loom/src/plan_server/wire/fixtures/live-presence.json"
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "web/src/plan/live/**"
        - "web/src/plan/hosted/nickname-dialog.tsx"
        - "web/src/plan/hosted/nickname-dialog.test.tsx"
        - "web/src/plan/hosted/nickname-dialog.css"
        - "web/src/plan/header/**"
        - "web/src/plan/api/schema-live-presence.ts"
        - "web/src/plan/api/schema-live-presence.test.ts"
        - "web/src/plan/api/socket.ts"
        - "web/src/plan/api/socket-live-presence.test.ts"
        - "web/src/plan/api/fixtures/live-presence.json"
        - "web/scripts/hosted/journey-live-presence.mjs"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::presence::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::hosted::access::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/live src/plan/api src/plan/header src/plan/hosted"
          timeout_secs: 1200
        - "rg -qF 'FollowMoved' loom/src/plan_server/wire/live_presence.rs"
      wiring:
        - source: "loom/src/plan_server/live/presence/*.rs"
          pattern: "LivePresenceMessage::FollowMoved"
          literal: true
          description: "the presence service sends FollowMoved to followers"
        - source: "web/src/plan/live/presence-bar.tsx"
          pattern: "PresenceCard"
          literal: true
          description: "the presence bar opens the redesigned person card"
      contracts:
        - id: follow-moves-with-the-target
          file: loom/src/plan_server/live/presence/review_contract_tests.rs
          scenario: "A follows B in alpha; B's connection sends here for beta; A's connection receives LivePresenceMessage::FollowMoved { feature: alpha, target: <B's person id>, to_feature: beta }"
          rejects: "a service that drops B's alpha membership silently and only clears A's follow after the 30 s grace, leaving A on the old feature"
        - id: follow-move-respects-access
          file: loom/src/plan_server/live/presence/review_contract_tests.rs
          scenario: "same as above but A has no SeePresence on beta: A receives no message naming beta, and receives Follow { feature: alpha, target: None }"
          rejects: "a FollowMoved sent to every follower regardless of access, leaking the name of a feature the follower cannot see"
        - id: late-arrival-sees-last-pointer
          file: loom/src/plan_server/live/presence/review_contract_tests.rs
          scenario: "B shares its pointer on document doc/product/alpha/index.md and sends one pointer frame; then A's tab arrives on the same document: A's connection receives a pointer frame from B's slot without B moving again; after B turns sharing off, a third tab C arriving receives none"
          rejects: "a relay that forwards only live frames, so a viewer who arrives while the sharer's pointer is still sees nothing, or one that replays a pointer after sharing stopped"
        - id: eight-people-are-distinguishable
          file: loom/src/plan_server/live/presence/review_contract_tests.rs
          scenario: "eight person ids p1..p8 assigned in sequence with colours::assign, each with everyone before it present: every pair of the eight colours is at least 0.25 apart on the module's distance, and none is index 0"
          rejects: "a first-fit assign from the hash start with a 0.10 minimum over a palette clustered in blue and violet"
        - id: selection-does-not-replace-pointer
          file: web/src/plan/live/pointer-review.contracts.test.tsx
          scenario: "with a non-collapsed selection inside the tracked root, a pointermove over a different word sends a sample whose offset is the caret under the pointer, not the selection focus"
          rejects: "a sampler that sends selection ?? pointer, freezing the shared pointer at the selection end"
        - id: pointer-label-stays
          file: web/src/plan/live/pointer-review.contracts.test.tsx
          scenario: "a received pointer from person Bo stays still for 10 s (fake timers): its label still shows the text Bo, is not marked faded, and its background uses Bo's --live-colour variable"
          rejects: "a label that fades to opacity 0 after 3 s or is drawn in neutral colours"
        - id: follower-navigates-to-new-feature
          file: web/src/plan/live/follow-feature.contracts.test.tsx
          scenario: "following B in alpha, a live_presence follow_moved message {feature: alpha, target: B, to_feature: beta} arrives: the router location becomes a route under /f/beta and followTargetAtom still names B after the navigation"
          rejects: "a web client that ignores the message or clears the follow target on the feature change"
        - id: person-card-mentions-in-chat
          file: web/src/plan/live/people.contracts.test.tsx
          scenario: "open the card of person Bo from the presence bar: it is a menu with items named 'Go to', 'Follow' and 'Mention in chat'; choosing 'Mention in chat' makes the open room's draft text start with '@Bo '"
          rejects: "a card without the mention action, or one that writes the mention somewhere the room composer does not read"

    - id: collaboration
      name: "Chat input, files in shared chats, reviews and the inbox"
      summary: "The shared chat composer is redesigned and can attach files from your computer by button, drag or paste; the chat panel explains how to talk to people and to Claude; Request review stays visible on plans and sections; and the inbox explains what it is for when it is empty."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 2400
      working_dir: "."
      dependencies: []
      description: |
        Fix issues 10 to 14 (doc/plans/IN_PROGRESS-PLAN-planner-hosted-review.md once loom run has started, doc/plans/PLAN-planner-hosted-review.md before). doc/plans/briefs/planner-hosted-review/common.md holds decisions D11 to D14 and the design direction; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md: keep the planner design language (web/src/plan/ui/DESIGN.md, web/src/plan/ui/design.css, theme tokens; reference screen: the /new threshold). Verify rendered output at the skill's viewport widths in one light and one dark theme.
        LANES: start one codex unit (W1, gpt-6.2-sol, effort high: security-sensitive upload ownership) with a one-line prompt naming its absolute brief path; in the same message spawn W2 as loom-software-engineer with model fable and effort medium (operator-pinned for the chat input) and W3 as loom-senior-software-engineer with model opus and effort medium (operator-pinned for the inbox). W2 and W3 start at once against the server interfaces pinned in their briefs. Codex runs no git and touches no .loom/ path: after the unit run git status --short and revert anything outside its owned files. A codex timeout is re-split against the partial tree.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | room file attachments, upload ownership, candidate cap | codex sol | loom/src/plan_server/uploads/**; loom/src/plan_server/collab/rooms/post.rs; loom/src/plan_server/collab/rooms/post/**; loom/src/plan_server/collab/reviews/candidates.rs | common.md | doc/plans/briefs/planner-hosted-review/collaboration/w1-room-files.md |
        | W2 | room composer, file intake, chat-panel guidance | fable (effort medium) | web/src/plan/chat/room-*; web/src/plan/chat/room.css; web/src/plan/chat/chips.tsx; web/src/plan/chat/chat-list.tsx; web/src/plan/chat/chat-surface.css; web/src/plan/chat/composer-hooks.ts; web/scripts/hosted/journey-rooms.mjs; web/scripts/hosted/journey-rooms-prompts.mjs | common.md | doc/plans/briefs/planner-hosted-review/collaboration/w2-room-composer.md |
        | W3 | inbox, review entry, comment placeholder | senior (opus, effort medium) | web/src/plan/inbox/**; web/src/plan/reviews/**; web/src/plan/files/doc-heading-view.tsx; web/src/plan/comments/composer.tsx; web/scripts/hosted/journey-inbox.mjs; web/scripts/hosted/journey-reviews.mjs | common.md | doc/plans/briefs/planner-hosted-review/collaboration/w3-inbox-and-reviews.md |

        AFTER THE WAVE (main agent, in order): run the stage's acceptance module filters. Send every failure in codex-written code to ONE loom-senior-software-engineer fix worker (opus, effort medium: upload ownership is security-sensitive); UI failures to a loom-software-engineer that loads loom-frontend-design first; a second failure of the same test goes one tier up, briefed with both attempts. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round (loom-code-reviewer, opus, with loom-security-audit for uploads and room posts; plus one reviewer that loads loom-frontend-design for the composer, chat panel, inbox and review entry). Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompts): a room post resolves a file id only for the person who uploaded it, and the refusal for a foreign id is identical to the one for a missing id; solo uploads and the solo composer behave as before; useFileIntake changes keep the solo composer's tests green; accessible names Message, Send, to Claude and Request review are unchanged; the inbox empty heading stays "Your inbox is empty.".
        INVARIANTS: a person attaches to a room only bytes they uploaded; no client value reaches a filesystem path.
        INTEGRITY: expected edits are web/src/plan/chat/rooms-composer.test.tsx and rooms-panel.test.tsx (new composer structure), the chips tests (documentsOnly removed for rooms), web/src/plan/reviews/*.test.tsx that pin the request button hiding once reviewers exist or the cap of 10, web/src/plan/inbox/inbox-popover.test.tsx (new empty state); additions only to Rust tests W1 owns. Any edit to an existing *.contracts.test.tsx or *contract_tests.rs file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, each file at most 400 lines and rustfmt- or oxfmt-clean):
        - loom/src/plan_server/collab/rooms/file_attach_contract_tests.rs, a child module of plan_server::collab::rooms, drives a hosted room post the way loom/src/plan_server/collab/rooms/post/tests.rs does, after storing uploads through the upload route's store the way loom/src/plan_server/uploads tests do, as persons A and B with editor on feature alpha. The post body's attachments take {"kind": "file", "id": <upload id>, "name": <name>} (plan_session::attachments::FileAttachmentInput).
        - web/src/plan/chat/room-attach.contracts.test.tsx mounts the room composer as web/src/plan/chat/rooms-composer.test.tsx does, with POST /api/attachments and the room post mocked through fetch.
        - web/src/plan/inbox/inbox-empty.contracts.test.tsx opens the inbox popover as web/src/plan/inbox/inbox-control.test.tsx does with an empty inbox.
        - web/src/plan/reviews/review-entry.contracts.test.tsx mounts a hosted settleable section heading as web/src/plan/reviews/review-panel.test.tsx and the doc heading tests do, with one review already requested.
        The contracts are red at freeze: rooms accept document attachments only, the room composer filters files, the inbox empty state is one sentence, and Request review hides once someone was asked.
      files:
        - "loom/src/plan_server/uploads/**"
        - "loom/src/plan_server/collab/rooms/post.rs"
        - "loom/src/plan_server/collab/rooms/post/**"
        - "loom/src/plan_server/collab/rooms/file_attach_contract_tests.rs"
        - "loom/src/plan_server/collab/rooms/mod.rs"
        - "loom/src/plan_server/collab/reviews/candidates.rs"
        - "web/src/plan/chat/room-*"
        - "web/src/plan/chat/rooms-*"
        - "web/src/plan/chat/room.css"
        - "web/src/plan/chat/chips.tsx"
        - "web/src/plan/chat/chips*.test.tsx"
        - "web/src/plan/chat/chat-list.tsx"
        - "web/src/plan/chat/chat-list*.test.tsx"
        - "web/src/plan/chat/chat-surface.css"
        - "web/src/plan/chat/composer-hooks.ts"
        - "web/src/plan/chat/file-intake.test.tsx"
        - "web/src/plan/inbox/**"
        - "web/src/plan/reviews/**"
        - "web/src/plan/files/doc-heading-view.tsx"
        - "web/src/plan/files/doc-heading-view.test.tsx"
        - "web/src/plan/comments/composer.tsx"
        - "web/src/plan/comments/composer.test.tsx"
        - "web/scripts/hosted/journey-rooms.mjs"
        - "web/scripts/hosted/journey-rooms-prompts.mjs"
        - "web/scripts/hosted/journey-inbox.mjs"
        - "web/scripts/hosted/journey-reviews.mjs"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::uploads::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/chat src/plan/attachments src/plan/inbox src/plan/reviews src/plan/files src/plan/comments"
          timeout_secs: 1800
        - "rg -qF 'Upload from your computer' web/src/plan/chat"
      wiring:
        - source: "web/src/plan/chat/room-composer.tsx"
          pattern: "useFileIntake"
          literal: true
          description: "the room composer takes dropped and pasted files"
      contracts:
        - id: room-post-carries-own-upload
          file: loom/src/plan_server/collab/rooms/file_attach_contract_tests.rs
          scenario: "A uploads notes.txt and posts to a room on alpha with that file attachment: the post is accepted and the queued or delivered message's attachment block names notes.txt"
          rejects: "a room post that still deserializes only document attachments and refuses or drops a file attachment"
        - id: room-refuses-foreign-upload
          file: loom/src/plan_server/collab/rooms/file_attach_contract_tests.rs
          scenario: "B uploads secret.txt; A posts with B's upload id: the answer is byte-identical to the answer for a well-formed id nobody uploaded, and nothing is queued for the room"
          rejects: "a room post that resolves any stored upload id, letting one person attach another person's file, or that answers a foreign id differently from a missing one"
        - id: room-composer-sends-dropped-file
          file: web/src/plan/chat/room-attach.contracts.test.tsx
          scenario: "drop a File notes.txt (text/plain) on the room composer, wait for the upload answer {id: f1, ...}, type hello and press the button named Send: the room post request's JSON attachments contain {kind: file, id: f1, name: notes.txt}"
          rejects: "a composer that still filters kind file out of the post, or ignores drops"
        - id: room-composer-offers-upload
          file: web/src/plan/chat/room-attach.contracts.test.tsx
          scenario: "the composer shows a button whose accessible name contains 'Attach'; activating it shows menu items 'Upload from your computer' and 'Attach a project document'; the textbox named Message has a non-empty placeholder"
          rejects: "a composer whose only attach control is the native document select, with no way to pick a file from the computer"
        - id: inbox-empty-state-explains
          file: web/src/plan/inbox/inbox-empty.contracts.test.tsx
          scenario: "an empty inbox: the popover shows 'Your inbox is empty.' and text naming mentions, replies, review requests and prompts"
          rejects: "an empty state that is still the single sentence"
        - id: request-review-stays-visible
          file: web/src/plan/reviews/review-entry.contracts.test.tsx
          scenario: "an owner on a hosted settleable section with one review already requested: a button named 'Request review' is visible in the heading actions without opening the Reviews dialog, and activating it shows the field 'Search reviewers'"
          rejects: "a heading that hides Request review inside the Reviews dialog once anyone has been asked"

    - id: help-and-docs
      name: "Help, spec and README for the hosted planner"
      summary: "Help gains a Working together topic for shared planners and updated Chat, Findings and Getting around topics; the product spec, README and design record describe the merged behaviour."
      stage_type: standard
      skills: ["loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["home-and-drafts", "findings-and-fetch", "presence", "collaboration"]
      description: |
        Fix issue 15 and document decisions D1 to D15 (doc/plans/IN_PROGRESS-PLAN-planner-hosted-review.md once loom run has started, doc/plans/PLAN-planner-hosted-review.md before). doc/plans/briefs/planner-hosted-review/common.md holds the decisions; every worker reads it first, then reads the merged code it describes. loom memory show --all lists the design decisions the four earlier stages recorded.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of common.md. Verify the help dialog renders at the skill's viewport widths in one light and one dark theme.
        LANES: Claude only. In ONE message spawn W1 and W2 as loom-software-engineer (sonnet).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | help topics | sonnet | web/src/plan/help/** | common.md | doc/plans/briefs/planner-hosted-review/help-and-docs/w1-help.md |
        | W2 | product spec, README, design record | sonnet | doc/product/feat-planner/**; doc/product/planner-collaboration/**; README.md; web/src/plan/ui/DESIGN.md | common.md | doc/plans/briefs/planner-hosted-review/help-and-docs/w2-docs.md |

        AFTER THE WAVE (main agent, in order): run the stage's acceptance; send failures to ONE loom-software-engineer fix worker. cd web && node_modules/.bin/oxfmt; one loom check beside the final review round (loom-code-reviewer, opus: every help note and spec claim matches the merged code; it loads loom-frontend-design for the help UI).
        INTEGRITY: expected edits are web/src/plan/help/topics.test.tsx (ten topics and the changed notes; the operator asked for this content) and the help scene tests whose text changes. Any edit to an existing *.contracts.test.tsx file is a defect.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test at most 50 lines, the file at most 400 lines and oxfmt-clean):
        - web/src/plan/help/hosted-help.contracts.test.tsx imports the topics list from web/src/plan/help/topics.ts as web/src/plan/help/topics.test.tsx does and mounts the help dialog as web/src/plan/help/help-dialog.test.tsx does (without its topics mock).
        The contract is red at freeze: no topic with id together exists.
      files:
        - "web/src/plan/help/**"
        - "web/src/plan/ui/DESIGN.md"
        - "doc/product/feat-planner/**"
        - "doc/product/planner-collaboration/**"
        - "README.md"
      acceptance:
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/help"
          timeout_secs: 1200
        - 'web/node_modules/.bin/markdownlint-cli2 README.md web/src/plan/ui/DESIGN.md "doc/product/feat-planner/*.md" "doc/product/planner-collaboration/*.md"'
        - "rg -qF 'plan.web_fetch_mode <ask|listed|only|always|never>' README.md"
      contracts:
        - id: help-has-working-together-topic
          file: web/src/plan/help/hosted-help.contracts.test.tsx
          scenario: "the topics list has a topic with id together and label 'Working together' placed right after the topic labelled 'Chat and sessions'; its text mentions nickname, Follow, Mention in chat, to Claude, Request review, inbox and 'Upload from your computer'; typing follow in the help dialog's 'Search help' field lists 'Working together'"
          rejects: "help that adds a hosted note to an existing topic only, or a topic search cannot find"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites, reviews the whole change, and checks in the running planner that each of the sixteen review issues is fixed."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design", "loom-security-audit"]
      working_dir: "."
      dependencies: ["help-and-docs"]
      description: |
        Final verification of the plan (doc/plans/IN_PROGRESS-PLAN-planner-hosted-review.md). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan's Issue map and Exploration findings, doc/plans/briefs/planner-hosted-review/common.md, loom memory show --all, doc/loom/knowledge/INDEX.md and only the planner sections it points to.
        FIRST: cd web && bun run build, so web/dist matches the merged sources; then run loom check integration-verify once. Zero tolerance; nothing is pre-existing.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents (opus): security (room file attachments and upload ownership, the status-many route, the only fetch mode, FollowMoved and pointer replay access), architecture and concurrency (presence locks and follow flow, the shared draft committed check), test coverage, and UI (loads loom-frontend-design: Home, findings board, Settings pane, people UI, pointers, composer, inbox, help). Fix every finding with an engineer agent of the tier the fix needs (Claude only; UI fixes load loom-frontend-design); every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL (from this session's shell, after the builds): run scripts/plan-screens.sh and check Home order, the findings board's To verify lane with selection, hosted Settings › Web fetches, the room composer's attach menu, the inbox empty state and the Working together help topic at the loom-frontend-design widths; run scripts/hosted-journeys.sh with loom/target/debug/loom where the host can start a hosted planner and report each journey's result (journeys that cannot start in this sandbox print PENDING; say which); start a solo planner with plan.web_fetch_mode set to only in a scratch project config and confirm Settings shows "Only listed domains".
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".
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
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/planner-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist'
          timeout_secs: 900
        - "git ls-files '*.md' | rg -v '^doc/plans/' | rg -v '^loom/tests/fixtures/' | xargs web/node_modules/.bin/markdownlint-cli2"
      files:
        - "web/dist/**"
        - "loom/**"
        - "web/src/**"
        - "web/scripts/**"
        - "doc/product/feat-planner/**"
        - "doc/product/planner-collaboration/**"
        - "README.md"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records what this plan changed and learned about drafts, findings triage, web fetch modes, presence and following, shared chats and files, the inbox and help in the planner knowledge."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; lean on them and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Issue map and common.md's decisions, and the knowledge sections they touch: architecture/planner-feature-screens.md (Kickoff drafts), architecture/planner-web-shell.md (Home and kickoff; chat panel), architecture/planning-trace.md (Findings), architecture/planner-hosted-mode.md (Configuration and startup; What hosted mode refuses and changes), architecture/planner-live-collaboration.md (Presence and pointers), architecture/planner-rooms-and-reviews.md, and concerns/planner-live-collaboration-followups.md and concerns/planner-rooms-and-reviews-followups.md (close the items this plan fixed).
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated.
        Then curate mistakes (prevention rules), patterns, decisions and conventions via loom knowledge update. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link.
        Update README sections for changed behaviour if help-and-docs or integration-verify left a gap; if nothing user-facing changed elsewhere, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->

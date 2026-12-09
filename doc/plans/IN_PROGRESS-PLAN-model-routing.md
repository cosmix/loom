# Plan: Model, Effort and Lane Routing

Implements: none

## Overview

The audit in `doc/REPORT-agy-2026-12-09-model-selection.md` measured 30 days of loom's own usage:
about half of all weighted Claude tokens ran on opus and fable, 97.5% of sonnet tokens ran at
effort high, haiku did under 1% of the coding and scouting, and no turn ran at effort low. This
plan changes the defaults, hooks and guidance that produce that split, and adds the config keys
and one deterministic merge path the audit found missing. Reviewers, the logic prober and
unknown-cause debugging stay on opus.

## Decisions

Taken with the operator on 2026-12-09, against the report's Section 7:

| Report item | Decision |
| --- | --- |
| D1 `Explore` | Spawn guard resolves an `Explore` with no model to haiku; an explicit sonnet is no escalation; `claude-code-guide` stays sonnet. Guidance moves `Explore` to `effort: medium`, with `effort: high` only to trace concurrency or a state machine. The report offered low or medium for locate sweeps; medium is chosen because the corpus holds zero turns at low. |
| D2 engineer effort | `agents/loom-software-engineer.md` frontmatter `effort: medium`; callers pass `effort: high` to debug or converge failing tests. |
| D3 developer effort | Frontmatter stays `effort: high`; callers pass `effort: medium` for mechanical edits. |
| D4 plan-writer | Every worked example gains haiku rows; three rules added (tier downward, bundle within a tier, the four-item haiku brief). No new `loom plan verify` warning. |
| D5, D10 built-ins | All recommended values become Rust built-in defaults now (table in `doc/plans/briefs/model-routing/routing-runtime/common.md`). |
| D6 interactive default | Host setting, outside the repository: see Operator follow-ups. |
| D7 adjudication, merge | `models.adjudication_*`, `models.adjudication_edit_*` and `models.merge_*` keys; `[adjudication] model` is no longer read; an index-only merge conflict lands without a session. |
| D8 reviewer split | Optional `models.standard_code_reviewer_model`; unset keeps `models.code_reviewer_model`. |
| D9 Codex | Guidance documents `gpt-6.2-astra` (request-only) and `--effort medium` for terra boilerplate; `/pressure` Codex effort default drops to high. No Codex pass inside integration-verify. |
| Lanes for this plan | Codex `gpt-6.2-astra` at high for the Rust key plumbing, Codex `gpt-6.2-sol` at high for mechanical units, Claude for the rest. |

Two designs the report left open are settled here:

- **Which disputes use the cheaper judge.** Only an integrity dispute whose every event is an
  assertion edit (`TI-edit-*`). A dispute that also carries a count or ratchet event, and every
  other kind, runs on `models.adjudication_model` at `models.adjudication_effort` (opus / high,
  today's behaviour). The audit's evidence (28 of 28 recent adjudications) is all of the
  assertion-edit kind.
- **Merge escalation.** The first resolver of a merge starts on `models.merge_model` /
  `models.merge_effort` (sonnet / medium). A second or later attempt on the same merge runs on
  at least opus at high, which is today's fixed setting.

## Goals

- Omitted-model `Explore` spawns run on haiku; the sonnet engineer stops paying effort high by
  default, and callers pass `effort: medium` to the haiku developer for mechanical edits (its
  frontmatter stays `effort: high`, D3). Every guidance or prompt text that spawns `Explore` to
  read behaviour names `model: sonnet`, so the new haiku default reaches only locate sweeps.
- Stage, contract-writer, reviewer, pressure and planning sessions start on the cheaper
  built-ins the audit validated or recommended.
- Adjudication, merge and standard-stage first-round review become configurable through
  `[models]`.
- A merge whose only conflict is the generated knowledge `INDEX.md` lands with no session.
- Plans written from the plan-writer skill allocate haiku and terra rows for settled work.

Non-goals: a Codex pass inside integration-verify, a `loom plan verify` tier lint, moving
`claude-code-guide` or the developer frontmatter, any change to the byte ceilings of
`CLAUDE.md.template` (21,000) and `skills/loom-orchestration/SKILL.md` (25,600), host
configuration files.

## Evidence the plan rests on

Read at commit `812699f56`; each claim of the report was checked against the tree by `Explore`
subagents and the cited ranges.

- `loom-hooks/_spawn_policy.sh:211-217` resolves `Explore | claude-code-guide` to sonnet;
  `loom-hooks/spawn-guard.sh:160-174` warns when an explicit model outranks the resolved tier.
  No hook sets an effort for `Explore`; effort is guidance text only.
- `loom/src/orchestrator/terminal/launch/prepare.rs:117-136`: merge sessions are fixed at
  opus / high; adjudication reads `[adjudication] model` from `.loom/work/config.toml` only, at
  a fixed effort high. `model_and_effort` receives `(kind, stage, work_dir)`; the dispute is in
  scope one call up, in `spawn_for` (`loom/src/orchestrator/adjudication/session.rs:171`).
  Its only caller, `claude_command` (`prepare/command.rs:18-26`), already takes seven
  parameters, clippy's `too_many_arguments` limit.
- `loom/src/commands/hook/reviewer_model.rs:33-43` knows the stage id and the review rounds,
  never the stage type.
- Built-in defaults: `loom/src/models/stage/defaults.rs:78-109`, `loom/src/claude.rs:21-48`,
  `loom/src/codex.rs:107`, `loom/src/user_config/plan.rs:15`,
  `loom/src/user_config/plan_authoring.rs:26`.
- `merge_tree` (`loom/src/git/merge/tree.rs:184`) has four production callers, two of which
  decide whether a merge lands (listed below); nothing in `loom/src/git` or the merge handler
  treats the knowledge index specially.
  `generate_index` (`loom/src/fs/knowledge/index.rs:171`) is deterministic and reads a
  directory on disk.
- Byte headroom at base: `CLAUDE.md.template` 20,548 of 21,000;
  `skills/loom-orchestration/SKILL.md` 25,394 of 25,600. Rule 7 points 1-5 of that skill are
  byte-identical to `BLOCK_B` in `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`.
- The three worked worker tables under `skills/loom-plan-writer/references/` hold no haiku row.
- Found by the pressure test, each checked against the tree:
  - `reachable` (`loom/src/verify/goal_backward/reachable.rs:41-70`) walks only resolved
    source-graph edges. `claude_command` calls `super::model_and_effort(..)` and
    `model_and_effort` calls `crate::fs::work_dir::config_sections::resolve_*(..)` by full
    path; neither edge resolves (`loom map --impact model_and_effort` lists only tests;
    `loom map --impact resolve_contract_writer_model_effort` lists nothing). A callee imported
    with `use` and called by bare name resolves, through a `pub use` re-export too
    (`resolver_spawn.rs:14` imports `crate::git::merge::merge_tree`, and
    `clean_merge_settled` is a 0.85 import edge of `merge_tree`). `reachable` matches a method
    by its last scope segment (`loom/src/context/resolve/record.rs:96-101`).
  - `merge_tree` has four production callers: `merge_and_advance` (`git/merge/mod.rs:224`,
    the landing path every `merge_stage` caller uses), `Orchestrator::clean_merge_settled`
    (`merge_handler/resolver_spawn.rs:95`, the daemon's probe that decides whether a resolver
    spawns), `resolver_conflicting_files` (`resolver_spawn.rs:360`, the conflict list a
    resolver signal shows) and `Committer::merge_of` (`git/stage_commit/checks/guarded.rs:81`).
  - `docs_root_for(repo)` (`loom/src/fs/docs_root.rs:354`) returns `Err` for an ambiguous or
    unsafe docs root; it reads the operator checkout's working tree, so the index-only merge
    does not call it.
  - `git checkout-index` takes file paths only: `-- doc/loom/knowledge/` exits 1 ("is not in
    the cache"). `loom/src/git/runner.rs:90-101` is a timeout table, not an allow-list;
    `run_git` has no stdin, and `hash-object -w --no-filters -- <file>` is the repository's
    blob-writing precedent (`loom/src/plan_server/live/versions/git.rs:236-242`).
    `run_git_with_env` (`runner.rs:224`) strips `GIT_INDEX_FILE` and the other redirect
    variables before applying the caller's.
  - A modify/delete conflict on `INDEX.md` reports one path and leaves the edited file in the
    conflict tree; a lone conflict in a nested `<knowledge>/architecture/INDEX.md` reports
    exactly that path (`git/merge/tree.rs:211-216` deduplicates the list).
  - `web/dist` is tracked and embedded; `web/scripts/source-hash.mjs:14-20` hashes every
    `web/` file except `dist/`, `output/`, `node_modules/`, tests and markdown, so
    `web/src/api/fixtures/config.json` and `web/src/components/settings-model.ts` are bundle
    inputs and `loom/tests/web_bundle_fresh.rs` fails until `bun run build` is committed.
  - A contract that passes at the stage base is refused at freeze
    (`loom/src/verify/contracts/freeze.rs:106-111`). At base the spawn guard already returns
    sonnet for `claude-code-guide`, no escalation for `Explore` with sonnet, and an
    escalation warning for `Explore` with opus.
  - Spawns that rely on the `Explore` sonnet default: `loom/src/commands/knowledge/bootstrap/prompt.rs:35`,
    `skills/loom-plan-writer/references/plan-template.md:57`, `skills/loom-plan-writer/SKILL.md:136`
    and `skills/loom-plan-writer/references/bookend-stages.md:9`.
  - Stale text outside the first draft's lists: `loom/src/cli/types_pressure.rs:36,44`
    (`--help` says "default: xhigh"), `README.md:1024` ("thirty-six base configuration keys",
    "the thirteen `models.*`"), `README.md:1035` ("Thirty-three of the thirty-five keys"),
    `README.md:1392` (`loom-software-engineer` "Sonnet (effort high)"),
    `loom/src/orchestrator/core/merge_handler/resolver_attempts.rs:34-37` ("opus/xhigh"), and
    `loom/src/planning/summary/config/tests.rs:15`, which pins `overview_model: "sonnet"`.
- Found by the second pressure review, each checked against the tree:
  - `docs_root_for` (`docs_root.rs:354`) scans the checkout's first-level directories
    (`scan_trees`, `:230`) and reads the project and user `docs.root` preference (`:325`). A
    merge of two revisions must not take its knowledge root from either: M derives it from the
    two merged revisions (see the stage's PUBLIC SURFACE).
  - The daemon reserves a resolver attempt before it spawns and gives it back when the spawn
    fails (`resolver_spawn.rs:68-79`, `ReservedAttempt` in `resolver_attempts.rs:73-110`).
    The daemonless path, `spawn_merge_resolver` (`commands/stage/merge_resolver.rs`, reached
    from `complete_route.rs:293` and `progressive_complete/outcome.rs:174`), launches without
    one, so once the counter picks the model two direct launches would both start on the cheap
    slot.
  - `spawn_for` (`adjudication/session.rs:171`) holds the typed request and saves the session
    that `prepare_session_launch_with` returns (`prepare.rs:260-302`); `record_outcome`
    (`record.rs:124`) receives the judge's `session_id`, and
    `crate::fs::session_files::load_session_exact` loads it. The launched model can therefore
    travel with the session to the verdict.
  - `Workspace::value_of` (`user_config/workspace.rs:116`) falls through to the user tier's
    value of the same key, and `shadows` (`:125`) is true only when the project sets that key.
    Both `loom config --list` (`commands/config/mod.rs:128`) and the dashboard
    (`config_api/entries.rs:48`) report through them, so an unset
    `standard_code_reviewer_model` would show the user/default model while the hook follows a
    project `code_reviewer_model`.
  - The Codex signal text is pinned twice: `effort_doctrine_contract_tests.rs:14-30` requires
    `--effort high` and no `xhigh` outside the hard-unit sentence (an added medium sentence
    passes it), and `signal_sections_keep_their_bytes`
    (`format/sections_contract_tests.rs:85`, implementers codex and claude) pins the digest of
    the whole Codex section. The spawn guard's native-lane refusal
    (`_spawn_policy.sh:124`) is pinned verbatim by
    `loom/tests/integration/hooks_spawn_guard_codex.rs:5`.
  - `loom config` resolves the user tier from `LOOM_HOME` (`user_config/mod.rs:172`) and the
    project tier from the working directory's project root (`commands/config/mod.rs:109`);
    `HOME` alone isolates neither. `loom/tests/memory_spool_query.rs:6-20` is the isolated
    CLI pattern (`CARGO_BIN_EXE_loom`, `LOOM_*` removed, `LOOM_HOME` and a temporary cwd).

One report claim was wrong in detail: the orchestration skill has 206 bytes of headroom, where
the report says 220. The guidance brief pays for its additions by collapsing the `Explore`
sentence inside Rule 7 to a pointer at Session start.

## Execution Diagram

```mermaid
graph LR
    routing-runtime --> integration-verify
    routing-guidance --> integration-verify
    integration-verify --> knowledge-distill
```

`routing-runtime & routing-guidance` run concurrently. There is no knowledge-bootstrap stage:
the tier-1 knowledge files already describe this repository and `loom knowledge sync` runs
clean.

## Stages

### routing-runtime

Rust and web changes: seven new `[models]` keys with their resolvers and consumers, twelve
changed built-in defaults, the index-only merge path, the README, and the web config fixture.

Why a stage of its own (Stage Necessity Test Q4): together with the guidance work it would hold
eleven worker reports, two contract sets and a logic probe in one session, past the
500,000-token budget; the two halves share no file.

Wall clock: K1, then K2, then W run in sequence, because K2 compiles only against K1's symbols
and W regenerates a fixture from the finished payload. A Codex unit has a 1,500 s deadline, so
the chain is at most about 60 minutes; D and M run beside K1. With the probe and one review
round the estimate is 85 minutes.

Risk-checklist walk:

- Configuration propagation: `merge-model-reads-config` (project and user tier),
  `adjudication-keys-reach-their-slot`, `launch-arms-use-their-slots` (the launch path reads
  the attempt counter and the dispute behind an adjudication session).
- Lifecycle (retry): `merge-retry-escalates` (the resolver), `direct-launch-counts-its-attempt`
  (the daemonless launch reserves through the daemon's `ReservedAttempt`, so a direct retry or
  a daemon takeover after a direct attempt reads the higher count; a failed launch gives its
  attempt back).
- Lifecycle (launch to verdict): the judge's session carries the slot taken from the typed
  request at admission and the model it was launched on; the verdict records that model, and
  re-resolves the slot only when no launched model is on record (`loom stage adjudicate` run
  without a judge session).
- Check-then-use and rule scope: `adjudication-slot-needs-only-assertion-edits`,
  `standard-reviewer-key-stays-in-standard-stages`, `conflict-beside-index-stays-a-conflict`
  (another conflicted file, a nested `INDEX.md`, a deleted index, a mode change, two
  knowledge roots in one revision, different roots in the two revisions).
- Configuration reporting: `config-list-reports-routing-defaults` (the fresh binary in an
  isolated home and project reports the seven keys, the new defaults, and an unset
  `standard_code_reviewer_model` inheriting the project `code_reviewer_model`).
- Filesystem paths: `index-only-conflict-merges-clean` (the resolved tree, read back from git
  objects and compared byte for byte with `generate_index`, with a `*.md ident` attribute that
  a filtered checkout would expand, and an unrelated `docs/loom/knowledge` in the operator
  checkout); the symlink case, the `merge_stage` end-to-end landing and the daemon admission
  path with zero resolver sessions are unit tests in the M brief and invariants for the prober.
- Behaviour the stage exists to add: `built-ins-follow-the-routing-table`.
- Reachability: `reachable` checks from `model_and_effort`, `record_verdict_text`,
  `resolve_for`, `merge_and_advance`, `clean_merge_settled`, `spawn_for` and
  `spawn_merge_resolver`.
- Shipped bundle: `--test web_bundle_fresh` proves the rebuilt `web/dist` matches its inputs.
- Untrusted input, process volume, external data: not touched.

Test integrity: the stage changes assertions that pin the old defaults and removes the tests of
`resolve_model`. It files one `loom stage dispute-integrity` for those events.

### routing-guidance

Hook, agent-file and guidance-text changes: the spawn guard's `Explore` tier, the engineer's
effort, Rule 7 in `CLAUDE.md.template` and the orchestration skill, and the plan-writer skill
with its references.

Why a stage of its own: Q4, as above.

Wall clock: three workers in parallel, about 30 minutes, plus one review round: 55 minutes.

Risk-checklist walk:

- Configuration propagation: `explore-without-model-resolves-haiku`,
  `engineer-frontmatter-runs-at-medium`; the bootstrap prompt wiring keeps knowledge-bootstrap
  `Explore` spawns on sonnet.
- Check-then-use and rule scope: `explore-sonnet-is-no-escalation`,
  `explore-opus-still-warns`, `claude-code-guide-stays-sonnet`, each opening with the haiku
  check so it fails at base and freezes.
- Behaviour the stage exists to add: `worked-examples-carry-haiku-rows`,
  `plan-writer-states-the-routing-rules`, `codex-signal-states-the-terra-and-astra-rules`
  (the text a stage's main agent actually reads: the native Codex section, the mixed-lane
  paragraph and the guard's native-lane refusal), `review-round-fixes-go-to-one-worker`
  (the plan-writer's fix-routing sentence agrees with the review signal's ONE fix worker).
- Untrusted input: the agent-type character check at `_spawn_policy.sh:193-194` is unchanged.

Test integrity: one assertion changes the pinned `Explore` effort from high to medium
(`delegation_doctrine_contract_tests.rs:109-110`), one hook test is renamed and asserts haiku,
two array literals change without touching an `assert!`, and the recorded digest of the Codex
section in `signal_sections_keep_their_bytes` follows the new Codex text. The stage files one
`loom stage dispute-integrity` with the ids loom reports.

### Integration Verification

Full suite, doctests, clippy, rustdoc and format on the merged tree, the web check
(`tsc`, `oxlint`, `oxfmt`, full `vitest`), the rebuilt-bundle comparison CI runs, and the hook
suite; a logic probe over the merge path; four reviewers; a functional check, in an isolated
`LOOM_HOME` and an empty working directory, that the built binary reports the new defaults, and
that the spawn guard resolves an `Explore` spawn to haiku.

### Knowledge Distillation

Applies the stale-knowledge corrections this plan causes (listed in the stage), then curates
memories.

## Operator follow-ups

1. This plan can be initialised only after the `kept-pass-reuse` run finishes: that run's
   integration-verify stage is still executing and may edit
   `skills/loom-orchestration/SKILL.md`. Commit the plan and its briefs first.
   The base must also be green before `loom run`: at commit `812699f56` the dry run shows
   `orchestrator::signals::format::sections_contract_tests::signal_sections_keep_their_bytes`
   failing (it also fails outside confinement), plus
   `identity_setup_lives_only_in_shared_helper` and `test_code_defines_no_local_git_runner`
   in the full suite. The first sits inside the `routing-guidance` criterion
   `--lib orchestrator::signals::`; that stage does not own the fix. The last two fail because
   `loom/tests/impact_vouch_contracts.rs:61,67` (a kept-pass-reuse file) defines a local
   `fn git` and sets `user.email`; re-run the dry run once the kept-pass-reuse
   integration-verify stage has finished, and fix that file first if it still fails.
1b. Run this plan alone against `autonomous-recovery` and `live-test-lane`, one plan to
   completion before the other starts:
   - Byte headroom: after G2, `CLAUDE.md.template` holds about 20,975 of 21,000 bytes.
     `autonomous-recovery` gate-waivers W4 replaces the Rule 13 parenthetical with one about
     230 bytes longer, and its check-routes W5 adds text to
     `skills/loom-orchestration/SKILL.md`. Whichever plan runs second re-measures with
     `wc -c` and pays for its additions with cuts. Never raise a ceiling.
   - Shared files: `autonomous-recovery` spawn-recovery W3 edits `spawn_for` in
     `loom/src/orchestrator/adjudication/session.rs`, `session_tests.rs`, `mod.rs` and
     `loom/src/claude.rs`; its stall-recovery W2 adds code to
     `loom/src/orchestrator/core/merge_handler/resolver_spawn.rs` (393 lines at base);
     check-routes, gate-waivers and `live-test-lane` R3 edit `loom/src/models/dispute.rs`
     (384 lines) and `loom/src/models/mod.rs`; `live-test-lane` live-profile S1 edits
     `Stage::default` in `loom/src/models/stage/defaults.rs`. The later plan re-measures the
     line counts its briefs quote and re-greps `resolve_model`.
1c. Sibling plans touching the same contracts (BLOCKING notes for those plans):
   - `PLAN-model-router-hooks.md` (BLOCKING amendment before its classifier is enabled beside
     this plan): its classifier response contract allows only `loom-software-engineer` and
     `loom-senior-software-engineer`, so its PreToolUse advisory would contradict a correct
     `Explore` or `loom-software-developer` spawn that this plan's guidance now asks for. The
     sibling must abstain (no output) for any `subagent_type` outside its two supported types,
     or add `loom-software-developer` and `Explore` to its enum, and exercise both hooks on one
     spawn. Its YAML carries no such check today.
   - `PLAN-ignored-plan-inputs.md` and `PLAN-solo-multi-chat.md` edit the planning brief text
     (`common_brief.md`) and the plan-writer references, and solo-multi-chat also edits pressure
     and the dashboard bundle. Whichever runs second rebases on the other, reruns the pinned
     guidance tests and regenerates `web/dist` from the combined sources.
   - `PLAN-loom-ui-mods.md`, `PLAN-web-host-graft-followthrough.md` and
     `PLAN-vm-test-devices.md` may edit the spawn guard, the config API and
     `loom/maintainability-baseline.txt`; the later plan reconciles those files and reruns
     their contracts.
2. After the plan merges, install the assets so `~/.claude` picks up the hooks, agents and
   skills.
3. Host config, `~/.loom/config.toml`: the keys the host already overrides
   (`integration_verify_effort`, `code_reviewer_effort`, `contract_writer_effort`) now equal
   the built-ins and can go; `[pressure] claude_effort` and `codex_effort` are still set to
   `xhigh` there and override the new default until changed. A project
   `[adjudication] model` line is ignored from now on.
4. `~/.claude/settings.json` still defaults interactive sessions to fable at high (8% of all
   weighted tokens, 19% after December 8). The report recommends opus or sonnet at medium.
5. After seven days of normal use, compare against the report's targets (haiku coding and
   scouting toward 10-20% of turns, medium above high on sonnet, opus plus fable toward 20-30%
   of weighted tokens) with no rise in retries or disputes. Windows: the seven days before
   this plan merged (baseline) and the first seven full days after `~/.claude` picked up the
   installed assets (follow-up 2). Before each window closes, save `loom config --list` from
   each project worked on, so the settings in force (host overrides of follow-up 3 included)
   are on record beside each number.
   - Model share: `loom usage --since 7d --json` reports token rows by model and scope
     (`commands/usage/sections/by_model.rs`); take the opus plus fable share of weighted tokens
     and the haiku share of subagent turns from it.
   - Effort mix: the usage report carries no effort. Rerun the report's transcript method
     (its Section 2.1 deduplication, then the Section 3.2 model by effort table) over the same
     window and compare the sonnet medium and high shares.
   - Retries and disputes, which neither report counts: per window, the denominator is stages
     that reached `completed`. Count merge resolver sessions per merged stage (session records
     of type merge; a count above one is a retry) and dispute requests per completed stage
     (`.loom/work/disputes/<stage>/<id>/request.md`), with the model each verdict record
     stores. Read them before a plan's `.loom/work` is cleaned. A rise in either rate over the
     baseline is the signal to raise the matching default back.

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
    - id: routing-runtime
      name: "Routing keys, built-in defaults and index-only merges"
      summary: "Adds config keys for adjudication, merge and standard-stage review models, lowers the built-in model and effort defaults the audit named, and lets a merge that conflicts only in the generated knowledge index land without a session."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-frontend-design"]
      implementers: ["codex", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Implement the runtime half of doc/plans/PLAN-model-routing.md. Read its Decisions and
        Evidence sections by line range first.
        Use parallel subagents and skills to maximize performance.

        SHARED CONTEXT: doc/plans/briefs/model-routing/routing-runtime/common.md pins every
        key name, default value and signature. Every worker reads it first.

        PUBLIC SURFACE the contracts call (the contract session writes from this alone):
        - crate::models::dispute::AdjudicationSlot { General, AssertionEdit } (Debug, Clone,
          Copy, PartialEq, Eq, Serialize, Deserialize with serde rename_all = "snake_case")
          and DisputeKind::adjudication_slot(&self) -> AdjudicationSlot.
          AssertionEdit only for DisputeKind::Integrity whose evidence is non-empty and whose
          every IntegrityEvent has kind == EventKind::AssertionEdit
          (loom/src/models/integrity.rs). Everything else is General. Write it with
          `matches!` or a wildcard arm, never an exhaustive match: a DisputeKind variant
          another plan adds (autonomous-recovery adds Gate) judges on General.
        - Visible to a child module of crate::fs::work_dir::config_sections (the contract
          file is declared there and imports with `use super::{...}`): ModelsConfig (already
          pub(crate)), ModelsConfig::from_section_toml (today a private #[cfg(test)] method at
          models_config.rs:47; K1 makes it pub(crate), still #[cfg(test)]), and these
          functions, the three new ones in routing.rs re-exported with `pub use`, the two
          existing ones made pub(crate) at models_config.rs:148 and :243 and re-exported with
          `#[cfg(test)] pub(crate) use` (an unused non-test re-export fails clippy):
          resolve_merge_from(project: &ModelsConfig, user: &UserConfig, attempt: u32)
            -> (String, String)
          resolve_adjudication_from(project: &ModelsConfig, user: &UserConfig,
            slot: AdjudicationSlot) -> (String, String)
          resolve_first_round_reviewer_from(project: &ModelsConfig, user: &UserConfig,
            stage_type: Option<StageType>) -> (String, String)
          resolve_from(project, user, stage_type, None, None) and
          resolve_contract_writer_from(project, user).
          Other imports: crate::user_config::UserConfig (UserConfig::default(), and
          crate::user_config::parse_document("[models]\n...") for a user tier),
          crate::models::stage::StageType, crate::models::dispute::{AdjudicationSlot,
          DisputeKind}, crate::models::integrity::{IntegrityEvent, EventKind}.
        - Project keys in the [models] section, each a string: adjudication_model,
          adjudication_effort, adjudication_edit_model, adjudication_edit_effort,
          merge_model, merge_effort, standard_code_reviewer_model.
        - Built-ins: merge sonnet/medium for attempt 0 and 1; for attempt 2 or more the
          higher of the configured model and opus (CLAUDE_MODELS order: haiku, sonnet,
          opus, fable) at the higher of the configured effort and high
          (ALLOWED_REASONING_EFFORTS order: low, medium, high, xhigh, max); adjudication
          General opus/high, AssertionEdit sonnet/medium, each slot reading only its own
          key pair; first-round reviewer opus/medium, with standard_code_reviewer_model
          applying only to Some(StageType::Standard); contract writer sonnet/medium; stage
          types Standard sonnet/medium, Knowledge sonnet/medium, KnowledgeDistill
          sonnet/medium, IntegrationVerify sonnet/high. Every new key falls through on its
          own: project, then user, then built-in.
        - Launch (K2, loom/src/orchestrator/terminal/launch/prepare.rs, private to that
          module, so the launch contract file is declared from prepare.rs as
          `#[cfg(test)] mod launch_slots_contract_tests;` and resolves to
          loom/src/orchestrator/terminal/launch/prepare/launch_slots_contract_tests.rs):
          fn model_and_effort(kind: SessionType, stage: &Stage, session: &Session,
          work_dir: &Path) -> (String, String). SessionType::Merge reads the attempt from
          the counter file <work_dir>/merge-resolver-attempts/<stage id>.count (a decimal
          number; absent reads 0) through crate::orchestrator::core::merge_resolver_attempts.
          SessionType::Adjudication takes the slot from session.adjudication_slot
          (Option<AdjudicationSlot>, a new serde field of Session, default None, skipped
          when None), set with Session::new_adjudication(stage_id).with_adjudication_slot(slot);
          None gives General. The launch path reads no dispute file.
        - Session also gains launch_model: Option<String> (same serde treatment):
          prepare_session_launch_with sets it to the model it launches an Adjudication
          session on, and spawn_for saves that session. spawn_for builds the session with
          .with_adjudication_slot(job.request.kind.adjudication_slot()) from the typed
          request it already holds.
        - crate::orchestrator::core::reserve_merge_resolver_attempt(work_dir: &Path,
          stage_id: &str) -> anyhow::Result<ReservedAttempt> (pub(crate), re-exported from
          orchestrator::core beside merge_resolver_attempts; ReservedAttempt and its keep()
          become pub(crate)): reads merge_resolver_attempts, returns Err when it is at or
          above MAX_MERGE_RESOLVER_ATTEMPTS, else records attempt n + 1 through
          ReservedAttempt::record. Dropping the returned value without keep() restores the
          count it replaced; keep() leaves it recorded. The daemonless launch
          (spawn_merge_resolver, loom/src/commands/stage/merge_resolver.rs) reserves with it
          immediately before launch_resolver and keeps it after a successful launch.
        - crate::git::merge::merge_tree_resolving_index(repo: &Path, target: &str,
          branch: &str) -> anyhow::Result<TreeMerge>: TreeMerge::Clean { tree } when all of
          these hold, else exactly what crate::git::merge::merge_tree returns:
          (a) the conflicted path list is exactly one entry P of the form
          <r>/loom/knowledge/INDEX.md, four `/`-joined components, with <r> accepted by
          DocsRoot::parse;
          (b) the knowledge root is taken from the two merged revisions, never from the
          checkout or config: in each of `target` and `branch`, the first-level directories
          <d> for which <d>, <d>/loom and <d>/loom/knowledge are all trees (ls-tree mode
          040000) form exactly the one-element set {<r>} (the rule scan_trees applies to a
          checkout, docs_root.rs:230, applied to each revision); two roots in one revision
          or different roots in the two revisions return the conflict;
          (c) both `target` and `branch` hold P as a regular file (ls-tree mode 100644 or
          100755) with the same mode;
          then P is replaced by crate::fs::knowledge::index::generate_index over the
          knowledge files of the conflict tree, materialised from raw blobs
          (git cat-file blob, never checkout-index, so no .gitattributes filter, ident or
          eol conversion applies). The function never calls docs_root_for. A symlink, a
          deletion on either side, a mode mismatch, a nested
          <knowledge>/<category>/INDEX.md and every failure while resolving return the
          original Conflict, never Clean and never a new Err. Temporary repositories are
          built with crate::git::merge::test_support (init_repo, commit_file, stage_branch,
          git_ok, git_out, rev), as loom/src/git/merge/tree/tests.rs builds them; test code
          never defines a local git runner and never sets user.email
          (loom/tests/test_git_guard_contracts.rs fails the suite otherwise).

        WORKERS (one ownership table; codex units are started by you, the main agent):

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | K1 | key registry and resolvers | codex astra | loom/src/claude.rs, loom/src/user_config/mod.rs, loom/src/user_config/models.rs, loom/src/user_config/keys.rs, loom/src/user_config/tests.rs, loom/src/fs/work_dir/config_sections.rs, loom/src/fs/work_dir/config_sections/models_config.rs, loom/src/fs/work_dir/config_sections/models_config/tests.rs, loom/src/fs/work_dir/config_sections/routing.rs, loom/src/models/dispute.rs, loom/src/models/dispute_slot.rs, loom/src/models/mod.rs, loom/src/user_config/models_toml.rs, loom/src/user_config/keys_models.rs, loom/src/user_config/workspace.rs | common.md | doc/plans/briefs/model-routing/routing-runtime/k1-registry.md |
        | K2 | launch, adjudication, reviewer and resolver-attempt consumers | codex astra | loom/src/models/session/types.rs, loom/src/models/session/methods.rs, loom/src/orchestrator/adjudication/session.rs, loom/src/orchestrator/adjudication/session_tests.rs, loom/src/orchestrator/adjudication/record.rs, loom/src/orchestrator/adjudication/record_tests.rs, loom/src/orchestrator/adjudication/mod.rs, loom/src/orchestrator/terminal/launch/prepare.rs, loom/src/orchestrator/terminal/launch/prepare/command.rs, loom/src/orchestrator/terminal/launch/tests_launch.rs, loom/src/commands/hook/reviewer_model.rs, loom/src/commands/stage/merge_resolver.rs, loom/src/orchestrator/core/mod.rs, loom/src/orchestrator/core/merge_handler/resolver_attempts.rs, loom/src/orchestrator/core/merge_handler/resolver_admission_tests.rs | common.md | doc/plans/briefs/model-routing/routing-runtime/k2-consumers.md |
        | D | built-in defaults and README | codex sol | loom/src/models/stage/defaults.rs, loom/src/codex.rs, loom/src/user_config/plan.rs, loom/src/user_config/plan_authoring.rs, loom/src/user_config/plan/tests.rs, loom/src/user_config/overview_default_contract_tests.rs, loom/src/commands/status/web/config_api/tests/updates.rs, loom/src/cli/types_pressure.rs, README.md | common.md | doc/plans/briefs/model-routing/routing-runtime/d-defaults.md |
        | M | index-only merge | opus | loom/src/git/merge/index_conflict.rs, loom/src/git/merge/index_conflict/tests.rs, loom/src/git/merge/mod.rs, loom/src/orchestrator/core/merge_handler/resolver_spawn.rs, loom/src/orchestrator/core/merge_handler/spawn_loop_tests.rs | common.md | doc/plans/briefs/model-routing/routing-runtime/m-index-merge.md |
        | W | config fixture, settings rows, rebuilt bundle | sonnet | web/src/api/fixtures/config.json, web/src/components/settings-model.ts, web/src/components/settings-model.test.ts, web/src/components/settings-plan-section.test.ts, web/dist/** | common.md | doc/plans/briefs/model-routing/routing-runtime/w-web-fixture.md |

        ORDER: start K1 (gpt-6.2-astra, effort high), D (gpt-6.2-sol, effort high) and M
        (loom-senior-software-engineer) together. Queue K2 (gpt-6.2-astra, effort high)
        behind K1 with --after codex:<K1 unit id>. The operator chose astra for K1 and K2
        and sol for D. When K1, K2 and D have returned, compile once
        (cargo check --manifest-path loom/Cargo.toml --all-targets), check git status --short
        for edits outside each unit's files, then spawn W (loom-software-engineer). K1 may
        report a file split (loom/src/user_config/models_toml.rs,
        loom/src/user_config/keys_models.rs, loom/src/models/dispute_slot.rs with
        loom/src/models/mod.rs): pass any deviation from common.md to K2 before it starts.
        D reports tests in files no unit owns that pin a changed default. Known at plan
        time: loom/src/pressure/models.rs:139,141, loom/src/commands/pressure/tests.rs:153,
        157,168, loom/src/planning/summary/config/tests.rs:15,
        loom/src/planning/guidance/models/tests.rs:18-21,
        loom/tests/summary_engine_contracts.rs:32 and
        loom/tests/planning_summary_cli_contracts.rs:238-242. Send them, with the first compile
        and test failures, to ONE loom-software-engineer fix worker that owns exactly those
        files; each literal becomes the value common.md gives. Codex writes first implementations only; every
        fix goes to a Claude worker.

        REACHABILITY RULE (K2, M): the source graph resolves only a callee imported with
        `use` and called by bare name. prepare.rs, record.rs and reviewer_model.rs import
        the resolvers they call with `use crate::fs::work_dir::config_sections::{...};` and
        call them by bare name; a full-path call
        (`crate::fs::work_dir::config_sections::resolve_*(..)`) leaves the `reachable`
        checks unmet. After K2 returns, run loom map --impact resolve_merge_model_effort,
        loom map --impact resolve_adjudication_model_effort and
        loom map --impact resolve_first_round_reviewer_model_effort: they must list
        model_and_effort, record_verdict_text (directly or through record_outcome) and
        resolve_for. K2 also imports and calls by bare name adjudication_slot in spawn_for,
        load_session_exact in record.rs and reserve_merge_resolver_attempt in
        merge_resolver.rs (spawn_merge_resolver). M calls merge_tree_resolving_index by bare
        name through a `use`
        import in mod.rs (merge_and_advance) and resolver_spawn.rs (clean_merge_settled);
        loom map --impact merge_tree_resolving_index must list both. The graph sees tracked
        files only: run these after you `git add` routing.rs, index_conflict.rs and the
        other new files.

        MERGE CALLERS (M): switch exactly two callers of merge_tree to
        merge_tree_resolving_index: merge_and_advance (loom/src/git/merge/mod.rs, the
        landing path behind every merge_stage caller: the daemon's land_stage_merge,
        loom stage merge, auto_merge and progressive_merge) and
        Orchestrator::clean_merge_settled (resolver_spawn.rs:95, the daemon probe that
        decides whether a resolver spawns). resolver_conflicting_files
        (resolver_spawn.rs:360) stays on merge_tree: it lists what the resolver's own
        git merge will conflict on, and an index-resolved empty list would make the
        resolver signal say "No conflict was predicted". Committer::merge_of
        (git/stage_commit/checks/guarded.rs:81) stays on merge_tree.

        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief.
        The UI change is three pair-row captions and one single row in the settings dialog;
        the design language to keep is the existing rows of
        web/src/components/settings-model.ts, and the W brief is that design brief. No codex
        unit touches web/. W ends by running `bun run build` in web/ and owns the rebuilt
        web/dist: config.json and settings-model.ts are bundle inputs
        (web/scripts/source-hash.mjs), and loom/tests/web_bundle_fresh.rs fails until the
        rebuilt web/dist/.source-hash is committed with them.

        INVARIANTS: merge_tree_resolving_index returns a conflict unchanged unless its path
        list is exactly the knowledge INDEX.md (a nested <knowledge>/<category>/INDEX.md or
        a root INDEX.md is another path); the resolved tree differs from the conflict tree
        in that one path only; the INDEX.md blob equals generate_index over the knowledge
        files of the same tree (read from raw blobs, no attribute filter), byte for byte;
        INDEX.md is replaced only when target and branch both hold it as a regular file of
        the same mode, so a symlink, a mode change or a deletion on either side returns the
        conflict; the knowledge root comes from the two merged revisions (exactly one
        <r>/loom/knowledge tree in each, the same in both), never from the checkout or
        config; nothing writes the operator's checkout, its index or a ref; every failure
        while resolving returns the original conflict, never Clean and never Err. A second
        merge attempt never runs below opus at high, whichever path (daemon or daemonless
        stage completion) launched the first; a launch that fails gives its attempt back.
        A dispute that carries any event other than an assertion edit never uses the
        adjudication_edit slot. The model a verdict records is the model its judge session
        was launched on.

        LAUNCH (K2): claude_command (prepare/command.rs:18-26) has seven parameters, the
        clippy too_many_arguments limit. It takes `session: &Session` in place of
        `kind: SessionType` and reads `session.session_type` (assigned_session sets it,
        prepare.rs:320); it never gains an eighth parameter, and it returns the launched
        model beside the command and effort so prepare_session_launch_with can set
        session.launch_model for an Adjudication session. The reviewer hook loads the
        stage with crate::fs::stage_store::load_stage (persistence is a private module);
        model_and_effort reads the merge counter through
        crate::orchestrator::core::merge_resolver_attempts (the merge_handler module is
        private). The verdict record stores session.launch_model of the session named by
        record_outcome's session_id (loaded with
        crate::fs::session_files::load_session_exact); only when there is no session id,
        no such session or no launch_model (a verdict recorded by hand through
        loom stage adjudicate) does it fall back to the model configured for
        kind.adjudication_slot() at record time. A record_tests.rs test launches the
        AssertionEdit slot with nothing set (sonnet), then writes
        [models] adjudication_edit_model = "haiku" before recording, and checks the
        verdict records sonnet.

        DIRECT LAUNCH (K2): spawn_merge_resolver (commands/stage/merge_resolver.rs) calls
        reserve_merge_resolver_attempt immediately before launch_resolver, keeps the
        reservation after launch_resolver and publish_merge_session succeed, and lets it
        drop on every error after it, so a failed launch gives its attempt back. At the cap
        it returns an error that names the manual resolution steps. Tests in
        resolver_admission_tests.rs, through the admission entry points (the CLI and daemon
        launches that file already drives): a first direct launch leaves the counter at 1
        (model_and_effort then gives sonnet/medium); a second direct launch leaves it at 2
        (opus/high); a direct launch whose spawn fails leaves the counter where it was; a
        direct launch followed by a daemon takeover leaves it at 2, so the daemon's resolver
        gets opus/high.

        CONFIG REPORTING (K1): loom config --list, loom config --print and the dashboard
        report through Workspace::value_of and Workspace::shadows
        (loom/src/user_config/workspace.rs:116, :125). For
        models.standard_code_reviewer_model, when the project tier does not set it and the
        user tier does not set it either, value_of returns value_of(models.code_reviewer_model)
        (so a project code_reviewer_model shows through) and shadows returns
        shadows(models.code_reviewer_model); has_key stays false, so the dashboard's
        explicit-set flag is never set by inheritance. The rule is the resolver's
        (resolve_first_round_reviewer_from): project standard, then user standard, then the
        resolved code_reviewer_model. Name the inheriting key in one place in workspace.rs.
        K1 adds tests in loom/src/user_config/tests.rs for: inherited value and source,
        an explicit project override, and clearing it.
        LOGIC PROBE: loom/src/git/merge and the merge handler are logic-risk files; spawn one
        loom-logic-prober once M has returned, with the INVARIANTS line, before the first
        review and the one loom check.

        INTEGRITY: expected events, each a pinned default or a removed function, none a
        weakened guard: TI-edit on loom/src/user_config/tests.rs,
        loom/src/fs/work_dir/config_sections/models_config/tests.rs,
        loom/src/orchestrator/terminal/launch/tests_launch.rs,
        loom/src/user_config/plan/tests.rs,
        loom/src/user_config/plan_authoring.rs (inline authoring_defaults),
        loom/src/user_config/overview_default_contract_tests.rs,
        loom/src/commands/status/web/config_api/tests/updates.rs,
        loom/src/pressure/models.rs (inline all_defaults_when_nothing_set, :139 and :141),
        loom/src/commands/pressure/tests.rs (:153, :157, :168 pin opus/xhigh),
        loom/src/planning/summary/config/tests.rs (:15 overview_model),
        loom/src/planning/guidance/models/tests.rs (:18-21 plan effort and overview agent),
        loom/tests/summary_engine_contracts.rs (:32) and
        loom/tests/planning_summary_cli_contracts.rs (:242) (old default literals become the
        values in common.md), and loom/src/orchestrator/adjudication/session_tests.rs (the
        tests of the deleted resolve_model are replaced by tests of the [models] path),
        loom/src/orchestrator/adjudication/record_tests.rs (only a pinned verdict model
        literal that now follows the launched model);
        TI-edit on web/src/components/settings-model.test.ts and
        web/src/components/settings-plan-section.test.ts (row count and one default follow
        the regenerated fixture). Paste this line into every reviewer prompt. After loom
        stage complete has run on the committed tree, file ONE
        loom stage dispute-integrity <stage-id> --event <id> ... --reason "<text>", copying
        every id loom stage review integrity <stage-id> lists; an event from a file outside
        this list is a defect to fix before filing.

        The pre-commit hook runs cargo fmt, markdownlint on staged markdown, the
        maintainability ledger test and, when doc comments were added, rustdoc with
        warnings as errors; all four are acceptance criteria. A shrunk function lowers its
        own row in loom/maintainability-baseline.txt in the same commit.

        MEMORY: record mistakes, decisions and surprises with loom memory immediately,
        subagents too; a knowledge file the tree contradicts gets
        loom memory note "stale-knowledge: ...". NEVER loom knowledge writes in this stage;
        NEVER Claude Code auto-memory.
      files:
        - "loom/src/claude.rs"
        - "loom/src/codex.rs"
        - "loom/src/models/mod.rs"
        - "loom/src/models/dispute.rs"
        - "loom/src/models/dispute_slot.rs"
        - "loom/src/models/session/**"
        - "loom/src/models/stage/defaults.rs"
        - "loom/src/user_config/**"
        - "loom/src/fs/work_dir/config_sections.rs"
        - "loom/src/fs/work_dir/config_sections/**"
        - "loom/src/orchestrator/adjudication/**"
        - "loom/src/orchestrator/terminal/launch/**"
        - "loom/src/orchestrator/core/merge_handler/**"
        - "loom/src/git/merge/**"
        - "loom/src/commands/hook/reviewer_model.rs"
        - "loom/src/commands/stage/merge_resolver.rs"
        - "loom/src/orchestrator/core/mod.rs"
        - "loom/src/commands/status/web/config_api/**"
        - "loom/src/commands/pressure/**"
        - "loom/src/pressure/**"
        - "loom/src/cli/types_pressure.rs"
        - "loom/src/plan_server/pressure/**"
        - "loom/src/planning/summary/**"
        - "loom/src/planning/guidance/models/tests.rs"
        - "loom/tests/summary_engine_contracts.rs"
        - "loom/tests/planning_summary_cli_contracts.rs"
        - "loom/tests/routing_config_cli_contracts.rs"
        - "loom/maintainability-baseline.txt"
        - "README.md"
        - "web/src/api/fixtures/config.json"
        - "web/src/components/settings-model.ts"
        - "web/src/components/settings-model.test.ts"
        - "web/src/components/settings-plan-section.test.ts"
        - "web/dist/**"
      before_stage:
        - command: "rg -qF 'pub fn resolve_model(' loom/src/orchestrator/adjudication/session.rs"
          exit_code: 0
          description: "adjudication still reads its model through the project-only resolve_model"
      after_stage:
        - command: "rg -qF 'pub fn resolve_model(' loom/src/orchestrator/adjudication/session.rs"
          exit_code: 1
          description: "the project-only adjudication model reader is gone"
      artifacts:
        - "loom/src/fs/work_dir/config_sections/routing.rs"
        - "loom/src/git/merge/index_conflict.rs"
      reachable:
        - symbol: resolve_merge_model_effort
          from: model_and_effort
          description: "a merge session's launch model comes from the merge keys (claude_command reaches model_and_effort through a super:: call the graph does not resolve, so the check starts one frame lower)"
        - symbol: resolve_adjudication_model_effort
          from: model_and_effort
          description: "an adjudication session's launch model comes from the adjudication keys"
        - symbol: resolve_adjudication_model_effort
          from: record_verdict_text
          description: "the recorded verdict model comes from the adjudication slot resolver"
        - symbol: resolve_first_round_reviewer_model_effort
          from: resolve_for
          description: "the reviewer-model hook resolves the first round through the standard-stage slot"
        - symbol: merge_tree_resolving_index
          from: merge_and_advance
          description: "the landing path merges through the index-resolving merge"
        - symbol: merge_tree_resolving_index
          from: clean_merge_settled
          description: "the daemon's clean-merge probe sees an index-only conflict as clean, so no resolver session starts"
        - symbol: adjudication_slot
          from: spawn_for
          description: "the judge's slot is taken from the typed request at admission"
        - symbol: load_session_exact
          from: record_verdict_text
          description: "the verdict reads the launched model from the judge's session record"
        - symbol: reserve_merge_resolver_attempt
          from: spawn_merge_resolver
          description: "the daemonless resolver launch counts its attempt, so a retry escalates"
      contracts:
        - id: merge-model-reads-config
          file: loom/src/fs/work_dir/config_sections/routing_contract_tests.rs
          scenario: "a ModelsConfig built with from_section_toml from merge_model = haiku and merge_effort = low, a default UserConfig, passed to resolve_merge_from with attempt 1; checks the result is (haiku, low); then a default ModelsConfig with attempt 0 and attempt 1; checks both give (sonnet, medium); then a default ModelsConfig with a UserConfig that crate::user_config::parse_document builds from a [models] section setting merge_model = haiku, and attempt 1; checks (haiku, medium)"
          rejects: "a merge resolver that returns its built-in model and effort and never reads the merge_model and merge_effort keys, or that reads the project tier and ignores the user tier"
        - id: merge-retry-escalates
          file: loom/src/fs/work_dir/config_sections/routing_contract_tests.rs
          scenario: "a default ModelsConfig and UserConfig passed to resolve_merge_from with attempt 2 and attempt 5; checks both give (opus, high); then merge_model = haiku with attempt 2; checks (opus, high); then merge_model = fable with attempt 2; checks (fable, high); then merge_effort = xhigh with attempt 2; checks (opus, xhigh)"
          rejects: "a merge resolver that returns the first-attempt model on every attempt, one that lowers a configured fable to opus on a retry, or one that lowers a configured xhigh effort to high on a retry"
        - id: adjudication-slot-needs-only-assertion-edits
          file: loom/src/fs/work_dir/config_sections/routing_contract_tests.rs
          scenario: "five DisputeKind values: Integrity whose evidence holds two IntegrityEvents of kind AssertionEdit; Integrity whose evidence holds one AssertionEdit and one Ratchet event; Integrity whose evidence holds one AssertionEdit and one DeclTotal event; Integrity with empty evidence; and Findings; adjudication_slot called on each; checks the first is AssertionEdit and the other four are General"
          rejects: "an adjudication_slot that returns AssertionEdit for every integrity dispute, for one where any event is an assertion edit, or that excludes only Ratchet events, so a ratchet loosening or a lost test declaration is judged on the cheaper slot"
        - id: adjudication-keys-reach-their-slot
          file: loom/src/fs/work_dir/config_sections/routing_contract_tests.rs
          scenario: "a ModelsConfig from adjudication_model = haiku, adjudication_effort = low, adjudication_edit_model = fable, adjudication_edit_effort = xhigh, with a default UserConfig; resolve_adjudication_from with General gives (haiku, low) and with AssertionEdit gives (fable, xhigh); then a ModelsConfig from adjudication_model = fable alone gives (fable, high) for General and (sonnet, medium) for AssertionEdit; then a default ModelsConfig gives (opus, high) for General and (sonnet, medium) for AssertionEdit"
          rejects: "a resolver that reads one key pair for both slots, an edit slot that falls back to the general keys, or one that returns built-ins whatever the config says"
        - id: standard-reviewer-key-stays-in-standard-stages
          file: loom/src/fs/work_dir/config_sections/routing_contract_tests.rs
          scenario: "a ModelsConfig from standard_code_reviewer_model = haiku with a default UserConfig; resolve_first_round_reviewer_from with Some(StageType::Standard) gives model haiku; with Some(StageType::IntegrationVerify) and with None gives model opus; then a ModelsConfig from code_reviewer_model = sonnet alone gives model sonnet for Some(StageType::Standard); every result's effort is medium"
          rejects: "a resolver that applies the standard-stage key to integration-verify reviewers, or that returns a fixed opus for a standard stage when only code_reviewer_model is set"
        - id: built-ins-follow-the-routing-table
          file: loom/src/fs/work_dir/config_sections/routing_contract_tests.rs
          scenario: "a default ModelsConfig and UserConfig; resolve_from for Standard, Knowledge, KnowledgeDistill and IntegrationVerify with no stage override; resolve_contract_writer_from; checks (sonnet, medium), (sonnet, medium), (sonnet, medium), (sonnet, high) and (sonnet, medium)"
          rejects: "a tree that adds the new keys and leaves integration-verify on opus at xhigh or the contract writer on opus at high"
        - id: index-only-conflict-merges-clean
          file: loom/src/git/merge/index_conflict_contract_tests.rs
          scenario: "a temporary git repository built with crate::git::merge::test_support whose main branch holds a .gitattributes line `*.md ident`, doc/loom/knowledge/architecture.md and a doc/loom/knowledge/INDEX.md equal to crate::fs::knowledge::index::generate_index over that knowledge directory; branch loom/s1 adds doc/loom/knowledge/patterns/alpha.md whose first paragraph (the blurb the index copies) contains the literal `$Id$` and commits INDEX.md regenerated with generate_index over the raw files; main then adds doc/loom/knowledge/patterns/beta.md and commits its own regenerated INDEX.md, so both sides add a row under the same new patterns heading; the operator checkout also holds an untracked docs/loom/knowledge/architecture.md (a second knowledge root on disk that docs_root_for reports as ambiguous); first checks merge_tree(repo, main, loom/s1) returns TreeMerge::Conflict whose paths are exactly [doc/loom/knowledge/INDEX.md]; records HEAD, git for-each-ref, git ls-files -s and the test_support::snapshot of the checkout; calls merge_tree_resolving_index(repo, main, loom/s1); checks the result is TreeMerge::Clean; writes the returned tree's doc/loom/knowledge files into a fresh temporary directory (git ls-tree -r -z <tree> -- doc/loom/knowledge, then git cat-file blob per regular-file entry, through test_support::git_out) and checks git show <tree>:doc/loom/knowledge/INDEX.md equals generate_index over that directory byte for byte, names both alpha and beta, contains the unexpanded `$Id$` and no `$Id:`, and holds no line starting with <<<<<<<; checks git diff-tree -r --name-only between the conflict tree and the returned tree lists only doc/loom/knowledge/INDEX.md; checks HEAD, the refs, the index listing and the checkout snapshot are unchanged"
          rejects: "a merge that takes one side's INDEX.md, one that regenerates the index from the operator's checkout (which holds beta and not alpha), one that materialises topics through checkout-index or any attribute-filtered path (ident expands $Id$), one that takes the knowledge root from the checkout through docs_root_for (the untracked second root makes it fail), one that strips the markers or unions both sides instead of regenerating, one that returns the conflict tree with its markers as Clean, or one that writes the real index or a ref; a fixture whose two INDEX.md edits merge cleanly would pass a no-op, so the precondition is asserted"
        - id: conflict-beside-index-stays-a-conflict
          file: loom/src/git/merge/index_conflict_contract_tests.rs
          scenario: "the same repository where both branches also change the same line of doc/loom/knowledge/architecture.md; merge_tree_resolving_index is called; checks the result is TreeMerge::Conflict whose paths hold both doc/loom/knowledge/INDEX.md and doc/loom/knowledge/architecture.md; then a repository whose only conflict is in src/lib.rs; then one whose only conflict is doc/loom/knowledge/architecture/INDEX.md (a nested file of that name); then one where loom/s1 deletes doc/loom/knowledge/INDEX.md and main edits it; then one where loom/s1 also commits docs/loom/knowledge/architecture.md (two knowledge roots in the branch) beside the index-only conflict; then one where loom/s1 changes INDEX.md to mode 100755 and main keeps 100644 while both edit it; for each of the last five checks the result equals what merge_tree returns for the same arguments"
          rejects: "a resolver that regenerates the index whenever INDEX.md is among the conflicted paths and reports the merge clean while another file still holds conflict markers, one that matches any path ending in INDEX.md, one that overrules a branch's deletion of the index, one that picks a knowledge root when a merged revision holds two, or one that picks either side's file mode"
        - id: launch-arms-use-their-slots
          file: loom/src/orchestrator/terminal/launch/prepare/launch_slots_contract_tests.rs
          scenario: "a temporary .loom/work directory with no config.toml and a standard Stage with id s1, built as loom/src/orchestrator/terminal/launch/tests_launch.rs builds them; model_and_effort(SessionType::Merge, stage, Session::new_merge(..), work_dir) with merge-resolver-attempts/s1.count holding 1 gives (sonnet, medium) and with 2 gives (opus, high); model_and_effort(SessionType::Adjudication, stage, Session::new_adjudication(\"s1\").with_adjudication_slot(AdjudicationSlot::AssertionEdit), work_dir) gives (sonnet, medium); the same with AdjudicationSlot::General gives (opus, high); Session::new_adjudication(\"s1\") with no slot gives (opus, high); a Session carrying adjudication_slot AssertionEdit and launch_model sonnet survives a serde_json round trip with both fields intact"
          rejects: "a launch path that keeps merge on a fixed opus/high, ignores the attempt counter, ignores the slot the session carries, or sends a session with no slot to the cheaper slot"
        - id: direct-launch-counts-its-attempt
          file: loom/src/orchestrator/terminal/launch/prepare/launch_slots_contract_tests.rs
          scenario: "a temporary .loom/work directory and a standard Stage s1; reserve_merge_resolver_attempt(work_dir, \"s1\") then keep(); checks merge_resolver_attempts reads 1 and model_and_effort(SessionType::Merge, ..) gives (sonnet, medium); a second reservation kept; checks 2 and (opus, high); a third reservation dropped without keep(); checks the counter reads 2 again; a counter file holding 6; checks reserve_merge_resolver_attempt returns Err and the file still holds 6"
          rejects: "a daemonless launch path that never records its attempt (every direct retry then starts on the first-attempt model), a reservation that is not given back when the launch fails, or one that records past the cap"
        - id: config-list-reports-routing-defaults
          file: loom/tests/routing_config_cli_contracts.rs
          scenario: "runs env!(\"CARGO_BIN_EXE_loom\") config --list the way loom/tests/memory_spool_query.rs:6-20 runs the CLI: every inherited LOOM_* variable removed, LOOM_HOME set to an empty temporary directory, the working directory a temporary project directory holding .loom/work/ (found by project_root in loom/src/commands/config/mod.rs); each run asserts exit 0. With no config.toml: the rows models.adjudication_model opus, models.adjudication_effort high, models.adjudication_edit_model sonnet, models.adjudication_edit_effort medium, models.merge_model sonnet, models.merge_effort medium, models.integration_verify_model sonnet and models.integration_verify_effort high, and models.standard_code_reviewer_model opus with origin default. Then .loom/work/config.toml holding [models] code_reviewer_model = \"sonnet\": models.standard_code_reviewer_model reads sonnet with a project origin. Then the same file plus standard_code_reviewer_model = \"haiku\": it reads haiku. Then the file back to code_reviewer_model = \"sonnet\" alone: it reads sonnet again"
          rejects: "a tree that lacks any of the seven keys or keeps the old integration-verify defaults, or whose report shows the user or built-in model for an unset standard_code_reviewer_model while the project sets code_reviewer_model (the reviewer hook would run sonnet while the dashboard and --list say opus), including after an explicit standard override is cleared"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::work_dir::config_sections::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::reviewer_model"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib models::stage::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib pressure::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::summary::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::models"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test summary_engine_contracts --test planning_summary_cli_contracts --test routing_config_cli_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh"
          timeout_secs: 1200
        - "rg -qF 'DEFAULT_PRESSURE_CLAUDE_EFFORT: &str = \"high\"' loom/src/claude.rs"
        - "rg -qF 'DEFAULT_PRESSURE_CODEX_EFFORT: &str = \"high\"' loom/src/codex.rs"
        - "rg -qF 'DEFAULT_PLAN_OVERVIEW_MODEL: &str = \"haiku\"' loom/src/user_config/plan.rs"
        - command: "rg -n -e 'integration_verify_effort = .xhigh' -e 'Sonnet .effort high' -e 'thirteen .models' -e 'thirty-five keys' -e 'default: xhigh' README.md loom/src/cli/types_pressure.rs"
          exit_code: 1
          description: "no README or --help line still states a default this plan changed"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "rg -qF 'models.adjudication_edit_model' web/src/api/fixtures/config.json"
        - command: "cd web && node_modules/.bin/vitest run src/components/settings-model.test.ts src/components/settings-dialog.test.tsx src/components/settings-plan-section.test.ts"
          timeout_secs: 600
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 600
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check src/api/fixtures/config.json src/components/settings-model.ts src/components/settings-model.test.ts src/components/settings-plan-section.test.ts"

    - id: routing-guidance
      name: "Explore tier, worker effort and routing guidance"
      summary: "Makes an Explore spawn without a model run on haiku, lowers the sonnet engineer's default effort to medium, and rewrites the routing rules and plan-writer examples so settled work goes to haiku and terra workers."
      stage_type: standard
      skills: ["loom-rust", "loom-ci-cd"]
      implementers: ["claude", "codex"]
      working_dir: "."
      dependencies: []
      description: |
        Implement the guidance half of doc/plans/PLAN-model-routing.md. Read its Decisions
        and Evidence sections by line range first.
        Use parallel subagents and skills to maximize performance.

        SHARED CONTEXT: doc/plans/briefs/model-routing/routing-guidance/common.md holds the
        routing table the texts must state, the byte ceilings and every phrase a test pins.
        Every worker reads it first.

        PUBLIC SURFACE the contracts call (the contract session writes from this alone):
        - loom-hooks/spawn-guard.sh, a PreToolUse hook: it reads one JSON object on stdin,
          {"tool_name":"Task","tool_input":{"subagent_type":...,"model":...,"prompt":...}},
          and prints one JSON object. With no model in tool_input it writes the resolved
          model to hookSpecificOutput.updatedInput.model; a warning appears in
          hookSpecificOutput.additionalContext as text starting LOOM_HOOK_WARN: and, for a
          model above the agent's tier, containing the word escalation. The helpers
          setup_hook, gated_payload and run_hook_payload in
          loom/tests/integration/hooks_spawn_guard.rs show the environment the hook needs
          (HOME and the working directory are empty temporary directories, so no agent
          definition file exists and the built-in table decides); they are private to that
          test target, so the contract file carries its own small driver and runs the hook
          from the repository's loom-hooks directory
          (concat!(env!("CARGO_MANIFEST_DIR"), "/../loom-hooks/spawn-guard.sh")). The driver
          starts bash with env_clear() and sets only PATH (from the parent), HOME (an empty
          temporary directory) and the working directory (another one): an inherited
          LOOM_STAGE_ID, LOOM_SESSION_ID or LOOM_WORK_DIR changes additionalContext and makes
          the hook write spawn records under the real .loom/work. Every run asserts exit
          code 0 and stdout that parses as JSON before any other check. The hook needs jq on
          PATH. Test code never defines a local git runner (loom/tests/test_git_guard_contracts.rs).
        - Every contract must FAIL at the stage base (a contract that passes before
          implementation is refused at freeze, loom/src/verify/contracts/freeze.rs:106-111).
          At base the hook already returns sonnet for claude-code-guide, no escalation for
          Explore with sonnet and an escalation for Explore with opus, so each of those three
          contracts first asserts that Explore with no model resolves to haiku, which fails
          at base.
        - After the stage: Explore with no model resolves to haiku; Explore with model
          sonnet produces no escalation warning; Explore with model opus produces one;
          claude-code-guide with no model resolves to sonnet.
        - agents/loom-software-engineer.md: frontmatter line effort: medium.
        - skills/loom-plan-writer/references/parallelization.md and authoring-detail.md: a
          table is a line whose trimmed text starts with `|` and has a cell equal to Tier,
          followed by a separator line of `| --- |` cells; leading indentation inside code
          fences is trimmed; a backtick-quoted pseudo-header such as
          `Worker | Role | Tier | ...` inside a prose line (authoring-detail.md:34,
          parallelization.md:5) is no table. At base parallelization.md holds one such table
          (near line 40) and authoring-detail.md two (near lines 52 and 102); after the stage
          each holds at least one row whose Tier cell is exactly haiku.
          references/stage-sizing.md names loom-software-developer in its worked example (it
          does not at base).
        - skills/loom-plan-writer/SKILL.md contains the bold rule leads `Tier every row
          downward.`, `Bundle within a tier, split across tiers.` and `A haiku brief settles
          four things.` and the string gpt-6.2-astra (none at base). Its review-round
          sentence starts `Route a review round's fixes to ONE worker` (absent at base) and
          the file never says to send one round's findings to two fix workers.
        - In references/stage-sizing.md the line of the GOOD example that starts
          `Spawn ONE` names loom-software-developer (at base it names
          loom-software-engineer).
        - crate::orchestrator::signals::format::format_codex_implementers_section(
          &Implementers, &CodexLane) -> String (pub(crate), format/codex.rs:11), with
          crate::models::stage::{Implementer, Implementers} and crate::codex::CodexLane, and
          crate::orchestrator::signals::test_prose::collapse_whitespace, as
          loom/src/orchestrator/signals/effort_doctrine_contract_tests.rs uses them. The
          signal contract file is loom/src/orchestrator/signals/routing_signal_contract_tests.rs,
          declared by G2 in loom/src/orchestrator/signals/mod.rs beside
          `mod effort_doctrine_contract_tests;` (line 48) as
          `#[cfg(test)] mod routing_signal_contract_tests;`. After the stage the native
          section for Implementers [Codex] still contains `--effort high`, also contains
          `--effort medium` and `gpt-6.2-astra`, and names xhigh only in the hard-unit
          sentence; the mixed-lane section for Implementers [Codex, Claude] contains
          `astra`. At base neither section names astra or `--effort medium`.

        WORKERS (one ownership table; the codex unit is started by you, the main agent):

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | G1 | spawn guard and its tests | sonnet | loom-hooks/_spawn_policy.sh, loom-hooks/spawn-guard.sh, loom/tests/integration/hooks_spawn_guard_gate.rs, loom/tests/integration/hooks_spawn_guard_cases.rs | common.md | doc/plans/briefs/model-routing/routing-guidance/g1-hooks.md |
        | G2 | Rule 7 doctrine, agent files, doctrine tests, bootstrap prompt | sonnet | CLAUDE.md.template, skills/loom-orchestration/SKILL.md, agents/loom-software-engineer.md, agents/loom-advisor.md, agents/loom-lead-engineer.md, loom/src/commands/knowledge/bootstrap/prompt.rs, loom/src/planning/guidance/text/common_brief.md, loom/src/orchestrator/signals/tests_doctrine_blocks.rs, loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/planning/guidance/exploration_contract_tests.rs, loom/src/orchestrator/signals/format/codex_native.rs, loom/src/orchestrator/signals/format/codex.rs, loom/src/orchestrator/signals/format/sections_contract_tests.rs (the Codex-bearing digest rows only), loom/src/orchestrator/signals/mod.rs (the one mod line) | common.md | doc/plans/briefs/model-routing/routing-guidance/g2-doctrine.md |
        | G3 | plan-writer skill and references | codex sol | skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/stage-sizing.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-plan-writer/references/authoring-detail.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/bookend-stages.md, skills/loom-plan-writer/references/plan-template.md | common.md | doc/plans/briefs/model-routing/routing-guidance/g3-plan-writer.md |

        EXPLORE CALLERS: an `Explore` spawn with no model runs on haiku after G1. Every text
        that spawns `Explore` to read behaviour names `model: sonnet`:
        loom/src/commands/knowledge/bootstrap/prompt.rs:35 (G2: "Spawn one `Explore`
        subagent per assignment with `model: sonnet` and `effort: medium`, all in one
        message."; the subagents return semantic knowledge entries),
        skills/loom-plan-writer/references/plan-template.md:57,
        skills/loom-plan-writer/SKILL.md:136 and references/bookend-stages.md:9 (G3: the
        knowledge-bootstrap Explore spawns gain `model: sonnet`).

        CODEX SIGNAL TEXT (G2, G1): the stage signal and the guard are what a stage's main
        agent reads, so they state the same rules as Rule 7. In the native section
        (codex_native.rs:38-50) the START line keeps `--effort {EFFORT}` (high); after the
        hard-unit sentence add one sentence: "Pass `--effort medium` for a terra unit that
        is boilerplate or scaffolding." In the tier list add
        "`--model gpt-6.2-astra` only when the user or plan asks." beside the luna line. In
        the mixed-lane paragraph (format/codex.rs:45-50) "luna: only when the user or plan
        asks" becomes "luna and astra: only when the user or plan asks". The frozen
        effort_doctrine_contract_tests.rs stays as it is and must still pass (it requires
        `--effort high` and no xhigh outside the hard-unit sentence). The digest rows of
        signal_sections_keep_their_bytes (format/sections_contract_tests.rs, implementers
        codex and claude at :85) whose section text changed are updated to the new length
        and SHA-256, and nothing else in that file. G1 adds one line after the command in
        loom_native_lane_refusal (_spawn_policy.sh:121-126): "Use --effort medium for a
        terra boilerplate unit; gpt-6.2-astra only on request." The pinned command line
        (loom/tests/integration/hooks_spawn_guard_codex.rs:5) is unchanged.

        ORDER: spawn G1 and G2 (both loom-software-engineer; pass effort: high to neither)
        and start G3 (gpt-6.2-sol, effort high; the operator assigned mechanical work to
        sol) in one message. G2's wording is settled in its brief; it stays on sonnet
        because it must fit two byte ceilings and converge contract tests. G1 stays on
        sonnet because it iterates on fixture-backed hook tests. After all three return,
        check git status --short for edits outside each worker's files, measure
        wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md against 21,000 and
        25,600, and send every failure to ONE loom-software-engineer fix worker (G3's
        files included: codex writes first implementations only).

        The byte ceilings are never raised. If the kept-pass-reuse plan changed
        skills/loom-orchestration/SKILL.md after this plan was written, the brief's byte
        counts are stale: G2 measures before editing and uses the cut list in its brief.

        INTEGRITY: expected events, each a pinned phrase that follows the new routing, none
        a weakened guard: TI-edit on
        loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs (:109-110, the
        assert! on the Explore spawn line changes from effort: high to effort: medium) and
        on loom/tests/integration/hooks_spawn_guard_gate.rs (:138-155, the built-in Explore
        tier asserted is haiku, and the test is renamed to say so). The array-literal edits
        in loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs (:14) and
        loom/src/planning/guidance/exploration_contract_tests.rs (:66, :81) keep their
        assert! statements and may raise no event; TI-edit on
        loom/src/orchestrator/signals/format/sections_contract_tests.rs (the recorded
        length and SHA-256 of each Codex-bearing section follow the new Codex text). Paste
        this line into every reviewer
        prompt. After loom stage complete has run on the committed tree, file ONE
        loom stage dispute-integrity <stage-id> --event <id> ... --reason "<text>", copying
        every id loom stage review integrity <stage-id> lists; an event from a file outside
        this list is a defect to fix before filing.

        REVIEW-ROUND ROUTING (G3): the plan-writer's sentence on review rounds agrees with
        the review signal (v2_section_review.rs:66, "Send all findings of a round to ONE
        fix worker"): "Route a review round's fixes to ONE worker at the tier its hardest
        finding needs: `loom-software-developer` when every finding is mechanical, lint,
        doc or a single assertion; `loom-software-engineer` otherwise."

        The pre-commit hook runs cargo fmt, markdownlint on staged markdown and the
        maintainability ledger test; all are acceptance criteria.

        MEMORY: record mistakes, decisions and surprises with loom memory immediately,
        subagents too; a knowledge file the tree contradicts gets
        loom memory note "stale-knowledge: ...". NEVER loom knowledge writes in this stage;
        NEVER Claude Code auto-memory.
      files:
        - "loom-hooks/_spawn_policy.sh"
        - "loom-hooks/spawn-guard.sh"
        - "loom/tests/integration/hooks_spawn_guard_gate.rs"
        - "loom/tests/integration/hooks_spawn_guard_cases.rs"
        - "CLAUDE.md.template"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-plan-writer/SKILL.md"
        - "skills/loom-plan-writer/references/stage-sizing.md"
        - "skills/loom-plan-writer/references/parallelization.md"
        - "skills/loom-plan-writer/references/authoring-detail.md"
        - "skills/loom-plan-writer/references/codex-implementers.md"
        - "skills/loom-plan-writer/references/bookend-stages.md"
        - "skills/loom-plan-writer/references/plan-template.md"
        - "agents/loom-software-engineer.md"
        - "agents/loom-advisor.md"
        - "agents/loom-lead-engineer.md"
        - "loom/src/commands/knowledge/bootstrap/prompt.rs"
        - "loom/src/planning/guidance/text/common_brief.md"
        - "loom/src/planning/guidance/exploration_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
        - "loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/signals/format/codex_native.rs"
        - "loom/src/orchestrator/signals/format/codex.rs"
        - "loom/src/orchestrator/signals/format/sections_contract_tests.rs"
      wiring:
        - source: "loom-hooks/_spawn_policy.sh"
          pattern: "--effort medium for a terra boilerplate unit"
          literal: true
          description: "the guard's native-lane refusal, which a main agent reads instead of the skill, states the terra medium effort and the astra rule"
        - source: "loom-hooks/_spawn_policy.sh"
          pattern: "Explore)"
          literal: true
          description: "the built-in table has an Explore arm of its own (at base the only arm is `Explore | claude-code-guide)`, so this fails until the arm is split)"
        - source: "loom/src/commands/knowledge/bootstrap/prompt.rs"
          pattern: "`Explore` subagent per assignment with `model: sonnet`"
          literal: true
          description: "knowledge bootstrap keeps its behaviour-reading Explore spawns on sonnet once the omitted-model default is haiku"
      contracts:
        - id: explore-without-model-resolves-haiku
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "runs loom-hooks/spawn-guard.sh through a driver that clears the environment (env_clear, then PATH from the parent, HOME and the working directory set to two empty temporary directories) with a Task payload whose tool_input is subagent_type Explore and a prompt, no model; checks exit code 0, stdout parses as JSON, and hookSpecificOutput.updatedInput.model is haiku"
          rejects: "a guard whose built-in table still resolves Explore to sonnet while only the guidance text changed"
        - id: explore-sonnet-is-no-escalation
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "the same driver; first runs Explore with no model and checks updatedInput.model is haiku; then runs Explore with model sonnet; checks exit code 0, stdout parses as JSON, updatedInput.model is absent or sonnet, and additionalContext, when present, does not contain the word escalation"
          rejects: "a table change to haiku with the escalation comparison left as it was, so every behaviour-read spawn on sonnet is told it needs recorded evidence"
        - id: explore-opus-still-warns
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "the same driver; first runs Explore with no model and checks updatedInput.model is haiku; then runs Explore with model opus; checks exit code 0, stdout parses as JSON, and additionalContext contains LOOM_HOOK_WARN: and the word escalation"
          rejects: "an exemption that silences the escalation warning for every explicit model on Explore"
        - id: claude-code-guide-stays-sonnet
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "the same driver; runs Explore with no model and checks updatedInput.model is haiku; then runs subagent_type claude-code-guide with no model; checks exit code 0, stdout parses as JSON, and hookSpecificOutput.updatedInput.model is sonnet"
          rejects: "an edit to the shared case arm that moves claude-code-guide to haiku together with Explore"
        - id: engineer-frontmatter-runs-at-medium
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "reads agents/loom-software-engineer.md with include_str and takes the lines between the first two --- lines; checks one of them is exactly effort: medium and the model line is still model: sonnet"
          rejects: "a change that rewrites the Rule 7 table to say effort medium and leaves the agent file, which decides what the worker runs at, on effort: high"
        - id: worked-examples-carry-haiku-rows
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "reads skills/loom-plan-writer/references/parallelization.md and authoring-detail.md with include_str; a table is a line whose trimmed text starts with | and has a cell equal to Tier, followed by a separator line whose cells are dashes (indentation inside code fences is trimmed; a backtick-quoted `Worker | Role | Tier` inside a prose line is no table); for each table collects the cells of the Tier column down to the first line that does not start with |; checks parallelization.md holds at least one table and authoring-detail.md at least two, and that every table has at least one cell equal to haiku; reads references/stage-sizing.md, finds the line whose trimmed text starts with `Spawn ONE` inside the GOOD example, and checks that line contains loom-software-developer and not loom-software-engineer"
          rejects: "a rewrite that mentions haiku in the prose around the examples while every worked table still assigns its leaf rows to sonnet and codex only, or that adds one new haiku table and leaves the existing tables sonnet-only"
        - id: plan-writer-states-the-routing-rules
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "reads skills/loom-plan-writer/SKILL.md with include_str; checks it contains each of the bold leads Tier every row downward., Bundle within a tier, split across tiers. and A haiku brief settles four things., and the string gpt-6.2-astra; reads skills/loom-plan-writer/references/codex-implementers.md and checks it contains gpt-6.2-astra and the text `medium` for a terra unit (the phrase G3 adds to the Codex lane bullet; codex-implementers.md already says effort medium for opus, so a bare medium proves nothing)"
          rejects: "a rewrite that adds haiku rows to the worked examples but states none of the three allocation rules the planner reads before copying an example, or that leaves astra and the terra medium effort out of the plan-writer"
        - id: review-round-fixes-go-to-one-worker
          file: loom/tests/routing_guidance_contracts.rs
          scenario: "reads skills/loom-plan-writer/SKILL.md with include_str; checks it contains `Route a review round's fixes to ONE worker` and does not contain `behavioural and multi-file findings to ONE`"
          rejects: "a plan-writer that splits one review round's findings between a developer and an engineer fix worker, contradicting the review signal's one fix worker per round"
        - id: codex-signal-states-the-terra-and-astra-rules
          file: loom/src/orchestrator/signals/routing_signal_contract_tests.rs
          scenario: "format_codex_implementers_section(&Implementers::new(vec![Implementer::Codex]), &CodexLane::Native), whitespace collapsed with test_prose::collapse_whitespace; checks it contains --effort high, --effort medium and gpt-6.2-astra, and that after removing the sentence `Use --effort xhigh only for a unit the plan marks as algorithmically hard` (backticks as the section writes them) it contains no xhigh; then the same with Implementers::new(vec![Implementer::Codex, Implementer::Claude]); checks it contains astra"
          rejects: "a change that writes the terra medium effort and astra into Rule 7 and the plan-writer while the signal a stage's main agent reads still prescribes high for every unit and omits astra"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test software_developer_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test spawn_guard_model_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test token_optimization_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "bash -n loom-hooks/spawn-guard.sh && bash -n loom-hooks/_spawn_policy.sh"
        - "bash loom-hooks/tests/spawn-guard-records-effort.sh"
        - "bash loom-hooks/tests/spawn-guard-reviewer-brief.sh"
        - "web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/stage-sizing.md skills/loom-plan-writer/references/parallelization.md skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/codex-implementers.md skills/loom-plan-writer/references/bookend-stages.md skills/loom-plan-writer/references/plan-template.md agents/loom-software-engineer.md agents/loom-advisor.md agents/loom-lead-engineer.md"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::bootstrap"
          timeout_secs: 1200

    - id: integration-verify
      name: "Integration Verification"
      summary: "Runs the full suite on the merged tree, probes and reviews the new merge path and the model resolvers, and confirms the built binary reports the new defaults and sends an Explore spawn to haiku."
      stage_type: integration-verify
      skills: ["loom-rust"]
      working_dir: "."
      dependencies: ["routing-runtime", "routing-guidance"]
      description: |
        Final verification after both stages. Verify FUNCTIONAL INTEGRATION as well as
        passing tests. NEVER Claude Code auto-memory.
        CONTEXT: read the plan's Overview, Decisions and stage sections by line range
        (doc/plans/), loom memory show --all, doc/loom/knowledge/INDEX.md and only the
        relevant sections.
        LOGIC PROBE: before loom check and the reviewers, one logic prober over the plan's
        changed files in logic-risk areas (review-loop step 0): loom/src/git/merge,
        loom/src/orchestrator/core/merge_handler and the launch model resolution. Its
        ## Probe Report goes into exactly one first-round reviewer brief, the reviewer
        covering those files. INVARIANTS: merge_tree_resolving_index returns a conflict
        unchanged unless its path list is exactly the knowledge INDEX.md (a nested or root
        INDEX.md is another path); the resolved tree differs from the conflict tree in that
        one path only; the INDEX.md blob equals generate_index over the knowledge files of
        the same tree, read from raw blobs with no attribute filter, byte for byte; INDEX.md
        is replaced only when target and branch both hold it as a regular file of the same
        mode, so a symlink, a mode change or a deletion on either side returns the
        conflict; the knowledge root comes from the two merged revisions (one
        <r>/loom/knowledge tree in each, the same in both), never from the checkout or
        config; nothing writes the operator's checkout, its index or a ref; every failure
        while resolving returns the original conflict, never Err; a merge landed this way
        passes every gate a clean merge passes and starts no resolver session; a second
        merge attempt never runs below opus at high, whether the daemon or a daemonless
        stage completion launched the first, and a failed launch gives its attempt back; a
        dispute carrying any event other than an assertion edit never uses the
        adjudication_edit slot; the model recorded with a verdict is the model its judge
        session was launched on (the configured slot model only when no judge session
        recorded one).
        BUILD & TEST (zero tolerance, fix ALL warnings and errors): run
        loom check integration-verify once (every acceptance command below: full suite,
        doctests, clippy as errors, rustdoc, format, the web check and the hook suite).
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: (1) the index-only merge
        (loom/src/git/merge/index_conflict.rs and its two switched callers,
        merge_and_advance and Orchestrator::clean_merge_settled; resolver_conflicting_files
        and Committer::merge_of stay on merge_tree): every path by which a conflicted tree
        could be reported clean, temp-index and temp-dir handling, the knowledge root taken
        from the two revisions (two roots in one, different roots in each, an unrelated
        root in the checkout), raw-blob materialisation (no attribute filter), a
        modify/delete conflict or a mode change on INDEX.md, signing and the landing gates;
        (2) the key plumbing (loom/src/user_config including workspace.rs, the
        config_sections resolvers, loom/src/orchestrator/terminal/launch,
        loom/src/orchestrator/adjudication, loom/src/commands/hook/reviewer_model.rs,
        loom/src/commands/stage/merge_resolver.rs and resolver_attempts.rs): per-key
        fall-through at both tiers, a project [models] section using each new key still
        parses, the verdict records the model the judge session was launched on, both
        resolver launch paths reserve and give back an attempt, the reported
        standard_code_reviewer_model equals what the reviewer hook runs, the reviewer hook
        never fails on a missing stage file, no reader of [adjudication] model remains;
        (3) the spawn
        guard (loom-hooks/_spawn_policy.sh, loom-hooks/spawn-guard.sh): Bash 3.2
        compatibility, the scope of the Explore exemption, a definition file still winning
        over the table; (4) the guidance text and test coverage: the routing table in
        doc/plans/briefs/model-routing/routing-guidance/common.md against
        CLAUDE.md.template Rule 7, the orchestration skill (Session start, Rule 7, BLOCK_B
        byte equality), the plan-writer skill and references, the README and the agent
        files, with one finding per place two texts disagree; writing style per
        CLAUDE.md.template Rule 19; byte ceilings unchanged; every changed pinned literal
        still asserts a default this plan names. Fix every finding with an engineer agent;
        every finding is fixed or disputed, never deferred.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each
        one implemented with loom memory resolve <id> --outcome implemented --reason
        <what changed>.
        FUNCTIONAL: with the binary the full-suite criterion built (the installed loom on
        PATH has the old defaults, so this is the one use of ./loom/target/debug/loom, an
        exception to CLAUDE.md Rule 11 the plan makes here and nowhere else), run, from a
        fresh empty directory so no project config is found,
        env -u LOOM_STAGE_ID -u LOOM_SESSION_ID -u LOOM_WORK_DIR LOOM_HOME="$(mktemp -d)"
        <repo>/loom/target/debug/loom config --list (never bare `loom config`, which may
        open an editor; the user tier comes from LOOM_HOME, not HOME, and the project tier
        from the working directory) and confirm the seven new models.* keys are listed with
        their defaults and that models.integration_verify_model reads sonnet and
        models.integration_verify_effort reads high. The executable check of the same
        report, including the inherited standard reviewer key, is the
        config-list-reports-routing-defaults contract, which the full suite runs; it is not
        replaceable by registry unit tests. Then pipe
        {"tool_name":"Task","tool_input":{"subagent_type":"Explore","prompt":"x"}} into
        env -i PATH="$PATH" HOME="$(mktemp -d)" bash loom-hooks/spawn-guard.sh and confirm
        updatedInput.model is haiku. Run rg -n 'resolve_model\(|get\("adjudication"\)' loom/src
        (the old reader is `value.get("adjudication").and_then(|a| a.get("model"))` in
        resolve_model) and confirm it lists nothing. Run
        rg -n 'effort: high' CLAUDE.md.template skills agents and confirm every remaining
        line is one this plan keeps (the developer and prober frontmatter, the concurrency
        clause for Explore, opus respawns, Codex).
        Record discoveries to loom memory for knowledge-distill, including any knowledge
        file the tree contradicts: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check && node_modules/.bin/vitest run"
          timeout_secs: 1800
        - command: "cd web && bun run build && test -z \"$(git status --short --untracked-files=all dist)\""
          timeout_secs: 1200
          description: "the committed web/dist is what the merged sources build (the CI bundle check)"
        - command: "LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 1800

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Rewrites the knowledge sections on model and effort defaults, adjudication, merge and exploration to match the new routing, and records what the plan learned."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads
        narrow.
        START with loom memory pending --group; read the plan's Overview, Decisions and
        stage sections by line range, and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge: memory in place with loom knowledge
        replace-section <file> "<heading>" "<body>", never with loom knowledge update.
        KNOWN STALE SECTIONS to rewrite to current truth (no "was", no change log):
        - conventions/model-and-effort-config.md: "[pressure] Keys and Defaults" (both
          efforts high); "[models] Keys and Defaults" (every stage type on sonnet; efforts
          medium except integration-verify high; reviewer effort medium; contract writer
          sonnet/medium; the seven new keys, the two adjudication slots and which disputes
          use the edit slot, merge escalation on a later attempt, the standard-stage
          reviewer key and its fall-through; drop the sentence that merge and adjudication
          are not configurable); "Resolution Code" (the routing resolvers); "Plan Doctrine"
          (the engineer's frontmatter effort and what callers pass); "[plan] Keys and
          Defaults" (overview haiku, plan authoring effort medium); "Exploration Is
          Delegated to Haiku or Sonnet" (effort medium, omitted model resolves to haiku).
        - conventions/dispute-and-adjudication.md: the paragraph naming resolve_model and
          the opus default.
        - patterns/subagent-hierarchy.md: the per-type efforts, the Explore tier lines and
          the Model Playbook section.
        - entry-points/remote-control.md: the sentence that a merge resolver spawns at
          opus / xhigh through stage.effective_model().
        - architecture/planning-document-model.md: the Explore effort line.
        - architecture/merge-flow.md and patterns/merge-and-recovery.md: an index-only
          conflict lands through merge_tree_resolving_index (switched in merge_and_advance
          and clean_merge_settled; resolver_conflicting_files and Committer::merge_of stay
          on merge_tree) with no resolver session; the knowledge root is read from the two
          merged revisions, never the checkout; the resolver's index step remains for
          every other conflict; both resolver launch paths (daemon and daemonless stage
          completion) reserve an attempt through ReservedAttempt, so the merge slot
          escalates on any retry. merge-flow.md:65-66 already says runner.rs holds a timeout
          table; keep that.
        - conventions/dispute-and-adjudication.md also gains: a judge session carries its
          slot (from the typed request) and launch model, and the verdict records that
          model.
        - conventions/model-and-effort-config.md "Codex Implementers Run at Effort High and
          Never Fix": a Codex unit starts at `--effort high`, and the stage signal's Codex
          section, the guard's native-lane refusal, Rule 7 and the plan-writer all allow
          `--effort medium` for a terra boilerplate unit and name gpt-6.2-astra as
          request-only.
        - the `_spawn_policy.sh:27` warning text and
          loom/src/orchestrator/signals/v2_section_review.rs:54 name only
          models.code_reviewer_model; the first-round reviewer of a standard stage now
          reads models.standard_code_reviewer_model first. Record this as a concern (the
          signal text is pinned by v2_section_tests.rs:197).
        - any line rg -n 'xhigh|effort high|effort: high|opus' doc/loom/knowledge
          --glob '!mistakes*' finds that the new defaults make false.
        NEW ENTRIES: a patterns or conventions entry on tiering worker rows downward and
        the four-item haiku brief, with the audit's three haiku failure modes as the
        reason; a concerns entry listing what stays unmeasured (no turn has run at effort
        low; sonnet at medium has thin evidence for behaviour reads; the seven-day usage
        check in the plan's Operator follow-ups is owed), the report's rejected options
        (a Codex pass in integration-verify, a plan-verify tier lint), and that a verdict
        recorded by hand without a judge session stores the model configured for the
        dispute's slot at record time (every judged verdict stores the launched model).
        Then curate mistakes, patterns, decisions and conventions via loom knowledge
        update. TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1
        file; larger ones go to loom knowledge update <category>/<slug> with a 2-4 line
        tier-1 summary and link.
        README: the routing-runtime stage rewrote the configuration and Model Allocation
        sections; change the README here only where a memory shows it is still wrong.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its
        topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome
        promoted|merged|discarded|deferred right after the write that used it; finish with
        loom memory pending --strict and resolve whatever it lists.
        LAST, if this stage removed structural issues, ratchet the baseline:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-09: Claude opus, Codex gpt-6.2-astra; 1 round, review addressed

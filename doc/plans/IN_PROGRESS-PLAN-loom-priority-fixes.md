# Plan: Loom Priority Fixes

Implements: none

## Overview

This plan fixes fifteen live defects of loom, each self-contained: every stage leaves loom fully usable when it merges and needs nothing from any stage outside this plan. The fifteen items were carved from the larger plan `doc/plans/PLAN-unhobbling-loom.md` (48 stages), which acts on `doc/PROPOSAL-agy-2026-12-12-unhobbling-report.md` as revised by `doc/PROPOSAL-agy-2026-12-12-unhobbling-report-addendum.md`. Each stage reuses the larger plan's validated design for its item and narrows it to what the item needs; where the larger design relied on a symbol, command spelling or file another larger-plan stage introduces, the stage is rewritten against the tree at the starting revision.

The plan has 18 stages: 16 implementation stages (item 6 is two stages, `subagent-handback` and `subagent-handback-consumers`), then `integration-verify` and `knowledge-distill`. It has no knowledge-bootstrap stage: `doc/loom/knowledge/` already holds curated tier-1 and tier-2 content about this repository, and `loom knowledge sync` runs clean, so a bootstrap would have nothing to write.

Three rules shape the graph:

- **Per-file order.** Any two stages that edit one path are ordered, or the edit moves to a stage that is already ordered with the other writer. Moves are preferred where an edge would lengthen the critical path (see Decisions).
- **One README writer.** Twelve stages change README sentences. They leave `README.md` unedited, name each sentence in their design and briefs, and `knowledge-distill` applies them all against the merged tree. The alternative, twelve stages ordered on one file, would serialise most of the plan.
- **Measured size caps.** Two tests cap `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md` (`loom/src/orchestrator/signals/tests_size.rs` and `delegation_doctrine_contract_tests.rs`). A stage that grows a capped file sets both of its caps to the file's measured size in the same stage, in dependency order.

Each stage section below is the stage's full design; the same text is in `doc/plans/briefs/loom-priority-fixes/<stage-id>/stage.md`, beside one brief per worker. The YAML description is authoritative where they differ.

The plan runs on the loom binary and the agent, skill and hook assets installed when it starts. Stage sessions use today's command spellings: `loom memory note`, `loom memory decision`, `loom stage dispute-criteria`, `loom stage dispute-findings`, `loom stage dispute-contract`, `loom stage dispute-integrity`.

The critical path is seven stages long: `approve-and-reachable-dispute`, `retry-bounds`, `minor-findings-and-check-timing`, `dead-hooks-removal`, `host-git-routing`, `integration-verify`, `knowledge-distill`.

## Goals

- Close the live read bypasses of the credential guard, the in-process commit backdoor and the Target Guard's knowledge carve-out.
- Close the outer walls a session can walk through today: bypass-permissions mode, unrestricted web tools, and knowledge writes from standard and integration-verify stages.
- Make operator approval release every budget that parked a stage, and route a failing `reachable` entry end to end.
- Bound every unattended loop: eight failed completion runs, four full-change review rounds with a finding open, six agent-filed disputes, and an idle bound on foreground Claude, Codex and planner pressure steps.
- Stop false hangs and false blocks: a handed-back subagent is finished, a minor finding is a suggestion, a guard that cannot parse a command refuses it only when it could reach one of its blocks, a harmless tmux warning no longer fails a stage, and an operator's own hooks warn rather than refuse.
- Correct the signals the agents read, the stub and assertion checks that misjudge finished files, the pass cache that drops test names, and the skill reference reads a worktree refuses.
- Pin every host-side git call to its repository, delete hooks and commands whose output no model ever sees, and keep the skill-trigger hook with its ordering defect fixed.

## The fifteen items

| # | Item | Stage | What it fixes | What it leaves to the larger plan |
| --- | --- | --- | --- | --- |
| 1 | Credential guard reads | `credential-guard-reads` | Bug #1 a, b, c in `loom-hooks/credential-guard.sh`: a single-slash `denyRead` entry also matches as an absolute path; a path-less `Grep`/`Glob` is judged from the payload `cwd`; relative secret globs above the state root block | The Rust file-tool guard (`loom hook pre-file-tool`), `allowRead` semantics, the repo-relative typo warning, the terminal-history relocation (`file-tool-guard-port`, `terminal-history-relocation`) |
| 2 | Commit path and Target Guard | `commit-path-and-target-guard` | `loom stage commit` refuses a session without scratch and needs the operator's user token in process; the knowledge carve-out is deleted, any unattested gap holds, control paths are judged on the net endpoint diff | The operation-state refusal and `MERGE_HEAD` attribution, the relay call nonce, the object and ref quarantine (`git-hardening`, `relay-call-nonce`, `git-object-ref-quarantine`) |
| 3 | Outer-wall closures | `outer-wall-closures` | Bypass-permissions disabled in every generated session; `WebFetch` and `WebSearch` denied unless the plan opts in per host inside its network grant; knowledge writes only from knowledge stages and merge resolvers, and completion rejects a knowledge diff (bug #5) | Package-cache isolation, the file-tool guard that would close unlisted `WebFetch` hosts (`package-cache-isolation`, `file-tool-guard-port`) |
| 4 | Approve and reachable dispute | `approve-and-reachable-dispute` | `human-review --approve` releases every dispute budget and the amendment cap through baselines, refuses while a native worker is admitted and cancels the host job; a failing `reachable` entry gets a label, a block route, a dispute field, an adjudicator briefing and a verdict (bug #6) | Cargo package names as graph evidence (Fix 1), the narrowing integration-verify rule, the `loom stage dispute` grammar, the operator amend line for gap-labelled failures |
| 5 | Retry bounds | `retry-bounds` | Caps of 8 failed runs, 4 counted review rounds, 6 agent-filed disputes; full rejection diagnostics; the held flag; a truthful freeze give-up marker; the per-tick retry fix | Nothing of its source design; its README sentences go to `knowledge-distill` |
| 6 | Subagent handback | `subagent-handback`, `subagent-handback-consumers` | A recorded `SubagentHandback` ends the watch with success and counts as returned for `loom check`, the verdict wait and the stall kill; a growing subagent holds the kill; a handed-back reviewer's round is harvested; the waiting doctrine names foreground parallel `Agent` calls | The agent-role renames and the spawn guard (`agent-roles-and-spawn-guard`) |
| 7 | Signal defects | `signal-defects` | Bugs #2, #4, #9: budget copy from the real constants, the merge-signal contradictions, one memory section and no memory nag for knowledge stages, the feedback file cleared at freeze | Prefix stripping and box removal (`signal-defects-and-prefix`, `signal-prefix-cuts`) |
| 8 | Foreground timeout | `foreground-timeout` | Bug #13: an idle bound in `claude::run_foreground` (covers `loom pressure` and `loom knowledge bootstrap`), the Codex runner bound, the planner pressure wait; config key `pressure.step_timeout_secs` | The single-pass default, `--cross-model`, the `/address` effort default, the dry-run step-bound line (`pressure-bounds`) |
| 9 | Brittle checks | `brittle-checks` | A shared lexer for the stub check and the assertion-statement scanner: stub words in literals no longer fail a file, comments and string forms no longer derail statements, a commented-out assertion is caught | Nothing of its source design |
| 10 | Small live bugs | `small-live-bugs` | Bug #15 (`judge_cached` keeps passed test names), bug #14 (skill `references/**` readable in a worktree), bug #3 (`/pressure` text on contracts) | The cargo-nextest kept-pass work and the rest of the doctrine alignment (`kept-pass-nextest`, `doctrine-prose-alignment`) |
| 11 | Bash guard parse interest | `bash-guard-parse-interest` | Bug #7: per-guard parse interest in `hooks/guard/entry.rs`, raised splice limits, `=~` tracking, lexer refusals of valid Bash | The single `loom hook pre-bash` dispatcher, the registration change, the isolation relaxations, the verdict algebra (`guard-dispatch-and-relaxations`) |
| 12 | Host git routing | `host-git-routing` | Every host-side git call pinned to its repository identity; runner defaults neutralise config-driven programs; a source-scan guard | A landing gate on `.gitattributes`, the directory-level ref and object deny (`git-object-ref-quarantine`) |
| 13 | tmux and hook preflight | `tmux-and-hook-preflight` | tmux spawn judged by exit code plus `has-session`; operator hooks warn when unverifiable, except a resolver that would run from a session-writable directory; the dry run names the bind setting | The capsule extensions of `capsule-extensions-and-hook-cwd`, the rest of `preflight-and-tmux`, frontmatter hook scanning |
| 14 | Minor findings and check timing | `minor-findings-and-check-timing` | A finding marked exactly `minor` becomes a `[minor]` suggestion at parse time; the fail-open round reads fail closed; the integration-verify rule ignores suggestions | The writer-guard relaxation of selections, optional contracts, optional integration-verify, `carries_integration`, the completion review sweep (`review-policy`) |
| 15 | Invisible and dead hooks removed; the keyword-trigger hook made cheap and precise | `dead-hooks-removal` | Deletes `commit-guard.sh` (its one real check moves to `loom hook idle-stop`), `learning-validator.sh`, the two invisible notices, the dead `apply_patch` post hook and `loom context`; `skill-trigger.sh` (kept, owner decision) runs no subprocess on a prompt with no match and a failed ledger lookup no longer suppresses the suggestion (bug #10); a single word never qualifies a skill by itself; 193 everyday single-word triggers leave 52 skills; the hint is one line per skill with the installed path | The read-gate removal, guard relaxations, the rest of the CLI consolidation (`hook-subtractions`, `cli-consolidation`); the skill repairs, splits and delivery (`skill-repairs-and-adapter-pointers`, `skill-split-and-edit`, `skill-delivery`) |

## Lanes

Codex first (operator rule): `codex astra` (gpt-6.2-astra, `--effort xhigh`, every unit marked algorithmically hard and budgeted at twice a sol unit) for security-sensitive code, parsers, state machines and anything a wrong design gets past its tests; `codex sol` (gpt-6.2-sol) for substantial specified units; `codex terra` (gpt-6.1-terra) for mechanical work. A Claude `loom-software-engineer` row exists only where Codex cannot do the piece; its reason is in the table. Every fix round of Codex code goes to a fresh `loom-software-engineer`. Verification is Claude opus: one `loom-code-reviewer` round (more until no finding is open) and one `loom-logic-prober` per stage (every stage carries an `INVARIANTS:` line), and the integration-verify stage.

| Stage | Astra units | Sol units | Terra units | Claude rows (why not Codex) | Opus verification |
| --- | --- | --- | --- | --- | --- |
| `approve-and-reachable-dispute` | 3 (`budget-ledger`, `approve-flow`, `cap-charge`) | 3 (`reachable-adjudication`, `gaps-verify`, `gaps-routes`) | 2 (`foundation`, `text-and-doctrine`) | `approve-fixtures`: Codex runs no fixture-backed tests, so the stage store, plan lock, host job and native-worker fixtures converge here; `route-fixtures`: host-job kept fixture, git-backed integration-verify fixture, block-guard session fixture | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `bash-guard-parse-interest` | 1 (`lexer-conditional`) | 2 (`lexer-limits`, `parse-interest`) | 0 | `pinned-tests`: fixture-backed tests that Codex cannot run, two shell scripts, and iteration on failures in the codex rows' output | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `brittle-checks` | 2 (`lexer-engine`, `statement-scanner`) | 3 (`lexer-tests`, `statement-tests`, `stub-check`) | 1 (`doctrine-sync`) | none | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `commit-path-and-target-guard` | 2 (`guard-core`, `commit-gate`) | 0 | 1 (`docs-sync`) | `converge`: fixture-backed test convergence; Codex runs no fixture tests, and a failing test in codex code goes to a Claude fixer | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `credential-guard-reads` | 1 (`guard-core`) | 0 | 0 | `converge`: a shell hook proved by running its loom-hooks/tests/\*.sh scripts and iterating on Bash 3.2 and BSD tools, which Codex does not do, and a failing test in Codex code goes to a Claude fixer | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `dead-hooks-removal` | 0 | 1 (`idle-stop-writer`) | 6 (`registry-core`, `context-removal`, `trigger-purge-1`, `trigger-purge-2`, `trigger-purge-3`, `trigger-purge-4`) | `shell-hooks`: the proof is running the hook scripts under Bash 3.2 rules and iterating, which Codex cannot do; `pin-convergence`: counts and fixtures converge only by running the scoped unit tests; also fixes whatever the Codex rows left red in its files; starts after the phase 1 rows return; `pin-convergence-integration`: integration tests that install into isolated HOME directories and run the hook converge only by running them; starts after the phase 1 rows return, in parallel with pin-convergence | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `foreground-timeout` | 2 (`foreground-bound`, `codex-runner-bound`) | 2 (`idle-clock`, `planner-wait`) | 2 (`config-key`, `docs`) | `web-fixture`: the cargo fixture regeneration and vitest are fixture-backed runs Codex does not do; every command is given | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `host-git-routing` | 4 (`pin-routing`, `runner-routing`, `runner-stream`, `runner-defaults`) | 1 (`user-git-callers`) | 1 (`unrouted-callers`) | `converge`: fixture-backed test convergence; Codex runs no fixture tests; starts after rows 1-6 return | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `minor-findings-and-check-timing` | 2 (`minor-demotion`, `fail-closed-reads`) | 0 | 1 (`signal-and-doctrine`) | `harvest-and-cap-tests`: converges on git-worktree and transcript fixtures that a Codex unit cannot run | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `outer-wall-closures` | 5 (`web-grammar`, `web-opt-in`, `knowledge-access`, `knowledge-emitters`, `completion-rejection`) | 0 | 2 (`knowledge-hint`, `doctrine`) | `converge`: fixture-backed test convergence; Codex runs no fixture tests | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `retry-bounds` | 7 (`f1b-review-churn`, `f2s-retry-state`, `w5-freeze-give-up`, `w6a-dispute-cap`, `f2c-charge-sites`, `w1a-monitor-detection`, `w1b-park`) | 2 (`f3-excerpt-fingerprint`, `w3-diagnostics-pending`) | 3 (`m0-mechanical-foundation`, `d1-doctrine-budgets`, `w6b-releases-and-lines`) | `c1-apply-freeze-tests`: job-directory and tick-driven fixtures that codex cannot run; iterates on failing tests; `c2-monitor-park-wait-tests`: stage, round and job-directory fixtures; tick-driven scan; `c3-dispute-release-tests`: daemon dispute fixtures and the approve, reset and retry fixtures | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `signal-defects` | 0 | 1 (`w5-memory`) | 3 (`w2-budget-copy`, `w3-merge-rules`, `w4-feedback`) | `w1-baseline`: off Codex because it runs fixture-backed tests and converges failing pins | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `small-live-bugs` | 0 | 1 (`cache-names`) | 1 (`pressure-text`) | `skill-files`: a shell hook whose proof is running and iterating its test scripts, which Codex cannot do | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `subagent-handback` | 0 | 1 (`recognizer`) | 1 (`unit-tests`) | none | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `subagent-handback-consumers` | 1 (`liveness-and-holdoff`) | 1 (`gates-and-sweep`) | 2 (`budget-copy`, `doctrine-sync`) | `start-hook`: off Codex because the proof is running the hook test under Bash 3.2 rules, which Codex cannot do; `liveness-tests`: off Codex because the tests are fixture-backed and converge by running; starts after liveness-and-holdoff; `gate-tests`: off Codex because it runs fixture-backed tests and re-records a digest from a failing run; starts after gates-and-sweep and budget-copy | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |
| `tmux-and-hook-preflight` | 1 (`preflight-core`) | 1 (`tmux-spawn`) | 1 (`dry-run-bind`) | `preflight-tests`: fixture-backed tests that Codex does not run, and every fix to code Codex wrote; starts after the three Codex rows return | `loom-code-reviewer` round(s) and `loom-logic-prober`, opus |

Totals: 31 astra units, 19 sol units, 27 terra units, 21 Claude implementer rows.

## Decisions and residuals for the operator

Decisions the assembly made:

| # | Decision | Why |
| --- | --- | --- |
| 1 | `README.md` has one writer, `knowledge-distill`; every other stage names its README sentences and leaves the file | Twelve stages change README sentences; ordering them would serialise most of the plan. The README criteria of those stages moved to `knowledge-distill`, which checks each sentence against the merged tree |
| 2 | `retry-bounds` applies two plan-writer sentences of `approve-and-reachable-dispute` (`reachable` in the `--field` list and the `[reachable n]` label in `skills/loom-plan-writer/SKILL.md`; the zero-test guard row in `v2-contracts.md`) | `retry-bounds` runs after that stage and edits both files; leaving them in `approve-and-reachable-dispute` would need an edge to `outer-wall-closures` or `brittle-checks` that lengthens the critical path |
| 3 | The waiting doctrine of `subagent-handback` (template bullet, the orchestration skill's "Checking on subagents" block, three skill references, their pins) is written by `subagent-handback-consumers` | The consumers stage already follows every other writer of the two capped files (`dead-hooks-removal`, `retry-bounds`, `minor-findings-and-check-timing`); keeping the doctrine in `subagent-handback` would need an edge to `minor-findings-and-check-timing` costing about 55 minutes on the critical path |
| 4 | Size caps follow the measured-size rule | `retry-bounds` sets `ORCHESTRATION_SKILL_MAX_BYTES` and `ORCHESTRATION_SKILL_CAP` (25,600 at the base) to the skill's measured size (about 26,000). `minor-findings-and-check-timing` keeps the skill at that size. No other stage edits the template. `subagent-handback-consumers` sets all four constants (template about 21,062; skill about 26,214). Approving this plan approves these raises |
| 5 | `credential-guard-reads` runs one `codex astra` unit for the hook and the new script cases and one `loom-software-engineer` row that runs the scripts and converges failures | Codex-first lane rule; the shell-test iteration stays with Claude |
| 6 | The stale comment in `credential-guard.sh` naming `learning-validator.sh` is reworded by `credential-guard-reads` to name only the hooks that stay | The two stages are unordered; the wording is true before and after `dead-hooks-removal` |
| 7 | `loom-hooks/tests/run-all.sh` is not an acceptance criterion; `integration-verify` runs it in its session, and its criterion runs the focused hook scripts the confined runner can run | The confined criteria runner cannot exec `/bin/ps`, which the tests that walk process ancestry need, and a bare `mktemp -d` ignores `TMPDIR` on macOS |
| 8 | Edges added for shared files: `retry-bounds` after `signal-defects`, `outer-wall-closures` and `brittle-checks`; `small-live-bugs` after `dead-hooks-removal` and `outer-wall-closures` | Each pair edits one path, except the second `small-live-bugs` edge: the skill-file guard relaxation follows the outer walls, and that edge is already implied through `dead-hooks-removal`, `minor-findings-and-check-timing` and `retry-bounds`. None of these edges lengthens the critical path on the stage estimates |
| 9 | The skills mechanism stays whole (owner decision): every skill, the `loom-skills` loader, the catalog root, `skill-trigger.sh` with its index, `loom skill-index`, `loom hook project-types` and the capsule's Python wrapping stay; `dead-hooks-removal` applies Option B of report 5.5 to the trigger instead of deleting it | The owner wants the keyword suggestions; the defect that cost every prompt a subprocess and could drop a suggestion is fixed with a hook test that fails at the base |

Residuals the operator accepts with this plan (each stage records them as `loom memory decision` entries):

- **`commit-path-and-target-guard`.** Without the object and ref quarantine, `refs/` and `objects/` under the main checkout's git directory stay session-writable: a session can move `refs/heads/<target>` by a file write or a hook-disabled `git update-ref` (the Target Guard then holds the unattested gap on its next tick), move a sibling `loom/<other>` branch before that stage verifies, or plant objects. Without the operation-state refusal a session can plant `MERGE_HEAD`, `rebase-merge`, `CHERRY_PICK_HEAD` or `index.lock` for the Committer to commit over. Without the relay call nonce a subagent of the main session can republish a control ticket inside the main call's window. With attestation off (a tracked `core.hooksPath`, husky and similar) a crafted fast-forward with no control path passes. An attested operator touch-and-revert of a control path is clear by design. A same-uid unconfined process that reads `user.token` passes the operator proof. Other in-process `Operator` commands (`loom stage complete`) are not gated here.
- **Knowledge commits held when attestation fails.** With the carve-out deleted, a knowledge commit whose attestation append fails (the warning in `attest_knowledge_commit`) holds the target until `loom target accept`; before, it passed because it touched only knowledge paths. The case needs the ledger unwritable by the daemon, which is what the hold exists for.
- **`outer-wall-closures`.** With at least one `WebFetch(domain:<host>)` opt-in, unlisted `WebFetch` hosts fall to the stage's permission mode (no hook guards `WebFetch`); a stage that wants none leaves `web_tools` empty. The knowledge deny binds Claude Code capsules; a native Codex worker can write the directory and the completion rejection is the barrier there. `loom knowledge sync`, `annotate` and `bootstrap` in a read-only session fail with the bare OS error. Reads of the knowledge directory stay open. Three agent front matters still list the web tools (the capsule deny outranks them).
- **`host-git-routing`.** Filter, merge and diff drivers the operator configured globally fire on content a session wrote when a `.gitattributes` the session lands selects them (revisit when a merge gate holds attribute files). On Linux the single-file deny detaches when host git renames `config`, `packed-refs`, `HEAD` or `index`. The operator's own git in a tampered checkout is not covered; nothing treats a signed commit as authentic.
- **`foreground-timeout`.** The bound counts only time without progress: a step that keeps showing progress (transcript growth, output) but never finishes is not stopped, a session waiting on a person is never stopped, and a terminal session loom cannot observe is never stopped. The default is 1800 s; `pressure.step_timeout_secs` changes it and refuses zero.
- **`dead-hooks-removal`.** `skill-trigger.sh` stays registered for Claude and Codex. Phrases keep weight 2, so five of the proposal's twelve sample prompts (5.5) still produce a one-line hint: `exponential backoff`, `clean up` and `unused imports` are phrases, `git rebase` is two domain words, and `structured logging` and `state machine` are true hits. A prompt with a keyword hit still spawns `python3` and `loom hook project-types`.
- **`credential-guard-reads`.** A `Glob` pattern that hides `terminal-history` behind a wildcard in a directory component (`**/terminal-h*/*`) is not parsed; only the root rules cover it (revisit with a glob matcher that models dotfile and `**` semantics). The path-swap race between the check and the tool's read stays as recorded.

Open decisions with the stage authors' recommendations:

- `approve-and-reachable-dispute`: Cargo package names as graph evidence (Fix 1) — recommended as a later separate stage.
- `minor-findings-and-check-timing`: selections (`--criterion`, `--contracts`) stay refused while a worker is out, as at the base — recommended to revisit with the larger plan's single writer guard.
- `tmux-and-hook-preflight`: refusing a relative or empty `PATH` entry for hook resolvers — recommended for the larger plan.

## Relation to the larger plan

This plan runs first. `doc/plans/PLAN-unhobbling-loom.md` has 48 stages; its header section "Work carried out first by PLAN-loom-priority-fixes" maps each stage of this plan to the larger-plan stages it came from, and `doc/plans/briefs/unhobbling-loom/PRIOR-WORK.md` states, per affected larger-plan stage, what this plan already delivers, what it did differently and what remains. After this plan merges, and before `loom init` on the larger plan, the affected larger-plan stages are re-scoped against the merged tree and `loom plan verify --strict --dry-run` is run on it again.

| Stage here | Larger-plan source stage(s) |
| --- | --- |
| `credential-guard-reads` | `file-tool-guard-port` |
| `commit-path-and-target-guard` | `git-hardening` |
| `outer-wall-closures` | `outer-wall-closures` |
| `approve-and-reachable-dispute` | `approve-and-reachable-dispute` |
| `retry-bounds` | `retry-bounds` |
| `subagent-handback` | `subagent-handback` |
| `subagent-handback-consumers` | `subagent-handback-consumers` |
| `signal-defects` | `signal-defects-and-prefix` |
| `foreground-timeout` | `pressure-bounds` |
| `brittle-checks` | `brittle-checks` |
| `small-live-bugs` | `kept-pass-nextest`, `file-tool-guard-port`, `doctrine-prose-alignment` |
| `bash-guard-parse-interest` | `guard-dispatch-and-relaxations` |
| `host-git-routing` | `host-git-routing` |
| `tmux-and-hook-preflight` | `preflight-and-tmux`, `capsule-extensions-and-hook-cwd` (hook preflight only) |
| `minor-findings-and-check-timing` | `review-policy` |
| `dead-hooks-removal` | `hook-subtractions`, `cli-consolidation` (`loom context` only) |

## Stage graph

```mermaid
flowchart TD
  approve-and-reachable-dispute
  signal-defects
  outer-wall-closures
  brittle-checks
  tmux-and-hook-preflight
  commit-path-and-target-guard
  credential-guard-reads
  foreground-timeout
  bash-guard-parse-interest
  approve-and-reachable-dispute --> retry-bounds
  signal-defects --> retry-bounds
  outer-wall-closures --> retry-bounds
  brittle-checks --> retry-bounds
  retry-bounds --> minor-findings-and-check-timing
  signal-defects --> subagent-handback
  tmux-and-hook-preflight --> dead-hooks-removal
  brittle-checks --> dead-hooks-removal
  minor-findings-and-check-timing --> dead-hooks-removal
  commit-path-and-target-guard --> host-git-routing
  dead-hooks-removal --> host-git-routing
  dead-hooks-removal --> small-live-bugs
  outer-wall-closures --> small-live-bugs
  subagent-handback --> subagent-handback-consumers
  minor-findings-and-check-timing --> subagent-handback-consumers
  signal-defects --> subagent-handback-consumers
  retry-bounds --> subagent-handback-consumers
  integration-verify --> knowledge-distill
  subagent-handback-consumers --> integration-verify
  host-git-routing --> integration-verify
  small-live-bugs --> integration-verify
  credential-guard-reads --> integration-verify
  foreground-timeout --> integration-verify
  bash-guard-parse-interest --> integration-verify
```

Every implementation stage is a dependency of `integration-verify`; the diagram draws only the edges from stages no other stage depends on.

## Stages

### Stage: approve-and-reachable-dispute — Approve releases every parking budget; a dispute route for `reachable`

Necessity: Q1 merge-order — `retry-bounds` extends the release function this stage creates (`loom/src/commands/stage/human_review_budgets.rs`) and reads the baseline type this stage adds (`loom/src/models/stage/dispute_budgets.rs`); it must merge after this stage.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 2 item 6a (Bug #6 (a)); 7.4 reset audit | `human-review --approve` leaves `dispute_count`, `finding_disputes`, `contract_disputes`, `integrity_disputes`, `impact_disputes` spent; `freeze_refusal_disputes` is released only with contracts; the amendment cap is not released; unlike `loom stage retry` (`skip_retry.rs` `retry_in`, `persist_retry_delta`) approve takes no admission lock, never calls `ensure_no_native_workers` and never cancels the stage's host job | Approve records a per-kind baseline and an amendment baseline; every budget reads filed minus baseline; one release function (`release_budgets`) that `retry-bounds` extends. `handle_approve` takes the admission lock, refuses while a native worker is admitted or unproven, and cancels the stage's host job once the requeue stands, in the order `retry_in` uses | contracts `approve-releases-every-dispute-kind`, `approve-releases-the-amendment-cap`; unit tests `approve_refuses_while_a_native_worker_is_admitted`, `approve_cancels_the_stages_host_job`, `approve_leaves_a_frozen_stage_contract_budget_alone`; reachable `release_budgets`, `verdicts_charged`, `record_approval` |
| 2 item 6a (`evidence_rounds`) | `evidence_rounds` left spent | No lever: every filing zeroes it (`stage_service/dispute.rs`, `dispute_kinds.rs`) and the cap is read only on a `NeedsAdjudication` stage, which only a filing produces. Recorded in the counter table below and in the doc comment of `release_budgets` | unit test in `human_review_tests.rs` (approve, file, `evidence_rounds == 0`) |
| 2 item 6b; 7.4 (`Missing Reachable dispute route`) | `DisputeField` and `CriterionField` have no `reachable`; a failing `reachable` entry parks the stage | `CriterionField::Reachable` and `DisputeField::Reachable`; every gap is `[reachable n]` with its plan index; a graph that cannot be built yields `[reachable n] could not be evaluated` per entry; recorded as `reachable-n` outcomes; the block guard refuses and names the route; filing validates against the reachable list, with `--owner-stage` from integration-verify; the adjudicator gets a reachable briefing; accept may amend or delete (delete only with a cited test file); integration-verify re-runs the amended plan entry and prints the owner dispute command | contracts `reachable-gap-keeps-its-plan-index`, `reachable-index-is-checked-against-the-reachable-list`, `failed-reachable-entry-refuses-a-block`, `reachable-delete-needs-a-test-citation`; reachable `unevaluated_gaps`, `reachable_delete_question` |
| 2 item 6c (Bug #6c, removed by the addendum); 7.4 (`verdict_reuse.rs`) | The addendum shows `run_counts` sound: `decides` requires `JobState::Passed`, and a `VerdictComplete` run is not kept-eligible (`kept.rs` `eligible`), so it reruns every held criterion | No code change. A regression test that a criterion held in a failed run runs again in the verdict-completion run, and a doc line on `run_counts` | test `a_criterion_held_in_a_failed_run_runs_in_the_verdict_completion` in `host_verify/tests_kept.rs` |

**Counter table: every counter that moves a stage to `NeedsHumanReview` or `Blocked`**

| Counter (where enforced) | Cap | After approve today | After this stage | Lever |
| --- | --- | --- | --- | --- |
| `fix_attempts` (`models/stage/methods.rs` `is_at_fix_limit`) | `max_fix_attempts`, default 3 | 0 | 0 | approve (`release_budgets`) |
| `stall_recoveries` (`event_handler/recover_hung.rs` `MAX_STALL_RECOVERIES`) | 2 | 0 | 0 | approve |
| `merge.handbacks` (`merge_handler/resolver_handback.rs`, `MAX_MERGE_HANDBACKS`) | 2 | 0 | 0 | approve: only `loom stage reset` (`state.rs` `apply_reset`) also clears it, so the zeroing is required |
| merge-resolver attempts file (`resolver_attempts.rs` `MAX_MERGE_RESOLVER_ATTEMPTS`) | 6 | already cleared | same | none: the routing that parks the stage clears it (`merge_handler/review_route.rs`, `resolver_give_up.rs`, via `clear_merge_resolver_attempts`) |
| contract respawns, disk (`core/contract_budget.rs`) | 3 | reset when the stage has contracts | same: reset only while contracts are not frozen | approve (`reset_contract_budget`, moved into `release_budgets`); `verify/contracts/store.rs` `reset_attempts` returns without writing when the freeze file exists |
| `dispute_count` (criterion, `stage_service/dispute.rs` `refusal`) | 3 | spent | baseline = count | approve |
| `finding_disputes`, `contract_disputes`, `integrity_disputes`, `impact_disputes` (`dispute_kinds.rs` `escalate_exhausted`) | 3 each | spent | baseline = count | approve |
| `freeze_refusal_disputes` (`dispute_kinds.rs`) | 3 | zeroed only with contracts | baseline = count, every stage | approve |
| amendment cap: distinct verdict ids in the `plan_versions/` audit (`plan/amendment/apply.rs` `count_verdicts`) | `max_amendments_per_stage` | spent | baseline = verdicts charged to the stage | approve (`verdicts_charged` read before the stage lock) |
| `evidence_rounds` | 5 | spent | same | none: zeroed by every filing |
| adjudication attempts (`adjudication/session.rs` `MAX_ADJUDICATION_ATTEMPTS`), verdict apply attempts (`adjudication/mod.rs` `MAX_APPLY_ATTEMPTS`) | 3 each | per dispute id | same | none: approve closes open disputes; a new filing has a new id |
| evidence nonces (`handoff/completion/checkpoint.rs`, `MAX_EVIDENCE_NONCES`) | 32 per `(stage_id, session_id)` checkpoint | per session | same | none: approve queues a fresh session with a new checkpoint |
| `retry_count` (`orchestrator/retry.rs`) | `max_retries` | not reachable by approve (`Blocked`) | same | `loom stage retry` |
| failed completion runs (8), counted review rounds (4), agent-filed disputes across kinds (6) | added by `retry-bounds` | do not exist yet | `retry-bounds` adds each to `release_budgets` | approve |

Transitions with no counter (reject verdict, degenerate verdict, unknown writer ownership, merge-gate control path, zero commits, stall park, agent block, crash, incoherent stage) need no lever: each is one event the operator judges.

**Differs from the proposal**

| Proposal says | Code shows | Stage does instead | Why it still resolves the finding |
| --- | --- | --- | --- |
| Reset all dispute counters to 0 on approve | `adjudication/apply_persist.rs` `persist_verdict_result` refuses a stale verdict by comparing `dispute_count` with the value it loaded; zeroing makes a later round with the same count pass (ABA). `status/data/collector.rs` shows `filed_total` as history | Counters stay monotone; approve writes `tally.approved` baselines and every budget compares filed minus baseline | Approve releases every budget and each binds again for the next `MAX_DISPUTES_PER_KIND` filings without reopening the stale-verdict window |
| Reset `amendments_applied` | The cap counts distinct verdict ids in the audit log (`plan/amendment/apply.rs` `count_verdicts`); `amendments_applied` is display only | Baseline of verdicts charged to the stage, recorded at approve; the cap reads charged minus baseline | The cap releases at approve, which zeroing the field would not do |
| Reset `evidence_rounds` | Reset by every filing; read only on a stage a filing put in `NeedsAdjudication` | No lever; documented | Nothing parks on a stale `evidence_rounds` after approve |
| Reject `run_counts` when any outcome is `RunOrigin::Kept` (draft Bug #6c; removed by the addendum) | `verdict_reuse.rs` `decides` requires `JobState::Passed`; `kept.rs` `eligible` admits only `Complete` and `Check`, so a `VerdictComplete` run forgets stored passes (`child_complete.rs` `forget_unless_eligible`) | No code change; the held-then-verdict regression test and the doc line | Rejecting would send every accepted impact-tests dispute on a keeping stage to a fresh session for no soundness gain |
| Add `Reachable` to `DisputeField` and `CriterionField` | The gap has no index (`reachable.rs` `verify_reachable` drops it), `gap_labels.rs` ignores the label, the block guard, adjudicator prompt, verdict validator and integration-verify re-run know only four lists | The whole route, end to end | An enum value alone files a dispute nobody can address or judge |
| Approve must not reset `contract_budget` on frozen contracts (`reset_contract_budget` "resets without a `load_freeze` check") | The wrapper only tests `stage.contracts.is_empty()`, but it calls `store::reset_attempts`, which checks the freeze file under the directory lock and returns without writing; `skip_retry_tests.rs` `retry_leaves_a_frozen_stage_budget_alone` pins it for retry | No production change; `release_budgets` keeps calling `reset_contract_budget`; a new approve test pins the frozen case | The over-reset does not occur; the test stops a later refactor from introducing it |
| `refuse_live_writer` omits `ensure_no_native_workers` and `submit::cancel` | Confirmed: `handle_approve` calls only `refuse_live_writer` (live worker and merge-resolver sessions) | Admission lock first, native-worker gate inside `refuse_live_writer`, host-job cancel after the requeue stands, as `retry_in` and `persist_retry_delta` do | No native worker can be admitted between the gate and the status write, and a run for the old attempt has nobody left to report to |
| (not in proposal) amendment cap charged to the amended stage | An integration-verify verdict that amends a completed owner's list counts against the owner, while `escalate_amendment_cap` parks the integration-verify stage, so approving it could never release the cap | The cap is charged to the filing stage: the part of the audit `dispute_id` before `:` (`apply_accept.rs` `audit_key`), else the amended stage | The stage that parks is the stage whose count and baseline the cap reads |

**Design**

Seam (worker `foundation`, first; every other worker starts on the pinned interfaces and compiles once it lands):

- `loom/src/models/dispute_criterion.rs`: `CriterionField::Reachable` after `Artifacts`; `as_str` and `gap_label` both `"reachable"`; `amendment_field` `AmendmentField::Reachable`. New `pub const GOAL_GAP_FIELDS: [CriterionField; 4] = [Artifacts, Wiring, WiringTests, Reachable]` and `pub fn entries_in(self, stage: &Stage) -> usize` on `impl CriterionField`.
- `loom/src/cli/types_stage_disputes.rs`: `DisputeField::Reachable` between `Artifacts` and `ImpactTests`, `to_field` arm, `--field` help naming `reachable` and `[reachable n]`, `--owner-stage` accepted with `wiring` or `reachable` (the refusal keeps the substring `use it with --field wiring`, pinned by `owner_stage_names_another_stages_wiring_only`).
- Relay grammar needs no change: `hooks/guard/relay/relay_guard/kind.rs` and `loom-hooks/_relay_kinds.sh` map every `dispute-criteria` other than `--field impact-tests` to `dispute`.
- Exhaustive matches on `CriterionField` outside the seam, four: `orchestrator/adjudication/plan_patch.rs` (`admitted_fields`), `prompt.rs` (`build`), `apply.rs` (`disputed_entry`), all owned by `reachable-adjudication`, and `stage_service/dispute.rs` (the list-length match in `refusal`, `CriterionField::WiringTests => stage.wiring_tests.len()`), owned by `budget-ledger`. `budget-ledger` therefore writes its `field.entries_in(stage)` replacement of that match, with the `owner_list_len` change, as its first step, before anything else. The lib check is red in those four files until `reachable-adjudication` has returned and that first step is written; `verdict_indices.rs`, `dispute_transport.rs` (its `match` has a catch-all arm) and `daemon/protocol_debug.rs` need no edit.

Budget ledger (worker `budget-ledger`):

- `loom/src/models/stage/dispute_budgets.rs`: `#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)] pub struct ApprovalBaseline { criterion, findings, contract, integrity, impact, freeze_refusal, amendments: u32 }` (each field `#[serde(default)]`), held as `#[serde(default)] pub approved: ApprovalBaseline` in `DisputeTally` (top-level stage-file key `approved`). `pub fn spent(stage: &Stage, kind: &DisputeKind) -> u32` is filed minus baseline, saturating; `exhausted` and `Stage::dispute_budget_exhausted` read `spent`; `pub fn record_approval(stage: &mut Stage, amendments_charged: u32)` copies every `filed` value and the amendment count into the baseline. `filed`, `filed_total` and `spend` unchanged; no filed counter is ever written by approve.
- `stage_service/dispute.rs`: `exhausted_refusal` prints `spent`; `refusal` takes the list length from `field.entries_in(stage)`; `owner_wiring_len` becomes `owner_list_len`, admitting `Wiring` and `Reachable` (messages keep `--field wiring`, `not completed`, `not merged`, `names the filing stage`, `invalid --owner-stage`; the non-integration-verify refusal says "wiring and reachable entries"). `dispute_kinds.rs` `escalate_exhausted` prints `spent`.

Approve flow (worker `approve-flow`):

- New `loom/src/commands/stage/human_review_budgets.rs`, declared in `human_review.rs` as `#[path = "human_review_budgets.rs"] mod budgets;`. Pinned for `retry-bounds` (consumed unchanged):
  - `pub(super) struct ApprovalCounts { pub(super) amendments: u32 }` (no field is added by `retry-bounds`)
  - `pub(super) fn counts_before_approval(stage_id: &str, work_dir: &Path) -> Result<ApprovalCounts>`: reads outside the stage lock (calls `verdicts_charged`).
  - `pub(super) fn release_budgets(stage: &mut Stage, work_dir: &Path, counts: &ApprovalCounts) -> Result<()>`: runs inside approve's `update_stage` closure after `try_approve_review`; zeroes `fix_attempts`, `stall_recoveries`, `merge.handbacks`, calls `super::super::skip_retry::reset_contract_budget`, then `dispute_budgets::record_approval(stage, counts.amendments)`. `retry-bounds` adds `stage.release_retry_bounds(now)` after `record_approval` and adds its rows to the doc comment's counter table. The doc comment carries the "none needed" rows of the table above, each with the line that makes it so.
  - `loom/src/models/stage/dispute_budgets.rs`: `ApprovalBaseline`, `spent`, `record_approval` exactly as above.
- `handle_approve` becomes `pub(super)` and runs, in this order: `let _admission = crate::fs::stage_admission::lock(work_dir, stage_id)?` held to the end (`retry_in` takes it first too; daemon callers use the timed `lock_for_daemon`); `refuse_live_writer`, whose first statement becomes `crate::native_worker::gate::ensure_no_native_workers(work_dir, stage_id)?`, then its live-worker and merge-resolver refusals unchanged; dispute-dir lock; `counts_before_approval`; close open disputes; `update_stage { try_approve_review; release_budgets }`; then `crate::host_verify::submit::cancel(work_dir, stage_id, "stage approved")`, a failure printing `Warning: could not cancel the host job of stage '<id>': <error>` and never failing the approve (as `persist_retry_delta` does); print. Lock order: admission, dispute dir, plan versions (released), stage store; dispute dir before plan versions before stage store is the order verdict apply uses. An operator `loom stage amend` landing between the count and the transition leaves the baseline one low, which only makes the cap stricter. `release_budgets` adds no freeze check of its own.
- The two printed lines that say approve gives "fresh fix attempts" name the released budgets instead.
- Integration code imports each cross-module function with `use` and calls it by bare name (the source graph does not bind module-qualified calls; the `reachable` entries depend on it).

Amendment cap (worker `cap-charge`):

- `loom/src/plan/amendment/apply.rs`: `fn charged_stage<'a>(dispute_id: Option<&'a str>, amended: &'a str) -> &'a str` (prefix before `:` of the dispute id, else the amended stage); `pub(super) fn count_charged(rows: &[AuditRow], stage_id: &str) -> u32` (distinct base verdict ids charged to `stage_id`, a row without a dispute id counting once); `count_verdicts` and `continues_counted_verdict` count rows charged to the request's charged stage; `prepare_content` loads the charged stage before the cap check and compares `count.saturating_sub(stage.tally.approved.amendments) >= cap`; `AmendmentCapExceeded.applied` carries that difference. An unreadable charged stage is an error (fails closed).
- `loom/src/plan/amendment.rs`: `pub fn verdicts_charged(work_dir: &Path, stage_id: &str) -> Result<u32>`, defined beside `count_amendments_for_stage` (not a re-export): `Ok(0)` and nothing created when `plan_versions_dir(work_dir)` does not exist; otherwise takes `PlanVersionsLock`, reads the audit rows and calls `count_charged`. New test module `charged_tests.rs`, declared in `amendment.rs` beside the other test modules.

Reachable route, verification side (workers `gaps-verify`, `gaps-routes`):

- `verify/goal_backward/reachable.rs`: `verify_reachable` keeps its signature and labels each gap with its entry's index through `super::indexed_gaps(CriterionField::Reachable, index, ..)` (enumerate before the filter). New `pub(crate) fn unevaluated_gaps(checks: &[ReachableCheck], error: &anyhow::Error) -> Vec<VerificationGap>`: one `GapType::Unreachable` gap per entry, description `[reachable <n>] could not be evaluated: <error:#> (<entry description>)`, suggestion naming the cause and the `--field reachable` dispute. `verify/goal_backward/mod.rs` `reachable_gaps` returns `Vec<VerificationGap>` (no `Result`); `static_gaps.rs` drops its `?`. `gap_labels.rs` `leading_label` accepts every `GOAL_GAP_FIELDS` label. Doc lines in `child_complete.rs` (`record_goal_gaps`) and `verdict_reuse.rs` (`run_counts`).
- `verify/completion/complete_verification_v2.rs` `reverify_reachable`: one graph build; on error every completed stage's entries get `unevaluated_gaps`; each failing stage adds `A reachable entry no correct work could satisfy: loom stage dispute-criteria <iv> --field reachable --owner-stage <owner> --criterion-index <n> --reason "<why>"`. It keeps reading `completed_definitions` (the plan file), so an amended entry is what it checks.
- Block guard: `control_block.rs` `DisputableFailures` replaces `artifacts`, `wiring`, `wiring_tests` with `gaps: Vec<(CriterionField, Vec<usize>)>` (non-empty lists only, `GOAL_GAP_FIELDS` order); `control_block_gaps.rs` `failed_gaps(stage, results) -> Vec<(CriterionField, Vec<usize>)>` uses `field.gap_label()` as the outcome prefix and `field.entries_in(stage)` as the bound; the refusal's "Other routes" text adds `--field reachable`. `control_block.rs` is 399 lines: the net change must not grow it.
- `verify/completion/guidance.rs` `failure_guidance` gains the line `<dispute> --field reachable --criterion-index <n> --reason "<why>"  ([reachable n])`.
- Text (worker `text-and-doctrine`): `goal_backward_section.rs` prints each reachable entry with `[reachable n]`, `n` its position in the plan's `reachable` list, so the label a session reads is the index it files. The operator-side amend line for a gap-labelled failure (`status/blocked_guidance.rs`) is left out: it needs the gap lists on `StageSummary.block_detail`, a wire type shared with `web/`; it belongs to a later stage that changes that type with its web parity tests.

Reachable route, adjudication side (worker `reachable-adjudication`):

- `plan_patch.rs`: `admitted_fields(Reachable) = "\"reachable\""`; `normalize` accepts `"reachable"`; new `pub(super) fn accept_question(disputed: CriterionField, field: AmendmentField, patches: &[AmendmentPatch], citations: &[Citation], plan_patch_raw: &Value) -> Option<String>` returning, in order, the wrong-list question, the duplicate-index question, then `reachable_delete_question(field, patches, citations)`: a reachable `Delete` needs a citation whose `file` satisfies `crate::context::rank_source::is_test_path`, else it asks for a cited test that executes the path from `from` to `symbol`, or a replace naming a caller `loom map --impact <symbol>` lists. `verdict.rs` `validate_accept` replaces its two checks with one `accept_question` call (the file is 396 lines and must shrink). `apply.rs` `disputed_entry`: `CriterionField::Reachable => "reachable entry"`. `prompt.rs` dispatch calls new `prompt/criterion_reachable.rs` `build_reachable`, modelled on `criterion_artifacts.rs` and the owner loading of `criterion_entry.rs` `build_wiring` (`owner_site` becomes `pub(super)`).

Error handling: refusals stay `Response::Error`, never `Err`; an unreadable baseline stage in the cap check is an error; `verdicts_charged` with no audit history is 0.

Doctrine this stage makes false, each owned in `files:` (worker `text-and-doctrine`):

| File | Sentence | Edit |
| --- | --- | --- |
| `README.md` | CLI Reference synopsis `loom stage dispute-criteria <stage-id> [--field acceptance\|wiring\|wiring-tests\|artifacts] ...` | add `reachable` |
| `README.md` | "`--field wiring`, `--field wiring-tests` or `--field artifacts` makes the index point into those lists" | add `--field reachable` and the `[reachable n]` label |
| `README.md` | CLI Reference synopsis `loom stage amend <stage-id> --field acceptance\|wiring\|wiring-tests\|contracts\|harness\|artifacts` | add `reachable` (the amend CLI already accepts it) |
| `README.md` | "`loom stage human-review <stage-id> --approve`, which resets the stall count and re-queues the stage" | says what approve releases: fix attempts, stall recoveries, merge handbacks, contract respawns, every dispute kind and the amendment cap |
| `skills/loom-plan-writer/SKILL.md` | "`[--field acceptance\|wiring\|wiring-tests\|artifacts]` ... `--field` picks the wiring, wiring-tests or artifacts list, and `loom stage complete` labels a failure `[criterion n]`, `[wiring n]`, `[wiring_tests n]` or `[artifact n]`" | add `reachable` and `[reachable n]` (applied by `retry-bounds` row d1: it runs after this stage and edits both plan-writer files) |
| `skills/loom-plan-writer/references/verification-rules.md` | "with `loom stage amend --field acceptance\|wiring\|wiring-tests\|artifacts`" | add `reachable` |
| `skills/loom-plan-writer/references/v2-contracts.md` | zero-test guard row "(with `--field` for a wiring or wiring-tests entry)" | name the wiring, wiring-tests, artifacts and reachable lists (applied by `retry-bounds` row d1) |
| `loom/src/cli/types_stage.rs` | `--approve` help "resume execution with fresh fix attempts" | names the released budgets |

`skills/loom-orchestration/SKILL.md` states neither the field list nor what approve resets, so it is untouched (its byte ceiling in `signals/tests_size.rs` is not in play). No `codex/` copy restates any of these.

INVARIANTS: approve changes no filed counter and no audit row, only baselines, so every budget reads filed minus baseline and binds again for MAX more filings or cap more verdicts; a refused approve transition writes no baseline, resets no on-disk budget and cancels no host job; approve runs only while no native worker is admitted or unproven and no live worker or merge-resolver session exists, under the stage admission lock; a frozen stage's contract respawn count is never reset; the amendment cap is charged to the filing stage (dispute-id prefix before `:`, else the amended stage) and compared with that stage's baseline; a `[reachable n]` index is the entry's position in the plan's `reachable` list, never its rank among failing entries, and the same index is what filing validates and what the verdict patches; a reachable delete is accepted only with a cited test-path file; a `VerdictComplete` run keeps no pass, so a criterion held in the failed run it follows runs again.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| foundation | seam: enum values, CLI value, list helpers | codex terra (medium; mechanical enum and CLI arms) | loom/src/models/dispute_criterion.rs, loom/src/cli/types_stage_disputes.rs | `CriterionField::Reachable`, `GOAL_GAP_FIELDS`, `entries_in`; runs first and alone | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/foundation.md |
| budget-ledger | baselines, `spent`, filing refusal texts and list lengths | codex astra, algorithmically hard (xhigh; the stale-verdict ABA and per-kind budget rules a wrong design passes tests with) | loom/src/models/stage/dispute_budgets.rs, loom/src/stage_service/dispute.rs, loom/src/stage_service/dispute_kinds.rs | `ApprovalBaseline`, `spent`, `record_approval`, `entries_in` | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/budget-ledger.md |
| approve-flow | lock order, native-worker gate, release function, host-job cancel | codex astra, algorithmically hard (xhigh; lock ordering and check-then-use) | loom/src/commands/stage/human_review.rs, loom/src/commands/stage/human_review_budgets.rs | `ApprovalCounts`, `counts_before_approval`, `release_budgets`, `handle_approve` pub(super); pinned for `retry-bounds` | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/approve-flow.md |
| cap-charge | amendment cap charged to the filing stage, baseline compare, `verdicts_charged` | codex astra, algorithmically hard (xhigh; counting rule and fail-closed load) | loom/src/plan/amendment.rs, loom/src/plan/amendment/apply.rs, loom/src/plan/amendment/charged_tests.rs | `verdicts_charged`, `count_charged`, `charged_stage` | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/cap-charge.md |
| reachable-adjudication | plan-patch rule, verdict validation, prompt builder | codex sol (7 file-sized changes with pinned interfaces and pure-JSON tests) | loom/src/orchestrator/adjudication/plan_patch.rs, loom/src/orchestrator/adjudication/plan_patch_tests.rs, loom/src/orchestrator/adjudication/verdict.rs, loom/src/orchestrator/adjudication/apply.rs, loom/src/orchestrator/adjudication/prompt.rs, loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs, loom/src/orchestrator/adjudication/prompt/criterion_entry.rs, loom/src/orchestrator/adjudication/prompt/tests_kinds.rs | `accept_question`, `build_reachable`; starts when `foundation` returns | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/reachable-adjudication.md |
| gaps-verify | indexed reachable gaps, unevaluated gaps, label parsing | codex sol (pure functions and their unit tests; 7 small changes) | loom/src/verify/goal_backward/reachable.rs, loom/src/verify/goal_backward/reachable_tests.rs, loom/src/verify/goal_backward/mod.rs, loom/src/verify/goal_backward/static_gaps.rs, loom/src/verify/goal_backward/gap_labels.rs, loom/src/host_verify/child_complete.rs, loom/src/host_verify/verdict_reuse.rs | `verify_reachable` labelled, `unevaluated_gaps` | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/gaps-verify.md |
| gaps-routes | block guard, guidance, integration-verify re-run | codex sol (5 file-sized changes over the pinned gap shape; fixture tests go to `route-fixtures`) | loom/src/stage_service/control_block.rs, loom/src/stage_service/control_block_gaps.rs, loom/src/verify/completion/guidance.rs, loom/src/verify/completion/guidance_tests.rs, loom/src/verify/completion/complete_verification_v2.rs | `failed_gaps` new shape, `DisputableFailures.gaps`, `unevaluated_gaps` | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/gaps-routes.md |
| text-and-doctrine | signal label, README and skill sentences, `--approve` help | codex terra (text edits; started when a codex slot frees) | loom/src/orchestrator/signals/format/sections/goal_backward_section.rs, loom/src/cli/types_stage.rs, skills/loom-plan-writer/references/verification-rules.md | none | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/text-and-doctrine.md |
| approve-fixtures | fixture-backed tests and convergence of the approve and cap units | loom-software-engineer (sonnet; Codex runs no fixture-backed tests, so the stage store, plan lock, host job and native-worker fixtures converge here) | loom/src/commands/stage/human_review_tests.rs, loom/src/stage_service/dispute_filing_tests.rs, loom/src/daemon/server/dispute_kinds_tests.rs, loom/src/daemon/server/dispute_owner_tests.rs | starts after `budget-ledger`, `approve-flow` and `cap-charge` return; also fix worker for `charged_tests.rs` | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/approve-fixtures.md |
| route-fixtures | fixture-backed tests and convergence of the reachable route | loom-software-engineer (sonnet; host-job kept fixture, git-backed integration-verify fixture, block-guard session fixture) | loom/src/stage_service/control_block_gap_route_tests.rs, loom/src/commands/stage/complete_verification_v2_tests.rs, loom/src/host_verify/tests_kept.rs | starts after `gaps-verify`, `gaps-routes`, `reachable-adjudication` and `text-and-doctrine` return; also fix worker for the pure tests those units wrote | doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/route-fixtures.md |

Lane order: Codex runs at most 6 units at once. Start `foundation` alone, then `budget-ledger`, `approve-flow`, `cap-charge`, `reachable-adjudication`, `gaps-verify` and `gaps-routes`; start `text-and-doctrine` when a slot frees. A failing test or review finding in Codex-written code goes to `loom-software-engineer`, never back to Codex; a fix worker takes a Codex unit's files only after that unit returned, so no two writers hold one file. Contract scaffold lines in `commands/stage/mod.rs`, `stage_service/mod.rs`, `orchestrator/adjudication/mod.rs` and `verify/goal_backward/mod.rs` are the contract session's; `gaps-verify` keeps the scaffold line in `goal_backward/mod.rs`. Codex units run `cargo check --lib --tests` filtered to their own paths: a sibling's unfinished interface is an error outside their files and is not theirs to fix. The lib compiles again once `reachable-adjudication` has returned and `budget-ledger`'s first step is written; a Codex unit started inside that window checks with `cargo check` filtered to its own paths and runs its scoped tests at the end, once the lib compiles.

**Planned edits of pinned tests**

| Test file | What it pins | Edit | Owner |
| --- | --- | --- | --- |
| `loom/src/commands/stage/human_review_tests.rs` `test_human_review_approve_resets_an_unfrozen_stage_contract_budget` | `freeze_refusal_disputes == 0` after approve | assert the counter stays 3 and `spent` of a freeze refusal is 0; keep the contract-budget assertion | approve-fixtures |
| same file, `approval_allows_a_new_freeze_refusal_without_resetting_other_budgets` | approve does NOT release other kinds | rename `approval_releases_every_dispute_budget`; after approve and a new freeze refusal: freeze counter 4 with spent 1, contract counter 2 with spent 0; add the three unit tests named in Findings | approve-fixtures |
| `loom/src/models/stage/dispute_budgets.rs` `every_criterion_field_spends_the_criterion_budget` | the four fields | add `Reachable`; `dispute_count == 5` | budget-ledger |
| `loom/src/verify/goal_backward/reachable_tests.rs` `missing_node_names_the_symbol` | `starts_with("symbol not found: entrypoint")` | `starts_with("[reachable 0] symbol not found: entrypoint")` | gaps-verify |
| `loom/src/commands/stage/complete_verification_v2_tests.rs` `aggregated_reachable_reverified_in_iv` | `stage 'wire-orphan': orphan is not reachable from main` | `stage 'wire-orphan': [reachable 0] orphan is not reachable from main` | route-fixtures |
| `loom/src/verify/completion/guidance_tests.rs` `failure_guidance_names_every_route` | the route list | add the `--field reachable` route | gaps-routes |
| `loom/src/stage_service/control_block_gaps.rs` `a_gap_past_the_end_of_its_list_is_not_disputable` | the 3-tuple return | the `Vec<(CriterionField, Vec<usize>)>` shape, plus a `reachable-2` id past a 2-entry list | gaps-routes |
| `loom/src/cli/types_stage_disputes.rs` `owner_stage_names_another_stages_wiring_only` | `use it with --field wiring` for `--field acceptance --owner-stage` | text substring unchanged; add a passing `--field reachable --owner-stage up` case | foundation |
| `loom/src/daemon/server/dispute_owner_tests.rs` `the_owner_must_be_completed_and_the_field_wiring` | message contains `--field wiring`, `not completed` | unchanged; add a reachable owner filing case | approve-fixtures |
| `loom/src/verify/goal_backward/gap_labels_contract_tests.rs`, `loom/src/orchestrator/adjudication/artifacts_contract_tests.rs`, `loom/src/plan/amendment/cap_error_tests.rs`, `loom/src/host_verify/kept/tests.rs`, `loom/tests/session_auth_and_stalls_contracts.rs` (`approve_resets_stall_recoveries`), `loom/tests/adjudication_e2e.rs` (`amendments_applied`) | frozen or existing behaviour this stage keeps | no edit; must pass unchanged (approve with no `plan_versions/` creates nothing) | stage agent verifies |

No test pins the two printed approve lines edited in `human_review.rs` or the `--approve` help in `cli/types_stage.rs`; `status/attention_model.rs` and its test pin a different string and stay.

**Contracts**

Risk checklist:

1. Untrusted input: the dispute index arrives from the agent over the wire; the adjudicator's citation paths decide a delete. Contracts `reachable-index-is-checked-against-the-reachable-list`, `reachable-delete-needs-a-test-citation`.
2. Filesystem paths: `verdicts_charged` reads the audit log through the existing no-follow reader and creates nothing when `plan_versions/` is absent; no new path handling, no contract.
3. Process I/O scale: none.
4. Configuration propagation: `max_amendments_per_stage` set to the non-default 1 in `approve-releases-the-amendment-cap`.
5. Lifecycle and concurrency: approve followed by more filings and amendments (the second-run case) in the two approve contracts; the stale-verdict guard and lock order are review and probe targets via INVARIANTS.
6. Reachability from the entry point: the approve contracts drive `handle_approve`; `failed-reachable-entry-refuses-a-block` drives the block guard entry; reachable entries listed in the YAML.
7. External data: the reachable index contract uses the real Rust and Python extractors on in-memory sources.
8. Check-then-use and rule scope: one rule applied to every dispute kind (`approve-releases-every-dispute-kind`); the index validated is the index labelled and patched (`reachable-gap-keeps-its-plan-index`, `reachable-index-is-checked-against-the-reachable-list`).

Why each exists:

- `approve-releases-every-dispute-kind`: today's approve releases only freeze refusals; the plausible fix releases `dispute_count` too and leaves the four plan v2 kinds spent.
- `approve-releases-the-amendment-cap`: the plausible fix zeroes `amendments_applied`, which the cap never reads.
- `reachable-gap-keeps-its-plan-index`: `verify_reachable` filters before labelling, so a naive label uses the rank among failures.
- `reachable-index-is-checked-against-the-reachable-list`: a copied match arm measuring another list is the likely slip.
- `failed-reachable-entry-refuses-a-block`: a guard that never learns `reachable-n` lets the stage park on an intentional block.
- `reachable-delete-needs-a-test-citation`: without the rule, the cheapest accept deletes the check.

**Estimate**

Slowest chain: `foundation` (8 min), then `reachable-adjudication` (about 20 min) and `gaps-routes` (about 20 min) while the three astra units run (about 25 min each, xhigh), then `approve-fixtures` and `route-fixtures` in parallel (about 35 min), then one review round and fixes (about 20 min): about 85 minutes. Expected stage context about 225,000 tokens for the main session with review delegated, largest worker about 135,000; neither limit is passed.

### Stage: signal-defects — Signal defects: budget copy, merge rules, one memory section, freeze clears feedback

Necessity: Q2 (file overlap). The four fixes edit the same signal formatters and the pin tests beside them (`format/sections/*.rs`, `tests_cache.rs`, `tests_size.rs`, the section digests), so they share one stage and one re-baseline. `subagent-handback-consumers` depends on this stage because it adds a hold sentence to the budget copy in `format/helpers.rs`.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| Sec. 2 item 2 (bug #2) | `format_subagent_timeout_section` says the hung warning "never kills or retries anything; recovery stays with you". `recover_hung.rs` kills the session, writes a stall handoff, re-queues at `STALL_ESCALATION_MULTIPLIER` budgets of silence, parks after `MAX_STALL_RECOVERIES`, and parks a never-worked session at one budget. | The copy states that behaviour with the numbers computed from the two constants, names the holds that exist in code at HEAD (host job, foreground command with growing CPU time, native Codex worker, a recorded completion blocker) and how a running `loom stage complete` extends the line. The wait paragraph says a foreground `Agent` call needs no watch and a worker started with `run_in_background: true` (and a Codex worker) needs the one owned `loom subagents watch`. The text `ADVISORY ONLY` is gone. | contract `budget-copy-numbers-come-from-the-monitor`; in-file tests in `format/helpers.rs` |
| Sec. 2 item 4 (bug #4) | The merge signal says "Ask the user" and "Use TodoWrite", then "Nobody watches this terminal"; two bullets repeat `format_merge_important`. | `format_execution_rules_section()` takes no argument and emits only the pointer to `~/.claude/CLAUDE.md`; the two surviving rules exist once, in `format_merge_important`. | `tests_merge.rs` new test; in-file test in `section_formatters.rs` |
| Sec. 2 item 9 (bug #9), 3.3 turn-1 nag | A standard signal carries two `## Stage Memory` sections (semi-stable table and recitation) and two command lists, and the recitation shows an empty-memory box on turn 1. A `Knowledge` or `KnowledgeDistill` signal is told to "record what you learned before completing". | One `## Stage Memory` in the recitation. The empty-memory box is replaced by one plain paragraph that appears only when the signal resumes a stage (`EmbeddedContext::is_resumed()`). The trigger table moves from the semi-stable section to the recitation byte for byte. A `Knowledge` or `KnowledgeDistill` signal gets one paragraph with no table, no command list and no nag. | contract `one-memory-section-warning-only-when-resumed`; `reachable` `is_resumed` |
| Sec. 2 item 6d | `has_disputes` omits `freeze_refusal_disputes`, so adjudicator feedback after a refused freeze never shows. | The five-counter gate stays, renamed `stage_feedback_due`, with a comment saying freeze refusals are excluded on purpose. `freeze_with_reports` clears the refusal notice right after `store::write_freeze`, because that notice is written for the contract writer and nothing else clears it when the freeze later passes. | `generate_feedback_tests.rs`, `contracts_choices_tests.rs`; `reachable` `clear_feedback` |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Gate the empty-memory warning "on recovery or handoff" | `format_recitation_section(stage, ctx)` is shared with `recovery_format.rs`, which passes a context with no handoff after a crash. | New `EmbeddedContext.recovered`, set by `recovery_format.rs`; `is_resumed()` is `recovered                                                                                                                                                                                      |                                                                                                                                                                                                | parsed_handoff.is_some() |     | handoff_content.is_some()`. | One method decides; the signature of `format_recitation_section` is unchanged. |
| Add `freeze_refusal_disputes` to `has_disputes` | The freeze-refusal notice is written for the contract writer and ends in `loom stage contracts freeze` (`adjudication/apply_freeze_refusal.rs`); `feedback::clear_feedback` runs only in `adjudication/apply.rs` and the dispute commands, never when a freeze passes. Counting the sixth counter would show the writer's instructions to the implementer. | Keep the five-counter gate and clear the notice at the handover (`freeze_with_reports`). | The writer's notice reaches the writer only. |
| A `Knowledge` or `KnowledgeDistill` recitation "records nothing" | The distill stable prefix (`signals/cache.rs` step 2, `cache/distill_ordering.rs`) still tells the session to record its own findings before it begins distilling, and `loom-hooks/post-tool-use.sh` says a distill stage records nothing once distilling begins. The prefix blocks are not in this stage. | The paragraph says the recorded entries are the stage's input (`loom memory pending --group`, `loom memory show --all`) and that findings made after knowledge writing begins go straight into `loom knowledge update`. It has no table, command list or empty-memory sentence. | It removes the nag and the second section without contradicting the prefix this stage leaves in place. Planner decision: a stricter "records nothing at all" needs the prefix rewritten first. |

**Design**

Foundation first (sequential, before the wave): `w1-baseline` pass 1 removes the `STAGE_MEMORY_TABLE` import and `check_stage_memory_table` from `format/sections_contract_tests.rs`, because `w5-memory` deletes the table that file imports (mistakes `plan-authoring.md`, "A parallel wave changed signatures whose callers other workers owned").

Budget copy (`format/helpers.rs`, `pub(crate) fn format_subagent_timeout_section(timeout_secs: u64) -> String`, signature unchanged). Numbers come from `crate::orchestrator::monitor::stall_line::STALL_ESCALATION_MULTIPLIER` and `crate::orchestrator::core::MAX_STALL_RECOVERIES`; `{escalation}` is `timeout_secs.saturating_mul(STALL_ESCALATION_MULTIPLIER)`. The holds are a private `const STALL_HOLDS: &[&str]` joined by one helper, so the later stage `subagent-handback-consumers` adds its Claude-subagent hold by appending one entry and one test line, and a test that renders the section for every entry of `STALL_HOLDS` keeps the copy and the list together. At HEAD the entries are exactly the holds in code:

- `a running host job of this stage` (`recover_hung.rs` `escalation_held` -> `monitor/hung_latch.rs` `host_job_holds_session`),
- `a foreground command whose CPU time is still growing` (`recover_hung_forward.rs` `foreground_stall_facts` -> `monitor/foreground.rs` `foreground_command_holds`),
- `a native Codex worker that has not stopped` (`foreground_stall_facts` -> `native_worker/index.rs` `NativeDisposition::blocker`),
- `a completion blocker recorded for this stage` (`recover_hung.rs` `completion_blocker_owns_stage`).

A running `loom stage complete` is not a hold: it lengthens the line to the completion's own allowance (`monitor/stall_line.rs` `running_completion_line`), and a completion that truly hangs is still recovered; the copy says that in its own sentence. The Claude-subagent hold does not exist at HEAD and the copy must not name it.

Memory (`format/sections/recitation.rs`): `format_recitation_section(stage, embedded_context)` keeps its signature. The section renders, in order: the heading `## Stage Memory`; for `Standard` and `IntegrationVerify` the memory block (`**YOUR WORKING MEMORY** - Notes and decisions from this stage:` then the entries) or, when memory is absent and `embedded_context.is_resumed()`, the paragraph `No memory entries are recorded for this stage although earlier work exists. Record what you learned before completing; each entry is advice to your future self.`; then the trigger table as `const MEMORY_TRIGGER_TABLE`, moved out of `semi_stable.rs` without changing a byte after its heading line (it keeps `SESSION MEMORY REQUIRED`, the `loom/src/x.rs:42` examples and the `NEVER` lines: de-shouting and the repository-path examples are other work); then one line naming `loom memory list --stage {stage_id}` and `loom memory show --all`. `MEMORY_COMMANDS_HEAD`, `MEMORY_COMMANDS_TAIL` and `push_memory_commands` are deleted (the table is the command list). For `Knowledge` and `KnowledgeDistill` the section is the heading and one paragraph (text in the w5 brief). `semi_stable.rs` emits no memory section for `Standard` and `IntegrationVerify`. `section_boxes.rs` keeps the knowledge-update and execution-path boxes; only `append_empty_memory_box` is deleted.

Feedback: `generate.rs` renames `has_disputes` to `stage_feedback_due` (one call site) and documents the exclusion. `stage_service/contracts.rs` (389 lines; the call formats to nine lines, 398 in all, and `freeze_with_reports` stays near 36 lines) gets `if let Err(error) = crate::orchestrator::adjudication::feedback::clear_feedback(&work_dir, stage_id) { tracing::warn!(...) }` directly after `store::write_freeze(&work_dir, &record, &files)?;`. If the formatted result passes 400 lines the worker stops and reports. A later freeze result is ignored once frozen (`host_verify/freeze.rs` `apply_freeze_result`), so no notice is written after the clear.

Ceilings and digests move only by what these bugs change. Expected changes: `standard semi-stable` (table out, budget copy new), `standard recitation`, `distill recitation`, `knowledge recitation`. `standard dynamic`, `distill semi-stable`, `distill dynamic`, `knowledge semi-stable` and `knowledge dynamic` must keep their hashes; one that moves is reported, not recorded. `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` is set to the measured floor (stable prefix plus semi-stable bytes of the default test stage), exactly, as the original was; `STABLE_PREFIX_MAX_BYTES` and the other caps stay.

Doctrine (sentences these bugs make false). Owned here: `README.md` (the `subagent_timeout_secs` table row calls the budget "advisory" and omits the kill; the memory paragraph says a recovery signal "carries no recitation", which `recovery_format.rs` has never matched, and the fresh-signal journal sentence), `loom/src/orchestrator/signals/contract.rs` (comment: "No `has_disputes` gate ... only the adjudication apply clears it"). Searched and clean: `loom-hooks`, `skills`, `agents`, `commands`, `codex`, `CLAUDE.md.template`, `AGENTS.md.template`, `plan-plugin` (no sentence about the hung warning, the merge rules, the empty-memory box or the freeze-refusal gate). `loom-hooks/post-tool-use.sh` ("A knowledge-distill stage records nothing once distilling begins") and `commit-guard.sh` stay true under the distill paragraph, so this stage leaves them to `dead-hooks-removal`. Knowledge files that restate removed text, for `stale-knowledge:` memories by the stage (not edited here): `doc/loom/knowledge/architecture/signal-generation.md` (`## Stage Memory` in the semi-stable section; the recitation and budget sections), `doc/loom/knowledge/patterns/subagent-hierarchy.md` ("The 'appears hung' warning stays advisory only"; "the advisory IDLE budget").

INVARIANTS: the empty-memory paragraph appears if and only if memory is empty and `EmbeddedContext::is_resumed()` holds, once per signal, and never in a `Knowledge` or `KnowledgeDistill` signal; every signal carries exactly one `## Stage Memory` of its own (a handoff document quoted from an earlier session may hold another heading; the tests count signals built without such text); the numbers in the budget copy are computed from the constants the monitor decides with, never typed, and every hold the copy names exists in code at the commit under test; the stage-signal feedback gate counts exactly the five implementer-facing counters and the freeze handover clears the refusal notice, so a notice written for the contract writer is never shown to the implementer; merge signals state each rule once and none contradicts "Nobody watches this terminal".

**Workers**

Order: `w1-baseline` pass 1, then `w2-budget-copy`, `w3-merge-rules`, `w4-feedback`, `w5-memory` in parallel, then `w1-baseline` pass 2, then one fix round by fresh `loom-software-engineer` spawns for any failing test in a file a Codex row wrote (a fix round never goes back to Codex), then one review round.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-baseline | pass 1 compile seam; pass 2 re-record section digests, set the floor ceiling, run the scoped modules and the contract tests (two spawns) | loom-software-engineer (sonnet); off Codex because it runs fixture-backed tests and converges failing pins | loom/src/orchestrator/signals/format/sections_contract_tests.rs, loom/src/orchestrator/signals/tests_size.rs | none | doc/plans/briefs/loom-priority-fixes/signal-defects/w1-baseline.md |
| w2-budget-copy | budget copy from the monitor's constants, holds list, in-file tests | codex terra; text and tests are fully given | loom/src/orchestrator/signals/format/helpers.rs | none | doc/plans/briefs/loom-priority-fixes/signal-defects/w2-budget-copy.md |
| w3-merge-rules | `format_execution_rules_section()` without argument, one merge test | codex terra; one function, one call site, given text | loom/src/orchestrator/signals/section_formatters.rs, loom/src/orchestrator/signals/merge.rs, loom/src/orchestrator/signals/tests_merge.rs | none | doc/plans/briefs/loom-priority-fixes/signal-defects/w3-merge-rules.md |
| w4-feedback | `stage_feedback_due` rename and comment, handover clear, two freeze tests, contract.rs comment | codex terra; given call text; its two freeze tests run later under w1-baseline pass 2 | loom/src/orchestrator/signals/generate.rs, loom/src/orchestrator/signals/generate_feedback_tests.rs, loom/src/orchestrator/signals/contract.rs, loom/src/stage_service/contracts.rs, loom/src/stage_service/contracts_choices_tests.rs | none | doc/plans/briefs/loom-priority-fixes/signal-defects/w4-feedback.md |
| w5-memory | one memory section across fresh, recovery and distill paths; `is_resumed`; delete the empty-memory box; pins | codex sol; 8 small files with pinned interfaces and exact text; off terra because the path spans three signal kinds | loom/src/orchestrator/signals/types.rs, loom/src/orchestrator/signals/format/sections/recitation.rs, loom/src/orchestrator/signals/format/sections/semi_stable.rs, loom/src/orchestrator/signals/format/section_boxes.rs, loom/src/orchestrator/signals/recovery_format.rs, loom/src/orchestrator/signals/recovery_sections.rs, loom/src/orchestrator/signals/tests_cache.rs, loom/src/orchestrator/signals/recovery_signal_tests.rs | none | doc/plans/briefs/loom-priority-fixes/signal-defects/w5-memory.md |

**Planned edits of pinned tests**

| Test file | What it pins | Edit | Owner |
| --- | --- | --- | --- |
| `signals/tests_cache.rs` `test_signal_subagent_timeout_section_gated` (about line 413) | `ADVISORY` in the budget section | needles become `kills the session` and `re-queues the stage` | w5-memory (owns the file) |
| `signals/tests_cache.rs` (about lines 150-165) | the `## Stage Memory` of the semi-stable section sits before `## Target` | exactly one `## Stage Memory`, after `## Target` and `## Immediate Tasks` | w5-memory |
| `signals/tests_cache.rs` `test_signal_contains_session_memory_section_for_standard_stages` | `SESSION MEMORY REQUIRED`, `RECORD AS YOU GO`, `NEVER use 'loom knowledge'` | unchanged (the table text is byte for byte); adds a count of exactly one `## Stage Memory` | w5-memory |
| `signals/recovery_signal_tests.rs` (about line 104) | `## Stage Memory` present in a recovery signal | adds: a crash recovery signal with no memory holds the empty-memory paragraph once and one `## Stage Memory`; one with memory does not hold it; a recovered `KnowledgeDistill` signal holds one `## Stage Memory`, no `loom memory note` and no box | w5-memory |
| `signals/section_formatters.rs` in-file tests `test_format_execution_rules_both`, `test_format_execution_rules_all` | `Preserve intent from BOTH/ALL branches`, `Do NOT modify code` | replaced by one test: the pointer text, and `Ask the user`, `TodoWrite`, `Preserve intent` absent | w3-merge-rules |
| `signals/tests_merge.rs` (about line 90) | `## Execution Rules` present | adds: `Preserve intent from BOTH branches` once, neither `Ask the user` nor `TodoWrite` | w3-merge-rules |
| `signals/generate_feedback_tests.rs` `feedback_renders_after_a_dispute_of_any_kind` | five counters render feedback | unchanged; new `feedback_is_not_shown_for_a_freeze_refusal_dispute` | w4-feedback |
| `stage_service/contracts_choices_tests.rs` | `admitted_choices_are_saved_and_the_freeze_records_the_test` | unchanged; new `a_passing_freeze_clears_the_refusal_notice` and `a_refused_freeze_keeps_the_refusal_notice` | w4-feedback |
| `signals/format/helpers.rs` in-file tests | none for the budget section | numbers for 450 and 900, no `ADVISORY`, each `STALL_HOLDS` entry rendered | w2-budget-copy |
| `signals/format/sections_contract_tests.rs` | nine section lengths and SHA-256 values; `STAGE_MEMORY_TABLE` import and `check_stage_memory_table` | import and check removed (pass 1); four digests re-recorded (pass 2) | w1-baseline |
| `signals/tests_size.rs` | `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES = 10_509` | the measured floor | w1-baseline |
| `loom/tests/doctrine_guard_contracts.rs`, `signals/tests_brief_rendering.rs`, `signals/tests_working_dir.rs` | `NEVER use 'loom knowledge' in this stage`, box markers, `WHERE COMMANDS EXECUTE` | unchanged: the table text and the other boxes stay byte for byte | none |
| `signals/tests_guidance_manifest.rs`, `terminal/launch/tests_launch.rs` | stable prefix and BLOCK text | unchanged: no prefix block is touched | none |

**Contracts** (8-point walk of `v2-contracts.md`)

1. Untrusted input: none new; the empty-memory paragraph is fixed text and the handoff pointer line is untouched.
2. Filesystem paths and symlinks: `clear_feedback` removes one path under the stage's dispute directory (`remove_file` removes a link, not its target); covered by the in-file freeze tests, no contract.
3. Process I/O volume: none.
4. Configuration propagation: the budget copy reads `subagent_timeout_secs`; the contract sets two non-default values (450, 900), so a copy with the default typed in fails.
5. Lifecycle and concurrency: fresh against recovered, handed-off and distill signals; contract `one-memory-section-warning-only-when-resumed`.
6. Reachability: `is_resumed` from `format_recitation_section` and `clear_feedback` from `freeze_with_reports` carry `reachable` entries.
7. External data: the monitor's constants are the data the copy mirrors; the in-file test reads them, the contract pins the numbers they produce.
8. Check-then-use and rule scope: one `is_resumed()` decides the warning; the "no nag" rule is applied to the sibling `Knowledge` type and to the recovery path; the feedback gate and the handover clear are covered by in-crate tests, including the refused-freeze sibling case.

Contracts (file `loom/tests/signal_defects_contracts.rs`, black box over `loom::orchestrator::signals::{format_signal_with_metrics, generate_recovery_signal, RecoverySignalContent, EmbeddedContext}`):

- `one-memory-section-warning-only-when-resumed` rejects a gate on empty memory alone (the warning still shows on turn 1), a warning deleted from recovery, a semi-stable table left beside the recited section (two `## Stage Memory`), and a nag or command list left in a distill signal.
- `budget-copy-numbers-come-from-the-monitor` rejects typed-in old figures (900 and 300) and copy that still tells the stage recovery stays with it; it does not require any hold sentence, so it holds before and after `subagent-handback-consumers`.

**Estimate** About 80 minutes on the slowest chain (w1 pass 1 10, wave 25, w1 pass 2 25 with the scoped modules, review 20), about 250,000 tokens (`w1-baseline` pass 2 and the review largest). Neither passes the limits; if pass 2 slips, split the digest and floor re-baseline into its own stage.

### Stage: outer-wall-closures — Close the bypass, web-tool and knowledge-write walls

Necessity: Q2 file overlap. The bypass key, the web-tool denies and the knowledge deny all land in `session_settings/contents.rs`, `sandbox/config.rs`, `sandbox/settings.rs`, `sandbox/settings/policy.rs` and `verify/completion/knowledge.rs`, and the pinned tests of those files move together. The stage depends on no other stage of PLAN-loom-priority-fixes: nothing it needs is built elsewhere in the plan.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 9.3 item 5 (second bullet); 9.5 row 1 | Stage capsules omit `disableBypassPermissionsMode`; only planner sessions set it (`plan_session/sandbox/permissions.rs`) | `capsule_settings` sets `permissions.disableBypassPermissionsMode = "disable"` for every session kind | contract `bypass-mode-disabled-for-every-kind` |
| 9.3 item 6 (web tools); addendum 3.5 "Web tools" | `WebFetch` and `WebSearch` run in Claude Code's own process, outside the Bash sandbox, so `allowedDomains` does not bind them | Both denied in every launched capsule; opt-in per host as `WebFetch(domain:<host>)` and `WebSearch` in a new `sandbox.network.web_tools` list, validated against the same `network` section's own domain grant | contracts `web-tools-are-opt-in-by-host`, `a-web-opt-in-must-be-covered-by-the-network-grant` |
| 9.3 item 6 (`SendMessage`, `ListAgents`) | Peer-session tools | Left allowed: every launched capsule runs with agent teams enabled (the wrapper exports `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` for every kind, `orchestrator/terminal/launch/wrapper.rs`); planner sessions without a team scope already deny them (`plan_session/sandbox/permissions.rs`, `tool_denies`) | one unit test in `tests_capsule_routes.rs` |
| Section 2 item 5; 9.3 item 9; Bug #5; addendum 3.5 "Knowledge write ban" | `apply_knowledge_write_grant` (`sandbox/config.rs`) opens `doc/loom/knowledge/**` on every stage type; both emitters drop every knowledge deny (`names_knowledge_dir`, `sandbox/settings.rs` `edit_deny_rules`, `sandbox/settings/policy.rs` `filesystem_settings`); the plan-writer skill, the README and a comment in `models/stage/sandbox_config.rs` say `worktree-file-guard.sh` blocks knowledge writes, and that script never mentions knowledge | One function decides the grant from (stage type, session kind); `Standard` and `IntegrationVerify` sessions get a directory `denyWrite` plus an `Edit(<dir>/**)` deny; the emitters drop a knowledge deny only when the same config grants the directory; the false sentences are replaced | `knowledge-access-by-session`, `knowledge-deny-reaches-emitted-settings`, `reachable` `knowledge_access` |
| Section 2 item 5, 9.3 item 9a; addendum 4.1 | Rule 12 is enforced nowhere: `verify/completion/knowledge.rs` checks structure only | Completion rejects a `Standard` or `IntegrationVerify` stage whose diff touches the knowledge directory, on the in-process path, the host-verify child (both run `run_checks_with`) and `loom check --static` (`run_gates`) | `knowledge-diff-rejected-on-every-completion-path`, `reachable` entries |
| Dead relative read denies | `policy::deny_read_patterns` drops every entry containing `../`, so `default_deny_read`'s `../../**`, `../.worktrees/**` and `../.loom/work/<secret>` never reach a session; `credential-guard.sh` skips them too (line 551) | `default_deny_read` drops them; a plan or stage `deny_read` entry containing `../` is a validation error | converge-row unit tests |

**Differs from the proposal and from the unhobbling-loom source stage**

| Source or proposal | HEAD | This stage does instead | Why it still resolves the finding |
| --- | --- | --- | --- |
| Put `WebFetch`/`WebSearch` in `SESSION_TOOL_DENIES` | `plan_session/sandbox/permissions.rs` `tool_denies` chains `SESSION_TOOL_DENIES` into every planner session, `assert.rs` requires each entry in the planner deny list, and Authoring and Pressure sessions ask `WebFetch` and allow `WebSearch`; a deny outranks both | A second constant `SESSION_WEB_DENIES: [&str; 2]` in `contents.rs`, read only by `capsule_deny_rules`; `SESSION_TOOL_DENIES` is unchanged | Every launched capsule denies the tools; planner sessions keep their rules |
| Opt in with an `allow` rule next to the default deny | Claude Code evaluates deny, then ask, then allow; an allow cannot carve an exception out of a deny; a bare `WebFetch` deny removes the tool; a `WebFetch(domain:<host>)` rule in settings also adds `<host>` to the sandbox's allowed domains (permissions documentation, "Allow or deny every fetch") | With at least one opted host the bare `WebFetch` deny is not emitted and each host is allowed as `WebFetch(domain:<host>)`; `WebSearch` is denied unless opted in; a host must lie inside the same network section's `allowed_domains` or `additional_domains`, so the allow never widens Bash egress beyond the plan | Without an opt-in both tools are removed. With one, the listed hosts need no prompt. See Residuals for the unlisted hosts |
| Scope the knowledge grant by stage type only | `merge_config` has no session kind; a merge resolver of a `Standard` stage runs `loom knowledge sync --structural-only` and stages `INDEX.md` (`orchestrator/signals/merge/task.rs`, line 64) | Grant keyed to (stage type, session kind): a `Merge` session always holds it; `merge_config_for` takes the kind, `merge_config` keeps its signature | Stage-type-only scoping would break every merge that touches knowledge |
| Dropping the allow removes write access | The worktree is writable by default and both emitters erase every knowledge deny today | The merged config carries a deny spelled as the directory (no glob; Linux bubblewrap skips `/**` globs); `denyWrite` carries it as is, `permissions.deny` carries `Edit(<dir>/**)` | The deny reaches the capsule in both layers |
| Completion refusal tells the agent to `git checkout <target> -- <path>` | A `Standard` or `IntegrationVerify` capsule now denies writes to that directory in the OS sandbox and the `Edit` layer, so `git checkout` or `git rm` of those paths fails inside it | The refusal names the rule and the paths, says the change came from outside the sandbox (a native Codex worker, or a commit from before the rule), and gives two routes: a worker outside the sandbox reverts it, or `loom stage block` | A remedy the capsule forbids would strand the stage |
| `package-cache-isolation` removed the home cache grants first | Not in this plan; `PACKAGE_MANAGER_CACHE_WRITE_PATHS` is still emitted by `sandbox/settings/policy.rs` `allow_write_settings` | `dependencies: []`; the cache lines are left untouched, edits stay on the knowledge, bypass and web lines | Independent of cache handling |
| Host grammar parsed twice (capsule ignores bad entries, validation rejects them) | Two parsers would drift | One parser and one coverage rule in `loom/src/models/stage/web_tools.rs` as `NetworkConfig` methods; the capsule emits only entries that are valid and covered, validation reports every other entry | A plan that skipped validation still cannot widen egress |

**Design**

1. Bypass (row `web-opt-in`). `session_settings/contents.rs::capsule_settings` writes `settings["permissions"]["disableBypassPermissionsMode"] = "disable"` after `build_settings`, for every `SessionType`. `sandbox/settings.rs::generate_settings_json` is unchanged (the planner sets the key itself, `permissions.rs:107`). `sandbox/config.rs::validate_config` already rejects `permission_mode: bypass-permissions`; this closes the in-session switch.
2. Web tools.
   - `pub(crate) const SESSION_WEB_DENIES: [&str; 2] = ["WebFetch", "WebSearch"];` in `contents.rs` beside `SESSION_TOOL_DENIES`; the doc comment of `SESSION_TOOL_DENIES` (which says the web tools "stay allowed") is rewritten.
   - `NetworkConfig` gains `#[serde(default)] pub web_tools: Vec<String>` (`models/stage/sandbox_config.rs`). Entry forms, exact and case-sensitive, no surrounding whitespace: `WebSearch`, `WebFetch(domain:<host>)`. `<host>`: at most 253 bytes; an optional single leading `*.`; then one or more labels joined by `.`, each 1 to 63 bytes of `a-z0-9-`, not starting or ending with `-`. No uppercase, port, scheme, trailing dot, or bare `*`. A stage's own `network` section replaces the plan's whole, as for the other network keys.
   - New `loom/src/models/stage/web_tools.rs` (declared `mod web_tools;` in `models/stage/mod.rs`) with inherent methods on `NetworkConfig`: `web_search_enabled(&self) -> bool`; `web_fetch_hosts(&self) -> Vec<&str>` (entries valid under the grammar and covered by the coverage rule); `web_tool_errors(&self) -> Vec<String>` (one message per entry that is malformed or uncovered).
   - Coverage rule, over `allowed_domains` plus `additional_domains` of the same section, trimmed and compared lower-case. A host `h` is covered when some domain entry `d` satisfies: `d == h`; or `d == "*"`; or `d` starts with `*.` and `base(h)` is a proper subdomain of `d`'s suffix, where `base(h)` is `h` without its own leading `*.` and "proper subdomain" means `base(h)` ends with `.` plus the suffix. Examples: `docs.rs` is covered by `*.rs`, by `docs.rs`; `rs` is not covered by `*.rs`; `*.docs.rs` is covered by `*.rs` and by `*.docs.rs` but not by `docs.rs`.
   - Error messages: malformed: `web_tools entry '<entry>' is not valid; use WebSearch or WebFetch(domain:<host>) with a lower-case DNS name or *.<name>`; uncovered: `web_tools entry '<entry>' names a host outside sandbox.network.allowed_domains and additional_domains; Claude Code adds a WebFetch domain rule to the sandbox's allowed hosts, so it must not widen them`.
   - New `session_settings/contents/web_tools.rs`: `pub(super) struct WebOptIns { pub fetch_rules: Vec<String>, pub search: bool }` and `pub(super) fn web_opt_ins(network: &NetworkConfig) -> WebOptIns`. `capsule_deny_rules` appends `WebSearch` unless `search`, and `WebFetch` unless `fetch_rules` is non-empty; `capsule_settings` extends `/permissions/allow` with `fetch_rules` and, when `search`, `WebSearch`.
   - `plan/schema/validation/sandbox_rules.rs`: `validate_network_config` pushes one `ValidationError` per `web_tool_errors()` message, at plan and stage level, each section against its own lists.
   - Planner sessions are untouched. An operator-approved `WebFetch` rule in `permissions.allow` (`inputs.approved`) is shadowed by the default deny unless the plan opts in.
3. Knowledge write access.
   - `sandbox/config.rs`: `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum KnowledgeAccess { Write, ReadOnly }`; `pub fn knowledge_access(stage_type: StageType, kind: SessionType) -> KnowledgeAccess`; `pub fn merge_config_for(plan, stage_config, stage_type, kind: SessionType, docs_root) -> MergedSandboxConfig`; `merge_config` keeps its signature and delegates with `SessionType::Stage`; `fn apply_knowledge_access` replaces `apply_knowledge_write_grant`; `pub(crate) fn grants_knowledge_write(config) -> bool`. `KnowledgeAccess`, `knowledge_access` and `merge_config_for` are `pub` and re-exported from `sandbox/mod.rs` (the external test crate `loom/tests/knowledge_grant_contracts.rs` reaches them; `sandbox::config` is private), as is `stage_sandbox_for`.
   - Rule: `Write` for a `Merge` session of any stage type, and for `Stage` or `Knowledge` sessions of `Knowledge` and `KnowledgeDistill` stages; `ReadOnly` for everything else (`Standard` and `IntegrationVerify`, every `Adjudication` and `Contract` session).
   - `ReadOnly` removes every `allow_write` entry at or beneath the knowledge directory and every `deny_write` entry at or beneath it (component-boundary match, not a string prefix), then pushes one `deny_write` entry spelled as the directory (`root.knowledge()`, no glob) unless an authored `deny_write` entry with no glob character equals the directory or one of its ancestors (a deny beneath a denied directory aborts bubblewrap; a glob ancestor such as `doc/**` is skipped by bubblewrap and does not count). `Write` keeps today's behaviour with the same boundary match.
   - `sandbox/merge_resolver.rs`: `stage_sandbox_for(work_dir, stage, kind)`; `stage_sandbox` keeps its signature (kind `Stage`); `worktree_write_denies` merges with `SessionType::Merge` (its two callers are merge commits: `orchestrator/core/inbox_drain/commit.rs` `guarded_paths` and `orchestrator/signals/merge.rs`), so the guarded globs never include the directory. `launch/prepare.rs::session_sandbox` calls `stage_sandbox_for(work_dir, stage, kind)`.
   - `sandbox/settings.rs::edit_deny_rules` and `sandbox/settings/policy.rs::filesystem_settings` drop a knowledge-directory deny only when `grants_knowledge_write(config)`; otherwise `denyWrite` carries the entry as written and `permissions.deny` carries `Edit(<entry>)` for a glob entry and `Edit(<entry>/**)` for the bare directory. Both stale comments are rewritten.
   - `models/stage/sandbox_config.rs`: the comment in `default_deny_write` that cites `apply_knowledge_write_grant` and `worktree-file-guard.sh` is replaced (no file guard enforces the rule; the OS sandbox, the `Edit` deny and the completion check do); `default_deny_read` drops `../../**`, `../.worktrees/**` and the `../.loom/work/` prefix. `default_deny_write`'s `../../**` stays (the merge-resolver release logic and signal summaries use it).
   - `sandbox_rules.rs`: a plan or stage `deny_read` entry containing `../` is an error ``deny_read entry `<entry>` contains ../; session settings drop such entries (sandbox/settings/policy.rs deny_read_patterns), so it would deny nothing``; the knowledge `deny_write` warning fires only for a stage of type `knowledge` or `knowledge-distill` (stage level) or a plan holding one (plan level), message `Warning: <scope> deny_write entry '<entry>' is ignored for knowledge and knowledge-distill stages and for merge sessions: they write <dir>/** through loom knowledge. Every other session is already denied that directory, so the entry only matters there as a duplicate.`
4. Completion. `verify/completion/knowledge.rs::check(worktree, target, stage: &Stage)` fails a `Standard` or `IntegrationVerify` stage whose diff since the merge base touches the knowledge directory of the configured docs root, with the message of `verify/completion/knowledge_scope.rs::knowledge_scope_refusal(stage, target, paths) -> anyhow::Error`; other stage types keep structure validation. Both call sites (`mod.rs::run_checks_with`, `static_gates.rs::run_gates`) pass the stage. The decision keys on stage type only. `commands/knowledge/grant_hint.rs::explain_denied` wraps a permission-denied or read-only-filesystem error from `loom knowledge update`, `replace-section` and `delete-section` with the memory-note alternative.

INVARIANTS: every capsule (stage, contract, knowledge, merge, adjudication) carries `disableBypassPermissionsMode: "disable"`; `WebFetch` and `WebSearch` are denied in every launched capsule unless the section's `web_tools` opts in, a `WebFetch` opt-in never emits the bare deny and never names a host outside the same section's own domain grant, and `SESSION_TOOL_DENIES` never holds either tool; knowledge write access is decided in exactly one function from (stage type, session kind), a merged config grants or denies the directory and never both, a merge session always holds the grant and its guarded globs never include the directory, a deny is never emitted beneath another emitted deny directory; the completion rejection keys on stage type only, never on declared files and never on path spelling alone, so a configured docs root is covered.

**Residuals**

1. Opt-in leaves unlisted hosts to the permission mode. With at least one `WebFetch(domain:<host>)` opt-in the bare `WebFetch` deny is gone (deny would shadow the allow), unlisted `WebFetch` hosts have no allow rule and fall to the stage's permission mode (the auto-mode classifier). No hook guards `WebFetch` at HEAD, so nothing hard-denies them; this is stronger than today (any host once any domain is granted) and weaker than a deny. A stage that wants no `WebFetch` at all leaves `web_tools` empty.
2. The knowledge deny binds Claude Code capsules. A native Codex worker runs under Codex's own sandbox and can write the directory; the completion rejection is the barrier there, and the refusal says so.
3. `loom knowledge sync`, `annotate` and `bootstrap` run in a read-only session fail with the bare OS error; only `update`, `replace-section` and `delete-section` get the hint.
4. Reads of the knowledge directory stay open for every session (Knowledge Brief, `loom knowledge context`).
5. The `tools:` front matter of `agents/loom-software-engineer.md`, `agents/loom-senior-software-engineer.md` and `agents/loom-lead-engineer.md` still lists `WebFetch` and `WebSearch`; a capsule deny outranks it and the lines are harmless. They are not edited.

**Doctrine sentences this stage makes false (owned here)**

| File | Sentence or surface | Edit |
| --- | --- | --- |
| `skills/loom-plan-writer/SKILL.md` (line 348) | "Every stage's sandbox grants writes to `doc/loom/knowledge/**` ... `worktree-file-guard.sh` blocks Write and Edit on knowledge files" | Only knowledge and knowledge-distill stage sessions and merge resolvers write the directory; every other session has it denied in both layers and completion rejects a diff touching it; plus one sentence on `network.web_tools` |
| `skills/loom-plan-writer/references/sandbox.md` | Network section and "Configuration shape" YAML | Add `web_tools` to the YAML and a short paragraph: default deny, the two entry forms, the coverage rule, the residual |
| `README.md` (line 1475 note) | Same false sentence, plus the capsule tool-deny list omits the web tools | Rewrite the knowledge note; add `WebFetch` and `WebSearch` to the denied tools with the opt-in; add `web_tools: []` to the sandbox YAML sample (line 1471); one sentence in "Permission Mode" (line 1544) that every capsule disables bypass mode |
| `loom/src/models/stage/kinds.rs` | `StageType::IntegrationVerify` doc: "Can use `loom memory` and `loom knowledge` (for curating memories)" | Can use `loom memory`; its sandbox denies the knowledge directory and completion rejects a knowledge diff |

Searched and left unchanged: `CLAUDE.md.template`, `AGENTS.md.template` (rule 12 already says a stage records stale knowledge as a memory), `commands/`, `codex/`, `plan-plugin/`, `agents/` (only the `tools:` lines above), `loom/src/orchestrator/signals/**` (standard and integration-verify signals already say "NEVER use 'loom knowledge' in this stage", `format/sections/semi_stable.rs:109`). Knowledge files under `doc/loom/knowledge/**` are not edited by a standard stage; the stale claims are carried as `stale-knowledge:` memory notes (see the MEMORY block of the stage).

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| web-grammar | `web_tools` key, host grammar and coverage rule as `NetworkConfig` methods, dead `../` read defaults, comment, the three struct-literal sites | codex astra, algorithmically hard (host grammar and egress coverage decide what a capsule allows) | loom/src/models/stage/sandbox_config.rs, loom/src/models/stage/web_tools.rs, loom/src/models/stage/mod.rs, loom/src/sandbox/settings/tests.rs | Runs first and alone: the frozen lib contracts name `NetworkConfig::web_tools`, so the lib test binary does not compile before it lands. Touches `sandbox/settings/tests.rs` only at the three `NetworkConfig { .. }` literals (`web_tools: vec![]`) | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/web-grammar.md |
| web-opt-in | bypass key, web denies and allows, `SESSION_WEB_DENIES`, validation call, `../` read-deny error, warning scope | codex astra, algorithmically hard (trust decision over generated settings) | loom/src/orchestrator/terminal/launch/session_settings/contents.rs, loom/src/orchestrator/terminal/launch/session_settings/contents/web_tools.rs, loom/src/plan/schema/validation/sandbox_rules.rs | Starts after web-grammar returns; calls its three `NetworkConfig` methods | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/web-opt-in.md |
| knowledge-access | `KnowledgeAccess`, `knowledge_access`, `merge_config_for`, `apply_knowledge_access`, `grants_knowledge_write`, merge resolver kind, `session_sandbox` | codex astra, algorithmically hard (permission decision keyed on stage type and session kind; 3 substantive file-sized changes, `sandbox/mod.rs` is a re-export) | loom/src/sandbox/config.rs, loom/src/sandbox/mod.rs, loom/src/sandbox/merge_resolver.rs, loom/src/orchestrator/terminal/launch/prepare.rs | Starts with web-opt-in, after web-grammar; pins `pub(crate) fn grants_knowledge_write(config: &MergedSandboxConfig) -> bool` in `sandbox/config.rs`, called by `knowledge-emitters`; frozen `loom/tests/knowledge_grant_contracts.rs` (an external test crate: does not compile until both rows land) | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/knowledge-access.md |
| knowledge-emitters | Contradiction guard in `edit_deny_rules` and `filesystem_settings` | codex astra, algorithmically hard (bubblewrap nesting, deny emitted in both layers; two files) | loom/src/sandbox/settings.rs, loom/src/sandbox/settings/policy.rs | Starts with web-opt-in, after web-grammar; calls `grants_knowledge_write` written by `knowledge-access`; a compile error naming only that symbol is expected until both return | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/knowledge-emitters.md |
| completion-rejection | `knowledge::check` stage argument, `knowledge_scope_refusal`, both call sites | codex astra, algorithmically hard (completion gate on two paths) | loom/src/verify/completion/knowledge.rs, loom/src/verify/completion/knowledge_scope.rs, loom/src/verify/completion/mod.rs, loom/src/verify/completion/static_gates.rs | Starts with web-opt-in; frozen `knowledge_contract_tests.rs` | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/completion-rejection.md |
| knowledge-hint | `explain_denied` and its three call sites | codex terra (every decision settled in the brief) | loom/src/commands/knowledge/mod.rs, loom/src/commands/knowledge/grant_hint.rs | Starts with web-opt-in | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/knowledge-hint.md |
| doctrine | the four doctrine surfaces above | codex terra (sentences quoted in the brief) | skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/sandbox.md, loom/src/models/stage/kinds.rs | Starts with web-opt-in; no compile dependency | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/doctrine.md |
| converge | the flipped pinned tests, new unit tests, and contract convergence | loom-software-engineer (sonnet): fixture-backed test convergence; Codex runs no fixture tests | loom/src/sandbox/config/tests.rs, loom/src/plan/schema/tests/validation_tests.rs, loom/src/plan/schema/validation/criterion_hazards/docs_root_tests.rs, loom/src/orchestrator/terminal/launch/tests_launch_capsule.rs, loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs, loom/src/orchestrator/terminal/launch/tests_capsule.rs, loom/src/orchestrator/signals/generate_missing_allow_write_tests.rs | Starts after all codex rows return; after the codex units return, owns loom/src/sandbox/settings/tests.rs (from web-grammar) and every codex-written file, edited only to make a failing test or contract pass (it is the fix round for codex code) | doc/plans/briefs/loom-priority-fixes/outer-wall-closures/converge.md |

Order: `web-grammar`; then `web-opt-in`, `knowledge-access`, `knowledge-emitters`, `completion-rejection`, `knowledge-hint` and `doctrine` together (six Codex units; `knowledge-access` and `knowledge-emitters` compile only together, and an error naming only `grants_knowledge_write` is expected until both return); then `converge`. Contract files are frozen by the contract session before any row starts; the `mod` scaffold lines they add in parent modules (`launch/mod.rs`) are kept.

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs `the_agent_team_web_and_core_tools_stay_allowed` (line 60) | `WebFetch`/`WebSearch` allowed under `default_sandbox()` | Split: agent-team and core tools stay allowed for every kind; web tools are denied by default; add one test that no capsule denies `SendMessage` or `ListAgents` |
| loom/src/orchestrator/terminal/launch/tests_capsule.rs `every_kind_gets_exactly_the_section_10_write_denies_for_its_location` (line 334), consts `TOOL_DENIES` (line 280) and the per-location denies | Exact `/permissions/deny` and `denyWrite` sets of every kind under `default_sandbox()` (a `Standard` merge) | `TOOL_DENIES` gains `WebFetch WebSearch`; the expected `denyWrite` gains `doc/loom/knowledge` and the expected deny set `Edit(doc/loom/knowledge/**)` for every kind and location |
| loom/src/orchestrator/terminal/launch/tests_launch_capsule.rs `a_merge_session_keeps_the_absolute_write_denies_in_its_merged_config` (line 299) | exact `deny_write` of the `Stage` session | Stage list gains `doc/loom/knowledge` at the end; Merge list unchanged |
| loom/src/sandbox/config/tests.rs `test_merge_config_integration_verify_stage` (174) | IntegrationVerify holds the grant | Assert no grant and the directory deny; add a Merge-kind `Standard` case and a docs-root `docs` `Standard` case |
| same file `test_default_deny_read_contains_worktree_escape_patterns` (338), `default_deny_read_carves_out_daemon_secrets` (357) | `../../**`, `../.worktrees/**` and the `../.loom/work/` secrets are in `default_deny_read` | Assert absence of every entry containing `../`; the secrets loop covers the `.loom/work/` prefix only |
| same file `test_merge_config_knowledge_stage` (107), `test_merge_config_grants_the_knowledge_dir_of_a_docs_root` (146) | Knowledge stage holds the grant, authored deny stripped | Unchanged; they keep passing |
| loom/src/sandbox/settings/tests.rs `every_stage_type_can_write_the_knowledge_directory` (710) | all four stage types emit the allow and no deny | Rename `knowledge_write_access_follows_the_stage_type`; split by stage type; `Standard` and `IntegrationVerify` emit the deny in `denyWrite` and `permissions.deny` |
| same file `plan_authored_knowledge_deny_write_is_dropped_and_grant_added` (768) | authored deny stripped on a `Standard` stage | Switch to `KnowledgeDistill`; add the `Standard` counterpart (authored entry replaced by the single directory entry) |
| same file `test_deny_write_parent_traversal_not_in_os_sandbox` (463) | hand-built config with `doc/loom/knowledge/**` in `deny_write` and no allow: the entry never reaches either list | Expect it in `denyWrite` and as `Edit(doc/loom/knowledge/**)`; add the contradiction case (deny plus an `allow_write` knowledge entry) where it is dropped |
| same file `test_build_settings_scrubs_stale_knowledge_dir_deny_from_existing` (1117) | inherited knowledge denies scrubbed | Unchanged; add a `ReadOnly` case with exactly one `Edit(<dir>/**)` |
| same file, three `NetworkConfig { .. }` literals (lines 238, 402, 622) | struct literal without `web_tools` | `web_tools: vec![]` (row `web-grammar`) |
| loom/src/plan/schema/tests/validation_tests.rs (lines 658 to 723, three `check_sandbox_recommendations` tests), loom/src/plan/schema/validation/criterion_hazards/docs_root_tests.rs (lines 46 to 78) | warning `is ignored` for any knowledge deny | Fixtures gain a `knowledge` or `knowledge-distill` stage; add the `Standard`-only no-warning case and the `../` `deny_read` error case; add grammar edge cases for `web_tools` |
| loom/src/orchestrator/signals/generate_missing_allow_write_tests.rs `summary_inherits_plan_and_respects_network_override` (line 96) | `summary.deny_write == ["protected/**"]` for a default stage | Expect `["protected/**", "doc/loom/knowledge"]` |
| loom/src/verify/completion/knowledge.rs inline tests | `check(worktree, target)` | New `stage` argument (row `completion-rejection`, same file as the production change) |
| loom/tests/integration/relay_commit_e2e.rs, loom/tests/sandbox_route_contracts.rs, loom/tests/daemon_completion_contracts.rs, loom/tests/integration/capsule.rs, loom/src/stage_cache/session_contract_tests.rs, loom/src/stage_cache/session_tests.rs, loom/src/orchestrator/signals/format/sandbox_section.rs tests, loom/src/plan_session/sandbox/tests_kinds.rs, loom/tests/plan_session_sandbox_contracts.rs | build `Standard` configs or planner denies for other keys | Not expected to change; `converge` runs them and reports any failure by name |

**Contracts**

Risk checklist: (1) Untrusted input: plan YAML `web_tools` entries and hosts reach a settings rule; `a-web-opt-in-must-be-covered-by-the-network-grant` carries a malformed spelling, a `*` host and an uncovered host. (2) Paths and symlinks: the knowledge directory is resolved from the docs root at runtime; a docs root `docs` runs through the knowledge contracts. (3) Scale: none. (4) Configuration propagation: a stage-level `network` replaces the plan's, so `web-tools-are-opt-in-by-host` opts in at stage level; docs root `docs`. (5) Lifecycle: a merge session of a `Standard` stage keeps the grant (`knowledge-access-by-session`). (6) Reachability: the `reachable` entries; the host-verify path through `run_completion_checks`. (7) External data: Claude Code's rule semantics (deny, ask, allow order; `WebFetch(domain:...)` spelling and sandbox side effect; `disableBypassPermissionsMode`) come from its permissions documentation, re-read at authoring time. (8) Check-then-use and rule scope: the bypass key and web denies apply to every kind (contracts iterate all five), the knowledge rule to sibling session kinds.

Why each contract exists: `bypass-mode-disabled-for-every-kind` rejects setting the key in the stage branch only; `web-tools-are-opt-in-by-host` rejects adding the tools to `SESSION_TOOL_DENIES` (planner sessions lose their ask and allow), emitting the bare deny next to a domain allow (the allow is shadowed and the opt-in is dead) and re-allowing the bare tool once any domain is granted; `a-web-opt-in-must-be-covered-by-the-network-grant` rejects an opt-in that silently widens Bash egress; `knowledge-access-by-session` rejects a grant keyed only to stage type (merge resolvers lose `INDEX.md`) or only to session kind; `knowledge-deny-reaches-emitted-settings` rejects an emitter that keeps erasing the deny; `knowledge-diff-rejected-on-every-completion-path` rejects a path-only rule, a structure-only check, a hard-coded docs root and a rule on one completion path only. Every contract drives real generated settings or a real scratch git repository, so all are fixture-backed and converge in the `converge` row.

**Estimate**

Slowest chain: `web-grammar` (about 10 min), then `knowledge-access` (about 18 min: three substantive file-sized changes at about 6 minutes; every astra unit is at most about 18 minutes), then `converge` (about 35 min): about 65 minutes, expected context 350,000 to 420,000 tokens across workers. Neither passes 90 minutes or 300,000 tokens of main-session context (250,000 per worker).

Use parallel subagents and skills to maximize performance.

### Stage: brittle-checks — Comment- and literal-aware stub and assertion scanning

Necessity: Q4 context and Q2 isolation. No other stage of this plan touches `loom/src/verify/goal_backward/artifacts.rs` or `loom/src/verify/integrity/`; the design (one shared lexer, two consumers, per-language tables, three doctrine surfaces) is large enough to stand alone, and it has no dependency.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Item | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 9, `artifacts.rs` | Raw `content.contains` over eight markers on every non-Markdown file fires on comments, string literals, identifiers and fixtures | The stub check lexes the file and counts a marker only as a comment marker or a code-position placeholder; files with no scanner skip it | `stub-words-in-literals-and-identifiers-pass`, `file-without-scanner-skips-stub-check` |
| 9, `artifacts.rs` (false negative) | The eight markers are Rust, Python and JavaScript idioms; Kotlin `TODO(`, Go `panic("not implemented")`, `<!-- TODO -->` pass today | Per-language placeholder table and comment markers for every adapter language and the common config and markup formats | `stub-comments-and-placeholder-bodies-fail` |
| 9, `statements.rs` | Block comments stay code: comment edits change keys, a bracket in a comment closes depth early (truncates the statement, hiding an edit) or opens it (spans later tests) | The scanner consumes the shared lexer's spans; block comments are dropped like line comments | `assertion-scan-ignores-comment-and-literal-noise`, `assertion-scan-lists-weakened-and-commented-out-assertions` |
| 9, `statements.rs` | An assertion-regex match inside a comment or string starts a statement. Deleting dead commented code raises; commenting out a live `assert_eq!(a, b);` as `// assert_eq!(a, b);` leaves an identical statement, so it cancels and raises nothing | A match whose first byte is not code is not a statement | same two contracts |
| 9, `statements.rs` | Literal forms the scanner does not know leave a bracket open: JavaScript regex literals, Kotlin, Scala, Java, Swift and Dart triple quotes, C++ digit separators, Scala symbols, C# verbatim strings, Go raw strings ending in a backslash, Ruby `=begin`; a docstring word `assert` starts a scan inside a string | The lexer knows each form; the scanner never restarts string state mid-file | `assertion-scan-ignores-comment-and-literal-noise` |
| 9, doctrine | README, the wiring-test skill and the v2 contracts reference describe the old stub list, the Markdown exemption, the substring scan and the old statement definition | Each sentence is rewritten to the new rules (table under Design) | `rg` criteria on the three files plus the two doctrine pin tests |

**Differs from the proposal**

| Source design says | HEAD shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| The scanner "mishandles unclosed brackets inside strings" | Ordinary strings are handled: `statements.rs` `Quote::opening` -> `Scanner::string_char` -> `Quote::consume`, pinned by `semicolon_in_string_and_two_assertions` and `rust_char_literal_holding_a_quote_does_not_open_a_string`. The leaks are literal forms with no rule (list above) | Adds those rules and keeps a regression test for ordinary strings | The bracket leak is closed at its causes |
| Matches inside strings and comments are a false-positive source | They are also a false negative: a live assertion commented out cancels itself (`assertion_statements` keys the comment match by the same text) | Skips matches that start in a comment or literal | Commenting out now removes a statement and raises |
| Stub markers "trigger on comments" as a defect | A comment that begins with `TODO` or `FIXME` is the marker | Comments still count when the marker is a comment's first word or is followed by `:` or `(`; prose that merely mentions the word does not | Real stubs still fail, mentions pass |
| Fix means a smarter check of the same eight words | Eight words are three languages' idioms | Adds each adapter language's placeholder idiom | The check covers every language loom scans |
| Source stage left README and the two skills to other owners | This plan has no doctrine stage | This stage owns and edits them | No sentence the new rules falsify survives |

Carried over unchanged from the source design: the contracts, the INVARIANTS line, the `reachable` entries and the per-language scope. Dropped: the dependency on `knowledge-corrections`. Knowledge files that restate the old rules are corrected by a knowledge stage from the stale-knowledge notes, not here.

**Design**

Foundation first (`lexer-engine`), then the consumers.

- New module `loom/src/verify/lexical/` (`pub(crate) mod lexical;` added to `loom/src/verify/mod.rs`): `Syntax` (`for_id`, `for_path`, `id`), `Span { kind: LineComment | BlockComment | Literal, start, end }`, `lex_spans(content, &Syntax) -> Vec<Span>`, `span_at(&[Span], offset) -> Option<&Span>`. Bytes outside spans are code. One forward pass, O(n). Syntax ids: the registry language ids (`rust typescript javascript python go java kotlin scala csharp ruby php swift elixir c cpp dart`; `typescript` is `javascript`) plus `hash` (sh, bash, zsh, yaml, yml, mk, Dockerfile, Makefile), `toml`, `css`, `scss` (also less), `markup` (html, xml, svg, vue, svelte), `sql`. Any other file type (Markdown, JSON, text, lock files, binaries) has no scanner.
- Per-syntax rules are data in `syntaxes.rs`: comment leaders and nesting (Rust, Kotlin, Scala, Swift and Dart nest), literal openers with escape and multi-line flags (triple quotes for Java, Kotlin, Scala, C#, Swift, Dart, Python, Elixir; Go backtick without escapes; C# `@"`), the Rust and Scala char-literal rule (moved from `statements.rs`), the C++ digit-separator rule, the JavaScript regex-literal rule bounded to 1024 bytes. Unterminated single-line literals end at the line break, so a stray quote costs one line; an unterminated block comment or multi-line literal ends at end of file. Documented limits: heredocs, Swift `#"`, C++ `R"d(`, JavaScript template-literal interpolation nesting, Ruby `%q()`, Elixir sigils.
- `statement-scanner`: `assertion_statements` lexes the file once; a match whose first byte lies in a span is skipped; `Scanner` walks the spans (line comment: dropped; block comment: one space; literal: verbatim, invisible to depth and statement end); `display_text`, `statement_start`, `prefix_boundary` and `edits::normalize` all use the same spans. `Statement { text, key, start, end }`, `normalize`, `statements_of`, `lost_statements` keep their signatures. `count.rs` (`TI-assert`, `TI-decl`) stays line-based on purpose: its totals are the coarse backstop, and the commented-out case is now caught by `TI-edit`.
- `stub-check`: `goal_backward/artifacts/stubs.rs` with `find_stub_marker(path, content) -> Option<StubMarker { text, line }>`; `check_artifact_file` calls it. Comment marker: `TODO` or `FIXME` as a whole word that is the first word of a comment line or is followed by `:` or `(`. Placeholder body: a per-syntax regex whose first byte is code. No scanner: no stub check; existence and emptiness still apply; a plan wanting content checks on such a file uses `wiring` or an acceptance command. The gap text gains the line number.
- Pattern copied: `loom/src/verify/integrity/statements.rs` `Quote` and `rust_char_literal` (moved, not duplicated). Property not copied: a lexer keyed on the testrun profile name with `'` ending only at a line break and triple quotes for one language.

Doctrine sentences made false at HEAD, all owned by `doctrine-sync`:

| File | Sentence at HEAD (heading or location) | New meaning |
| --- | --- | --- |
| `README.md` | section "Verification that outlives the agent's opinion", `artifacts` bullet: "stub detection rejects `TODO`, `FIXME`, `unimplemented!`, `todo!`, `pass`, `NotImplementedError`" | Stub detection rejects a `TODO` or `FIXME` comment marker and a placeholder body in code (`todo!()`, `raise NotImplementedError`, `TODO("...")` and the other per-language forms); a word in a string or identifier does not count; a file with no scanner is not checked. Must contain the phrase `placeholder body` |
| `README.md` | section "Verification Is Enforced, Not Self-Reported": "a file that exists but contains `TODO`, `FIXME`, `unimplemented!`, `todo!`, a bare `pass`, or `raise NotImplementedError` does not count as delivered" | Same rule; "a bare `pass`" is dropped (the code never rejected it) |
| `skills/loom-wiring-test/SKILL.md` | `artifacts` section: gap list "contains a stub pattern" with the eight-marker block, "Markdown files skip stub detection", "Stub matching is a plain substring scan" | Replace the block with the two marker kinds and the per-language placeholder list; state that a file type with no scanner (Markdown, JSON, text, lock files) gets no stub check and that a marker word in a string, identifier or prose comment is fine. Must contain the phrase `no scanner` |
| `skills/loom-wiring-test/SKILL.md` | Checklist: "`artifacts` are specific implementation files that contain no stub text and aren't markdown-exempt where you needed stub detection" | Specific implementation files in a language loom scans; a file type with no scanner gets no stub check |
| `skills/loom-plan-writer/references/v2-contracts.md` | Section 5, `TI-edit-<path>` bullet: statement "ends at the first `;` or line break at bracket depth zero outside string literals; comments, whitespace and trailing commas outside strings do not count" | A match of the assertion pattern inside a comment or a string literal starts no statement (so commenting an assertion out removes it and raises); block and line comments, string, raw-string and regex literal forms of the language never change depth or end; comments, whitespace and trailing commas outside strings do not count. Must contain the phrase `starts no statement`, and keep the needles `assertion statement`, `loosens`, `loom hook reviewer-brief` that `tests_doctrine_v2` pins |

Searches run at HEAD for other restatements (`rg` over README, `skills`, `agents`, `commands`, `codex`, `plan-plugin`, templates, `web/src`, `loom/src`): `skills/loom-before-after/SKILL.md` ("no stub text") and `skills/loom-plan-writer/SKILL.md` ("no stub text") stay true; `skills/loom-python/SKILL.md` is unrelated. `doc/loom/knowledge/architecture/plan-lifecycle-and-fields.md`, `patterns/stage-lifecycle-and-verification.md` and `architecture/verification-v2-gates.md` restate the old rules and are knowledge files: they go through stale-knowledge notes.

INVARIANTS: one lexer (`verify::lexical::lex_spans`) classifies each byte of a file as code, comment or literal exactly once, and the stub check, the statement scanner, the statement display text and the statement key all consume that classification; a stub marker counts only in a comment (a comment line starting with the word, or the word followed by `:` or `(`) or as a placeholder pattern whose first byte is code; an assertion match counts only when its first byte is code, so commenting out an assertion removes a statement (raises) while editing a comment, or a literal outside any statement, changes no key; a literal or comment inside a statement never changes its depth, its end or (comments) its key, and literal text stays verbatim in the key; an unterminated single-line literal ends at the line break and an unterminated block comment or multi-line literal ends at end of file without reclassifying earlier bytes; regex-literal recognition is bounded at 1024 bytes per candidate so lexing stays linear; a file type with no scanner gets no stub check; the same rule set serves every language in the table.

**Workers**

Every row is a Codex unit (unit id is the worker name); briefs are repository-relative here and the orchestrator hands Codex the absolute path inside the stage worktree. Fix rounds for any of these go to `loom-software-engineer` with no plan row.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| lexer-engine | Foundation: lexer types, engine, literal scanning, syntax tables (starts first) | `codex astra`, algorithmically hard (`--effort xhigh`, about 18 min): a lexer with bounded look-ahead, nesting and 21 syntax ids, where a wrong design passes casual tests. Three production files plus one registration line stay inside 1500 s | loom/src/verify/mod.rs, loom/src/verify/lexical/mod.rs, loom/src/verify/lexical/literals.rs, loom/src/verify/lexical/syntaxes.rs | interface pinned in the brief and the stage description | doc/plans/briefs/loom-priority-fixes/brittle-checks/lexer-engine.md |
| lexer-tests | Engine and per-language unit tests, real-file and bound tests | `codex sol`: two large test files of pinned cases | loom/src/verify/lexical/tests.rs, loom/src/verify/lexical/tests_languages.rs | lexer interface; after `lexer-engine` | doc/plans/briefs/loom-priority-fixes/brittle-checks/lexer-tests.md |
| statement-scanner | Rebuild the statement scanner and `normalize` on the spans | `codex astra`, algorithmically hard (`--effort xhigh`): a state machine over spans where a wrong design survives the unit tests; two files | loom/src/verify/integrity/statements.rs, loom/src/verify/integrity/edits.rs | lexer interface; `moves.rs` calls `normalize` (read-only); after `lexer-engine` | doc/plans/briefs/loom-priority-fixes/brittle-checks/statement-scanner.md |
| statement-tests | Scanner test matrix and event-level tests; inverts the one pinned test | `codex sol`: two test files, 15 cases | loom/src/verify/integrity/statements_tests.rs, loom/src/verify/integrity/tests_statements.rs | scanner behaviour; after `statement-scanner` | doc/plans/briefs/loom-priority-fixes/brittle-checks/statement-tests.md |
| stub-check | Stub marker detector over the spans, placeholder table, tests | `codex sol`: three files, a settled regex table and 16 pinned cases (sol over terra because a wrong regex escape fails only at test time and a failed terra unit costs a Claude round) | loom/src/verify/goal_backward/artifacts.rs, loom/src/verify/goal_backward/artifacts/stubs.rs, loom/src/verify/goal_backward/artifacts/stubs/tests.rs | lexer interface; after `lexer-engine` | doc/plans/briefs/loom-priority-fixes/brittle-checks/stub-check.md |
| doctrine-sync | Rewrite the doctrine sentences listed under Design | `codex terra`, effort medium: doc text with every sentence settled | skills/loom-wiring-test/SKILL.md, skills/loom-plan-writer/references/v2-contracts.md | none; runs beside `lexer-engine` | doc/plans/briefs/loom-priority-fixes/brittle-checks/doctrine-sync.md |

Order: `lexer-engine` and `doctrine-sync` start together. When `lexer-engine` returns and `cargo check` passes, `lexer-tests`, `statement-scanner` and `stub-check` start together; `statement-tests` starts after `statement-scanner`. No row needs a Claude lane: the tests are pure unit tests with string fixtures, so convergence on them is a fix round. What would move a piece to Claude: a lexer case that needs a real-file loop (fix round, `loom-software-engineer`). The frozen contract files are `loom/tests/stub_marker_contracts.rs` and `loom/tests/assertion_scan_contracts.rs`; they call only the existing public `verify_artifacts` and `lost_statements`, so they compile before the work.

**Planned edits of pinned tests**

| Test file | Pins | Edit | Owner |
| --- | --- | --- | --- |
| loom/src/verify/integrity/statements_tests.rs `lexical_matches_inside_comments_and_strings_are_included` | a match inside a comment or string is a statement | Invert to `matches_inside_comments_and_strings_are_not_statements` | statement-tests |
| loom/src/verify/integrity/edits.rs inline `string_contents_are_kept_verbatim`, `python_keeps_trailing_commas_other_languages_drop_them` | `normalize` quoting and commas | None; must pass on the lexer | statement-scanner |
| loom/src/verify/integrity/{moves_tests,tests_moves,tests,tests_ratchet}.rs, loom/tests/integrity_noise_contracts.rs, loom/tests/reviewer_brief_contracts.rs | statement, move and event behaviour | None; must pass | statement-scanner, statement-tests |
| loom/src/verify/goal_backward/artifacts.rs inline tests | regression-test and glob behaviour | None (no test pins the stub list) | stub-check |
| loom/src/orchestrator/signals/tests_doctrine_v2.rs `v2_contracts_reference_describes_the_statement_detector` | Section 5 of the v2 contracts reference holds `assertion statement`, `loosens`, `loom hook reviewer-brief` | None; the rewrite keeps the three needles | doctrine-sync |
| loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs (includes `README.md`) | delegation doctrine strings in README | None; the edit touches no pinned string | doctrine-sync |

No test pins the README stub sentences, the wiring-test skill text or the TI-edit sentence beyond the three needles (searched `loom/src`, `loom/tests`).

**Contracts**

Risk checklist walk:

1. Untrusted input: applies. Both checks parse source files an agent wrote. Hostile shape: a 200000-repetition line that would make an unbounded regex-literal or quote search quadratic. Covered by the pathological-line fixture inside `stub-words-in-literals-and-identifiers-pass` (it is red at HEAD because of the string `TODO`, and bounds elapsed time).
2. Filesystem paths and symlinks: does not apply; `verify_artifacts` reads through `safe_read::read_bounded` unchanged and its symlink tests stay.
3. Process I/O volume and scale: applies; same fixture and the 10 MiB bound already in `MAX_VERIFICATION_FILE_BYTES`.
4. Configuration propagation: does not apply; no setting.
5. Lifecycle and concurrency: does not apply; pure functions.
6. Reachability: applies. Contracts drive the public entry points `verify_artifacts` and `lost_statements`; `reachable` entries prove `lex_spans` is called from `assertion_statements` and `verify_artifacts`, and `find_stub_marker` from `verify_artifacts`.
7. External data correctness: applies. The lexer encodes language syntax. Fixtures use the exact literal forms of each language's reference and `lexer-tests` lexes real files of this repository (Rust, TypeScript, shell, Python) and fails when any span runs to end of file without its own closer.
8. Check-then-use and rule scope: applies. One rule (a match counts only in code; a marker counts only in comment or placeholder position) is applied to every sibling language; contracts cover Rust, Python, TypeScript, Go, Kotlin, C++, HTML and YAML. The line-based `TI-assert` count is the sibling that keeps the old rule, with the reason stated above.

Why each contract exists: `stub-words-in-literals-and-identifiers-pass` rejects the substring search; `stub-comments-and-placeholder-bodies-fail` rejects "strip comments and literals, keep the eight words" (a fix that loses the real stubs); `file-without-scanner-skips-stub-check` rejects a raw-substring fallback for unknown types; `assertion-scan-ignores-comment-and-literal-noise` rejects the current scanner on its false positives; `assertion-scan-lists-weakened-and-commented-out-assertions` rejects a fix that only stops the noise and still lets a commented-out or comment-truncated assertion cancel.

**Estimate**

Slowest chain: `lexer-engine` 18 min, then `statement-scanner` 16 min, then `statement-tests` 8 min, about 42 min of Codex time, plus the orchestrator's checks between units, one expected fix round (`loom-software-engineer`, 15 min), contract run and two review rounds: about 80 min. Expected context about 300,000 tokens across the stage (Codex tokens excluded). Under both bounds. If `lexer-engine` returns TIMED OUT, re-split it against its partial tree: engine plus `literals.rs` in one unit, `syntaxes.rs` in a chained second unit.

### Stage: tmux-and-hook-preflight — Hook preflight trust split with the working-directory rule, tmux spawn judged by the session, bind refusal named in the dry run

Necessity: Q2 file overlap and Q4 context. The three changes share no file with each other or with another stage of this plan except one README sentence (`sandbox/config/preflight/**` with `commands/run/confinement.rs`, `orchestrator/terminal/tmux/**` with `commands/attach/overview.rs`, `commands/plan/verify/dry_run_*`), and each fixes a defect that stops `loom run` or hides a need until after a run. The trust split and the working-directory rule edit one decision (what check 5 refuses), so one worker owns both.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 9.4 item 6, first clause (row `hook preflight`) | Check 5 refuses `loom run` for benign operator hooks (`bunx`, `npx`, `uvx`, `cargo`, `python3 -c`, `cd`) | The scan splits by who owns the document (`HookTrust`). A hook loom cannot verify in the operator's `~/.claude/settings.json` becomes one `loom run` warning naming the hook and the reason; in the committed `R/.claude/settings.json` it still refuses. A path proven under a session-writable root refuses in both. `R/.claude/settings.local.json` is no longer scanned (no session loads it). | contracts `operator-hook-unverifiable-warns-not-refuses`, `operator-hook-proven-hazard-still-refused`, `repository-hook-unverifiable-still-refused`, `hook-trust-follows-document-source` |
| Same row, consequence of the relaxation | Once an unverifiable operator hook only warns, `npx tool`, `cargo run`, `make` or `uvx tool` in a hook run with the stage worktree as working directory and read `node_modules/.bin`, `rust-toolchain.toml`, `Makefile`, `uv.toml` from it: session-written code, unsandboxed | A program that reads what it runs from its working directory is refused in every document when the hook's effective working directory is session-writable. A literal `cd` to a fixed directory outside every writable root moves the directory and the hook is then judged by trust only. | contracts `cwd-directed-resolver-in-session-cwd-refused`, `literal-cd-to-a-fixed-directory-moves-the-cwd`, `run-preflight-refuses-session-cwd-resolver` |
| 9.4 item 6, third clause | `evaluate_new_session` treats any stderr as fatal, so a harmless `~/.tmux.conf` warning fails every stage | A spawn succeeds when `new-session` exits 0 and `has-session` for the same socket and session name exits 0. Stderr is logged, and carried into the error only when the probe fails. The overview viewer build shares the rule and its probe gains the bounded runner. | contracts `exit-zero-stderr-warning-with-session-is-ok`, `exit-zero-creation-failure-without-session-is-refused-with-stderr`; `reachable` entries |
| 9.4 item 6, second clause | macOS Seatbelt defaults `allow_local_binding: false`, so a test that binds a port fails; the need shows only after a run | `loom plan verify --dry-run` classifies a failed run whose output holds a refused-bind marker and whose `loopback_refused` is set as `RefusedBind`, an error finding that quotes the line and names `sandbox.network.allow_local_binding: true`. The default stays false. | contracts `dry-run-names-the-bind-setting`, `bind-token-without-refused-loopback-stays-red` |

**Differs from the proposal**

| Proposal says | The code and Claude Code show | The stage does instead | Why that still resolves the finding |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Replace the preflight with hook isolation, so stage sessions do not run the operator's hooks | Every session launches `--settings <capsule> --setting-sources user,project` (`orchestrator/terminal/launch/capsule.rs`, `SessionCapsule::require_isolation`). Claude Code merges hooks across scopes and has no key or flag that drops one scope's hooks and keeps the capsule's: `disableAllHooks` in `--settings` disables the capsule hooks too, `allowManagedHooksOnly` and `strictPluginOnlyCustomization` are managed-settings only. `--setting-sources ""` drops the project hooks and keeps the capsule hook, but also drops `~/.claude/agents`, `~/.claude/skills` and the user `CLAUDE.md`, so a stage cannot spawn its `loom-*` workers; the `user` source is what loads them, so the addendum's `--setting-sources project` loses them too. A generated `CLAUDE_CONFIG_DIR` or `HOME` logs the session out on macOS. | Keeps the scan and changes what it refuses, by document owner. The worker re-reads the installed `claude --help` and settings reference first and stops without coding if a per-scope hook switch now exists. | The operator's own hooks no longer stop `loom run`; what the scan can prove still refuses. |
| Addendum 3.5: check 5 still scans `settings.local.json`, "already excluded" | `hook_commands.rs::hook_documents` reads `R/.claude/settings.local.json` into the scan. No session loads that scope: stage and planner sessions use `user,project` (`launch/capsule.rs` `capsule_from`, `plan_session/launch/script.rs:48`), `loom ask` passes `""`. | `hook_documents` reads `R/.claude/settings.json` (`Repository`) and `~/.claude/settings.json` (`Operator`) only. | A hook no session loads cannot run, so refusing it blocked `loom run` for nothing. Revisit if a session kind adds `local` to its setting sources. |
| `loom plan verify --dry-run` or the runner should report a denied bind | The completion-time runner reports it (`verify/environment.rs::refused_bind_note`). The dry run sets `CriterionResult::loopback_refused`, but `dry_run_classify::classify_with` ignores it, so a refused bind prints as an ordinary note. | Classifies it as `DryOutcome::RefusedBind` right after the zero-test check. | The need is visible before the run. Tests a stage adds do not exist at base, so only existing listening tests are caught; the completion-time note stays for the rest. |
| (design carried from the earlier cwd rule) a remedy of "run it by absolute path or after `cd`", `Unknown` working directory left to the unverifiable path, and one cwd threaded through the whole command | `npx`, `cargo`, `make` read their cwd files whatever path started them (`/usr/bin/npx` still resolves `./node_modules/.bin`). `cd "$DIR" && npx x` leaves a dynamic directory that can be the checkout. `cd /fixed                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |                                                                                                                                                                                                               | npx x`, `cd /fixed                                                                                                                                                     | npx x`and`cd /fixed & npx x`run`npx`in the original directory.`shell_lex::simple_commands` drops the separators. | The rule keys on the program's basename and names only `cd <fixed directory outside every writable root>` as the remedy. An unknown directory counts as session-writable for a cwd-directed program. A fixed directory carries across `;` and `&&` only; any ` |     | `, ` | `, ` | &`or`&` boundary resets it to the session directory. The walk reads its own separators from the tokens (`shell_lex` is not edited). | A literal `cd /fixed && npx x` is accepted and every form that can leave `npx` in the checkout is refused. |

Surfaces made false and fixed in this stage: `README.md` `loom plan verify` paragraph says a plain failure is "a note" and lists only environment failures and timeouts as errors; a refused bind is now an error (row `dry-run-bind` owns `README.md`). No README, skill, agent or template describes check 5 or the tmux spawn rule. Knowledge entries that the tree now contradicts are reported by the workers as `stale-knowledge:` memory notes for the knowledge stage: `concerns/runtime-and-session-safety.md` first section and `architecture/terminal-backends.md` (any stderr with exit 0 fails a spawn), `mistakes/tmux-backend.md` rule 1, `mistakes/sandbox-protected-hooks-dir.md` and `mistakes.md` "Check 5 Hook Preflight Fixes", `concerns/state-confinement-gaps.md` and `architecture/plan-lifecycle-and-fields.md` Severity bullet (dry run shows no refused-bind note; refused bind is a note-level failure).

**Design**

Hook preflight (worker `preflight-core`, under `loom/src/sandbox/config/preflight/` and `loom/src/commands/run/confinement.rs`). Two sequential Codex jobs on one tree: job A trust split, job B working-directory rule.

Job A, trust split:

- `hook_commands/trust.rs`: `pub(crate) enum HookTrust { Operator, Repository }`, re-exported from `hook_commands.rs` as `pub(crate) use trust::HookTrust;`. `HookDocument` gains `pub trust: HookTrust`. `hook_documents(repo_root, home)` keeps its signature, assigns `Repository` to `R/.claude/settings.json` and `Operator` to `~/.claude/settings.json`, and no longer reads `settings.local.json`. Trust comes from the file only, never from the command text. `trust.rs` also holds the function that turns one hook's `Walk` into findings.
- `exec_wrappers.rs`: `Reason` (today `pub(super) type Reason = Cow<'static, str>`) becomes a struct `{ text: Cow<'static, str>, proven: bool }` with `Display`, `From<&'static str>` and `From<String>` (unverifiable, so every existing `.into()` and `?` site compiles unchanged), `Reason::writable(String)` (proven) and `is_proven(&self)`. `Reason::writable` is used only by `paths::under_root`, by the refusal of a program or script resolving under a writable root, and by the working-directory rule.
- `hook_commands/walk.rs` (moved out of `hook_commands.rs`, which is 349 lines): `command_targets`, `simple_targets`, `program_targets`, `interpreter_targets`, `env_command`, `program_index`, `check_assignment`. They stop returning `Result<Vec<PathBuf>, Reason>` as one unit and accumulate `Walk { targets: Vec<PathBuf>, proven: Vec<Reason>, unverified: Vec<Reason> }`. A simple command that cannot be followed records its reason and the walk moves to the next one. For a `SELF_DIRECTED` or unsupported program the program word is still located on PATH and every argument still goes through `check_argument_paths` (the module doc already says that rule holds whatever the program). A wrapper or interpreter whose inner command is unknown stops only that branch. `check_argument_paths` and `check_assignment_path` errors are proven. The nesting limit stays and hitting it is unverifiable.
- `scan_hook_registrations(&HookScan) -> HookFindings` keeps its signature. Proven reasons and writable targets refuse for any trust, with today's wording. Unverified reasons refuse for `Repository` with today's text (`hook `E` in L cannot be verified: R. Use a literal executable and script path or move the logic into a protected script.`) and become ONE warning per hook for `Operator`: ``hook `<event>` in <label> runs a command loom cannot verify (<reason>); loom runs it as written. It runs unsandboxed in every session, so anything it executes from the checkout is code a session could have written. Remove it or keep it knowingly.`` Hard-link warnings stay. `commands/run/confinement.rs` already prints warnings and refuses on refusals.
- The module doc says the scan stays incomplete (plugin hooks, MCP launchers, `statusLine`, `apiKeyHelper`, managed settings are unread). The program tables are not extended and no trust-once flow is built (`mistakes/sandbox-protected-hooks-dir.md`).

Job B, working-directory rule:

- `hook_commands/session_cwd.rs`: `pub(super) const CWD_DIRECTED: [(&str, &str); N]` pairs each program basename with the cwd files that direct it: `npx`, `bunx` (`node_modules/.bin`, `.npmrc`); `bun` (`package.json`, `bunfig.toml`); `npm`, `pnpm`, `yarn` (`package.json`, `.npmrc`); `uv`, `uvx` (`uv.toml`, `pyproject.toml`, `.python-version`); `poetry` (`pyproject.toml`); `tox` (`tox.ini`); `nox` (`noxfile.py`); `make` (`Makefile`); `just` (`justfile`); `cargo` (`rust-toolchain.toml`, `.cargo/config.toml`); `go` (`go.mod`, `go.work`); `gradle` (`settings.gradle`); `mvn` (`.mvn/`); `rake` (`Rakefile`); `dotnet` (`global.json`, `*.csproj`). The worker confirms each entry from the tool's own documentation and drops, and reports, any entry that reads nothing from its working directory. Entries stay in `SELF_DIRECTED`: the cwd check runs first, so a proven reason is recorded before the unverifiable one. `gradlew`, `mvnw` and `./script` forms resolve under the repository already and are refused by the existing path rule.
- `pub(super) enum HookCwd { Session, Fixed(PathBuf), Unknown }`. `Session` is the hook's starting directory.
- `pub(super) fn next_cwd(cwd: HookCwd, words: &[&Word], scan: &HookScan<'_>) -> HookCwd`: `cd` with one operand that is absolute after the expansions `paths::expand` already knows (`~`, `$HOME`, `${HOME}`, `$CLAUDE_PROJECT_DIR`, bare or as a prefix) gives `Fixed(resolved path)`; `cd` with one relative literal keeps the current value; any other `cd` (no operand, `-`, `$VAR`, a substitution, several operands, a flag) gives `Unknown`; a non-`cd` command keeps the value. `Fixed` paths go through `resolved()` so a symlink into a writable root is judged by its target.
- Separators: the walk reads the control tokens itself (a small splitter in `session_cwd.rs`; `shell_lex` is not edited). A `Fixed` or `Unknown` value carries across `;` (a newline lexes as `;`) and `&&`. After `||`, `|`, `|&` or `&` the next command starts from `Session`.
- `pub(super) fn cwd_directed(name: &str, cwd: &HookCwd, session_cwd_root: Option<&Path>, roots: &WritableRoots) -> Option<Reason>`: `Reason::writable(..)` when `name` is listed and the cwd is `Session` with `session_cwd_root` under a writable root, `Unknown`, or `Fixed(p)` with `p` under a writable root. Text: `` `<name>` reads what it runs from <files> in the hook's working directory, which in a stage session is the stage worktree under the session-writable root <root>; start the hook with `cd <a fixed directory outside every writable root> &&` ``. Running it by absolute path does not help and the text does not suggest it.
- `program_targets` calls `cwd_directed` on the program's basename before `check_followable`, and the call sits on every program reached through `env`, wrappers and inline shell code (`sh -c`), which start from the enclosing `HookCwd`. A wrapper that changes directory itself (`env -C`, `make -C`) is not followed: the walk keeps the enclosing value, so the rule refuses it.
- `HookScan` gains `pub session_cwd_root: Option<&'a Path>`. `commands/run/confinement.rs` passes `Some(host.repo_root)`: a stage session's cwd is a worktree under the repository root, which `sandbox::control_surfaces::session_writable_roots` lists first. `None` (tests) means the session directory is not known to be writable. Every other `HookScan` literal in tests passes `None` unless it tests this rule.
- Not built here: refusing a relative or empty `PATH` entry (OPEN), scanning agent and skill frontmatter hooks or `statusLine`-style commands (DROPPED).

tmux (worker `tmux-spawn`, under `loom/src/orchestrator/terminal/tmux/` and `loom/src/commands/attach/overview.rs`):

- New `spawn_check.rs`: `pub(crate) fn evaluate_new_session(socket: &str, status_success: bool, stderr: &str) -> Result<()>` (moved from `mod.rs`; fails only when `!status_success`, message `tmux new-session failed for socket '{socket}': {stderr}`) and `pub(crate) fn confirm_session(program: &OsStr, socket: &str, session_name: &str, status_success: bool, stderr: &str) -> Result<()>`: `evaluate_new_session`, then `-L <socket> has-session -t <session_name>` built with `tmux_control_command_at(program, ..)` and run through `crate::process::run_bounded_output` with `TMUX_PROBE_TIMEOUT` and operation text `tmux has-session (<socket>)`. A non-zero probe fails with `tmux has-session failed for '{session_name}' on socket '{socket}': {probe stderr}`, with ` (new-session said: {stderr})` appended when that stderr is not blank, so `error creating <path> (Operation not permitted)` stays in the error. A probe that cannot run or times out keeps the `Failed to probe tmux session ...` context. A passing probe with non-blank `new-session` stderr logs one `tracing::warn!` and returns `Ok`.
- `mod.rs`: `mod spawn_check;` and `pub(crate) use spawn_check::{confirm_session, evaluate_new_session};`; `spawn_in_tmux` calls `confirm_session(OsStr::new("tmux"), ..)` where it ran `evaluate_new_session` plus the inline probe, keeps the best-effort `PRESENTATION_OPTIONS` loop, and its "Success detection" doc lists two conditions. `#[cfg(test)] mod tests_confirm;`. `overview.rs::verify_viewer_session` calls `confirm_session` for the viewer socket and `OVERVIEW_SESSION` and deletes its own unbounded `Command::new("tmux")` probe; its doc stops describing an exit-0-with-stderr rule. `backend.rs` `spawn` doc drops the claim that a stderr warning rejects a spawn. Error prefixes stay byte-identical (`backend_tests.rs`, `core/merge_handler/resolver_stop_tests.rs`, `tests_spawn.rs::assert_abort_cleanup` read them). The abort path in `TmuxBackend::spawn` is unchanged.
- Not changed: `plan_session/tmux_io.rs::check` also fails on any stderr, for planner control calls that are not `new-session` (OPEN).

Dry run (worker `dry-run-bind`, under `loom/src/commands/plan/verify/` and `README.md`):

- `DryOutcome::RefusedBind(String)`, the text being `verify::environment::refused_bind_note`'s note. `classify_with` returns it right after the zero-test check, before the environment-marker branch and whatever `has_summary` is. `severity` returns `Some(DrySeverity::Error)` for both dependency shapes. `describe` prints the note. `dry_run.rs` is not edited (`outcome_of` compares against `DryOutcome::Failed` only).
- `README.md` `loom plan verify` paragraph: add the refused bind to the errors and keep "a plain failure as a note".

INVARIANTS: a hook command is refused only when a path it names resolves under a session-writable root, or a program that reads its working directory runs where that directory is, or may be, session-writable, or it is unverifiable and sits in a `Repository` document; an unverifiable command in an `Operator` document is warned about, never refused and never called safe; trust comes from which file a hook was read from, never from its text; a proven finding in one word of a command survives an unverifiable word elsewhere in it; the effective working directory is the session's unless a literal absolute `cd` outside every writable root precedes the program on a `;` or `&&` path, and a dynamic or conditional `cd` never moves it; a cwd-directed program is judged by basename whatever path started it; a tmux spawn succeeds if and only if `new-session` exits 0 and `has-session` for the same socket and session name exits 0, and stderr never decides; a bind refusal is named only when `loopback_refused` is set.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| preflight-core | Job A trust split (`Reason`, `Walk`, `HookTrust`), then job B working-directory rule, plus the `confinement.rs` wiring | `codex astra`, `algorithmically hard` (security-sensitive parser-like decision; a wrong form passes tests). Two sequential jobs of one concern each, each inside 1500 s | loom/src/sandbox/config/preflight/hook_commands.rs, loom/src/sandbox/config/preflight/hook_commands/paths.rs, loom/src/sandbox/config/preflight/hook_commands/trust.rs, loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs, loom/src/sandbox/config/preflight/hook_commands/walk.rs, loom/src/sandbox/config/preflight/exec_wrappers.rs, loom/src/commands/run/confinement.rs | frozen contracts loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs and loom/src/commands/run/tests/hook_cwd_contracts.rs; `preflight.rs` and `commands/run/tests/mod.rs` carry the contract session's `mod` lines | doc/plans/briefs/loom-priority-fixes/tmux-and-hook-preflight/preflight-core.md |
| tmux-spawn | `confirm_session`, move of `evaluate_new_session`, viewer sharing, unit tests with an injected stub program | `codex sol` (one concern across 4 files with pinned signatures; tests use an injected program path so Codex only compiles them) | loom/src/orchestrator/terminal/tmux/mod.rs, loom/src/orchestrator/terminal/tmux/spawn_check.rs, loom/src/orchestrator/terminal/tmux/backend.rs, loom/src/orchestrator/terminal/tmux/tests.rs, loom/src/orchestrator/terminal/tmux/tests_confirm.rs, loom/src/commands/attach/overview.rs | frozen contract loom/tests/tmux_new_session_contracts.rs | doc/plans/briefs/loom-priority-fixes/tmux-and-hook-preflight/tmux-spawn.md |
| dry-run-bind | `RefusedBind` outcome, severity, text, tests, README sentence | `codex terra` (every decision settled; contained unit tests) | loom/src/commands/plan/verify/dry_run_classify.rs, loom/src/commands/plan/verify/dry_run_describe.rs, loom/src/commands/plan/verify/dry_run_tests.rs | frozen contract loom/tests/dry_run_bind_contracts.rs | doc/plans/briefs/loom-priority-fixes/tmux-and-hook-preflight/dry-run-bind.md |
| preflight-tests | Pinned-test edits, the new working-directory unit tests, convergence of the preflight, tmux and dry-run suites against the frozen contracts | `loom-software-engineer` (sonnet): fixture-backed tests that Codex does not run, and every fix to code Codex wrote; starts after the three Codex rows return | loom/src/sandbox/config/preflight/tests_hook_commands.rs, loom/src/sandbox/config/preflight/tests_hook_arguments.rs, loom/src/sandbox/config/preflight/tests_hook_registrations.rs, loom/src/sandbox/config/preflight/tests_hook_cwd.rs | the frozen contract files of the three rows above; may repair a failing test in `tmux/tests*.rs` and `dry_run_tests.rs` only after those rows have returned | doc/plans/briefs/loom-priority-fixes/tmux-and-hook-preflight/preflight-tests.md |

The contract files `loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs`, `loom/src/commands/run/tests/hook_cwd_contracts.rs`, `loom/tests/tmux_new_session_contracts.rs` and `loom/tests/dry_run_bind_contracts.rs` belong to the contract session, with the `mod` lines in `preflight.rs` and `commands/run/tests/mod.rs`. Phase 1 runs `preflight-core` (job A then job B), `tmux-spawn` and `dry-run-bind` in parallel; phase 2 runs `preflight-tests`. The main agent runs the scoped tests between phases.

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| loom/src/sandbox/config/preflight/tests_hook_commands.rs, `document()` and `scan()` helpers | builds `HookDocument { label, settings }` and `HookScan` without the new fields | `document()` gets `trust: HookTrust::Repository` so every existing refusal pin (`cannot be verified`, `names no command`, `shell builtin`, `not found on PATH`) keeps asserting the Repository behaviour; `scan()` passes `session_cwd_root: None`; add `operator_document()` and `scan_in_stage_worktree()` (passes `Some(&scene.repo)`) |
| loom/src/sandbox/config/preflight/tests_hook_arguments.rs, `a_build_runner_is_refused_as_choosing_what_it_runs` | `cargo`, `go`, `gradle` refused as `cannot be verified` | unchanged (Repository document, `None` cwd root); add an Operator variant that warns and names the program, and a stage-worktree variant that refuses with the cwd text |
| loom/src/sandbox/config/preflight/tests_hook_registrations.rs, `a_loom_hook_registration_resolving_inside_the_repository_is_refused` | two documents, refusal names `settings.local.json` | register the in-repository script in the home document `~/.claude/settings.json`, expect two documents (project, home), the refusal names the home file, a stray `settings.local.json` is not read, each document's `trust` is asserted |
| loom/src/orchestrator/terminal/tmux/tests.rs, `new_session_succeeds_only_on_clean_exit_and_empty_stderr` | exit 0 and empty stderr is `Ok` | rename to `new_session_exit_zero_is_ok_whatever_stderr_holds`; add a non-empty stderr case that is `Ok` |
| same file, `new_session_exit_zero_with_stderr_is_a_failure` | exit 0 plus stderr is an error | delete; the regression moves to `tests_confirm.rs` (exit 0, creation error, `has-session` fails, the error carries `Operation not permitted`) |
| same file, `new_session_nonzero_exit_is_a_failure` | non-zero exit carries stderr and socket | unchanged |
| loom/src/orchestrator/terminal/tmux/backend_tests.rs, loom/src/orchestrator/core/merge_handler/resolver_stop_tests.rs, loom/src/orchestrator/terminal/tmux/tests_spawn.rs | the `tmux new-session failed` and `tmux has-session failed` prefixes | unchanged (prefixes byte-identical) |
| loom/src/commands/plan/verify/dry_run_tests.rs, `severity_follows_dependencies` | one row per `DryOutcome` | add `RefusedBind` with `Some(Error)` for both shapes; add `classify` tests for the new variant |
| loom/tests/dry_run_contracts.rs | `matches!` on existing variants | unchanged (no exhaustive match) |
| loom/src/commands/run/tests/confinement.rs | `confinement_findings` over a clean host with `path: &[]` and no hooks | unchanged (no hook documents in its scene) |

**Contracts**

Risk checklist walk:

1. Untrusted input: applies. Hook text comes from a committed settings file a third party can author, and bind markers come from process output. `repository-hook-unverifiable-still-refused` rejects applying the warning to every document; `bind-token-without-refused-loopback-stays-red` rejects matching the marker without the confinement gate.
2. Filesystem paths and symlinks: applies. `operator-hook-proven-hazard-still-refused` uses a PATH program that is a symlink into a writable root; `literal-cd-to-a-fixed-directory-moves-the-cwd` uses a `cd` target that is a symlink into one.
3. Process I/O volume: the tmux probe runs through `run_bounded_output` with its timeout. The viewer probe moves from an unbounded `Command` to the same bounded call. No new unbounded read.
4. Configuration propagation: applies to `HookTrust` (from `hook_documents` to the scan) and to `session_cwd_root` (from `confinement.rs` to the scan). `hook-trust-follows-document-source` and `run-preflight-refuses-session-cwd-resolver` assert it end to end.
5. Lifecycle and concurrency: a spawn that now succeeds with stderr must not be aborted and one that fails after the server came up must still abort. The abort wiring is unchanged and pinned by `tests_spawn.rs::a_failed_spawn_aborts_and_leaves_no_pid_file`; `exit-zero-stderr-warning-with-session-is-ok` pins the success side.
6. Reachability: `reachable` entries prove `confirm_session` is called from `spawn_in_tmux` and `verify_viewer_session` and `cwd_directed` from `program_targets`; the dry-run variant is proven by the contract driving `classify`, which `dry_run::outcome_of` already calls.
7. External data correctness: the stub `tmux` prints the exact text recorded in `mistakes/tmux-backend.md` (`error creating <path> (Operation not permitted)`); the bind line is bun's `EADDRINUSE`, a form `verify/impact_tests/bind_refusal_contract_tests.rs` pins.
8. Check-then-use and rule scope: applies. The probe names the same socket and session `new-session` created; the trust rule covers both document kinds; the spawn rule covers the sibling caller (the overview viewer); the cwd rule covers every operator (`cd`, `;`, `&&`, `||`, `|`, inline `sh -c`, absolute program path) and is tested with Node, Python, Rust and Make fixtures.

Why each contract exists:

- `operator-hook-unverifiable-warns-not-refuses`: an Operator document holding `watch -n 1 /usr/bin/true`, `python3 -c pass` and `cd /somewhere && /usr/bin/true` yields no refusal and one warning per hook. Rejects deleting only `watch` from `SELF_DIRECTED` (the next unlisted program refuses again) or dropping the warning.
- `operator-hook-proven-hazard-still-refused`: an Operator document with `cd /somewhere && <writable>/hook.sh`, `watch -n 1 <writable>/script.sh` and a PATH program that is a symlink into a writable root. Rejects downgrading a whole command to a warning once any word of it is unverifiable.
- `repository-hook-unverifiable-still-refused`: committed settings with `watch -n 1 /usr/bin/true` still refuse with `cannot be verified`. Rejects applying the relaxation to every document.
- `hook-trust-follows-document-source`: the same hook in `R/.claude/settings.json`, `R/.claude/settings.local.json` and the home file gives exactly two documents, one refusal naming the project file, one warning for the home file, and no finding naming `settings.local.json`. Rejects trust derived from the command, one hard-wired value, or a scan that still reads the local scope.
- `cwd-directed-resolver-in-session-cwd-refused`: with `session_cwd_root` the repository, an Operator document holding `npx tool`, `bunx tool`, `uvx tool`, `cargo run`, `make all`, `/usr/bin/npx tool` and `env npx tool` refuses each with the file the program reads in the text. Rejects leaving them as warnings, a Node-only table, and a check keyed on the bare name that an absolute path escapes.
- `literal-cd-to-a-fixed-directory-moves-the-cwd`: `cd /opt/tools && npx tool`, `cd /opt/tools; cargo run` and `sh -c 'cd /opt/tools && make'` (directory outside every writable root) give no refusal; `cd <writable>/sub && npx tool`, `cd sub && npx tool`, `cd "$DIR" && npx tool`, `cd /opt/tools || npx tool`, `cd /opt/tools | npx tool` and a `cd` target that is a symlink into a writable root refuse. Rejects ignoring `cd`, accepting any `cd`, threading the directory across `||` and pipes, and judging the unresolved path.
- `run-preflight-refuses-session-cwd-resolver`: `confinement_findings` over a `RunHost` whose home document holds `npx tool` refuses it, and holds `cd /opt/tools && npx tool` without a refusal. Rejects a scan that is correct but never handed `session_cwd_root` by `confinement.rs`.
- `exit-zero-stderr-warning-with-session-is-ok`: a stub `tmux` first on PATH whose `new-session` prints a config warning and exits 0, whose `has-session` and `set-option` exit 0: `spawn_in_tmux` returns `Ok`. Rejects the stderr rule.
- `exit-zero-creation-failure-without-session-is-refused-with-stderr`: the stub prints `error creating <path> (Operation not permitted)`, exits 0, and `has-session` exits 1: `spawn_in_tmux` is `Err` and the message holds `Operation not permitted`. Rejects an exit-code-only check and a fix that drops the stderr from the error. The stub needs no tmux server.
- `dry-run-names-the-bind-setting`: `classify` of a failed result with `loopback_refused` set and `EADDRINUSE` on a line is `RefusedBind` whose text holds `sandbox.network.allow_local_binding`, with `Error` severity with and without dependencies. Rejects leaving it `Failed`.
- `bind-token-without-refused-loopback-stays-red`: the same output with `loopback_refused` false is `Failed`. Rejects matching the token alone, which would call a real port clash a sandbox refusal.

**Estimate**

Slowest chain: `preflight-core` job A about 25 minutes and job B about 25 minutes (astra budgeted at twice a sol unit), then `preflight-tests` about 30 minutes, about 80 minutes in all; `tmux-spawn` and `dry-run-bind` finish in 20 minutes alongside. Expected context about 350,000 tokens across workers (the astra row stays under 250,000 per job). Neither figure passes 90 minutes or 300,000 tokens of main-session context (250,000 per worker). The contract session adds about 15 minutes before them. If job A overruns 1500 s the main agent re-splits at the `Walk` refactor and starts job B on the partial tree.

### Stage: commit-path-and-target-guard — Target Guard without the knowledge carve-out, in-process stage commit gated

Necessity: Q2 file overlap and Q1 merge order: the stage edits `commands/stage/commit.rs`, which `host-git-routing` also edits (its `user_git(cwd)?` change lands after this stage, so that stage depends on this one), and the Target Guard files `git/target_guard/**` and `loom-hooks/git-reference-transaction-hook.sh`, which no other stage of the plan touches. It needs nothing from another stage.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 9.3 item 3, bullet 3 (Target Guard); addendum 3.5 row "Target Guard" | Knowledge-only fast-forward carve-out in the hook (`knowledge_only`, the `allow` line) and in the evaluation (`unattested_paths` drops the knowledge prefix) | Deletes both and the `allow` line. Every writer of the target is attested without the carve-out (list below), so an unattested knowledge move now holds | contract `target-guard-knowledge-gap-held`; flipped unit tests |
| 9.3 item 3, bullet 3 (net diff) | Endpoint net-diff blindness: an unattested commit plus its revert, or a same-tree merge, leaves no path between the accepted tip and the tip | The gap rule holds on a non-empty `rev-list at..end`, whatever the paths. `ControlPaths` stays the net endpoint diff, as the addendum directs, so an operator's attested touch-and-revert of a control path stays clear | contract `revert-pair-held-attested-pair-clear`; unit test `an_attested_control_touch_and_revert_is_clear` |
| 9.3 item 10 bullet 2; addendum 3.5 row "In-process commit backdoor" | `env -u LOOM_SESSION_ID -u LOOM_SCRATCH_DIR loom stage commit` reaches `RelayMode::Operator` and `commit_in_process`; a session with an id and no scratch directory (`NoScratch`) takes the same path; so does a session that sets `LOOM_HOOK_CONTEXT=1` (`relay/emit.rs` `mode`) | `NoScratch` is refused before the native-worker gate and the hooks. `Operator` needs a readable `user.token` before either | contracts `no-scratch-commit-refused`, `operator-commit-needs-token`, `hook-flag-session-needs-token` |

Writers of the target branch at HEAD and how each is attested, so deleting the carve-out holds no legitimate move:

- Loom's own merge landing: `git/merge/mod.rs:271` `record_merge` calls `target_guard::record_advance`, which moves the accepted tip (`git/merge/mod.rs:214` consults `check_locked` first).
- Knowledge-scope daemon commits (a knowledge session's `loom stage commit` relays; the daemon commits): `orchestrator/core/inbox_drain/commit.rs:94` calls `attest_knowledge_commit` (`:288`) which calls `append_attestation`.
- The plan rename commit at run start: `commands/run/plan_inputs.rs:111` `commit_rename` calls `fs/plan_lifecycle/commit.rs:228` `attest_plan_commit`.
- The plan-completion commit: `fs/plan_lifecycle/commit.rs:213` calls `attest_exact_commit` (`:247`).
- The operator's own git in the checkout, the plan-server web commits included (`plan_server/run/commit.rs:138`, `plan_server/trace/settle_commit.rs:234`, both `user_git`, hooks on): the reference-transaction hook appends `attest` because the operator process can write the ledger. `loom target accept` and trust on first use (`git/target_guard/mod.rs` `trust_on_first_use`) write the record.
- No session writer exists. `Committer::commit_staged` (`git/stage_commit.rs:178`, called by `commit_in_process` and `inbox_drain/commit.rs`) moves only `scope_ref`: `refs/heads/loom/<stage>` for `StageBranch` and `Merge`, `refs/heads/<target>` only for the daemon's `Knowledge` scope. The in-process CLI path uses `StageBranch`.
- Behaviour change to accept: a knowledge commit whose attestation append fails (the warning in `attest_knowledge_commit`) used to pass because it touched only knowledge paths; it now holds the target until `loom target accept`. The failure case needs the ledger unwritable by the daemon, which is the case the hold exists for.

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| Draft report: judge every commit of a range for `Unattested` and `ControlPaths` (per-commit walk) | The addendum withdraws it for `ControlPaths`: an attested operator touch-and-revert has an empty net diff but would list the path per commit and hold forever | `ControlPaths` keeps `changed_paths(accepted, tip)`. The unattested-gap rule holds on `rev-list --count at..end > 0`, independent of paths. `gap_paths` (`git log -m --name-only -z`) words the message only and never lowers the hold | The only hole the walk closed was an unattested commit plus revert, and the rev-list rule closes it. With attestation off (`required` false) a pair of unchecked commits with a control path passes as today (Residuals) |
| Require `.loom/work/user.token` or `MergeLock` for `Operator` | `MergeLock::acquire` opens `.loom/work/merge.lock` for write: it proves only that the caller can write `.loom`, which an unconfined same-uid process can | Requires the token only, read with `crate::daemon::read_user_token` (`daemon/server/tokens.rs:84`, re-exported at `daemon/mod.rs:20`). Every capsule denies it (`sandbox/settings.rs` token `denyRead`; the native file tools by `loom-hooks/credential-guard.sh`) | A confined session cannot read the file, so `env -u LOOM_SESSION_ID` and `LOOM_HOOK_CONTEXT=1` buy it nothing. The operator shell reads it as it does for every daemon request. No hook in `loom-hooks/` runs `loom stage commit` (`rg 'stage commit' loom-hooks` lists reminder text) |
| (source design of this stage) Resolve the state root with `WorkDir::new(cwd)?.project_root()` then `WorkDir::new(project_root)?.root()` | In a stage worktree `.loom/work` is a symlink to the main state root. `WorkDir::new(worktree)` resolves root `<worktree>/.loom/work` (`fs/work_dir.rs:47`), `project_root()` is two hops up that path, which is the worktree (`fs/work_dir/discovery.rs:81`), and `WorkDir::new(worktree).root()` is the same symlink again; `read_user_token` opens it with `O_NOFOLLOW` and fails | The proof resolves the main root with `WorkDir::new(cwd)?.main_project_root()` (`fs/work_dir.rs:311`: follows the link, canonicalizes, then two hops) and reads `WorkDir::new(main_root)?.root()`. The contract `operator-commit-needs-token` runs from a worktree and fails if the hop is skipped | The operator in a worktree presents the token through the real directory, a session still cannot |
| (source design) `loom docs move` and the `allow` line | `loom docs move` rewrites the `allow <old>/loom/knowledge/` line of `target-guard.refs`: `commands/docs/rewrite.rs:137` `guard_refs`, `commands/docs/transaction.rs:176-181`, the help text `cli/types_docs.rs:16`, README `loom docs move` paragraph | The rewrite, its plan step, its two tests, the help clause and the README clause are deleted with the line they rewrite | The `allow` line no longer exists, so nothing remains to move |
| Contract `attested-control-touch-and-revert-clear` | The behaviour already holds at HEAD (`changed_paths` is the net diff), so the contract freeze would refuse it as passing before implementation | Phase 1 of contract `revert-pair-held-attested-pair-clear` (red at HEAD through phase 2); the same case is a unit test | The contract keeps rejecting the per-commit control filter and now freezes |

**Design**

Rows 1 to 3 run in parallel over disjoint files; the converge row starts after they return.

1. Target Guard (`guard-core`).
   - `loom-hooks/git-reference-transaction-hook.sh`: delete `knowledge_only`, the `allow` variable and its `allow *)` case. The prepared branch becomes `elif ! append attest && [ -n "$LOOM_SESSION_ID" ]; then refuse`. Rewrite the header comment: a loom session cannot write the ledger, so its move of a guarded ref is refused; with no session id the move is allowed without a line and the daemon holds it. Refusal text unchanged (`orchestrator/terminal/launch/tests_confinement_target.rs` and `loom/tests/target_ref_hook_*` pin it). POSIX `sh`; keep `GIT_NO_REPLACE_OBJECTS`, `GIT_GRAFT_FILE` and both `rev-parse` calls.
   - `git/target_guard/record.rs`: `refs_text` writes the header and `ref` lines only; `write_record` no longer resolves the docs root, and the `DocsRoot` import goes.
   - `git/target_guard/evaluate.rs`: in `chain_gap`, where no attested step leads on, compute `end = gap_end(..)`; when `run_git_checked(["rev-list", "--count", "<at>..<end>"])` is above zero return `HoldReason::Unattested { from: at, to: end, paths: gap_paths(repo, &at, &end) }`; at zero continue to `end`. New module-private `fn gap_paths(repo: &Path, from: &str, to: &str) -> Vec<String>`: `run_git` (never `run_git_checked`: NUL output must not be trimmed or decoded lossily) with `log --no-renames -m --name-only -z --format= --ignore-submodules=none <from>..<to> --`; a non-zero exit or a non-UTF-8 entry returns an empty list; split on NUL, drop empties, sort, dedup, truncate to `MAX_GAP_PATHS`. Delete `unattested_paths` and the `docs_root_for` import. `reasons` keeps `changed_paths(repo, accepted, tip)` for the control-path filter with one comment line saying it is the net diff on purpose. Update the doc comments of `attestation_gap` and `chain_gap` (no knowledge exception, no path condition).
   - Written by `docs-sync`, not `guard-core`: `git/target_guard/mod.rs`: module doc and the `HoldReason::Unattested` doc drop "outside `doc/loom/knowledge/`"; `paths` may be empty. `git/target_guard/text.rs`: an `Unattested` reason with no paths reads `unattested move <from>..<to> (commits with no net path change)`; with paths the text is unchanged.
   - Pattern to copy: `git/merge/control_paths.rs` NUL listing. Property not to copy: its `Result` strictness (a failed listing here only empties a message).
2. Commit gate (`commit-gate`).
   - `commands/stage/commit.rs` `commit_with`: after `validate_message` and the session-stage check, before `ensure_no_native_workers`: `RelayMode::NoScratch` returns `bail!("This session cannot relay a commit (no LOOM_SCRATCH_DIR), and a session never commits in-process. Run loom stage commit {stage_id} from a shell that keeps the session's environment, or from the operator shell; loom stage retry {stage_id} starts a session that can. Nothing was committed.")`; `RelayMode::Operator` calls `operator_proof::require_operator_token(cwd)?`; `RelayMode::Relay` is unchanged. `mod operator_proof;` is declared in `commit.rs` (`commands/stage/mod.rs` is not touched).
   - `commands/stage/commit/operator_proof.rs` (new): `pub(super) fn require_operator_token(cwd: &Path) -> anyhow::Result<()>`: `main_root = WorkDir::new(cwd)?.main_project_root()` (`None` is an error naming `cwd`); `state_root = WorkDir::new(&main_root)?.root().to_path_buf()`; `crate::daemon::read_user_token(&state_root)` must be `Some` and non-empty, else `bail!("loom stage commit without a session needs the operator's credential: {state_root}/user.token is not readable from this shell, so the commit was not made. A session that unset LOOM_SESSION_ID cannot read it. Run the command in the operator shell. Nothing was committed.")`. The token is only read: never compared, the daemon is not contacted, the contents are not parsed.
   - `relay/emit.rs`: doc comments only. The `NoScratch` doc names `loom stage commit` with `loom check` and `loom stage complete`; the `Operator` doc says `loom stage commit` needs `user.token` readable from the shell.
3. Sentences the stage makes false (`docs-sync`): `commands/docs/rewrite.rs` `guard_refs` and its call in `commands/docs/transaction.rs` are deleted (nothing else calls them; the compiler decides the imports); the clause "and the target-guard knowledge allowance" leaves the `Move` help in `cli/types_docs.rs`; in `README.md` the `loom docs move` paragraph loses "the `target-guard.refs` knowledge allowance,", the `loom stage commit` command-table comment gains "from the operator shell it needs `.loom/work/user.token` readable", and the paragraph beginning "A session does not run `git commit`" gains: a session without a scratch directory is refused, and a command run with a cleared session id commits only from a shell that can read `user.token`.
4. Converge (`converge`): fixture-backed test convergence; Codex runs no fixture tests. After the three codex units return it runs the scoped tests and the five contracts and fixes the codex-written files (`guard-core`, `commit-gate`, `docs-sync` territories) only to make a failing test or contract pass. It owns the flipped pinned tests below and the unit tests named in its brief.

Residuals (state plainly; recorded as `loom memory` decisions in the MEMORY block, curated into knowledge by the distill stage):

- What a session capsule denies under `R/.git` at HEAD (`sandbox/control_surfaces/session_denies.rs:128-132,147-174`, `session_denies_ref_store.rs:63-92`): `hooks/`, `config`, `config.worktree`, `logs/` (every reflog), `packed-refs`, every sibling stage's `worktrees/<name>/` directory, its own administrative directory's `config.worktree`, `gitdir` and `commondir`, and, in a worktree session, the common `HEAD` and `index` when they are regular files. The comment at `session_denies_ref_store.rs:43-50` states why `refs/` stays writable. What stays session-writable: all of `refs/` (`refs/heads/<target>`, any `refs/heads/loom/<other>`, tags), `objects/`, `info/`, and in a main-checkout session `HEAD` and `index`.
- So a session can still: write loose objects; move `refs/heads/<target>` by a file write or `git update-ref` with hooks disabled, which skips the `reference-transaction` hook and leaves no ledger line (a ref write by hook-enabled git is refused by the hook, `tests_confinement_target.rs`); move a sibling `refs/heads/loom/<other>` or its own stage branch.
- What the Target Guard then catches, because `check` runs on every orchestrator tick (`orchestrator/core/target_hold.rs:99`) and before every landing (`git/merge/mod.rs:214`): any target tip that is not a fast-forward of the accepted tip, any net control-path change, any `rev-list accepted..tip` commit not covered by an attested step (the rev-list rule makes this total, whatever the paths, when attestation is required), and `loom/*` stage work carried by the tip. A move that leaves the target at the accepted tip changes nothing to catch.
- What it does not catch: the stage refs. A session moving `loom/<other>` is stopped at landing only when that stage already verified (`git/merge/mod.rs:185-188`: the branch tip must equal `completed_commit`); before that stage verifies, the planted commit is what the stage verifies. Planted objects are not detected anywhere until they are referenced. Prevention of both is the object and ref quarantine, which is not in this plan.
- Not closed without the operation-state refusal: a session can plant `MERGE_HEAD`, `rebase-merge`, `CHERRY_PICK_HEAD` or `index.lock` where the Committer commits over it or reconciliation attributes a `MERGE_HEAD` that merges nothing. The Committer check needs the worktree's real administrative-directory accessor that `host-git-routing` (which depends on this stage) adds.
- Not closed without the relay call nonce: a subagent of the main agent's session can republish a control ticket inside the main call's window (same session, same stage). The `NoScratch` and `Operator` closure above does not depend on it.
- Attestation off (a tracked `core.hooksPath`, husky and similar; README target-guard paragraph) keeps `required` false: a crafted fast-forward with no control path and no `loom/*` work passes, and a control path added and removed in separate commits passes the net diff. An attested operator touch-and-revert of a control path is clear by design. A same-uid unconfined process (a hook, an operator-acknowledged unconfined session) that reads `user.token` passes the operator proof, as it passes every daemon request.
- Other commands with an `Operator` in-process mode (`loom stage complete`, for one) are not gated here; only `loom stage commit` reached the Committer.

INVARIANTS: an unattested move of a guarded target is held whenever attestation is required and `rev-list accepted..tip` has a commit not covered by an attested step, whatever its net diff or paths, and the hold never depends on `gap_paths`; `ControlPaths` is judged on the net endpoint diff only; every legitimate writer of the target appends an attestation or moves the record; `loom stage commit` makes no in-process commit without a non-empty `user.token` read through the main state root, and refuses `NoScratch` before any hook runs; a session that sets `LOOM_HOOK_CONTEXT=1` reaches the same token check.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| guard-core | Remove the carve-out from hook and evaluation; rev-list gap rule; refs text; hold wording | codex astra, algorithmically hard (trust decision on a commit-graph walk that a wrong design passes tests of; xhigh, 3 file-sized changes) | loom-hooks/git-reference-transaction-hook.sh, loom/src/git/target_guard/evaluate.rs, loom/src/git/target_guard/record.rs | Design 1. Ownership of these files passes to `converge` after the codex units return | doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/guard-core.md |
| commit-gate | `NoScratch` refusal, operator token proof, `RelayMode` docs | codex astra, algorithmically hard (security-sensitive trust check; xhigh, 3 file-sized changes) | loom/src/commands/stage/commit.rs, loom/src/commands/stage/commit/operator_proof.rs, loom/src/relay/emit.rs | Design 2. Ownership passes to `converge` after the codex units return | doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/commit-gate.md |
| docs-sync | `loom docs move` allow-line rewrite removed; help text, README sentences, target-guard module doc and empty-path wording | codex terra (mechanical: deletions and sentence edits whose text the brief states) | loom/src/commands/docs/rewrite.rs, loom/src/commands/docs/transaction.rs, loom/src/cli/types_docs.rs, loom/src/git/target_guard/mod.rs, loom/src/git/target_guard/text.rs | Design 3 and the fourth bullet of Design 1. Ownership passes to `converge` after the codex units return | doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/docs-sync.md |
| converge | Fixture-backed test convergence; flipped pinned tests; fix round for the codex units | loom-software-engineer (fixture-backed test convergence; Codex runs no fixture tests, and a failing test in codex code goes to a Claude fixer) | loom/src/git/target_guard/evaluate_tests.rs, loom/src/git/target_guard/tests.rs, loom/src/git/target_guard/memo_tests.rs, loom/src/git/target_guard/text_tests.rs, loom/src/commands/stage/commit/tests.rs, loom/src/commands/docs/tests.rs, loom/tests/target_guard_contracts.rs, loom/tests/target_ref_hook_contracts.rs, loom/tests/target_ref_hook_refusal_tests.rs, loom/src/orchestrator/core/merge_lifecycle_e2e_tests_guard_contracts.rs, loom/src/orchestrator/terminal/launch/tests_confinement_target.rs | Starts after `guard-core`, `commit-gate` and `docs-sync` return; may then edit their files, only to make a failing test or contract pass | doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/converge.md |

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| loom/src/git/target_guard/evaluate_tests.rs | Five tests that end on an unattested knowledge commit: `an_unattested_knowledge_only_change_is_accepted` (:89), `malformed_and_dangling_ledger_lines_are_skipped` (final commit `c`, :172), `a_ledger_of_resets_does_not_cycle` (final `k`, :200), `knowledge_gaps_between_attested_steps_are_walked_to_the_tip` (:220), `a_knowledge_commit_after_a_reset_and_its_undo_is_accepted` (:293) | The first and fourth become held (`Unattested` naming the knowledge path). In the other three the final commit is attested with the file's `attest` helper and the expected state stays `Clear`. New cases: an unattested commit plus its revert is held with the path named by `gap_paths`; a same-tree merge is held; an empty unattested commit is held with an empty path list; `an_attested_control_touch_and_revert_is_clear`; the same pair with `required = false` is clear, named `attestation_off_control_pair_is_a_stated_residual` |
| loom/src/git/target_guard/memo_tests.rs | `an_unevaluable_hold_is_evaluated_again_once_its_cause_is_repaired` expects `Clear` after repair for an unattested knowledge commit (:16) | Attest `k` once the ledger is repaired, so the repaired evaluation is `Clear` through the ledger |
| loom/src/git/target_guard/tests.rs | Refs file text with `allow doc/loom/knowledge/` (:99) | Expected text has no `allow` line |
| loom/src/git/target_guard/text_tests.rs | `Unattested` display with paths (:24) | Unchanged case kept; new case for the empty-path wording |
| loom/tests/target_guard_contracts.rs | `unattested_knowledge_only_move_is_accepted` (:190) | Renamed `unattested_knowledge_only_move_is_held`; asserts an `Unattested` reason naming `doc/loom/knowledge/x.md` |
| loom/tests/target_ref_hook_contracts.rs | Module doc (:2) and `sandboxed_session_knowledge_only_commit_is_allowed` (:126) | Doc reworded; renamed `..._is_refused`: non-zero exit, tip unchanged, stderr holds `loom: refusing to move` |
| loom/tests/target_ref_hook_refusal_tests.rs | Module doc ("the knowledge-only test", :2) | Doc reworded; the cases stay refusals |
| loom/src/orchestrator/core/merge_lifecycle_e2e_tests_guard_contracts.rs | Module doc (:3) and `knowledge_only_commit_lets_merges_continue` (:223) | Renamed `unattested_knowledge_commit_holds_merges`: `guard` returns a hold, `try_auto_merge(ID)` is false, the stage stays unmerged |
| loom/src/commands/stage/commit/tests.rs | `operator_mode_calls_commit_staged_in_process` (:260) | Writes `.loom/work/user.token` into its fixture first. New cases: `no_scratch_commit_is_refused_before_hooks`, the unit tests of `require_operator_token` (main checkout with a token passes; a worktree whose `.loom/work` links to it passes; no file, an empty file, and a link replaced by an empty directory refuse). The message-validation tests (`an_empty_message_is_refused` and the three after it) stay unchanged: the message check runs before the mode check |
| loom/src/commands/stage/commit.rs (module `native_gate_tests`, :243) | `cli_commit_refuses_before_hooks_in_both_modes` expects the native-worker text in both modes | Edited by `converge` after the hand-over (the module lives in the production file `commit-gate` writes): Operator without a token and `NoScratch` refuse with their own texts and no hook runs; a token plus a seeded worker still reaches the native-worker text |
| loom/src/commands/docs/tests.rs | `guard_refs_rewrite_changes_only_the_knowledge_allowance` (:73) and the refs half of `move_rewrites_summaries_and_guard_refs` (:103) | The first is deleted; the second keeps the summary half and drops the refs file |
| loom/src/orchestrator/terminal/launch/tests_confinement_target.rs | Comment at :32 naming "the hook's nor the guard's knowledge exception" | Comment only |

Literals swept for pins across `loom/src`, `loom/tests`, `loom-hooks`, `skills`, `agents`, `codex`, `plan-plugin`, `commands`, `web`, `README.md`, `CLAUDE.md.template`, `AGENTS.md.template`, `.github`: `knowledge_only`, `allow doc/loom`, `unattested_paths`, `target-guard.refs` rewrite, `loom: refusing to move` (unchanged), `running native Codex workers`, `RelayMode::NoScratch` (consumers: `commands/verify_relay.rs`, `commands/stage/{state_relay,complete_relay,adjudicate,merge/relay,contracts/freeze}.rs`, `commands/subagents/native_start.rs`, `orchestrator/adjudication/record.rs`: untouched). No skill, agent, codex, plan-plugin, command or template text names the knowledge carve-out or an in-process operator commit.

**Contracts** (risk walk): 1 untrusted input: the token file's contents are never parsed, only presence and non-emptiness (unit test in converge). 2 paths and symlinks: `operator-commit-needs-token` runs from a worktree whose `.loom/work` is a link (`O_NOFOLLOW` read refuses it), so a state root taken from the worktree fails the operator. 3 volume: none, no list grows (`gap_paths` is capped at `MAX_GAP_PATHS`, unit-tested). 4 configuration: none. 5 concurrency: none new (`check_locked` already holds the merge lock). 6 reachability: `reachable` entries `gap_paths` from `check_locked` and `require_operator_token` from `commit_with`; contracts 3 to 5 drive the built binary. 7 external data: git output on real temporary repositories, hook installed through `install_reference_transaction_hook`. 8 check-then-use and rule scope: `target-guard-knowledge-gap-held` (the knowledge rule removed for a sibling case), `revert-pair-held-attested-pair-clear` (the rev-list rule must hold the unattested pair and must not extend to an attested control touch), `no-scratch-commit-refused`, `operator-commit-needs-token` and `hook-flag-session-needs-token` (the three entrances to `commit_in_process`).

- `target-guard-knowledge-gap-held`: rejects an evaluation that still drops knowledge-prefix paths.
- `revert-pair-held-attested-pair-clear`: rejects a gap check that diffs endpoints and accepts a commit plus its revert, and rejects a control-path filter applied per commit.
- `no-scratch-commit-refused`: rejects a `NoScratch` path that still commits in-process (a valid token is present, so a token check alone would not refuse).
- `operator-commit-needs-token`: rejects an `Operator` path that commits on unset variables alone, and one that reads the token through the worktree link and so refuses the operator too.
- `hook-flag-session-needs-token`: rejects a gate keyed on `LOOM_SESSION_ID` being unset instead of on the token.

**Estimate** — slowest chain: codex units about 18 minutes (`guard-core` 3 file-sized changes at about 6 minutes each; the others run beside it), `converge` about 35 minutes, one review round with the logic probe about 20: about 75 minutes. Expected context about 250,000 tokens. Under both limits.

Use parallel subagents and skills to maximize performance.

### Stage: credential-guard-reads — Close three read bypasses in the credential guard

Necessity: Q2 file overlap (`loom-hooks/credential-guard.sh` and its five shell tests are owned by no other stage of this plan, and the contract file is new) and Q3 checkpoint (the guard is the only layer between a checkout-rooted session and the denied files, so the fix is proved on its own before later stages touch hook territory).

Order in the plan: no dependency. The in_loom_session comment is worded so it is true before and after dead-hooks-removal deletes learning-validator.sh.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| Section 2 item 1; 9.3 item 1 (denyRead part); addendum 4.2 bug #1 (a) | `expand_deny_entry` (`loom-hooks/credential-guard.sh`, the `/*)` arm) maps a single-slash `denyRead` entry to `$PROJECT_DIR/<rest>`. The capsule writes single-slash absolute entries (plan `deny_read` verbatim from `sandbox/settings/policy.rs::deny_read_patterns`; hidden host sockets from `sandbox/host_sockets.rs::hidden_socket_paths`), so a checkout-rooted session (Knowledge, Adjudication, Merge) reads, greps and globs them | `expand_deny_entry` prints one expansion per line; a `/p` entry yields the absolute `/p` and `$PROJECT_DIR/p`, and `deny_read_blocks` tests every line. `//p`, `~`, `~/p`, `./p` and bare `p` keep their single reading | contract `deny-entry-single-slash-absolute`; `credential-guard-deny-read.sh`, `credential-guard-session-policy.sh` new cases |
| Addendum 4.2 bug #1 (b) | A `Bash` `cd .loom/work` moves the persistent cwd of a checkout-rooted session; a later path-less `Grep`/`Glob` searches `.loom/work`, while the guard judges it as `$PROJECT_DIR` (the `Glob \| Grep) RAW_TARGET="$PROJECT_DIR"` arm) | An omitted `path` and every relative `path` resolve against the payload's absolute `cwd` (`.cwd // $PWD`); a missing, empty or relative `cwd` falls back to `$PWD`. The state-root rules then judge that root | contract `pathless-search-judged-from-payload-cwd`; `credential-guard-terminal-history.sh` new cases |
| Addendum 4.2 bug #1 (c) | `filtered_search` lets a relative `Glob` pattern (`**/*.terminal`, `*.token`, `*attestation.key`) through, so a search rooted above the state root enumerates its secrets | In a loom session, a `Glob` pattern is a filter that can reach the state root when it is absolute, holds `..`, has a `.loom` or `terminal-history` component, or its last component (one `{a,b}` group expanded, at most 32 alternatives) matches a state-root secret name sample and not the neutral name `a.rs`. A `Grep` `glob` of any text already counts and stays so. A `Glob` pattern with `..` from a root inside the state root blocks | contract `relative-secret-glob-above-state-root`; `credential-guard-terminal-history.sh` new cases |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| A single `/p` entry is absolute | Older Claude Code read `/p` as project-relative, and an operator `.claude/settings.local.json` may have been written for that reading (`doc/loom/knowledge/architecture/execution-containment.md`, "Sandbox-List vs Permission-Rule Path Syntax") | `/p` denies under both readings | The absolute reading closes the bypass; keeping the project reading can only deny more, so no operator file written for the old reading loses a deny |
| Allow entries read as absolute only; innermost match decides (big plan) | The shell hook never reads `allowRead` (`deny_read_blocks` reads `denyRead` only), and no loom session capsule at HEAD carries `allowRead` for a session this hook guards (`allowRead` is written only for plan sessions, `plan_session/sandbox/mod.rs`, which the Rust plan-session guard judges) | No allow handling is added | Nothing reopens a denied path; adding allow semantics would widen the hook with no writer to serve |
| Typo note for a repo-relative `/foo` entry in `settings.local.json` | `PreToolUse` stderr on an allowed call (exit 0) reaches no one | Dropped | Both readings now deny, so a `/foo` the operator meant for the project no longer silently does nothing |
| Set `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=1` in the wrapper (addendum 4.2) | The variable is set nowhere in the tree; the hook payload already carries the moved `cwd` | The guard judges the payload `cwd`; the wrapper stays unchanged | The bypass closes without changing how Claude Code's Bash tool tracks directories |

**Design**

All changes are in `loom-hooks/credential-guard.sh`, written for macOS Bash 3.2 and BSD tools (no associative arrays, no `mapfile`, no `${var,,}`, no `[[ -v ]]`; `jq` as today). Names below are fixed.

1. Search base. After the `case "$TOOL_NAME"`, read the payload once: `PAYLOAD_CWD=$(printf '%s' "$INPUT_JSON" | jq -r '.cwd // empty' 2>/dev/null || true)`; `case "$PAYLOAD_CWD" in /*) SEARCH_BASE="$PAYLOAD_CWD" ;; *) SEARCH_BASE="$PWD" ;; esac`. The path-less arm sets `RAW_TARGET="$SEARCH_BASE"` (not `$PROJECT_DIR`); the relative-path arm builds `LEXICAL_TARGET="$SEARCH_BASE/$RAW_TARGET"` (not `$PWD/...`). `PROJECT_DIR` keeps its one remaining job, rooting project-relative deny entries. The header comment names the payload `cwd` rule and why (the persistent cwd of a checkout-rooted session moves with `cd`).
2. Deny entry readings. `expand_deny_entry` prints one absolute path per line: `//p` prints `/p`; `/p` prints `/p` then `$PROJECT_DIR/p`; `~` forms and bare or `./` forms print one line each. In `deny_read_blocks`, replace the single `expanded=$(...)` with an inner `while IFS= read -r expanded` loop over the printed lines, `split_pattern` and `pattern_matches` per line, the entry text published in `DENY_ENTRY` on the first match. The comment above the function states the new rule and drops the claim that a single leading `/` is project-relative.
3. Relative secret globs. A new function `glob_names_secret <pattern>` returns 0 when the pattern can reach a state-root secret: (a) a component equal to `.loom` or `terminal-history` (tested with `case "/$pattern/" in */.loom/* | */terminal-history/*`); (b) the last component, with one `{a,b,...}` group expanded by splitting the inner text on `,` (more than 32 alternatives counts as a match), matches, as a bash glob (`[[ $sample == $alt ]]`, where `*` crosses nothing because samples hold no `/`), at least one sample in `admin.token`, `user.token`, `completion-attestation.key`, `x.terminal` and does not match `a.rs`. `filtered_search` calls it for `Glob` beside the existing absolute and `..` tests. Limit, stated in a comment with its revisit condition: a pattern that hides the name behind a wildcard in a directory component (`**/terminal-h*/*`) is not parsed; it is reached only by the root rules, so a revisit comes with any glob matcher that models dotfile and `**` semantics.
4. `..` from inside the state root. Where `walks_into_state_root` ends, add one arm: the call is a `Glob` whose pattern holds `..` and `TARGET` is inside the state root (`*/.loom/work/*` or under `WORK_ROOT`) blocks with the reason `a ".." pattern from a root inside the state root can climb out of it to the token files`.
5. Comment. The `in_loom_session` comment says "Same test as teammate-idle.sh, pre-compact.sh and learning-validator.sh"; `dead-hooks-removal`, which this stage does not wait for, deletes `learning-validator.sh`. The sentence becomes "Same test as teammate-idle.sh and pre-compact.sh", true before and after that stage.

Unchanged: the registration tables (`loom/src/fs/permissions/hooks/config.rs` rows for `credential-guard.sh`), `loom-hooks/tests/run-all.sh` (the five credential tests already have `run_test` lines; no new script is added), the block banners (their first lines are what contracts read), and rules (a) and (b)'s secret-name list.

README sentence (applied by `knowledge-distill`, README hand-over): in the paragraph beginning "Note: every stage's sandbox grants writes to `doc/loom/knowledge/**`", the sentence saying a checkout-rooted session's file tools are not checked against these files becomes: "`credential-guard.sh` checks file-tool paths against the session capsule's `denyRead` list in every session kind (a single-slash entry is read as an absolute path and as a project path); in a worktree `worktree-file-guard.sh` also refuses paths outside it."

Knowledge sentences this makes false (named in the report to the main agent; the worker records `loom memory note "stale-knowledge: ..."` for each it confirms, and writes no knowledge file): `doc/loom/knowledge/concerns/sandbox-and-confinement-gaps.md` where it says checkout-rooted file tools are not checked, or that an omitted search path is the project root; `doc/loom/knowledge/architecture/execution-containment.md` "Sandbox-List vs Permission-Rule Path Syntax" where it gives the credential hook's reading of a single `/`.

INVARIANTS: a single-slash deny entry matches under its absolute AND its project-relative reading, and every other spelling under exactly one reading; an omitted or relative search root is resolved from the payload `cwd`, never from `CLAUDE_PROJECT_DIR`, and falls back to the hook's own directory only when the payload carries no absolute `cwd`; a `Glob` filter that can name a state-root secret blocks from any root above the state root exactly as an absolute or `..` pattern does, while `**/*`, `*` and `**/*.rs` still run; the blocks apply in loom sessions only, so the operator's own session is refused nothing new; a missing or invalid capsule in a loom session still blocks.

Temp directories. All five `credential-guard-*.sh` scripts create their root with a bare `mktemp -d`, which on macOS ignores `TMPDIR` and creates under `/var/folders`, a path the confined criteria runner denies. Each becomes `mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"` (guard-core in its three scripts, converge in `credential-guard-tokens.sh` and `credential-guard-dotdot.sh`), so the stage's five script criteria run in the confined runner and in every later run.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| guard-core | Design items 1 to 5 in `credential-guard.sh` and the new cases in three existing test scripts | `codex astra`, algorithmically hard (gpt-6.2-astra, `--effort xhigh`: a trust decision in a security hook, path readings and glob reachability that a wrong design gets past its own tests; 4 file-sized changes, budgeted at twice a sol unit, about 25 minutes) | loom-hooks/credential-guard.sh, loom-hooks/tests/credential-guard-deny-read.sh, loom-hooks/tests/credential-guard-terminal-history.sh, loom-hooks/tests/credential-guard-session-policy.sh | Design items 1 to 5, INVARIANTS. Ownership of these four files passes to `converge` after the unit returns | doc/plans/briefs/loom-priority-fixes/credential-guard-reads/guard-core.md |
| converge | Run the five credential scripts, the syntax check and the frozen contracts; fix every failure in the unit's hook and scripts | `loom-software-engineer` (sonnet; off Codex: a shell hook proved by running its `loom-hooks/tests/*.sh` scripts and iterating on Bash 3.2 and BSD tools, which Codex does not do, and a failing test in Codex code goes to a Claude fixer) | loom-hooks/tests/credential-guard-tokens.sh, loom-hooks/tests/credential-guard-dotdot.sh | Starts after `guard-core` returns; may then edit its four files, only to make a failing script or contract pass; edits the two regression scripts only if a case needs a payload change | doc/plans/briefs/loom-priority-fixes/credential-guard-reads/converge.md |

The contract file `loom/tests/credential_guard_read_contracts.rs` is written and frozen by the contract session before either row starts; both read it and never edit it.

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| `loom-hooks/tests/credential-guard-deny-read.sh` | `denyRead` readings of `~`, project-relative and symlinked entries | add a `/<abs>` entry: Read of the absolute path blocks, Read of `<project>/<abs>` blocks, `//<abs>` blocks only the absolute path, a sibling path allows |
| `loom-hooks/tests/credential-guard-session-policy.sh` | capsule policy in a checkout-rooted loom session | add a single-slash absolute capsule entry for every tool in the existing loop (Read, Write, Edit, MultiEdit, NotebookEdit, Grep, Glob) |
| `loom-hooks/tests/credential-guard-terminal-history.sh` | state-root walk and history blocks | add `cwd` to payloads: path-less Grep and Glob with `cwd` = state root block, with `cwd` = repo root or a state-root subdirectory run; relative `**/*.terminal`, `*.token`, `*attestation.key`, `*.{rs,terminal}` Glob patterns from the repo root block in a session and run outside one; `**/*.rs`, `**/*` and `*` run; `../*.token` from a state-root subdirectory blocks, `*.md` there runs |
| `loom-hooks/tests/credential-guard-tokens.sh`, `credential-guard-dotdot.sh` | token files through the symlink; `..` normalisation | none unless a case needs a `cwd` in its payload (converge); run as regression |
| `loom/tests/hook_payload_guard_contracts.rs` | `credential-guard.sh` fails closed on a bad payload | none; run unchanged |
| `loom/src/plan_session/guard/search.rs`, `tests_cases.rs` | comments name `filtered_search`; the Rust plan-session guard is a separate port | none |

Every literal changed or pinned elsewhere was searched (`expand_deny_entry`, `filtered_search`, `walks_into_state_root`, the banner text) across `loom/src`, `loom/tests`, `loom-hooks`, `skills`, `agents`, `codex`, `plan-plugin`, `commands`, `web`, `README.md`, `CLAUDE.md.template`, `AGENTS.md.template` and `.github`: only the script and the Rust comment above name them.

**Contracts**

8-point walk: (1) parsing: deny-entry spellings and Glob pattern text with brace alternatives, contracts 1 and 3; (2) trust decisions: the read denial and state-root block, with a control beside each; (3) check-then-use: the path-swap residual stays as recorded, no contract; (4) state machine: none; (5) numeric bounds: the 32-alternative cap is conservative (over the cap blocks), covered by a script case; (6) concurrency: none; (7) sibling case: `Grep` glob beside `Glob` pattern, and Glob/Grep both for the path-less rule, covered inside contracts 2 and 3; (8) cross-platform: the entry is written in the tempdir's non-canonical spelling so macOS `/var` against `/private/var` is exercised.

Contracts (file `loom/tests/credential_guard_read_contracts.rs`, driving `bash loom-hooks/credential-guard.sh` found through `env!("CARGO_MANIFEST_DIR")` with `../loom-hooks`, the pattern of `loom/tests/hook_payload_guard_contracts.rs`; `jq` from `PATH`, a cleared environment otherwise; exit 2 blocks, exit 0 allows):

- `deny-entry-single-slash-absolute`: loom session (cwd and `CLAUDE_PROJECT_DIR` = `<tmp>/checkout`, `LOOM_SESSION_ID`, `LOOM_STAGE_ID`, `LOOM_WORK_DIR` = `<tmp>/work`, capsule `denyRead` `["/<tmp>/outside/secret", "//<tmp>/outside/deep"]`). Rejects reading `/p` as project-relative only.
- `pathless-search-judged-from-payload-cwd`: the knowledge-session shape after `cd .loom/work`. Rejects judging a path-less search from the project directory.
- `relative-secret-glob-above-state-root`: Glob of `<tmp>/main` with `**/*.terminal`, `*.token`, `*attestation.key` blocks; `**/*.rs` and `**/*` run; the same patterns outside a loom session run. Rejects a guard that blocks only absolute and `..` patterns, and one that blocks every glob.

**Estimate**

Slowest chain: `guard-core` about 25 minutes (astra at xhigh, four file-sized changes), then `converge` about 25 minutes (run the scripts and contracts, fix), then one review round and fixes about 15: about 65 minutes. Context about 120,000 tokens. Acceptance runs no binary build: the five credential scripts source no helper that builds or locates the loom binary and write only under `mktemp -d` in `TMPDIR`.

### Stage: foreground-timeout — Idle bound on Claude foreground sessions, the Codex runner and the planner pressure wait

Necessity: Q2 file overlap and Q4 context. One idle clock and one config key bound four waits (`claude::run_foreground`, the Codex runner thread, the planner's `wait_claude`, and through the first, `loom knowledge bootstrap`); the config key forces the web config fixture and bundle. The stage owns `loom/src/claude/**`, `loom/src/pressure/codex_run/**`, the planner pressure driver files and the `[pressure]` config files, which no other stage of this plan edits for this purpose. It depends on nothing.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| Bug #13 (proposal 2 item 13; 8.2 and 8.3 rows "CLI `loom pressure` (Claude)") | `claude::session::run_foreground` (`loom/src/claude/session.rs:87`) loops on `try_wait` and the marker forever | The idle bound lives inside `run_foreground` with its signature unchanged. A session that shows no progress for `pressure.step_timeout_secs` gets SIGTERM, a 4 s grace, SIGKILL, its marker removed, and `Err(StepStalled)` | contracts `a-silent-claude-step-is-stopped-and-not-recorded`, `a-claude-step-with-transcript-growth-outlives-the-bound`; `claude::session::stall_tests` |
| Bug #13 (addendum row "Knowledge: `bootstrap/mod.rs`") | `loom knowledge bootstrap` waits on the same loop: `spawn_session` (`loom/src/commands/knowledge/bootstrap/mod.rs:256`) calls `run_foreground` | Covered by the bound inside `run_foreground`; `spawn_session` is not edited. The `Err` already propagates after the brief is removed and before the receipt is written | contract `a-silent-bootstrap-session-is-stopped-without-a-receipt` |
| Bug #13 (8.3 row "CLI `loom pressure` (Codex)") | `pressure::codex_run::run_attempts` (`loom/src/pressure/codex_run.rs:235`) blocks in `child.wait()` | The runner thread polls `try_wait` and the attempt log's mtime; a log that stops growing for the bound gets its process group killed, the run returns `Err(StepStalled)`, and no fallback model starts | contract `a-silent-codex-attempt-is-killed-not-retried`; `pressure::codex_run::idle::tests` |
| Bug #13 (8.3 row "Planner-server pressure") | `plan_server::pressure::driver::step::wait_claude` (`step.rs:198`) waits without a bound | `wait_claude` runs an `IdleClock` fed by bridge events of its session and its transcript mtimes, paused while the session waits for a person; a stall ends the step `Failed` with a reason, and the existing teardown ends the session and Codex | `plan_server::pressure::tests::stalls`; `reachable` |
| Bug #13 ("configurable, default 1800 s") | no key | `pressure.step_timeout_secs`, user and project tier, number, minimum 1, built-in 1800 | contract `step-timeout-key-defaults-to-1800-and-refuses-zero`; `user_config` and `config_api` tests |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| "wall-clock timeout, default 1800 s" | `run_foreground` spawns the session with inherited stdin, stdout and stderr (`claude/session.rs:103-105`); it is an interactive session a person reads and steers, and `loom knowledge bootstrap` runs the same one | The bound counts time without progress, never elapsed time. A working or attended session is never stopped | A hung or abandoned step still ends after the bound (default 1800 s). A wall clock would kill a review someone is reading |
| Bound "in `wait_claude` / `CodexHalf`" | `CodexHalf::wait` already polls every 100 ms; the unbounded call is `child.wait()` in the shared runner thread (`codex_run.rs:240`) | One bound inside `run_attempts`, used by the CLI and the planner server alike | A bound in `CodexHalf` leaves the CLI runner unbounded |
| A separate bounded entry point at the `loom pressure` call site | `run_foreground` has two callers, `commands/pressure/spawn.rs:87` and `commands/knowledge/bootstrap/mod.rs:259` | `run_foreground` reads the key itself (`pressure::models::step_timeout_for(cwd)`); `spawn_codex_with_fallback` reads it from its `repo_root` the same way | No call site changes and no signature changes: every present and later caller is bounded without knowing about the bound |
| A progress signal from the session's output | Stdio is inherited, so loom sees neither the output nor the input | Progress for a Claude foreground session is a `*.jsonl` transcript under `~/.claude/projects/<slug>/` modified after the spawn (`provider_data::resolve::projects_root`, `project_slug`, `loom/src/provider_data/resolve.rs:92,101`), or, on a terminal, the tty device's access time (best effort) | Transcript growth is real at HEAD and is what `loom usage` already reads. A session whose transcript directory never appears on a terminal is never stopped: an unobservable session is not an idle one |

**Design**

Every driver reads the same `IdleClock` and the same key; no call site of `run_foreground`, `spawn_codex_with_fallback` or `CodexRetirement::spawn_with_fallback` changes.

1. Config (`config-key`). `pressure.step_timeout_secs`: `ValueKind::Number`, `number_min` 1, built-in `crate::claude::DEFAULT_PRESSURE_STEP_TIMEOUT_SECS: u32 = 1800`. Declared in `user_config/keys.rs` `HEAD_KEYS` after `pressure.rounds` with help "Seconds a Claude or Codex step of loom pressure or loom knowledge bootstrap may show no progress before it is stopped (at least 1)". Parsed in `user_config/pressure.rs` `PressureSection` (`parse::get_u32`), read by `UserConfig::pressure_step_timeout_secs() -> u32`, resolved in `pressure_value_of`, rendered by `pressure_toml`. Project tier: `PressureConfig::step_timeout_secs() -> Option<u32>` (zero dropped with the same warning `rounds` uses) and the `"step_timeout_secs"` arm of `pressure_key` in `user_config/workspace.rs`. Resolvers in `pressure/models.rs`: `pub fn resolve_step_timeout(project: &PressureConfig, user: &UserConfig) -> Duration` (project, then user, then built-in) and `pub fn step_timeout_for(root: &Path) -> Duration` (`project_pressure_config(root)` plus `UserConfig::load()`). There is no flag. Copy `pressure.rounds` through every layer.
2. Idle clock (`idle-clock`, `loom/src/claude/idle.rs`, `pub(crate)`, declared by `pub(crate) mod idle;` in `claude.rs`): `IdleClock::{new(limit: Duration, now: Instant), progress(&mut self, now), pause(&mut self), resume(&mut self, now), idle(&self, now) -> Duration, expired(&self, now) -> bool}` on monotonic `Instant`; progress never moves the last-progress instant backwards; a paused clock reports zero idle and never expires; `resume` counts from `now`. `MtimeWatch::{new(), advanced(&mut self, newest: Option<SystemTime>) -> bool}` (true only when `newest` is later than every earlier value). `newest_mtime<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<SystemTime>` (regular files only, missing and unreadable skipped, symlinks not followed). `newest_mtime_under(dir: &Path, since: SystemTime) -> Option<SystemTime>` (`*.jsonl` files at depth at most 3 whose mtime is at least `since`; a subdirectory is entered only when its own mtime is at least `since`; symlinks skipped; at most 20 000 entries examined). `describe(limit: Duration) -> String` ("90 seconds", "30 minutes"). `StepStalled { pub(crate) step: String, pub(crate) idle: Duration }` with `Display` "`<step>` made no progress for `<describe(idle)>` (pressure.step_timeout_secs); it was stopped" and `std::error::Error`.
3. Foreground bound (`foreground-bound`, `claude/session.rs` plus `claude/session/bound.rs`). `run_foreground(claude_path, cwd, args, marker) -> Result<ClaudeOutcome>` keeps its signature. It builds `StepBound::for_claude_session(crate::pressure::models::step_timeout_for(cwd), cwd)` and runs the private `run_foreground_with(claude_path, cwd, args, marker, &StepBound)`, which the stall tests call with short limits. `StepBound::new(limit: Duration, transcripts: Vec<PathBuf>, tty: Option<PathBuf>, probe_every: Duration)`; `tty` is `Some` exactly when stdin is a terminal, and `StepBound::for_claude_session(limit, cwd)` sets `transcripts` to `projects_root()` joined with `project_slug(canonical cwd)` and `project_slug(cwd as given)` (deduplicated; the first is what Claude Code derives on a path with symlinks), `tty` to the device of `ttyname(stdin)`, and `probe_every` to 5 s. Each 300 ms poll keeps today's order: child exit (the marker wins over the exit code), then the marker, then, new, the probe every `probe_every`. A probe feeds the `IdleClock` with the newest of `newest_mtime_under(dir, spawn_time)` over `transcripts` and the tty device's access time (a read of the terminal is a keystroke; its modification time is Claude's own redraw and never counts), through one `MtimeWatch`, and records whether any transcript directory exists. The bound expires only when `clock.expired(now)` and the session is observable: a transcript directory was seen at least once, or `tty` is `None`. Expiry runs `terminate_idle_session` (SIGTERM, `TERM_GRACE_MS` grace, SIGKILL; the session shares the operator's foreground process group, so no `killpg`), removes the marker and returns `Err(anyhow::Error::new(StepStalled { step: "the claude session".into(), idle }))`. The terminal access time is best effort and is not exercised against a real terminal in the tests (`tty` is a plain file there); a platform that does not update it only loses the keystroke signal, and transcript growth still counts. Revisit when a person is observed stopped while typing. `commands/pressure/spawn.rs` `run_claude_foreground` adds the `anyhow` context "`<slash>` stopped; the run ended before its record, so the plan was not recorded as pressure-tested and keeps what the session had edited (review `git diff`); rerun `loom pressure <plan>`" when the error is `StepStalled`; the existing `Err` paths already cancel a running Codex (`run_foreground_with_codex`, `terminal.rs:176`) and delete the report (`pressure/mod.rs:121-128`), so no record is written and `main` exits non-zero. `loom knowledge bootstrap` needs no edit: `launch` removes the brief, then propagates the `Err` before `finalize` and the receipt, and the lock is released on return.
4. Codex runner bound (`codex-runner-bound`, `pressure/codex_run.rs` plus new `pressure/codex_run/idle.rs`; `codex_run.rs` has 20 lines of headroom, so the logic lives in `idle.rs`). `start_run` (private, called by `spawn_codex_with_fallback` and `CodexRetirement::spawn_with_fallback`) computes `step_timeout_for(repo_root)` into `CodexJob.idle_limit`; no public signature changes. `run_attempts` replaces `child.wait()` with `idle::wait_attempt(child: &mut Child, log_path: &Path, limit: Duration) -> io::Result<Attempt>`, `Attempt::{Exited(ExitStatus), Stalled}`: `try_wait` every 200 ms, `newest_mtime([log_path])` through an `MtimeWatch` every 2 s into `IdleClock::progress`; on expiry (checked after `try_wait` in the same tick) it calls `crate::process::kill_group` (`loom/src/process/owned.rs:203`) while the leader is still unreaped, so the group id cannot be recycled, then reaps. A stalled attempt makes `run_attempts` return `Err(anyhow::Error::new(StepStalled { step: "codex".into(), idle }))` at once, before the `unavailable_line` check, so no fallback model starts. `RunControl` stays the outside kill used by `retire` and `cancel_and_join`; it cannot carry the reason, which is why the bound lives in the thread that owns the `Child`. The CLI `wait_codex(..)?` (`terminal.rs:243`) and the planner's `classify` (`codex.rs:338`, "Codex failed: <error>") already carry an `Err` from `join`, so neither needs an edit.
5. Planner wait (`planner-wait`, `plan_server/pressure/driver/step.rs` plus new `driver/step/idle.rs`; `step.rs` has 18 lines of headroom). `Waited::Stalled(Duration)`; `state_of` maps it to `Failed`; `failed_verdict` maps it to `stop(label, "the session made no progress for <describe> (pressure.step_timeout_secs); it was stopped")`, which the view shows as a failed run with that step and reason; `end_claude` already tears the session and Codex down for any state but `Done`. `chat.rs` `Waited` match treats `Stalled` like `TimedOut` (it cannot occur there). `wait_claude` owns `IdleClock::new(self.step_idle, Instant::now())`; `next_end` takes `&mut IdleClock`: a `BridgeEvent` of this session (the variants carry `id`, except `Waiting`, which carries `session`) calls `clock.progress(now)`; `Waiting { waiting: true, .. }` calls `pause()`, `waiting: false` calls `resume(now)` (the holder-away grace, not this bound, ends a wait for a person); the existing 2 s `found` duty also feeds `newest_mtime(main + subagents of sessions.transcripts(id))` through an `MtimeWatch` into `progress`. The expiry check runs last in each tick, after the end, stop, Codex-poll, teammate and pane checks, so an `Ended` event and a Stop win over the bound. `RunEnv.step_idle: Duration` comes from `Tools.step_idle: Option<Duration>` (tests) else `step_timeout_for(ctx.root())`, fixed in `accept` (`driver.rs:215`). Both `wait_claude` callers (`step.rs:98` with Codex, `claude_only.rs:50` without) are bounded.
6. Web and docs (`web-fixture`, `docs`). The new key is a row of the web settings page: `web/src/api/fixtures/config.json` is pinned to a real payload by `commands::status::web::config_api::tests::the_config_fixture_matches_a_real_payload` (regenerated with `REGEN_FIXTURE`, then `oxfmt`), `web/src/components/settings-model.test.ts` pins the pressure row count (4 becomes 5), and the page bundle `web/dist` embeds the fixture's keys' consumers, so the stage's main agent runs `bun run build` in `web/` and stages `web/dist/` before the final review. No wire type and no zod schema changes: the strict schema already accepts a number row in a known section.

Doctrine and documentation sentences this change makes false or incomplete, with their owner (all `docs` unless noted):

| File | Sentence | Edit |
| --- | --- | --- |
| `README.md` line 670 | "Claude stays interactive and auto-closes when done." | Add: a Claude step or Codex review that shows no progress for `pressure.step_timeout_secs` (default 1800 s; transcript growth, bridge events and terminal input count as progress) is stopped, the run ends non-zero, no record is written, and rerunning `loom pressure <plan>` resumes |
| `README.md` config table (line 913-919) | lists the `pressure.*` keys | Add the row `pressure.step_timeout_secs`, `1800`, "integer, at least 1", "per key" |
| `README.md` line 1032 | "forty-three base configuration keys ... plus `pressure.rounds`" | forty-four; "plus `pressure.rounds` and `pressure.step_timeout_secs`" |
| `README.md` line 1043 | "Forty of the forty-two keys have a project tier" | forty-one of the forty-three |
| `README.md` line 1355 | `loom knowledge bootstrap` runs "an interactive foreground Claude session" | Add: it is stopped, with no receipt written, when it shows no progress for `pressure.step_timeout_secs` |
| `doc/product/feat-planner/section_11.md` ("A step fails" bullet, line 170) | a step fails only when a session dies or Codex exits fatally | Add the stalled-step case: reason "the session made no progress for 30 minutes (pressure.step_timeout_secs); it was stopped", run Failed, no record |

Knowledge files (`doc/loom/knowledge/concerns/runtime-and-session-safety.md` "Pressure Fallback Open Items" first bullet, which says Claude pressure steps have no timeout) are curated by the knowledge-distill stage: the implementing session records `loom memory note "stale-knowledge: ..."` for it. `loom/src/cli/types.rs` and `commands/address.md` need no edit.

INVARIANTS: a bound expires only after `limit` of continuous no-progress on a monotonic clock, never while a person is owed an answer (`Waiting`), never when the marker or the child exit is already visible in the same poll, and never when a terminal session cannot be observed; a stalled Codex attempt never selects a fallback model; a zero or missing `pressure.step_timeout_secs` never means "no bound" and never means "expire at once"; every driver (CLI Claude via `run_foreground`, CLI Codex via `run_attempts`, planner Claude, planner Codex via the same runner) reads the same `IdleClock` and the same key, and `run_foreground` bounds every Claude foreground launch (`loom pressure` and `loom knowledge bootstrap`) without a call-site change.

**Workers**

Order: `config-key`, `idle-clock`, `foreground-bound`, `codex-runner-bound` and `planner-wait` start in one message; each brief pins every foundation signature it calls (`step_timeout_for`, `IdleClock` and the rest), so the lib compiles once `config-key` and `idle-clock` return, and a compile error in a sibling's file is the sibling's. `docs` and `web-fixture` start after `config-key` returns. The stage's main agent rebuilds `web/dist` once after `web-fixture` and before the final review, then runs the gate; every failing test or review finding goes to `loom-software-engineer`, never back to Codex. No signature of an existing function changes, so no parallel worker's callers sit in another worker's files.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| config-key | the `pressure.step_timeout_secs` key through every config layer, the two resolvers, the default constant | codex terra (gpt-6.1-terra; mechanical copy of `pressure.rounds`, pinned test edits) | loom/src/claude.rs, loom/src/user_config/keys.rs, loom/src/user_config/pressure.rs, loom/src/user_config/workspace.rs, loom/src/user_config/tests.rs, loom/src/user_config/tests/value.rs, loom/src/fs/work_dir/config_sections/pressure_config.rs, loom/src/pressure/models.rs, loom/src/commands/status/web/config_api/tests/pressure_matrix.rs | Design 1 | doc/plans/briefs/loom-priority-fixes/foreground-timeout/config-key.md |
| idle-clock | `IdleClock`, `MtimeWatch`, mtime scans, `describe`, `StepStalled` and their unit tests | codex sol (gpt-6.2-sol; new module with pinned interface and unit tests) | loom/src/claude/idle.rs, loom/src/claude/idle/tests.rs | Design 2 | doc/plans/briefs/loom-priority-fixes/foreground-timeout/idle-clock.md |
| foreground-bound | the idle bound inside `run_foreground` and its stall unit tests, the stall context message | codex astra (gpt-6.2-astra, algorithmically hard: kill and no-kill decisions on a person's session, check-then-use order, observability rule) | loom/src/claude/session.rs, loom/src/claude/session/bound.rs, loom/src/claude/session/stall_tests.rs, loom/src/commands/pressure/spawn.rs | Design 3; frozen contract file `loom/tests/foreground_timeout_contracts.rs` | doc/plans/briefs/loom-priority-fixes/foreground-timeout/foreground-bound.md |
| codex-runner-bound | the idle bound in the Codex runner thread | codex astra (gpt-6.2-astra, algorithmically hard: process-group kill before reap, retry semantics) | loom/src/pressure/codex_run.rs, loom/src/pressure/codex_run/idle.rs, loom/src/pressure/codex_run/idle/tests.rs | Design 4; frozen contract file | doc/plans/briefs/loom-priority-fixes/foreground-timeout/codex-runner-bound.md |
| planner-wait | the planner `wait_claude` idle clock, `Waited::Stalled`, `Tools`/`RunEnv` fields and stall tests | codex sol (gpt-6.2-sol; stateful loop but the clock holds the logic; fake-session tests are converged afterwards by Claude) | loom/src/plan_server/pressure/install.rs, loom/src/plan_server/pressure/driver.rs, loom/src/plan_server/pressure/driver/step.rs, loom/src/plan_server/pressure/driver/step/idle.rs, loom/src/plan_server/pressure/driver/chat.rs, loom/src/plan_server/pressure/tests.rs, loom/src/plan_server/pressure/tests/stalls.rs, loom/src/plan_server/pressure/tests/fake.rs | Design 5 | doc/plans/briefs/loom-priority-fixes/foreground-timeout/planner-wait.md |
| docs | README and product-spec sentences | codex terra (gpt-6.1-terra; every sentence given) | doc/product/feat-planner/section_11.md | Design 6 (doctrine table) | doc/plans/briefs/loom-priority-fixes/foreground-timeout/docs.md |
| web-fixture | regenerate the config fixture and fix the web row count | loom-software-engineer (sonnet; off Codex: the cargo fixture regeneration and `vitest` are fixture-backed runs Codex does not do; every command is given) | web/src/api/fixtures/config.json, web/src/components/settings-model.test.ts, web/src/components/settings-dialog.test.tsx, web/src/components/settings-plan-section.test.ts | Design 6 | doc/plans/briefs/loom-priority-fixes/foreground-timeout/web-fixture.md |

**Planned edits of pinned tests**

| Test file | What it pins | Edit | Owner |
| --- | --- | --- | --- |
| loom/src/user_config/tests.rs (default match near line 368) | one default per key; an unlisted key panics | Add the arm `"pressure.step_timeout_secs" => assert_eq!(value, "1800")` | config-key |
| loom/src/user_config/tests.rs (`config --print` text near line 125-140) | the printed `[pressure]` block | Add `step_timeout_secs = 1800` after `rounds` where the full block is asserted | config-key |
| loom/src/commands/status/web/config_api/tests/pressure_matrix.rs | `pressure_values` returns `[_; 7]` | Return `[_; 8]` with `("pressure.step_timeout_secs", config.step_timeout_secs().map(ConfigValue::Number))` | config-key |
| web/src/api/fixtures/config.json (`the_config_fixture_matches_a_real_payload`) | the full config payload | Regenerate; the diff is one new entry | web-fixture |
| web/src/components/settings-model.test.ts (lines 42-54) | pressure section has 4 rows, row 3 single | 5 rows, rows 3 and 4 single | web-fixture |
| loom/src/plan_server/pressure/tests.rs (`tools_at`, line 281) | the `Tools { .. }` struct literal | Add `step_idle: None` | planner-wait |
| loom/src/plan_server/pressure/driver/chat.rs (match on `Waited`, line 40) | exhaustive match | Add the `Stalled` arm | planner-wait |
| loom/tests/pressure_pipeline_contracts.rs | the pipeline record writer | Unchanged; must stay green | none (acceptance) |

**Contracts**

Risk checklist walk:

1. Untrusted input: a config value of zero, a negative or a non-number for `pressure.step_timeout_secs`, and an unknown key in the project `[pressure]` table (`deny_unknown_fields`). Covered by `step-timeout-key-defaults-to-1800-and-refuses-zero` and the `user_config` and `pressure_config` unit tests.
2. Filesystem paths and symlinks: the transcript scan reads below `~/.claude/projects`; a symlink there must neither be followed nor count as progress. `claude::idle` unit test; read-only, not a trust boundary, so no contract.
3. Process I/O volume and scale: the scan runs every 5 s over a project directory holding thousands of transcripts. Subdirectories are entered only when their mtime is recent and at most 20 000 entries are examined; a unit test builds 2 000 stale files and bounds one probe. Bootstrap shares the scan and the cap.
4. Configuration propagation: a non-default `step_timeout_secs` (1 or 2) must change when a step stops, for the Claude foreground path, the bootstrap path and the Codex runner. Covered by the three stall contracts with non-default values.
5. Lifecycle and concurrency: a stalled Codex attempt must not start the fallback model and must not leave a grandchild running; a marker present at the instant of expiry completes the step; an `Ended` event or a Stop wins over the bound in the planner; a paused clock does not expire. Covered by `a-silent-codex-attempt-is-killed-not-retried` and unit tests for the other three.
6. Reachability: `run_foreground` from `run_live` and from `spawn_session`, `step_timeout_for` from `run_foreground`, `IdleClock` from `wait_claude` and `run_attempts` (`reachable`), plus the binary-driven contracts.
7. External data: the transcript layout (`~/.claude/projects/<slug>/<session>.jsonl`, `<session>/subagents/agent-<id>.jsonl`) is Claude Code's. The slug and layout come from the `provider_data::resolve` helpers `loom usage` already reads; a layout change makes the directory unobservable, which fails safe (a terminal session is then never stopped). The contract with transcript growth builds its path with the same slug rule the code uses.
8. Check-then-use and rule scope: the expiry check follows the marker and exit checks inside one poll (same state read and acted on). The same rule is applied to the sibling waits (CLI Claude, CLI Codex, planner), and the fourth sibling, bootstrap, is covered by the same function; its `Err` path (brief removed, no receipt, no refresh, marker gone) is covered by a contract.

Why each contract exists (all in `loom/tests/foreground_timeout_contracts.rs`; the CLI contracts run the built binary with a fake `claude` shell script first on `PATH`, no real `claude` binary; the Codex contract calls the public `loom::pressure::codex_run::spawn_codex_with_fallback` with a shell script standing in for `codex`; the pipeline contracts' `support.rs` helpers may be reused):

- `a-silent-claude-step-is-stopped-and-not-recorded`: an implementation that stops waiting but exits 0, records the plan, or leaves the session process running.
- `a-claude-step-with-transcript-growth-outlives-the-bound`: a wall-clock timeout that stops a working session two seconds after it started.
- `a-silent-bootstrap-session-is-stopped-without-a-receipt`: a bound added only at the `loom pressure` call site, which leaves `loom knowledge bootstrap`, the other `run_foreground` caller, waiting forever, or one that writes the receipt after the stop.
- `a-silent-codex-attempt-is-killed-not-retried`: a bound that kills Codex and lets the unavailable-model fallback start the next candidate, or kills only the group leader.
- `step-timeout-key-defaults-to-1800-and-refuses-zero`: a default other than 1800, and a zero that is stored and silently means "no bound" or "expire at once".

**DROPPED** (what `pressure-bounds` had that this scope leaves out): `--cross-model`, `pressure.cross_model` and the single-pass default for `loom pressure` and the planner server (`CodexAvailability::detect_for`, `MissingCodex::Off`, the record text "Claude review only", `dry_run` changes); the `/address` effort default change to `medium` and every pin of it; the dry-run `Step bound` line; `DryRun.step_timeout` and `TerminalDriver.step_timeout`; the `CodexOutcome.idle_timeout` field and the extra trailing parameter of `spawn_codex_with_fallback` (the stall is an `Err`, and the limit is read from the key); the `cli/types_pressure.rs` help text; `doc/product/feat-planner/section_01.md`; the knowledge-file memory notes other than the one stale bullet.

**Estimate**

Slowest chain: `foreground-bound` or `codex-runner-bound` about 45 minutes (astra at xhigh, twice a sol unit), beside `config-key` (10) and `idle-clock` (20); then `web-fixture` (10, after `config-key`), `bun run build` (5), the gate and one convergence round by `loom-software-engineer` (20): about 80 minutes. Expected context about 150 000 tokens for the largest worker.

### Stage: bash-guard-parse-interest — Per-guard parse interest, larger splice limits and fewer lexer refusals

Necessity: Q2 file overlap — `loom/src/hooks/guard/entry.rs`, the registry and `loom/src/parser/shell_lex/**` are one territory that no other stage of the plan edits, and the entry rule cannot ship before the lexer changes its refusals without leaving ordinary commands blocked.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| §2 item 7 (bug #7); addendum 3.2 | Every guard exits 2 on a command the lexer cannot parse, including the advisory guards (`prefer-modern-tools`, `poll-guard`) and `worktree-isolation`, so a lexer limit refuses a valid command with no way to run it | `loom hook run <name>` (`entry.rs::run_guard`) asks `registry::interest::blocks_on_unparsed(name, text)` before it refuses an `Unparsed`; a guard with interest `Never` allows, a blocking guard refuses only when the text can reach one of that guard's blocks | contracts `unparsed-needle-rule`, `fail-open-guards` |
| §9.4 item 1 (`MAX_SPLICE_BYTES`, `MAX_SPLICE_LEVELS`) | `sh -c` scripts over 16 KiB and splices nested past 2 levels are refused | `MAX_SPLICE_BYTES` 16384 to 131072 (128 KiB), `MAX_SPLICE_LEVELS` 2 to 4; every other bound stays | contract `lexer-limits-and-conditionals` |
| §9.4 item 1 (`Syntax::hash`) | `#` inside `[[ ]]` is refused as ambiguous, so `[[ x =~ (a #) ]]` and `[[ ( -n x ) ]] # note` make a guard fail | `=~` operands are tracked: `#` is literal inside the operand and a comment everywhere else; `Hash::Ambiguous` is deleted | contract `lexer-limits-and-conditionals`; differential tests |
| §9.4 item 1 (extglob in command position) | `!(..)` or `@(..)` where a command name may stand is refused with the generic ambiguity message | Still refused (bash reads it as a subshell with extglob off and a glob command name with it on, and the hook cannot see the shell option), now with `ParseError::ExtglobCommand` and a remedy message | contract `lexer-limits-and-conditionals` |

**Differs from the proposal**

| Proposal | Code | This stage | Why it still resolves the finding |
| --- | --- | --- | --- |
| Addendum 3.2: "never fail closed on `ParseError` for non-control commands" | `ctx.parse()?` runs in every guard before it knows whether the command concerns it (`git/git_add.rs::check`, `git/commit_filter/mod.rs::check`, `discipline/poll_guard/mod.rs::check`, `tools/modern_tools/mod.rs::check`); with no tree the only text a rule can read is the raw command | One rule in the entry point: a blocking guard still refuses an unparsable command, but only when the text names a word that guard's parsed check needs; guards whose blocks are retriable advice or backed by the sandbox allow | The rule only narrows the set of unparsable commands that block, and each guard's row (below) is proved against that guard's parsed check at HEAD |
| A shared needle list for every blocking guard plus per-guard extras (source design) | `commit-filter::indirection_intent` blocks `x=commit; $G $x ...` with no `git` in the text | `commit-filter` carries one extra needle, `commit`; the other rows follow the source design | A command the guard blocks when it parses must pass the same test when it does not |

**Design**

Interest table and entry rule (worker `parse-interest`):

- `loom/src/hooks/guard/registry/interest.rs` (new, declared by `registry.rs` as `pub(crate) mod interest;`): `pub(crate) enum ParseInterest { Never, Blocking { also_all: &'static [&'static str], also_any: &'static [&'static str] } }` (`Clone, Copy`); `const INTERESTS: &[(&str, ParseInterest)]`; `pub(crate) fn parse_interest(name: &str) -> ParseInterest` (a name absent from the table is `Never`); `pub(crate) const UNPARSED_NEEDLES: &[&str] = &["loom", "relay_v1", "git"]`; `pub(crate) fn normalized(text: &str) -> String` (remove every backslash-newline pair, then every `'`, `"` and `\`, then ASCII-lowercase); `pub(crate) fn mentions_all(text, needles) -> bool` and `mentions_any`, both true when `text` contains `$'` (ANSI-C quoting can spell any byte), else tested on `normalized(text)`; `pub(crate) fn blocks_on_unparsed(name: &str, text: &str) -> bool`: `Never` is false; `Blocking` is `mentions_any(text, UNPARSED_NEEDLES) || (!also_all.is_empty() && mentions_all(text, also_all)) || (!also_any.is_empty() && mentions_any(text, also_any))`; `#[cfg(test)] pub(crate) fn interest_names()` for the registry test.
- `entry.rs::run_guard`: the `Some(Err(Unparsed))` arm moves to a helper `refuse_unparsed(guard, ctx, err) -> i32` (keeps `run_guard` under 50 lines); it returns 0 without output when `!blocks_on_unparsed(guard.name, ctx.command().unwrap_or(""))`, else the existing `[<guard>/unparsed]` refusal. No registration, CLI, `Guard` struct, verdict or ledger change.
- `verify/matchers/mod.rs` gains `pub(crate) const VERIFY_PROGRAMS: &[&str]`, the lowercase program names `check_program` and its helpers recognise at HEAD: `python`, `bundle`, `php`, `uv`, `npm`, `bun`, `pnpm`, `yarn`, `cargo`, `go`, `pytest`, `tsc`, `eslint`, `make`, `sbt`, `rake`, `rails`, `dotnet`, `swift`, `mvn`, `mvnw`, `gradle`, `gradlew`, `dart`, `flutter`, `mix`, `node`, `vitest`, `jest`, `mocha`, `rspec`, `phpunit`, `pest`, `ctest`, `unittest` (`python3.11` and the like contain `python`). A unit test in `matchers/tests.rs` runs a sample command per matcher arm and fails when a recognised program is missing from the list.

The table, re-proved against the guards registered at HEAD (ten: `git-add-guard`, `commit-filter`, `loom-relay-guard`, `loom-control-complete`, `loom-control-subagents`, `subagent-verify-guard`, `worktree-isolation`, `poll-guard`, `prefer-modern-tools`, `graph-answer`). Each guard's `check` still returns `Err(Unparsed)` exactly as today; only the entry's reading of it changes, so the new set of blocks is a subset of the old set.

| Guard | Row | Proof that a command failing the test cannot reach a block of the parsed check |
| --- | --- | --- | --- |
| `git-add-guard` | `Blocking { also_all: &[], also_any: &[] }` | Its only block, `stages_too_much` (`git/git_add.rs`), needs a command whose program is `git` and a later `add`; word values come from quote removal, escapes and line continuations, which `normalized` undoes; `$'..'` forces the block |
| `commit-filter` | `Blocking { also_all: &[], also_any: &["commit"] }` | Blocks need `unset`/`-u LOOM_MAIN_AGENT_PID` (contains `loom`), `git` commit or add, `loom stage commit                                                                                                                                                                                                                                               | complete`, an `eval`whose text matches`EVAL_TARGET` (`git`or`loom stage complete`), or `indirection_intent`, which needs an assignment word `x=git`or`x=commit` (`git`or`commit` in the text) |
| `loom-relay-guard` | `Blocking { also_all: &[], also_any: &[] }` | The check returns `Allow` before parsing unless the text holds `loom`, `LOOM_R` or `RELAY_V1`; `normalized` is a superset of that test |
| `loom-control-complete` | `Blocking { also_all: &["stage", "complete"], also_any: &[] }` | `detect::completion` matches any binary followed by the word `stage` and a verb containing `complete`; `heredoc::completion` parses bodies through the same function or needs `loom`, `stage` and `complete` in the raw text |
| `loom-control-subagents` | `Blocking { also_all: &[], also_any: &[] }` | `detect::worker_command` returns `Err` only when the lowercased text holds `loom`, `subagents` and a worker verb, which includes `loom`; a renamed binary behind a parse failure is allowed today and stays allowed (see Left out) |
| `subagent-verify-guard` | `Blocking { also_all: &[], also_any: VERIFY_PROGRAMS }` | Decides its caller before it parses; a block needs a program `check_command` recognises, all in `VERIFY_PROGRAMS` |
| `worktree-isolation` | `Never` | Blocks on paths (`..`, main checkout, other worktrees, `git -C`), which no needle can list. The session sandbox confines Bash writes (architecture note "Worktree Isolation (4-Layer Defense)", sandbox layer), and a parse failure must not stop ordinary `cd` and `rm` work. A lexer refusal of valid Bash would otherwise block it with no way out |
| `poll-guard` | `Never` | Its blocks at HEAD are `repeat-watch`, `repeat-poll` (fifth identical status command) and the read-gate `first-read` (`read_discipline::deny_once`, once per file per session). All are main-agent nudges gated on `deny_enabled`, and each passes on repeat; none protects state. An unparsed command skips the nudge and its counter row |
| `prefer-modern-tools` | `Never` | Advisory only (`Verdict::Warn`); never blocks on a parsed command |
| `graph-answer` | `Never` | Advisory; `searched_identifier` already treats a parse failure as no search |

A command that spells its action only through expansions (`$g add -A`, globs) is outside both the needle test and the parsed check; the needle test never narrows what the parsed check could catch.

Lexer (workers `lexer-limits`, then `lexer-conditional`), `loom/src/parser/shell_lex/**`:

- `parse.rs` is at 400 lines. `splice_payloads`, `shell_payload` and `is_c_flag` move to a new `shell_lex/splice.rs` (declared `mod splice;` in `shell_lex.rs`). `MAX_SPLICE_BYTES` becomes 131072 and `MAX_SPLICE_LEVELS` 4; `ParseError::SpliceTooLong` stays and its message names 128 KiB (`sh -c script longer than 131072 bytes`), `SpliceTooDeep` is unchanged. `MAX_DEPTH` (64), `MAX_SCANNED_BYTES` (8 MiB), `MAX_COMMANDS` and the arithmetic probe budget stay and bound the work: four levels of 128 KiB scan 512 KiB. `ParseError::ExtglobCommand` is added with the message `an extended glob where a command name stands reads differently with extglob on and off; write "! (cmd)" with a space, or quote the pattern` (worker `lexer-limits`, so that `lexer-conditional` compiles against it).
- `scan.rs::Scan` gains `extglob_command: bool`; `Scan::error` returns `ExtglobCommand` when it is set and no earlier cause (`unterminated`, `too_deep`, `too_large`) applies, before `Ambiguous`. `syntax.rs::Scanner::paren_kind` sets it (and no longer sets `ambiguous`) for the `!(` / `@(` / `function @(` case that sets `ambiguous` today.
- `=~` operand tracking in a new `shell_lex/syntax/conditional.rs` (`pub(super) struct RegexOperand`, owned by `Syntax`): after the unquoted word `=~` directly inside `[[ ]]`, the next word is the operand; it spans balanced parentheses (whitespace inside them belongs to it) and `|`, and ends at whitespace or `]]` outside its own parentheses. `Syntax::hash` returns `Hash::Literal` for a word-start `#` inside the operand and `Hash::Comment` for every other `#` inside `[[ ]]` (including inside `[[ ( ... ) ]]` parentheses and glued to a closing `)`). The `Hash` enum keeps `Comment` and `Literal`; `scan.rs::hash` loses its `Ambiguous` arm. `ParseError::Ambiguous` stays for the cases that still use it (`$'..'` inside `"${..}"`, unclosed `[[` parentheses over a `case`, heredoc delimiters holding substitutions, `!(`-style text where `ExtglobCommand` does not apply).
- `shell_lex/bash_differential_tests.rs` (new): `pub(super) fn run_bash(script: &str) -> Vec<String>` runs `bash --noprofile --norc -c` through `sh -c 'ulimit -v 2000000 2>/dev/null; exec bash ...'` under `crate::process::run_bounded_output` with a 20 s deadline (skips with a printed note when `bash` is absent), and `pub(super) fn agrees(script, markers)` asserts that every `echo M<n>` bash printed is among the lexer's commands (the lexer may see more, never fewer). Cases: a 100,000-byte `sh -c`, four nested levels, and the `=~` constructs `[[ x =~ (a #) ]] && echo M1`, `[[ x =~ a|#b ]] && echo M2`, `[[ x =~ (a)#b ]] && echo M3`, `[[ x =~ (a) ]] #c` newline `echo M4`, `[[ ( -n x ) ]]` newline `echo M5`.

Left out, on purpose: the single `loom hook pre-bash` dispatcher and any registration change (settings keep `hook run <name>` rows); the verdict algebra and `outcome.rs`; the block-ledger `action` field; every isolation relaxation (cwd tracking, main-checkout and cross-worktree reads, `eval` rules); control-guard and commit-filter behaviour beyond the table (including a renamed binary behind a parse failure for `loom-control-subagents`, which HEAD allows); `eval` splicing and heredoc substitution parsing; the commit-msg hook. A needle is a substring of the normalised text, so words such as `legitimate` also hold `git`; this only matters for a command that already failed to parse.

README: the sentence in `README.md` (the "A name without an extension is a guard built into the binary" paragraph) that says the guards "block a command they cannot parse with exit 2" becomes: a blocking guard refuses a command it cannot parse only when the command can reach one of that guard's blocks; `worktree-isolation` and the advisory guards allow it.

INVARIANTS: a parse failure blocks, in `loom hook run <name>`, only for a `Blocking` guard and then if and only if the quote- and escape-stripped, lowercased text holds a needle of that guard's row or the raw text holds `$'`; every command a blocking guard's parsed check can block passes that test (the set of blocked unparsable commands only shrinks against HEAD); `Never` guards exit 0 on `Unparsed`; the lexer reports every command bash would run within its work bounds (extra commands allowed, never fewer), and a script past a bound is `Unparsed`, never truncated; `#` is literal exactly where bash reads it as regex text and a comment everywhere else inside `[[ ]]`; raising a splice limit never removes it (`SpliceTooLong` past 131072 bytes, `SpliceTooDeep` past 4 levels); an extglob where a command name may stand is never parsed, only refused.

**Workers**

Order: `lexer-limits` and `parse-interest` in parallel; `lexer-conditional` after `lexer-limits`; `pinned-tests` after `parse-interest`. Fix rounds for failing tests in codex-written code go to `loom-software-engineer`.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| lexer-limits | Move splice extraction, raise limits, `ExtglobCommand` variant, differential harness and limit cases | codex sol; every number and name is pinned and the move is mechanical (not astra: no new algorithm) | loom/src/parser/shell_lex.rs, loom/src/parser/shell_lex/parse.rs, loom/src/parser/shell_lex/splice.rs, loom/src/parser/shell_lex/tests.rs, loom/src/parser/shell_lex/bash_differential_tests.rs | Design: Lexer; INVARIANTS | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/lexer-limits.md |
| lexer-conditional | `=~` operand tracking, `Hash::Ambiguous` deletion, extglob error routing | codex astra, algorithmically hard (effort xhigh, twice a sol budget): a lexer mismatch hides commands and unit tests alone do not catch it | loom/src/parser/shell_lex/syntax/conditional.rs, loom/src/parser/shell_lex/syntax.rs, loom/src/parser/shell_lex/scan.rs, loom/src/parser/shell_lex/grammar_tests.rs, loom/src/parser/shell_lex/nesting_tests.rs | Design: Lexer; INVARIANTS | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/lexer-conditional.md |
| parse-interest | Interest table, normaliser, entry rule, `VERIFY_PROGRAMS`, registry test | codex sol; six files with every signature, row and proof pinned | loom/src/hooks/guard/registry/interest.rs, loom/src/hooks/guard/registry.rs, loom/src/hooks/guard/entry.rs, loom/src/hooks/guard/tests/registry.rs, loom/src/hooks/guard/verify/matchers/mod.rs, loom/src/hooks/guard/verify/matchers/tests.rs | Design: Interest table and entry rule | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/parse-interest.md |
| pinned-tests | Pinned test and shell-script edits, README sentence, convergence of the fixture-backed entry and poll-guard tests | loom-software-engineer (sonnet): fixture-backed tests that Codex cannot run, two shell scripts, and iteration on failures in the codex rows' output | loom/src/hooks/guard/tests/entry.rs, loom/src/hooks/guard/discipline/poll_guard/tests.rs, loom-hooks/tests/prefer-modern-tools-quoted-payload.sh, loom-hooks/tests/worktree-isolation-quoted-payload.sh | Planned edits of pinned tests | doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/pinned-tests.md |

Bash differential probes run inside the Rust test through the bounded runner, so Codex can write them; the orchestrator runs them after each unit and routes a failing case to a `loom-software-engineer` fix worker at `effort: high`.

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| `loom/src/hooks/guard/tests/entry.rs::an_unparsable_command_blocks_naming_the_reason` | `[test-guard/unparsed]` for `echo 'open` | An unregistered name has interest `Never`: the test builds its guard under the registered name `git-add-guard` with `git status 'open` and expects `[git-add-guard/unparsed] ...`; new tests: `echo 'open` allows (exit 0, empty stderr); a `Never` name (`poll-guard`) allows `git status 'open`; `$'` text blocks |
| `loom/src/hooks/guard/discipline/poll_guard/tests.rs::an_unparsable_command_is_refused_as_unparsed` | exit 2 and `[poll-guard/unparsed]` for `pwd '` | Renamed `an_unparsable_command_is_allowed`: exit 0, empty stderr |
| `loom-hooks/tests/prefer-modern-tools-quoted-payload.sh` (block "Unterminated quote", lines 88 to 100) | exit 2 and `[prefer-modern-tools/unparsed]` | Expects exit 0 and empty stderr |
| `loom-hooks/tests/worktree-isolation-quoted-payload.sh` (lines 130 to 132) | `cat "../../foo` blocked as unparsed | Expects allow (`worktree-isolation` is `Never`); the comment says so; the parsed `cat "../../foo"` block case above it stays |
| `loom/tests/hook_run_contracts.rs::unterminated_quote_blocks_as_unparsed` | `[git-add-guard/unparsed]` for `git add -A 'unterminated` | Unchanged: the text names `git` |
| `loom-hooks/tests/git-add-guard-quoting.sh` A5 (lines 99 to 123) | `git add .work "oops` blocks as unparsed | Unchanged: names `git` |
| `loom-hooks/tests/loom-control-complete.sh:101`, `loom-control-tokenized-prefilter.sh:106` | `loom stage complete build-api "` blocks as unparsed | Unchanged: names `stage` and `complete` |
| `loom-hooks/tests/commit-filter-quoted-payload.sh` (m) | `git commit -m "wip` blocks | Unchanged: names `git` |
| `loom/src/hooks/guard/relay/relay_guard/tests.rs:283` | `loom stage commit "` through the entry blocks as unparsed | Unchanged: names `loom` |
| `Err(Unparsed)` assertions at check level (`subagent_verify/tests.rs:278`, `commit_filter/tests.rs:56`, `tools/modern_tools/tests.rs:130`, `tests/git_add.rs:89`, `control_subagents/tests.rs:202`, `control_complete/tests.rs:502`) | the guard's `check` returns `Err(Unparsed)` | Unchanged: no guard `check` changes |
| `loom/src/parser/shell_lex/tests.rs:276` (`env -S` three levels), `:360` (three `bash -c` levels), `:362` (16385-byte payload) | `SpliceTooDeep` at 3 levels, `SpliceTooLong` at 16 KiB | Three levels parse and expose `git commit`; a fifth level is `SpliceTooDeep`; a 131073-byte payload is `SpliceTooLong`; a 100,000-byte payload parses. `:368` (200 nested `$(`) is unchanged |
| `loom/src/parser/shell_lex/grammar_tests.rs` `text_bash_reads_inside_words_opens_no_heredoc_or_comment` (second loop) | `Ambiguous` for `[[ x =~ (a #) ]]` forms | The first two inputs parse and still show `git add -A`; the heredoc input `cat <<E; [[ x =~ (a` stays `Ambiguous`. The `sees_git_add` comment ("which every guard treats as a block") is corrected |
| `grammar_tests.rs` `context_bash_reads_two_ways_fails_closed` (lines 150 to 161) | `Ambiguous` for `!(`, `@()`, `function @()` | The first three expect `ExtglobCommand`; the `case` and `[[` paren cases stay `Ambiguous` |
| `grammar_tests.rs:197`, `:220` | `Ambiguous` for `${x:-$'a'}` in double quotes and a heredoc delimiter holding a substitution | Unchanged |
| `nesting_tests.rs` (`[[` cases, lines 120 to 210) | `[[ ]]` operators and `(` scanned as operators | Unchanged; re-run |
| `README.md` (the guard-registration paragraph) | "block a command they cannot parse" | Rewritten as stated in Design |

Not pinned, searched: `Ambiguous`, `SpliceTooLong`, `SpliceTooDeep`, `16384` and the `ParseError` display strings occur only in `shell_lex/**` tests and `hooks/guard/context.rs` (which prints the error through `Display`) across `loom/src`, `loom/tests`, `loom-hooks`, `skills`, `agents`, `codex`, `commands`, `plan-plugin`, `web`, the templates and `.github`. Knowledge files that become stale (named in the report, not edited here): `architecture/hook-system.md` ("Built-in Guards", the `Command the lexer refuses` row and the sentence that three advisory guards also block on an unparsable command; "Shell Lexer Design Choices": splice levels, 16 KiB, the ambiguous `#`), `concerns/code-quality-and-hook-debt.md` ("Built-In Guard Gaps").

**Contracts**

Walk of the 8-point checklist:

1. Untrusted input: the command text is attacker-shaped. The needle normaliser (backslash, quotes, `$'`, case) and the lexer cases are driven through the built binary in `unparsed-needle-rule` and `lexer-limits-and-conditionals`.
2. Filesystem paths: `worktree-isolation` still blocks a parsed main-checkout path from a worktree (`fail-open-guards` keeps that sibling).
3. Process I/O volume: a 100,000-byte `sh -c`, four nested levels, and the first sizes past each limit (140,000 bytes, five levels) are in `lexer-limits-and-conditionals`; the work stays bounded by `MAX_SCANNED_BYTES`.
4. Configuration propagation: none; the table is compiled in.
5. Lifecycle: no change to the watchdog or ledger.
6. Reachability: every contract drives `loom hook run <name>` through `env!("CARGO_BIN_EXE_loom")`, the registered entry point; wiring entries pin `blocks_on_unparsed` in `entry.rs` and `ExtglobCommand` in `scan.rs`.
7. External data: the Claude Code hook payload shape is untouched.
8. Rule scope: each narrowing has its still-blocking sibling in the same contract: `git-add-guard` blocks the needle case beside the allowed no-needle case; `worktree-isolation` fails open on `cat <main>/src/main.rs "oops` beside the parsed block of `cat <main>/src/main.rs`; `loom-control-complete` blocks a renamed binary naming `stage complete` beside `stage list`; `commit-filter` blocks `commit` indirection beside a plain `echo`; `$'` forces a block.

Why each contract exists:

- `unparsed-needle-rule` rejects an entry that maps every `Unparsed` to a block (the HEAD behaviour), one that maps every `Unparsed` to an allow, and a needle test that reads raw text without undoing quotes and escapes.
- `fail-open-guards` rejects giving `worktree-isolation` or an advisory guard a needle row, and rejects a rule that also lets a parsed block through.
- `lexer-limits-and-conditionals` rejects reading every `#` in `[[ ]]` as literal (a commented `git add -A` blocks) or as a comment (the regex operand hides `git add -A`), keeping the old limits, removing the limits instead of raising them, and parsing extglob command names.

**Estimate**

Slowest chain: `lexer-limits` 15 min, then `lexer-conditional` 40 min, then review 15 min; `parse-interest` 20 min then `pinned-tests` 25 min run beside it. About 70 minutes, main-agent context about 200,000 tokens, each worker under 150,000.

### Stage: retry-bounds — Bounded churn loops, full gate diagnostics, honest freeze give-up

Necessity: Q1 merge order (builds on `approve-and-reachable-dispute`'s approve release function `human_review_budgets.rs` `release_budgets` and its `dispute_budgets` baselines, which it extends) and Q2 file overlap (those dispute and approve files are that stage's territory until it merges).

Order in the plan: after approve-and-reachable-dispute (pinned interfaces); after signal-defects (both edit loom/src/orchestrator/signals/tests_size.rs); after outer-wall-closures (both edit loom/src/models/stage/mod.rs and skills/loom-plan-writer/SKILL.md); after brittle-checks (both edit skills/loom-plan-writer/references/v2-contracts.md).

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 7.4 row "Completion ToolFailed" (CHURN HOLE #1; addendum 3.3 "Retry caps", 4.1 L607) | A failing completion never creates a `CompletionBlocker`; a session can burn `MAX_EVIDENCE_NONCES = 32` host completion jobs, and that bound is per `(stage_id, session_id)` checkpoint, so a stage has 32 x N sessions | Stage-wide counter `failed_runs`: every failed completion run charges it whatever its failing fingerprint; at 8 the monitor parks the stage through the writer-takedown path with an operator reason; the 7th and the 8th tell the session | contracts `failed-completions-reach-cap`, `retried-application-charges-once`; reachable `charge_failed_run` |
| 7.4 row "`loom check` retries" (UNBOUNDED) | `loom check` reruns have no bound | A failed `loom check` run (not `--contracts` trials, not `--at-base`) charges the same counter only when its failing fingerprint equals the fingerprint of the previous failed run the stage saw; a check fix loop whose failures change is progress and charges nothing | contract `changing-check-failures-never-capped` (both halves); reachable `charge_check` |
| 7.4 row "Code review rounds" (UNBOUNDED; addendum 4.1 L609) | Review rounds unbounded; `fix_attempts` bounds merge retries only (`commands/stage/merge/preflight.rs` `admit_retry`); scoped and unscoped rounds share one number sequence (`verify/review/store.rs` `next_round`) | Rounds are counted from disk, by kind and never by number: a round with `ReviewRound::counts_for_gate()` true harvested after the last release counts; at 4 counted rounds with a finding open the monitor parks; scoped rounds never count; `loom stage review status` prints the budget | contracts `review-rounds-reach-cap`, `scoped-rounds-do-not-count`; reachable `review_churn` |
| 7.4 row "Disputes per stage" (CHURN HOLE #2) | 3 per kind times 6 kinds = 18 filings per stage | `MAX_DISPUTES_PER_STAGE = 6` over the agent-filed kinds only (criterion, findings, contract, integrity, impact-tests), applied in the criterion path and the plan v2 kinds path; the daemon's freeze refusals keep only their per-kind cap of 3 and are not summed; every agent filing prints the remaining budget | contract `stage-wide-dispute-cap`; reachable `dispute_budget_line` |
| 7.4 reset audit, 7.5 item 4 "reset ... on --approve" | Approve leaves counters spent | The new counters join `approve-and-reachable-dispute`'s `release_budgets`; `loom stage reset` and `loom stage retry` release them too | contract `approve-releases-retry-bounds`; reachable `release_retry_bounds` |
| 7.4 row "Post-job rejection diagnostic", 7.5 item 4 "full multi-line diagnostics" | Rejection reason cut to first line and 512 bytes | Full rejection text written to the job's `rejection.txt` and printed head plus tail; failed criteria print an 8 KiB head-and-tail excerpt of their full log within a 24 KiB report budget; failed checks keep their full message as a log | contract `excerpt-keeps-head-and-tail`; reachable `head_and_tail` |
| brief item 2, last sentence | A held (kept) criterion is recorded as plain passed in the checkpoint | `CriterionResult.held` records the origin (set in `apply_rejection.rs` from `origin == Some(RunOrigin::Kept)`); it enters the identity digest | unit tests of m0 and c1 |
| 7.4 row "Host-job apply retries" | Freeze give-up marker misread; refusal-write error loops every tick | Give-up marker names what happened (`refused the contract run: ...` when a refusal is filed); a failing refusal write is retried at most 5 times, then a marker is written | contracts `freeze-give-up-reports-filed-refusal`, `freeze-give-up-bounded` |
| brief item 4 | A slow gate looks like a hang | The pending line prints queued/running elapsed time, criteria done, the running criterion's log, and the last finished run's duration | w3 and c2 unit tests |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| Freeze job exhausting the cap files no FreezeRefusal ("SILENT DROP") | `host_verify/apply_retry.rs` `give_up` calls `record_freeze_failure`, which calls `record_job_refusal`; `orchestrator/core/host_jobs_tests.rs` `exhausted_freeze_retry_publishes_an_infrastructure_refusal` proves the refusal is filed | Fixes the two real defects: the `apply failed:` marker that `commands/stage/contracts/freeze_follow.rs` `report` reads as "filed nothing; run the freeze again", and the unbounded per-tick re-run when the refusal write errors | The writer is told the truth and the retry ends |
| Cap `ToolFailed` completions at 5-8 (addendum: 8, stage-wide) | `CompletionCheckpoint` is keyed by `(stage_id, session_id)` (`handoff/completion/checkpoint.rs` `ensure_identity`, `MAX_EVIDENCE_NONCES` per checkpoint), so a per-session cap bounds nothing across sessions; checks loop the same way and are as costly per criterion | One stage counter, `MAX_FAILED_RUNS = 8`. Every failed completion run charges it whatever its fingerprint. A failed check run charges only when its failing fingerprint equals the previous failed run's, because a check fix loop with changing failures is progress. The stored fingerprint is the previous failed run's whether or not that run charged, so a check loop that follows a different completion failure is still bounded from its second identical run. A passing completion run, approve, `loom stage reset` and `loom stage retry` release it | Both loops are bounded; a stage fixing one failure after another with `loom check` is not parked; the per-session 32 stays only as a backstop |
| Full multi-line diagnostics in `complete_relay.rs:224-235` | A failed run already prints each failure's summary (8 KiB, 20-line output tails) and its log path (`host_verify/wait_report.rs` `finished_text`); the first-line cut hits the `DaemonRejected` reason (`complete_relay.rs` `application`) and the checkpoint's `diagnostic_first_line` | The rejection reason is stored whole and printed head plus tail; failed criteria get a tail-heavy excerpt of the full log; check summaries keep head and tail instead of a head cut. `diagnostic_first_line` stays a one-line summary for status and handoff | The session sees the failing assertion and the path holding the rest |
| Stage-wide dispute total 6 needs a counter; reset all counters on approve | `approve-and-reachable-dispute` keeps every filed counter monotone (zeroing `dispute_count` reopens the stale-verdict guard in `adjudication/apply_persist.rs` `persist_verdict_result`) and approve writes per-kind baselines (`dispute_budgets::record_approval`; budgets read `spent`, filed minus baseline); `freeze_refusal_disputes` is filed by the daemon (`orchestrator/core/event_handler/freeze_refusal.rs` `file_refusal`), not by the agent, and `escalate_freeze_refusal` parks with its own text | No new counter; the cap reads `spent_total`, the sum of `spent` over the five agent-filed kinds, so the baselines approve records release it with no edit to the release function. `freeze_refusal_disputes` is excluded from the sum and keeps its per-kind cap of 3; `escalate_freeze_refusal` is not changed | Same bound for what an agent can do, one source of truth, the stale-verdict guard stays closed, and a writer whose freezes the daemon refuses is not charged for the daemon's filings |
| Approve resets the new counters by zeroing (7.5 item 4) | The baseline rule exists for counters compared as staleness tokens | The review cap uses a baseline timestamp (`review_release_at`; rounds harvested earlier do not count); the failed-run counter is zeroed inside `release_budgets` because nothing compares it as a token | Approve releases all three caps at the lever `approve-and-reachable-dispute` built |
| (not in the proposal) Review cap by a non-improving streak of open findings | The addendum (3.3) and the lead's decision: 4 counted rounds, whatever their findings; `verify/review/store.rs` `next_round` numbers scoped and unscoped rounds in one sequence, and `ReviewRound::counts_for_gate()` (`store_scope.rs`) is true for well-formed unscoped rounds only; `verify/review/gate.rs` `check` (line 67) reads `store::open_among(&rounds, &rulings, &carried)` with no severity filter | `review_churn` counts rounds by kind (never by round number) since the last release, and sets `open` to the length of `store::open_among` over the same rounds, rulings and carried findings the gate reads, so the cap's open finding is the gate's open finding by construction; the stage parks when the fourth counted round leaves a finding open; the streak rule is dropped. A finding the review gate does not count as open cannot park a stage | A review that keeps finding things is bounded at four full-change reviews; rounds that review part of the change cost the cap nothing; a fourth round that closes everything parks nothing |
| (not in the proposal) Order of the cap and the diagnostics | The addendum ships the cap "after" the full multi-line diagnostics | Both are in this stage and land in one commit: the helpers and the rejection file are written by `f2c-charge-sites` and `f3-excerpt-fingerprint`, `w3-diagnostics-pending` prints them, and the park reason names the job directory that holds the full logs | No state of the tree has the cap without the diagnostics |
| (source design) `apply.rs` gains `applied_note`, `FREEZE_REFUSED_NOTE`, `WRITER_GONE`; charge calls inside `apply_rejection.rs` | The freeze give-up worker needs those names while the charge worker owns `apply.rs`; `apply_rejection.rs` is only called from `apply.rs` `apply_failed` and `apply_passed` | `FREEZE_REFUSED_NOTE`, `ALREADY_FROZEN`, `WRITER_GONE` and `refused_note(detail)` live in `host_verify/freeze.rs`; `describe` in `apply.rs` and the give-up marker both use `refused_note`, and `commands/stage/contracts/freeze_follow.rs` reads `crate::host_verify::freeze::FREEZE_REFUSED_NOTE`; charge and clear calls sit in `host_verify/churn.rs` wrappers that `apply.rs` calls around `record_failure` and `record_rejection`, so `apply_rejection.rs` changes only by the `held` origin | Same behaviour, no two workers on one file, one constant for writer and reader |

**Design** (one value per decision)

Wave A (parallel, disjoint files, no dependency inside the stage):

1. m0: `CriterionResult` (`loom/src/handoff/schema/completion.rs`) gains
   `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub held: bool` (true when the pass was
   held from an earlier job, `RunOrigin::Kept`). `completion_validate.rs` `hash_criteria` encodes
   `"{id}={passed}"` unchanged when `held` is false and `"{id}={passed}:held"` when true, so digests of
   existing attempts do not move. Every struct-literal site of this `CriterionResult` gets `held: false`
   (the compiler is the authority: `cargo check --all-targets`; `verify::criteria::CriterionResult` is a different type).
   `host_verify/apply_rejection.rs` `criteria()` sets `held: outcome.origin == Some(RunOrigin::Kept)`.
   `orchestrator/monitor/events.rs` `CompletionEscalation` gains `NoProgress` and `ReviewNoProgress` (no
   `match` on it is exhaustive: `park.rs` uses `matches!`).
2. f1b: `loom/src/verify/review/churn.rs` (`pub mod churn` in `verify/review/mod.rs`):
   `pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4;`
   `pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32> }` with
   `pub fn exhausted(&self) -> bool` (`counted >= MAX_COUNTED_REVIEW_ROUNDS && open > 0`), `pub fn budget_line(&self) -> String`, `pub fn park_reason(&self, stage_id: &str) -> String`;
   `pub fn review_churn(rounds: &[ReviewRound], rulings: &Rulings, carried: &Carried, released_at: Option<DateTime<Utc>>) -> ReviewChurn`;
   `pub fn load_review_churn(work_dir: &Path, stage_id: &str, released_at: Option<DateTime<Utc>>) -> Result<ReviewChurn>`. This signature and `ReviewChurn::exhausted()` are consumed unchanged by item 14 (`minor-findings-and-check-timing`), which edits neither `churn.rs` nor `churn_tests.rs`: its cap-agreement test lives in `loom/src/verify/review/gate_tests.rs` and its contract in `loom/tests/review_cap_agreement_contracts.rs`.
   THE AGREEMENT RULE: a round counts when `round.counts_for_gate()` (well-formed and unscoped) and (`released_at` is `None` or its `harvested_at` is later); `rounds` lists the counted round numbers in order and `counted` is their number; round numbers are never compared. `open` is `store::open_among(&rounds, &rulings, &carried).len()` over every recorded round (scoped rounds' resolutions and rounds before the release included) with the current rulings and carried findings: the same call, over the same inputs, that `verify/review/gate.rs` `check` makes, with no severity filter and no suggestion counted. `review_churn` writes `open` through that call and never through a second count of findings.
   Texts: `budget_line` is `Review budget: <counted> of 4 full-change review rounds used since the last release (<open> findings open); scoped rounds do not count.` and, when `counted == 3`, ends with ` The next full-change round that leaves a finding open parks the stage for an operator.`; `park_reason` is `review round cap: <counted> full-change review rounds since the last release (rounds <list>) still leave <open> findings open; scoped rounds do not count. Read loom stage review status <stage_id>, then approve (fresh session; failed-run, review and dispute budgets released), force-complete or reject the review`.
3. f2s: `loom/src/models/stage/retry_bounds.rs` (`pub mod retry_bounds`, re-exported as
   `models::stage::{RetryBounds, RunKind, MAX_FAILED_RUNS}`), flattened into `Stage` as `pub retry: RetryBounds`
   after `tally` (`types.rs`, `defaults.rs`). Keys stay top-level in the stage file.
   `pub const MAX_FAILED_RUNS: u32 = 8;` `pub enum RunKind { Completion, Check }`.
   Fields: `failed_runs: u32`, `failed_runs_fingerprint: Option<String>` (the failing fingerprint of the most recent failed run seen, charged or not), `failed_runs_job: Option<String>` (that run's job id),
   `review_release_at: Option<DateTime<Utc>>` (serde default, `Option`s skipped when `None`).
   Methods: `pub fn failed_runs_after(&self, job_id: &str, kind: RunKind, fingerprint: &str) -> Option<u32>` (the count `failed_runs` holds once the job is applied, `None` when the run does not count: same job id as `failed_runs_job`: `Some(failed_runs)` when `failed_runs > 0`, else `None`; `Completion`: `failed_runs + 1` saturating; `Check`: `failed_runs + 1` when `fingerprint` equals `failed_runs_fingerprint`, else `None`),
   `pub fn record_failed_run(&mut self, job_id: &str, kind: RunKind, fingerprint: &str) -> Option<u32>` (no-op returning the same answer for a repeated job id; otherwise applies `failed_runs_after`, then sets `failed_runs_fingerprint` and `failed_runs_job` for every run, counted or not, so a retried application never counts twice),
   `pub fn clear_failed_runs(&mut self, job_id: &str)` (count 0, fingerprint `None`, job `Some`), `pub fn failed_runs_exhausted(&self) -> bool` (`failed_runs >= MAX_FAILED_RUNS`);
   `impl Stage { pub fn release_retry_bounds(&mut self, now: DateTime<Utc>) }` zeroes the run fields
   (count, fingerprint, job) and sets `review_release_at = Some(now)`.
4. f3: `loom/src/host_verify/run_fingerprint.rs` (`mod run_fingerprint`): `pub fn failing_fingerprint(outcomes: &[CriterionOutcome], error: Option<&str>) -> Option<String>`:
   sha256 hex over the failing outcomes sorted by label (`label`, NUL, normalized summary, NUL) then the
   normalized error; `None` when nothing failed and there is no error. Normalization replaces every
   match of `\b\d+(?:\.\d+)?\s?(?:ns|µs|us|ms|s|secs?|seconds|m|mins?|minutes|h)\b` with `<t>` and
   nothing else. Equality therefore means the same failing criteria with the same text apart from
   durations. Only a failed check run's charge depends on equality: a completion run charges
   whatever its fingerprint. Revisit when a runner prints a per-run value other than a duration (a
   timestamp or temp path makes check runs differ, which only delays a check loop's cap).
   `loom/src/host_verify/excerpt.rs` (`pub mod excerpt`):
   `pub fn head_and_tail(text: &str, head: usize, tail: usize) -> Cow<'_, str>` (char-boundary safe,
   prefers line boundaries, middle marker `[... <n> bytes omitted ...]`);
   `pub fn read_head_and_tail(path: &Path, head: usize, tail: usize) -> io::Result<(String, u64)>`
   (seeks, never reads more than head plus tail bytes, lossy UTF-8, returns the total size);
   constants `pub const EXCERPT_HEAD_BYTES: usize = 1024`, `pub const EXCERPT_TAIL_BYTES: usize = 7168`,
   `pub const REPORT_EXCERPT_BUDGET_BYTES: usize = 24576`, `pub const REJECTION_FILE: &str = "rejection.txt"`.
   Budget reason: Claude Code's Bash output default is 30,000 characters; 24 KiB of excerpts plus
   headings stays under it, and 8 KiB per criterion holds a libtest failures section. `host_verify/mod.rs` declares both modules.
5. w5: freeze give-up (below, item 9). A6: stage-wide dispute cap (below, item 10, first half).

Wave B (after the Wave A rows it names; see Workers):

6. f2c: `loom/src/host_verify/churn.rs` (declared from `apply.rs` as `#[path = "churn.rs"] mod churn;`, as `apply.rs` already declares `apply_waiting_tests.rs`):
   `pub(crate) fn charge_failed_run(work_dir: &Path, record: &JobRecord, outcomes: &[CriterionOutcome], error: Option<&str>) -> Result<u32>`
   (under `update_stage`; a failed completion run: `RunKind::Completion` with `failing_fingerprint(..)`, or the fixed text `no-failing-criterion` when nothing failed and there is no error; returns the stage's `failed_runs` afterwards);
   `pub(crate) fn charge_check(work_dir: &Path, record: &JobRecord) -> Result<Applied>`
   (a `Failed` check of the owning `Stage`/`Knowledge` session on an `Executing` stage, not `contracts`, not `at_base`; `RunKind::Check` with `failing_fingerprint(..)`, no charge when it is `None`; returns `Applied::Ignored("failed check counted: <n> of 8")` or `Applied::Ignored("failed check not counted: its failure differs from the previous failed run's")`, text that `describe` prints as the marker);
   `pub(crate) fn clear_failed_runs(work_dir: &Path, record: &JobRecord) -> Result<()>`;
   `pub(super) fn failed(work_dir, stage, session, record) -> Result<Applied>` (calls `apply_rejection::record_failure`, then `charge_failed_run` with the loaded result's outcomes and error) and
   `pub(super) fn reject(work_dir, stage, record, result, reason) -> Result<Applied>` (writes the whole reason, control characters stripped except `\n` and `\t` through `models::dispute::strip_control`, to `REJECTION_FILE` in the job directory with `store::save_job_file` before the checkpoint, calls `apply_rejection::record_rejection`, then `clear_failed_runs`).
   `apply.rs`: `apply_failed` calls `churn::failed`, both `record_rejection` call sites in `apply_passed` call `churn::reject`, the `JobKind::Check` arm calls `churn::charge_check`, `COMPLETING_SESSION_TYPES` becomes `pub(super)`, `describe` and `apply_freeze` use `freeze::refused_note` and `freeze::WRITER_GONE`. A cancelled or interrupted run and a `VerdictComplete` run charge nothing (the latter hands the stage to a fresh session whose own completion runs charge). The charge is idempotent by job id (`record_failed_run`), so `apply_finished` retried after a crash before the marker counts once.
7. w1a: `orchestrator/monitor/completion_blockers.rs` `scan_stage` evaluates, before the checkpoint read, for an `Executing` stage with a session:
   `stage.retry.failed_runs_exhausted()` gives an `Observation` with `NoProgress` (fingerprint `failed_runs_fingerprint`, or `failed-runs`; repeat `failed_runs`); else, for `plan_version == 2`, the cached review churn of `review_churn_watch.rs` (new; per stage it caches the key `(store::next_round, stage.retry.review_release_at)` and calls `load_review_churn` only when the key changes; a scoped round moves `next_round` too, so a scoped round that closes the last finding clears the cap on the next tick; a load error is logged and treated as not exhausted for that tick) gives `ReviewNoProgress` (fingerprint `review-round-<last counted round>`, repeat `counted`) when `ReviewChurn::exhausted()`. The existing blocker path runs only when neither fired. `w1a` also creates `orchestrator/monitor/no_progress_scan_tests.rs` with one pure test (the failed-run observation of an in-memory `Stage` with `failed_runs` 8 and no fingerprint carries the fingerprint `failed-runs`, which needs a small pure helper that builds it) and declares it in `completion_blockers.rs` as `#[cfg(test)] #[path = "no_progress_scan_tests.rs"] mod no_progress_scan_tests;`; `c2` extends it with the fixture-backed scan cases.
8. w1b: `orchestrator/core/loop_recovery/park.rs` `current_completion_failure`, for `NoProgress` and `ReviewNoProgress`, reloads the stage, requires `Executing` and the same session, then re-checks the cause on that fresh stage and on disk through `loop_recovery/no_progress.rs` (new): `pub(super) fn failed_runs_reason(stage: &Stage, work_dir: &Path) -> Option<String>` (`Some` when `stage.retry.failed_runs_exhausted()`) and `pub(super) fn review_rounds_reason(stage: &Stage, work_dir: &Path) -> Result<Option<String>>` (`Some(ReviewChurn::park_reason(..))` when `load_review_churn(..).exhausted()`); `None` means the cause was released and nothing parks. `park_completion` takes that reason unchanged for these two causes and keeps today's `completion blocked ... after N verified attempts` text for blocker escalations. `park.rs` is 397 lines: the free function `session_child_disposition` (park.rs line 257) and the helpers only it uses move first into `loop_recovery/child_disposition.rs`; the park keeps going through the writer-takedown path (an Active child waits, Unknown escalates ownership, NoChildren retires the writer then parks). The failed-run reason:
   `run limit: <n> failed runs counted against this stage since its last release (every failed completion run counts; a check run counts when its failure repeats the previous failed run's); last failing criteria <labels>; last job <id>, logs in <job dir>. Fix the plan or the code, then approve (fresh session; failed-run, review and dispute budgets released), force-complete or reject the review`.
   A stage parked for `NoProgress` keeps `failed_runs` at 8 until approve, reset or retry release it. `w1b` also creates `loop_recovery/park_no_progress_tests.rs` with one pure test (`failed_runs_reason` of a default in-memory `Stage` is `None`) and declares it in `loop_recovery/mod.rs` beside `park_tests`; `c2` extends it with the fixture-backed park cases.
9. w5: `apply_retry.rs` `record_freeze_failure` returns `Result<FreezeGiveUp>` (`Filed(detail)`, `Superseded`, `NotOwner`, `NotRunning`, `AlreadyFrozen`); `give_up` writes the marker: `Filed` as `freeze::refused_note(detail)` (`refused the contract run: infrastructure: the contract run could not be applied: <line>`), `Superseded` as `NEWER_REFUSAL`, `NotOwner` as `WRITER_GONE`, `NotRunning` as `the stage is no longer executing`, `AlreadyFrozen` as `ALREADY_FROZEN` (`freeze.rs`: `pub const FREEZE_REFUSED_NOTE: &str = "refused the contract run"`, `pub(super) const ALREADY_FROZEN: &str = "already frozen"`, `pub(super) const WRITER_GONE: &str = "contract writer no longer owns the stage"`, `pub(super) fn refused_note(detail: &str) -> String`; `freeze_refuse.rs`: `pub(super) const NEWER_REFUSAL: &str = "a newer freeze refusal is recorded"`). A refusal-write error bumps the job file `give-up-attempts`; below `MAX_GIVE_UP_ATTEMPTS = 5` it returns the error (retried next tick, no marker); at 5 the marker is `apply failed: <reason>; the refusal could not be recorded: <error line>`. VerdictComplete keeps its per-tick retry: its hand-back has no other owner, so dropping it would leave a held stage. What decides the stage in each skip case: `NotOwner`: the `ContractSessionEnded` handler charges `charge_contract_respawn` (`orchestrator/core/event_handler/contract_phase.rs`) and hands a fresh writer, or `request_contract_review` parks the stage; `NotRunning`: the status the stage moved to, decided by an operator through `loom stage human-review` or by the daemon's requeue; `AlreadyFrozen`: the freeze on record, and `orchestrator/core/stage_spawn.rs` `load_freeze` spawns the implementer. `freeze_follow.rs` replaces its private `REFUSED` constant with `crate::host_verify::freeze::FREEZE_REFUSED_NOTE`, so the note the daemon writes and the prefix the reporter matches come from one constant.
10. A6 and B5, disputes and releases. Built on `approve-and-reachable-dispute`'s pinned interfaces (`models/stage/dispute_budgets.rs`: `ApprovalBaseline`, `spent(stage: &Stage, kind: &DisputeKind) -> u32`, `record_approval(stage: &mut Stage, amendments_charged: u32)`; `commands/stage/human_review_budgets.rs`: `release_budgets(stage, work_dir, counts)`). A6 `dispute_budgets.rs`:
    `pub const MAX_DISPUTES_PER_STAGE: u32 = 6;`, `pub fn spent_total(stage: &Stage) -> u32` (sum of
    `spent` over the five agent-filed kinds: criterion, findings, contract, integrity, impact-tests; the
    daemon-filed `FreezeRefusal` kind is not summed), `pub enum Exhaustion { Kind { spent: u32 }, Stage { spent: u32 } }`,
    `pub fn exhaustion(stage: &Stage, kind: &DisputeKind) -> Option<Exhaustion>` (kind first, then, for every kind
    except `FreezeRefusal`, `spent_total >= MAX_DISPUTES_PER_STAGE`),
    `pub fn criterion_exhaustion(stage: &Stage) -> Option<Exhaustion>`, `exhausted` delegates,
    `Stage::dispute_budget_exhausted` uses `criterion_exhaustion`, `Stage::max_disputes_per_stage` is
    deleted (its one caller is `stage_service/dispute.rs` `exhausted_refusal`), `pub fn dispute_budget_line(stage: &Stage, kind: &DisputeKind) -> String`:
    `Dispute budget: <total> of 6 agent-filed disputes used for this stage, <k> of 3 <kind> disputes; a filing past either limit parks the stage for an operator.`
    Kind texts stay byte for byte whatever `approve-and-reachable-dispute` leaves in `dispute_kinds.rs` `escalate_exhausted` and `dispute.rs` `exhausted_refusal`; stage texts:
    `Dispute budget exhausted (<n> of 6 agent-filed disputes across all kinds); decide with loom stage human-review <id> (approve releases every dispute budget)`
    and `Dispute budget exhausted (<n> agent-filed disputes across all kinds; max is 6 per stage).`
    `dispute_kinds.rs` `exhausted_response`/`escalate_exhausted` and `dispute.rs` `exhausted_refusal` take their decision and text from the
    `Exhaustion`. `escalate_freeze_refusal` and `orchestrator/core/event_handler/freeze_refusal.rs` are not
    changed: a freeze refusal is decided by its own per-kind budget (`exhausted_response` refuses it
    and the daemon escalates through `escalate_freeze_refusal`), which `exhaustion` leaves to the kind check.
    B5: `commands/stage/dispute_next_step.rs` gains `pub(super) fn budget_note(stage_id: &str, kind: &DisputeKind) -> Option<String>` (best effort: `commands::common::work_dir_path()`, `load_stage`, `dispute_budget_line`; `None` on any error), and `dispute_transport.rs` prints it after a filed dispute on the socket path (`handle_response`), the relay path (`send_via_relay`) and the queued path (`queue_dispute`).
    `review_status.rs` prints `load_review_churn(..).budget_line()` after the open-findings section. `stage.release_retry_bounds(Utc::now())`
    is called in `human_review_budgets.rs` `release_budgets` (inside approve's
    `update_stage` closure, after `record_approval`), in `state.rs` `apply_reset` and in
    `skip_retry.rs` `apply_retry_delta`. `ApprovalCounts` gains no field: nothing of these caps is read
    outside the stage lock (the review baseline is a timestamp, the stage-wide dispute cap reads the
    baselines `record_approval` writes). The `release_budgets` doc comment's counter table gains three rows
    (failed-run counter, review rounds, stage-wide disputes). `apply_reset` also calls `dispute_budgets::record_approval(stage, 0)` before
    `release_retry_bounds`, so `loom stage reset` rebases every dispute budget the way approve does (filed counters are never changed).
11. Pending and diagnostics (w3). `wait_report.rs` `write_failure`: an acceptance outcome with a log
    prints `output::summary_head(summary)` (new in `verify/criteria/output.rs`: the summary up to the
    first `    stderr`/`    stdout` tail header) then `read_head_and_tail(log, 1024, 7168)` under
    `    output (first 1024 and last 7168 of <n> bytes; full log: <path>):`, the whole log when it
    fits; past `REPORT_EXCERPT_BUDGET_BYTES` a failure prints its summary's first line and the log path.
    `finished_text` of a failed Complete or Check run (not contracts, not at_base) computes
    `stage.retry.failed_runs_after(job, kind, &fingerprint)` (a Complete run with no failing fingerprint uses the same fixed text as the charge; a Check run with none prints nothing) and, when it is `Some(n)`, prints at `n == MAX-1` (7):
    `Run limit: this failed <completion|check> run is counted <n> of <MAX> against this stage (every failed completion counts, and a check counts when its failure repeats the previous failed run's). One more counted run parks the stage for an operator. Read the output above, change approach, or dispute a criterion that cannot pass where completion runs.`
    and at `n >= MAX` (8): `Run limit: <n> of <MAX> failed runs counted; loom parks the stage for an operator. End the session.`
    An uncounted check run prints neither. `failed_runs_after` gives the right count whether or not the daemon has applied this job yet; for a check run already applied it reports the stage's current count, an approximation that holds until a check-only loop shows the text misleading.
    `child_complete.rs` `check_outcome` returns `(CriterionOutcome, Option<Vec<u8>>)`: summary
    `head_and_tail(text, 2048, 6016)`, the full text as the outcome's log when it was cut (both call sites, `child_complete.rs` and `child.rs`); the goal
    summary in `child.rs` does the same. `wait.rs`: `WaitOutcome::Pending` and `Poll::Waiting` gain
    `since: Option<PendingSince>` (`pub struct PendingSince { pub queued_at: DateTime<Utc>, pub started_at: Option<DateTime<Utc>> }`,
    `None` before the job record is found). Pending line:
    `<heading>: running <elapsed> (queued <wait>), <done> criteria done. The gate is still working; run the same command again to keep waiting.`
    or `<heading>: queued <elapsed>, not started yet. Run the same command again to keep waiting.`
    then `The last finished <kind> run of this stage took <d>.` when one exists, durations through
    `utils::format_elapsed`. `complete_relay.rs`: the rejected arm prints `REJECTION_FILE` through
    `head_and_tail(.., 1024, 7168)` and `full text: <abs path>` when cut (falls back to
    `diagnostic_first_line`); the pending-after-pass line says how long ago the run passed.
12. Doctrine (d1). Sentences this stage makes false or incomplete, with their owner row `d1-doctrine-budgets`: `README.md` dispute section "Each kind has its own budget of three disputes per stage." (gains the stage-wide six and the printed remainder), `README.md` new paragraph "Run limits" (failed-run cap, review-round cap, what releases them), `README.md` command list comment for `loom stage review status` (gains the review budget), `skills/loom-orchestration/SKILL.md` "A fourth dispute of a kind means `NeedsHumanReview`." (gains the stage-wide seventh) and the completion paragraph (gains the run limits), `skills/loom-plan-writer/references/v2-contracts.md` "A stage may file 3 disputes of each kind; an exhausted budget sends it to human review." (gains six). The row first runs `rg -n -i 'budget|disputes? of each|failed run|review round' README.md skills agents codex commands CLAUDE.md.template AGENTS.md.template` and fixes any other sentence that states a dispute, failed-run or review-round count, listing it in its report. Row d1 also applies two sentences of `approve-and-reachable-dispute` in files this stage edits after it (`skills/loom-plan-writer/SKILL.md`: `reachable` in the `--field` list and `[reachable n]` in the label list; `v2-contracts.md`: the zero-test guard row names the artifacts and reachable lists), so the two stages stay parallel-safe without a second writer of either file. Size ceiling: the orchestration skill grows here, so d1 sets `ORCHESTRATION_SKILL_MAX_BYTES` (`signals/tests_size.rs`) and `ORCHESTRATION_SKILL_CAP` (`signals/delegation_doctrine_contract_tests.rs`), both 25,600 at the base, to the file's measured size after its edit (about 26,000). `minor-findings-and-check-timing` then holds the file at that size and `subagent-handback-consumers` raises both again to its own measured size.

No config key: an operator's lever is approve, which releases every budget; no operator has asked for a different number.

INVARIANTS: every failed completion run is charged once to the stage-wide failed-run counter whatever its fingerprint, and a failed check run is charged only when its failing fingerprint (after duration normalization) equals the previous failed run's, so a check fix loop whose failures change is never capped; the stored fingerprint and job id follow every failed run, charged or not, so each job id is charged at most once across apply retries and daemon restarts; counted review rounds are the `counts_for_gate()` rounds harvested after `review_release_at`, never compared by round number, and `ReviewChurn.open` is the length of `store::open_among` over the same rounds, rulings and carried findings `verify/review/gate.rs` `check` reads, with no severity filter and no suggestion counted, so the cap's open finding is exactly the gate's open finding and a stage parks only when the fourth counted round leaves one open; the stage-wide dispute cap sums `spent` of the agent-filed kinds only and never the daemon's freeze refusals; a park re-checks its cause on the freshly loaded stage and goes through the writer-takedown path that waits while a child is active; approve, reset and retry release every new counter; a freeze give-up writes its marker after at most 5 failed refusal writes and its note says whether a refusal was filed; excerpts never read more than head plus tail bytes of a log and never split a UTF-8 character.

**Workers**

Wave A rows start together; a Wave B row starts when the rows it names in "Shared context" report; a Wave C row starts when its named code rows report. Rows of one wave own disjoint files; a Wave C row owns only test files that exist at HEAD and are already declared, or a new test file its Wave B code row creates with one pure test and declares before it reports, so no row waits on a declaration another row writes. Every path has exactly one owner row: `m0` keeps the `held: false` sweep of `park_tests.rs` and `completion_blockers_tests.rs` (their struct-literal sites must compile once `held` lands), and `c2` writes its new cases in `no_progress_scan_tests.rs` (owned by `w1a`) and `park_no_progress_tests.rs` (owned by `w1b`), taking each over only after that row returned.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| m0-mechanical-foundation | A: `held` origin, hash rule, literal sweep, two escalation variants | `codex terra` (literal sweep, one-line rules, pinned) | loom/src/handoff/schema/completion.rs, loom/src/handoff/schema/completion_validate.rs, loom/src/handoff/completion/schema_tests.rs, loom/src/handoff/completion/shared_tests.rs, loom/src/handoff/completion/attest_tests.rs, loom/src/handoff/completion/checkpoint_tests.rs, loom/src/handoff/completion/conflict_tests.rs, loom/src/handoff/generator/lookup_tests.rs, loom/src/handoff/generator/tests.rs, loom/src/handoff/generator/merge_tests.rs, loom/src/status/data/completion_view/tests.rs, loom/src/status/data/criteria_results_tests.rs, loom/src/status/data/collector_tests.rs, loom/src/stage_service/control_block_agent_tests.rs, loom/src/stage_service/control_block_gaps.rs, loom/src/orchestrator/core/loop_recovery/park_tests.rs, loom/src/orchestrator/monitor/completion_blockers_tests.rs, loom/src/orchestrator/core/event_handler/recover_hung_tests.rs, loom/src/host_verify/apply_rejection.rs, loom/src/orchestrator/monitor/events.rs | Design 1 | doc/plans/briefs/loom-priority-fixes/retry-bounds/m0-mechanical-foundation.md |
| f1b-review-churn | A: the review round count and its agreement with the gate | `codex astra`, algorithmically hard (a count that disagrees with the gate parks a stage with nothing open, or never parks) | loom/src/verify/review/churn.rs, loom/src/verify/review/churn_tests.rs, loom/src/verify/review/mod.rs | Design 2; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/f1b-review-churn.md |
| f2s-retry-state | A: failed-run state machine on `Stage` | `codex astra`, algorithmically hard (idempotent charge rule keyed by job id and fingerprint) | loom/src/models/stage/retry_bounds.rs, loom/src/models/stage/retry_bounds_tests.rs, loom/src/models/stage/types.rs, loom/src/models/stage/defaults.rs, loom/src/models/stage/mod.rs | Design 3; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/f2s-retry-state.md |
| f3-excerpt-fingerprint | A: failing fingerprint and head-and-tail excerpt helpers | `codex sol` (two specified helpers with pure tests; one more than a terra unit) | loom/src/host_verify/run_fingerprint.rs, loom/src/host_verify/run_fingerprint_tests.rs, loom/src/host_verify/excerpt.rs, loom/src/host_verify/excerpt_tests.rs, loom/src/host_verify/mod.rs | Design 4 | doc/plans/briefs/loom-priority-fixes/retry-bounds/f3-excerpt-fingerprint.md |
| w5-freeze-give-up | A: freeze apply-retry bound and truthful marker | `codex astra`, algorithmically hard (bounded retry across ticks with an idempotent marker) | loom/src/host_verify/apply_retry.rs, loom/src/host_verify/freeze.rs, loom/src/host_verify/freeze_refuse.rs, loom/src/commands/stage/contracts/freeze_follow.rs | Design 9; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/w5-freeze-give-up.md |
| w6a-dispute-cap | A: stage-wide dispute cap over `spent` | `codex astra`, algorithmically hard (rule applied to sibling kinds, daemon kind excluded, baselines released) | loom/src/models/stage/dispute_budgets.rs, loom/src/stage_service/dispute_kinds.rs, loom/src/stage_service/dispute.rs | Design 10 first half; item 4 interfaces; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/w6a-dispute-cap.md |
| d1-doctrine-budgets | A: doctrine sentences the caps make false | `codex terra` (text sync with the sentences pinned) | skills/loom-orchestration/SKILL.md, skills/loom-plan-writer/references/v2-contracts.md, skills/loom-plan-writer/SKILL.md, loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs | Design 12; the two plan-writer sentences of `approve-and-reachable-dispute`; the skill size ceiling | doc/plans/briefs/loom-priority-fixes/retry-bounds/d1-doctrine-budgets.md |
| f2c-charge-sites | B: charge, clear and rejection file at the apply seam | `codex astra`, algorithmically hard (check-then-use between checkpoint write and charge, retried application) | loom/src/host_verify/churn.rs, loom/src/host_verify/apply.rs | Design 6; needs m0, f2s, f3, w5; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/f2c-charge-sites.md |
| w1a-monitor-detection | B: per-tick detection with a cache | `codex astra`, algorithmically hard (per-tick scan, cache invalidation by `next_round`) | loom/src/orchestrator/monitor/completion_blockers.rs, loom/src/orchestrator/monitor/review_churn_watch.rs, loom/src/orchestrator/monitor/no_progress_scan_tests.rs, loom/src/orchestrator/monitor/mod.rs | Design 7; needs m0, f1b, f2s; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/w1a-monitor-detection.md |
| w1b-park | B: park state machine with fresh re-check | `codex astra`, algorithmically hard (check-then-use window, child-ownership rules the tests do not exhaust) | loom/src/orchestrator/core/loop_recovery/park.rs, loom/src/orchestrator/core/loop_recovery/no_progress.rs, loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs, loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs, loom/src/orchestrator/core/loop_recovery/child_disposition.rs, loom/src/orchestrator/core/loop_recovery/mod.rs | Design 8; needs m0, f1b, f2s; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/w1b-park.md |
| w3-diagnostics-pending | B: session-facing output | `codex sol` (6 file-sized changes with pinned texts) | loom/src/host_verify/wait.rs, loom/src/host_verify/wait_report.rs, loom/src/host_verify/tests_wait_live_log.rs, loom/src/host_verify/tests_wait_criteria.rs, loom/src/host_verify/child_complete.rs, loom/src/host_verify/child.rs, loom/src/verify/criteria/output.rs, loom/src/commands/stage/complete_relay.rs | Design 11; needs f2s, f3 | doc/plans/briefs/loom-priority-fixes/retry-bounds/w3-diagnostics-pending.md |
| w6b-releases-and-lines | B: release wiring and budget lines | `codex terra` (call sites and prints with the texts pinned) | loom/src/commands/stage/human_review_budgets.rs, loom/src/commands/stage/state.rs, loom/src/commands/stage/skip_retry.rs, loom/src/commands/stage/dispute_transport.rs, loom/src/commands/stage/dispute_next_step.rs, loom/src/commands/stage/review_status.rs | Design 10 second half; needs f1b, f2s, w6a | doc/plans/briefs/loom-priority-fixes/retry-bounds/w6b-releases-and-lines.md |
| c1-apply-freeze-tests | C: fixture-backed tests of the apply seam and the freeze give-up | `loom-software-engineer` (job-directory and tick-driven fixtures that codex cannot run; iterates on failing tests) | loom/src/host_verify/tests_apply.rs, loom/src/host_verify/apply_rejection_tests.rs, loom/src/orchestrator/core/host_jobs_tests.rs, loom/src/commands/stage/contracts/freeze_follow_tests.rs | Needs f2c, w5; INVARIANTS | doc/plans/briefs/loom-priority-fixes/retry-bounds/c1-apply-freeze-tests.md |
| c2-monitor-park-wait-tests | C: fixture-backed tests of the scan, the park and the pending report | `loom-software-engineer` (stage, round and job-directory fixtures; tick-driven scan) | loom/src/host_verify/tests_wait.rs | Needs w1a, w1b, w3; INVARIANTS; after w1a and w1b return, c2 takes over and extends the two test files they created and declared (`no_progress_scan_tests.rs`, `park_no_progress_tests.rs`), as a fix worker takes a returned unit's files, so no two writers hold one file | doc/plans/briefs/loom-priority-fixes/retry-bounds/c2-monitor-park-wait-tests.md |
| c3-dispute-release-tests | C: fixture-backed tests of the cap, the release and the lines | `loom-software-engineer` (daemon dispute fixtures and the approve, reset and retry fixtures) | loom/src/daemon/server/dispute_kinds_tests.rs, loom/src/commands/stage/human_review_tests.rs, loom/src/commands/stage/state_tests.rs, loom/src/commands/stage/review_status_tests.rs, loom/src/commands/stage/dispute_next_step_tests.rs | Needs w6a, w6b | doc/plans/briefs/loom-priority-fixes/retry-bounds/c3-dispute-release-tests.md |

Lane note: every implementation unit is codex; the three Claude rows exist only because codex runs no fixture-backed test, and they also take every fix round. Wave A rows run the compile of their own files (`cargo check --manifest-path loom/Cargo.toml --lib`; an error in a file another running row owns is that row's in-flight edit: rerun once, then report it) and the scoped pure tests named in their briefs. Every Codex job has a hard 1500 s deadline, so an astra unit (run at `--effort xhigh`) is at most 25 minutes; its larger budget than a sol unit is met by keeping sol units near 12 minutes. Plan: dependencies inside the stage order the rows; the slowest chain is m0/f1b/f2s (at most 25 minutes) then w1a/w1b (at most 25) then c2 (about 15) then the review round (about 20): at most 85 minutes, inside the 90 limit, so no row is started early.

Reviewers and the logic prober receive the INVARIANTS line.

**Planned edits of pinned tests**

| Test file | What it pins | Edit | Owner |
| --- | --- | --- | --- |
| `loom/src/orchestrator/core/host_jobs_tests.rs` `exhausted_freeze_retry_publishes_an_infrastructure_refusal` | marker starts with `apply failed:` after a refusal is published | expect `refused the contract run: infrastructure:` | c1 |
| `loom/src/orchestrator/core/host_jobs_tests.rs` `an_application_that_fails_ten_times_is_marked_failed` | `apply failed: ` marker once refusal storage is writable again | expect `refused the contract run:`; one failed refusal write stays inside the 5-attempt bound | c1 |
| `loom/src/host_verify/tests_wait_live_log.rs` `pending()` helper, `a_pending_report_names_the_running_criterions_log` | `WaitOutcome::Pending { done, logs }` shape | add `since: None`; assert the log line still prints | w3 |
| `loom/src/host_verify/tests_wait_criteria.rs` | equality with `pending(0)` | unchanged when no job record is found; add `since` where a record exists | w3 |
| `loom/src/host_verify/tests_wait.rs` line 287 (`1 criteria done`) | pending text keeps `<n> criteria done` | unchanged; add pending, queued, last-run and run-limit cases | c2 |
| `loom/src/host_verify/tests_freeze.rs` line 283 | `Ignored("already frozen")` | unchanged: `ALREADY_FROZEN` keeps the text | none |
| CriterionResult literal sites (the 15 test and fixture files of m0 plus `control_block_gaps.rs` in-file tests) | struct literal `{ id, passed }` | add `held: false` | m0 |
| `loom/src/models/stage/dispute_budgets.rs` tests (`each_kind_spends_only_its_own_budget`) | `dispute_budget_exhausted()` after 3 of one kind | unchanged result; new stage-wide unit tests | w6a |
| `loom/src/commands/stage/human_review_tests.rs` (item 4's approve release tests) | approve releases every dispute kind | unchanged; add: approve after six mixed filings allows a seventh, and zeroes `failed_runs` and sets `review_release_at` | c3 |
| `loom/src/daemon/server/dispute_kinds_tests.rs`, `dispute_impact_tests.rs`, `dispute_tests.rs` | `Dispute budget exhausted`, `3 impact-tests disputes filed`, `findings disputes filed` | kind texts unchanged; add a stage-wide case and a case that a freeze refusal is still filed after six agent-filed disputes | c3 |
| `loom/src/orchestrator/core/loop_recovery/park_tests.rs` | `2 verified attempts` reason | unchanged (blocker text kept) except the `held: false` literal sweep; the two park cases go to `park_no_progress_tests.rs` | m0 (sweep); c2 (new cases) |
| `loom/src/commands/stage/contracts/freeze_follow_tests.rs` | note to advice mapping (`refused the contract run: ...`) | unchanged; add a give-up-note case | c1 |
| `loom/src/commands/stage/review_status_tests.rs` | review status output | add `Review budget:` | c3 |
| skills/loom-orchestration/SKILL.md, skills/loom-plan-writer/references/v2-contracts.md | dispute budget sentences (no test pins them; `rg` over `loom/src` and `loom/tests` finds none) | new text, checked by `rg -qF` criteria | d1 |
| `loom/src/orchestrator/signals/tests_size.rs`, `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` | `ORCHESTRATION_SKILL_MAX_BYTES` and `ORCHESTRATION_SKILL_CAP`, both 25,600; the skill is 25,597 bytes at the base | both set to the skill's measured size after the d1 edit (about 26,000) | d1 |

**Contracts** (risk walk)

1. Untrusted input: log text and rejection reasons are agent-influenced and printed to the session: `excerpt-keeps-head-and-tail` feeds multi-byte characters at both cut points.
2. Filesystem paths: logs are read by name from the host-written result inside the job directory; the rejection file is written through `store::save_job_file`. No new path input; no contract.
3. Process I/O volume: a log of hundreds of megabytes must not be read whole: `read_head_and_tail` seeks; unit test in f3 (a contract would need a large fixture in a frozen file).
4. Configuration: no new setting; not applicable.
5. Lifecycle and concurrency: `retried-application-charges-once` (apply retried after a crash before the marker); `freeze-give-up-bounded` (refusal write failing on every tick); `approve-releases-retry-bounds`.
6. Reachability: `approve-releases-retry-bounds` drives the operator CLI; `failed-completions-reach-cap` and `changing-check-failures-never-capped` drive `apply_finished`; `reachable` entries for the new units.
7. External data: libtest's real result line (`test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.52s`) is the fixture of `failed-completions-reach-cap` and `changing-check-failures-never-capped`.
8. Check-then-use and rule scope: `stage-wide-dispute-cap` asserts the cap on a plan v2 kind and on the criterion path and that the daemon's freeze refusals are not summed; the same counter takes completion and check runs under different charge rules, which `failed-completions-reach-cap` and `changing-check-failures-never-capped` pin apart; the review cap's agreement with the gate is `review-rounds-reach-cap` (four counted rounds, open from `open_among`); the monitor's fresh-load re-check is a c2 unit test.

Why each contract exists: `failed-completions-reach-cap` rejects a cap that treats a changed fingerprint or a fresh job id as progress for completions, which lets a stage burn a session's 32 nonces again in every new session; `changing-check-failures-never-capped` rejects a plain total of failed check runs (it parks a stage fixing one check failure after another) and a check counter that never charges a repeated failure; `retried-application-charges-once` rejects a charge without the job-id guard; `review-rounds-reach-cap` rejects a counter keyed on round numbers, which scoped rounds advance, or one that parks before the fourth counted round or with nothing open; `scoped-rounds-do-not-count` rejects a plain count of recorded rounds and one that ignores `released_at` after approve; `stage-wide-dispute-cap` rejects a per-kind-only check, one that sums the daemon's freeze refusals into the agent's cap, and one summed over filed counters so approve never releases it; `approve-releases-retry-bounds` rejects an approve that leaves the new counters spent; `freeze-give-up-reports-filed-refusal` rejects a marker the writer reads as "filed nothing"; `freeze-give-up-bounded` rejects a give-up that errors before any marker forever; `excerpt-keeps-head-and-tail` rejects a head-only cut.

**Estimate**: every Codex job has a hard 1500 s deadline, so an astra unit is at most 25 minutes. Slowest chain m0/f1b/f2s (at most 25 minutes) then w1a/w1b (at most 25 each, in parallel) then c2 (about 15) then one review round and its fixes (about 20): at most 85 minutes. Expected main-agent context about 250,000 tokens; codex units peak near 150,000 tokens each; the three Claude rows 60,000 to 120,000 each.

### Stage: minor-findings-and-check-timing — A `minor` finding is a suggestion; the review-round reads of `loom check` fail closed

Necessity: Q1 merge order and Q2 file overlap: the review-round cap that `retry-bounds` adds counts open findings through the review gate's own call, so the severity rule must reach the parser before that cap is trusted, and the stage edits `skills/loom-orchestration/SKILL.md` after `retry-bounds` and the dispute-budget stages rewrote neighbouring sentences under its 25,600-byte ceiling.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 7.2 item 4, 7.5 item 3, 10.4 decision 2; addendum 3.3 row 2 | The review gate blocks on every severity, so a `minor` nit costs a fix round and a re-review (`verify/review/gate.rs` `check` over `store.rs` `open_among`) | `verify/review/report.rs` `parse_finding` turns a finding whose severity, trimmed and ASCII-lowercased, is exactly `minor` into a reviewer suggestion `[minor] <claim>` that keeps its `file` and `line`; every other severity, a missing or unknown one included, stays a finding (`unspecified`) and blocks. The gate, `review status`, dispute admission, carried findings, the integration-verify refusal and the review-round cap read the store and so never see a minor finding | contracts `minor-finding-becomes-a-suggestion`, `unknown-severity-blocks`; unit tests `verify::review::report`, `commands::hook::review_harvest`; reachable `minor_suggestion` |
| 7.3 first bullet, 7.5 item 4 (first clause), 3.3 row 1 | `round_recorded` reads the round store with `unwrap_or(false)` and `iv_review_refusal` with `Ok(false)` plus `unwrap_or_default()`, so a damaged store silently allows the second full gate (standard) or the early full gate (integration-verify) | Both timing rules stay. Every refusal that reads the round store fails closed: an unreadable store refuses a full check with the read error and `--force`. The read is the existing `store::has_unscoped_round` / `store::open_findings` (no lock, creates nothing) | contract `full-check-timing-fails-closed`; unit tests `commands::verify::timing`; reachable `rounds_refusal` |
| 7.5 item 3 (integration-verify counts findings) | The integration-verify full-check refusal counts every open finding | It reads `store::open_findings`, so a demoted `minor` finding never refuses; a round whose only item was a `[minor]` suggestion lets the check through | contract `full-check-timing-fails-closed` (case e); unit test `a_round_whose_only_item_was_a_minor_suggestion_does_not_refuse` |
| Agreement with `retry-bounds` (review-round cap) | The cap's "open finding" must be the gate's open finding | A round made only of `[minor]` suggestions still counts as a round but leaves `open == 0`, so four of them never exhaust `ReviewChurn` and the gate passes; one `major` left open exhausts it | contract `minor-only-rounds-never-exhaust-the-review-cap`; unit tests in `verify::review::gate::tests` |
| Doctrine the demotion makes false | Five surfaces say every finding blocks whatever its severity | Rewritten in the reviewer agent, the orchestration skill, `v2-contracts.md`, the code-review skill and the v2 review signal (pinned by `v2_section_tests.rs`) | unit test `orchestrator::signals::v2_section`; criteria on `[minor]` in each file; size test `orchestrator::signals::tests_size` |

**Differs from the proposal**

| Proposal | Code | This stage | Why it still resolves the finding |
| --- | --- | --- | --- |
| Draft 7.5.3: "minor advisory" in `gate.rs`, filtered by a `blocks_completion` predicate at every consumer | `report.rs` `parse_finding` (lines 173-211) maps a missing or unknown severity to `unspecified` and keeps `minor` as a finding; `run_evidence_stages.rs` `open_findings` and `verify_timing.rs` `iv_review_refusal` read `store::open_findings` directly, so a gate-only filter leaves them counting a minor finding | Demote at parse time. The gate stays "every open finding blocks"; a finding recorded as `minor` no longer exists in a new round. A record written before this change that holds a `minor` finding keeps blocking (fail closed, no migration; `gate_tests.rs` `carried_json` and `run_evidence_stages.rs` `map_severity` keep their `minor` arm for such records) | A reviewer that omitted the severity did not call the finding a nit; only an explicit `minor` leaves the findings list. `" Minor "` is `minor`; `""`, `unspecified` and any other string block as before |
| 7.5.4: "a single live-writer guard", selections never refused | `verify_timing.rs` `refusal` (lines 93-129) refuses every selection except `--at-base` while a worker is out in a standard stage, and `--criterion`/`--contracts` never in integration-verify | Not changed: selections stay refused while a worker is out in a standard stage, exactly as at HEAD | The finding this stage owns is the fail-open read; relaxing the writer guard is a separate decision (OPEN in the report) |
| Addendum 3.3 row 1 fix: use the existing reader | `round_recorded` is `store::has_unscoped_round(..).unwrap_or(false)`; the read is `load_rounds`: `canonicalize`, `read_dir` (NotFound gives no rounds) and `read_bounded` with `O_RDONLY`, no lock, no created directory (`verify/review/store.rs` `round_numbers`, `load_round`; `fs/safe_read.rs`); `reviews` is in `sandbox/settings.rs` `STATE_READ_DIRS` | Fail closed with that reader in both stage kinds | A lock-taking or directory-creating read would fail inside the session sandbox and refuse every full check; this one cannot. A missing `reviews/<stage>` directory is still "no round" |

**Design**

1. Parse-time demotion (`loom/src/verify/review/report.rs`).
   - `pub const MINOR_PREFIX: &str = "[minor] ";` and `fn minor_suggestion(file: String, line: u32, claim: &str) -> Suggestion` returning `Suggestion { file: Some(file), line: Some(line), text: format!("{MINOR_PREFIX}{claim}") }`.
   - `parse_finding`, valid branch: `severity = string_field(object, "severity")?.unwrap_or_default().trim().to_ascii_lowercase()`. Exactly `"minor"` pushes `minor_suggestion(file, line.unwrap_or_default(), &claim)` and returns `Ok(())`; `"critical"` and `"major"` keep their value; everything else (missing, empty, unknown) is `"unspecified"` and stays a finding. The invalid branch (no scenario or rule) is unchanged: it already becomes a suggestion with no prefix and its severity is not read. `Finding.severity` therefore never holds `minor` in a new round. Keep `parse_finding` under 50 lines (extract `fn normalize_severity(raw: &str) -> Option<&'static str>` with `None` for minor if needed).
   - Flow, unchanged: `commands/hook/review_harvest.rs` `build_round` journals each suggestion through `suggestion_entry` as `<file>:<line> <text>`; the integration-verify signal's `Reviewer Suggestions` block lists pending ones. `build_round`'s idempotence check compares findings only, so it needs no edit.
   - The inline `mod tests` of `report.rs` (350 lines) moves to `report_tests.rs` with `#[cfg(test)] #[path = "report_tests.rs"] mod tests;`, as `store.rs` does, so the file stays under 400 lines.
2. Review signal text (`orchestrator/signals/v2_section_review.rs` `append_review_gate`): the gate sentence reads "`loom stage complete` fails until the latest review round matches the current state of the worktree and no finding is open. A `minor` finding is recorded as a `[minor]` suggestion and never blocks; every other finding blocks, one whose severity is missing or unknown (`unspecified`) included. Suggestions never block." The dispute bullet, the carried-findings text, `REVIEW_ORDER` and `IV_REVIEW_ORDER_NOTE` stay byte-identical.
3. Fail-closed timing reads (`commands/verify_timing.rs`). `refusal` keeps its structure and every selection rule at HEAD; only the two round reads change.
   - `fn rounds_refusal(work_dir: &Path, stage_id: &str) -> Option<String>` replaces `round_recorded` and is called where `round_recorded` was (`CheckSelection::All` in a standard stage): `match store::has_unscoped_round(work_dir, stage_id)` with `Ok(false)` giving `None`, `Ok(true)` the existing "a review round is recorded for stage ..." text byte for byte, `Err(error)` giving `Some(unreadable_text(stage_id, &error))`.
   - `fn unreadable_text(stage_id: &str, error: &anyhow::Error) -> String`: `"loom check refused: the review rounds of stage '{stage_id}' cannot be read ({reason}), so loom cannot tell whether this tree already had its one full gate. loom stage review status {stage_id} shows the same error; if the record is damaged, rerun with --force."` with `reason = crate::utils::text::single_line(&format!("{error:#}"))`.
   - `iv_review_refusal`: keep the `gate::covers` early return; `match store::has_unscoped_round(work_dir, id)`: `Ok(false)` keeps the no-round text, `Err(error)` gives `Some(unreadable_text(id, &error))`, `Ok(true)` continues; `store::open_findings(work_dir, id)` returning `Err` gives `Some(unreadable_text(id, &error))` instead of `unwrap_or_default()`. The other texts and the 10-id list are unchanged: every open finding counts, because a minor one never exists.
   - Module doc: the rule as the INVARIANTS line states it, the fail-closed read and why it works inside a session sandbox (no lock, creates nothing, `reviews` is a state read directory), `--force` as the way out. Delete the doc sentence "An unreadable round store refuses nothing, as `round_recorded` does."
4. Doctrine sentences (owned here; replacement text is exact).
   - `agents/loom-code-reviewer.md` line 101: "`severity` is `critical`, `major` or `minor`. Every finding except a `minor` one blocks the stage from completing, so each one must stand on its scenario or its rule; loom records a finding with neither as a suggestion, and a `minor` finding as a `[minor]` suggestion that never blocks. A missing or unknown severity blocks. Every Critical or Important item above is a finding (`critical` or `major`); a Suggestions item is a `minor` finding when it has a scenario or cites a rule." Line 102 keeps "Suggestions never block a stage; integration-verify weighs them."
   - `skills/loom-orchestration/SKILL.md` item 3: "Findings block completion at every severity; suggestions do not." becomes "Findings block completion; a `minor` one is recorded as a `[minor]` suggestion." The file sits at its ceiling: `retry-bounds` sets its two caps (`tests_size.rs` `ORCHESTRATION_SKILL_MAX_BYTES`, `delegation_doctrine_contract_tests.rs` `ORCHESTRATION_SKILL_CAP`) to its measured size; the net byte change of the whole file must be at most 0, shortening the same item if the new wording is longer.
   - `skills/loom-plan-writer/references/v2-contracts.md` "Review gate" bullet: "Every finding blocks completion whatever its severity." becomes "A finding blocks completion unless its severity is exactly `minor`: loom records that one as a `[minor]` suggestion, and a missing or unknown severity blocks."
   - `skills/loom-code-review/SKILL.md` "Review protocol" bullet: "Every recorded finding blocks completion regardless of severity; suggestions do not." becomes "Every recorded finding blocks completion except a `minor` one, which loom records as a `[minor]` suggestion; suggestions do not block."
   - Checked and unchanged: `README.md` states no all-severity rule (its one `minor` hit maps review severities to run-evidence levels and still applies to old records); there is no `codex/` copy; no knowledge file states the rule (`rg` clean).
5. Agreement with the review-round cap (a test and a contract; `churn.rs` is not edited). `retry-bounds` creates `loom/src/verify/review/churn.rs` with `pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4`, `pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32> }`, `exhausted()` = `counted >= 4 && open > 0`, `pub fn load_review_churn(work_dir: &Path, stage_id: &str, released_at: Option<DateTime<Utc>>) -> Result<ReviewChurn>`; `ReviewChurn.open` is the length of `store::open_among` over the inputs `gate::check` reads. This stage relies on that and adds only tests: in `gate_tests.rs`, `four_minor_only_rounds_never_exhaust_the_review_cap_and_the_gate_passes` and `one_open_major_exhausts_the_cap_after_four_rounds`, building each round from `parse_review` over a block and `write_round`.

INVARIANTS: a review finding blocks completion unless its severity, trimmed and ASCII-lowercased, is exactly `minor`, and that case never reaches the findings list: the harvest records it as a `[minor]` suggestion, so the gate keeps blocking on every open finding, and a missing, empty or unknown severity stays `unspecified` and blocks, own or carried; closing by a later `resolved` or a ruling is unchanged for every severity; a record written before the change that holds a `minor` finding still blocks; a full `loom check` from a standard stage's lead session is refused while a non-reviewer worker it started is out (every selection but `--at-base`) or, for a full check, once a well-formed unscoped review round is recorded; an integration-verify full check is refused while a worker or reviewer is out, before an unscoped round, or while a finding is open; every refusal that reads the round store fails closed (an unreadable store refuses a full check with the read error and `--force`), and that read takes no lock and creates nothing; nothing else refuses (`--static`, `--force` and joined requests never are); a round of only `[minor]` suggestions counts as a round for the review-round cap but leaves no open finding, so four such rounds never exhaust `ReviewChurn` and one `major` left open does; contracts and integration-verify stay mandatory.

**Workers**

Unit ids are the worker names. Codex rows run a compile check and the unit's scoped lib tests (no fixtures); the orchestrator runs every unit's tests after it returns. A failing test or review finding in code a Codex unit wrote goes to `loom-software-engineer`, never back to Codex.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| minor-demotion | parse-time severity rule and its parser tests | codex astra, algorithmically hard (effort xhigh): a parser rule that decides what blocks completion | loom/src/verify/review/report.rs, loom/src/verify/review/report_tests.rs | Design 1; INVARIANTS line | doc/plans/briefs/loom-priority-fixes/minor-findings-and-check-timing/minor-demotion.md |
| fail-closed-reads | fail-closed round reads in both stage kinds and their refusal tests | codex astra, algorithmically hard (effort xhigh): a trust decision over a store a session can damage; tests use temp dirs only | loom/src/commands/verify_timing.rs, loom/src/commands/verify_timing_tests.rs, loom/src/commands/verify_timing_iv_tests.rs | Design 3; INVARIANTS line | doc/plans/briefs/loom-priority-fixes/minor-findings-and-check-timing/fail-closed-reads.md |
| signal-and-doctrine | review-gate signal sentence, its pinned test, four doctrine sentences | codex terra (effort medium): the brief settles every sentence | loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/v2_section_tests.rs, agents/loom-code-reviewer.md, skills/loom-orchestration/SKILL.md, skills/loom-plan-writer/references/v2-contracts.md, skills/loom-code-review/SKILL.md | Design 2, 4 | doc/plans/briefs/loom-priority-fixes/minor-findings-and-check-timing/signal-and-doctrine.md |
| harvest-and-cap-tests | harvest journal test, the `REVIEW_ALT` fixture edit, the cap agreement tests | loom-software-engineer (sonnet): converges on git-worktree and transcript fixtures that a Codex unit cannot run | loom/src/commands/hook/review_harvest_tests.rs, loom/src/verify/review/gate_tests.rs | Design 1 (flow), 5; starts after minor-demotion returns | doc/plans/briefs/loom-priority-fixes/minor-findings-and-check-timing/harvest-and-cap-tests.md |

Contract files (frozen before implementation by a separate session, never edited by workers): `loom/tests/review_severity_contracts.rs`, `loom/tests/check_timing_rule_contracts.rs`, `loom/tests/review_cap_agreement_contracts.rs`.

Order: start minor-demotion, fail-closed-reads and signal-and-doctrine together (disjoint files); the integration-verify case of `fail-closed-reads` that builds a round with `parse_review` passes only once minor-demotion has returned, so the orchestrator runs that unit's tests after both return. Start harvest-and-cap-tests when minor-demotion has returned and `cargo check` passes.

**Planned edits of pinned tests**

| Test file | What it pins | Edit | Owner |
| --- | --- | --- | --- |
| `loom/src/commands/hook/review_harvest_tests.rs` `REVIEW_ALT` (used by `review_harvest_dedupe_tests.rs` lines 64 and 102, `the_same_agent_with_different_findings_records_a_new_round`, which asserts finding `F-2-1` claim `b() ignores errors`, and by `harvest_prefers_the_handback_over_a_disagreeing_final_text`, line 351) | a second well-formed block whose finding has severity `minor` | change that severity literal to `major` so it stays a finding; add `a_minor_finding_is_journaled_as_a_minor_suggestion` | harvest-and-cap-tests |
| `loom/src/verify/review/report.rs` inline tests (moved to `report_tests.rs`) | `unknown_severity_becomes_unspecified`, `finding_without_scenario_or_rule_becomes_suggestion` | unchanged; add `minor_finding_becomes_a_minor_suggestion`, `severity_is_trimmed_and_case_folded_before_the_minor_test` (`" Minor "`), `empty_and_unknown_severity_stay_findings` | minor-demotion |
| `loom/src/orchestrator/signals/v2_section_tests.rs` `review_gate_block_carries_block_e_verbatim` (line 195, `"Every finding blocks completion"`) | the all-severity gate sentence | assert the new sentence: ``"a `minor` finding is recorded as a `[minor]` suggestion"`` and `"no finding is open"` | signal-and-doctrine |
| `loom/src/commands/verify_timing_tests.rs` | `a_worker_out_refuses_every_selection_but_at_base`, `a_recorded_round_refuses_a_full_check_only`, `a_scoped_round_does_not_refuse_a_full_check`, `force_passes_both_refusals` | all unchanged (selections stay refused while a worker is out); add `an_unreadable_round_store_refuses_a_full_check_only` (a `round-1.json` holding `{`: `All` refused with `cannot be read` and `--force`, `Criteria` and `AtBase` not, `force` not) | fail-closed-reads |
| `loom/src/commands/verify_timing_iv_tests.rs` | IV refusals before a round, with open findings, with a reviewer out | every case kept; add `a_round_whose_only_item_was_a_minor_suggestion_does_not_refuse` (round from `parse_review` + `write_round`) and `an_unreadable_round_store_refuses` (an invalid `round-1.json`, and a round directory that cannot be listed) | fail-closed-reads |
| `loom/tests/check_timing_contracts.rs` (an earlier plan's contract file) | a recorded round refuses a full check and not a criterion; `--force` overrides; IV refuses before a round | unchanged | none |
| `loom/src/verify/review/gate_tests.rs` `carried_json` (severity `minor`, line 172) and `run_evidence_stages.rs` `map_severity`, `run_evidence_tests.rs` (line 229), `adjudication/prompt/findings.rs` (line 233) | records written before the change that hold `minor` | unchanged: they model old records, which keep blocking | none |
| `loom/src/verify/review/gate_tests.rs` | gate cases | add the two cap agreement tests | harvest-and-cap-tests |
| `loom/src/orchestrator/signals/tests_size.rs` `orchestration_skill_stays_under_its_size_ceiling` and `delegation_doctrine_contract_tests.rs` `byte_caps_hold` (both at the size `retry-bounds` measured) | size of `skills/loom-orchestration/SKILL.md` | not edited; the doctrine edit must not grow the file | signal-and-doctrine |
| `loom/src/orchestrator/signals/allocation_contract_tests.rs`, `tests_doctrine_v2.rs`, `loom/tests/token_optimization_contracts.rs` | read the reviewer agent, code-review skill, v2-contracts and agent front matter | not edited; they must pass unchanged | none |

**Contracts**

Risk checklist walk:

1. Untrusted input: the review round JSON is written by the harvest from reviewer text; the severity string is free text and decides whether a finding blocks → `minor-finding-becomes-a-suggestion`, `unknown-severity-blocks`.
2. Filesystem paths and symlinks: the only read is the existing bounded, no-follow round reader; the round directory is listed by `canonicalize` plus `read_dir`. A damaged or unlistable store is a unit test (`an_unreadable_round_store_refuses`) and a contract case.
3. Process I/O volume: one directory listing and the round files per refusal, as today. No contract.
4. Configuration propagation: no setting added or read. No contract.
5. Lifecycle and concurrency: the timing rule decides when a check may start against live workers, a recorded round and a damaged store, reading the store from inside the sandbox → `full-check-timing-fails-closed`.
6. Reachability from the entry point: the timing rule is reached through `loom check` (the contract drives the built CLI); the demotion through `parse_review` and `gate::check`; `reachable` entries cover the parser and the refusal.
7. External data correctness: none consumed.
8. Check-then-use and rule scope: the severity rule must give the same answer to the gate, the integration-verify refusal and the review-round cap, because a demoted finding never reaches any of them → `minor-only-rounds-never-exhaust-the-review-cap`; the fail-closed read must apply in both stage kinds and to both reads of the integration-verify branch.

Each contract: `minor-finding-becomes-a-suggestion` rejects keeping the minor finding in the findings list and filtering it in the gate, or dropping it without a suggestion; `unknown-severity-blocks` rejects "advisory means not critical or major" and an exact-case, untrimmed comparison; `full-check-timing-fails-closed` rejects `unwrap_or(false)` on an unreadable store, either integration-verify read failing open, a lock-taking read, dropping a round refusal, and relaxing the worker refusal for selections; `minor-only-rounds-never-exhaust-the-review-cap` rejects a second severity filter or open count inside the cap, and counting a minor suggestion as an open finding.

**Estimate**

Slowest chain: minor-demotion (about 25 minutes, astra) then harvest-and-cap-tests (about 25 minutes) then one fix round and the final review (about 20 minutes): about 70 minutes. fail-closed-reads (about 25 minutes) and signal-and-doctrine (about 10 minutes) run beside minor-demotion. Expected context about 250,000 tokens. Under both limits.

### Stage: subagent-handback — A recorded SubagentHandback ends the watch with success

Necessity: Q2 file overlap and Q1 merge order. The stage owns `loom/src/agent_state/**`, the `wait/` stall and evidence files, `commands/subagents/classify.rs` and `review_transcript.rs`, which no other stage edits. The consumers that read the start ledger, the daemon's kill hold-off, the review-harvest fallback and the waiting doctrine are the sibling stage `subagent-handback-consumers`, because one stage holding the recognizer, six consumers, a start-hook change, a review fallback and the doctrine passes 90 minutes and 300,000 tokens of main-session context (250,000 per worker), and because the doctrine files (`CLAUDE.md.template`, `skills/loom-orchestration/SKILL.md`) are also edited by `retry-bounds` and `minor-findings-and-check-timing` (the skill), which the sibling stage already follows.

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 4.4 UNHOBBLE bullet 3, steps 1-3; addendum 3.1 row 5 | A Claude worker that handed back through `SubagentHandback` but whose `SubagentStop` row never arrived stays `Active`, enters `stall::detect` and exits 6 once idle passes the budget (logged three times in `doc/loom/knowledge/mistakes/subagent-liveness-and-watch.md`). Consumer 1 of 6: `wait/stall.rs`. | `stall::detect` asks the recognizer before any stall rule and returns `Some(WorkerOutcome::Succeeded)` for a handed-back worker. | contracts `handback-without-stop-ends-in-success`, `handback-then-resume-is-not-terminal`; unit tests |
| Addendum 3.1 row 5, consumer 2 (`commands/subagents/classify.rs`, `final_report_for`) | `loom subagents list` and `harvest` classify a handed-back worker from its last row. A real transcript ends on the tool result or on bookkeeping rows, so the state reads `generating` or `unknown` and `final_report` stays empty because `final_report_for` answers only for `Done`. | `analyze_with_evidence_at_ceiling` asks the recognizer over the parsed rows: a handed-back transcript is `Done` and its report is the handback `message`. Exact lifecycle evidence still overrides afterwards (`apply_evidence`). | unit tests `classify_handback_tests.rs`; `reachable` `handback_report` |
| 4.5 item 4, first half | "Fix SubagentHandback terminal recognition in `agent_state/progress.rs` + `commands/subagents/wait/`". | One shared recognizer in new `agent_state/handback.rs`, used by the watch, the classifier, the reviewer harvest and, in the sibling stage, the start-ledger consumers: the single parser of the block shape. | unit tests; `reachable` |
| 4.5 item 4, second half, as revised by the addendum | Foreground parallel `Agent` calls are the default for Claude-only waves; `loom subagents watch` is for `run_in_background: true` spawns and Codex workers. | Written by `subagent-handback-consumers` (section "Doctrine this stage makes true" there). | that stage's pins |
| Consumers 3 to 6 of 6 and the daemon hold-off | `verify_timing.rs`, `verdict_wait.rs`, `claude_running.rs`, the reviewer harvest, `recover_hung_forward.rs`. | Stage `subagent-handback-consumers`, which depends on this stage and uses `transcript_handed_back`. | see that stage |
| Concern "Recurring Mistakes Awaiting a Check" | Record a `SubagentHandback` as terminal evidence in the hung rule. | Same change, at the same place. | as above |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves it |
| --- | --- | --- | --- |
| Fix recognition in `agent_state/progress.rs` (`resolve_state`). | `resolve_state` classifies one last row. Real transcripts end with bookkeeping rows after the handback result (`attachment` rows after the `tool_result`; real shape in `loom/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl`, rows 11 to 14: `api-request`, assistant `tool_use` named `SubagentHandback`, user `tool_result`, `attachment`). They make `AgentProgress::last` an `Unknown` row; older shapes end on the `tool_result` (`Generating`) or the `tool_use` (`ToolWait`). No single-row state can say "handed back". | The terminal test is a separate fold over the transcript rows (`agent_state/handback.rs`); `resolve_state` and `SubagentState` stay as they are; `classify.rs` overrides the state when the fold says handed back. | The wait and the classifier consult the recognizer before the stall table, so none of the three states the proposal lists can reach `stall_reason` for a handed-back worker. |
| `stall::detect` must change type to carry success. | `detect` already returns `Option<WorkerOutcome>` (`wait/stall.rs`) and `evidence.rs::outcome_from_index` passes any `Some` through. `engine.rs::terminal_evidence` already ends the wait when every outcome is `Succeeded`. | No signature change; the doc of `detect` is rewritten. | The type already carries success; the missing piece was a producer. |
| Edit `wait/classify.rs`. | No such file; `wait/stall.rs` imports `commands/subagents/classify.rs`. | `classify.rs` is edited for the list and harvest report only; the wait's handback path reads the transcript tail directly, cheaper than the full-file `analyze` read per poll. | One rule, two readers. |
| Five sibling consumers need terminal handling. | `verdict_wait.rs` (`worker_out`) has no logic of its own: it calls `verify_timing.rs::unreturned_workers`. | The sibling stage edits `unreturned_workers` once. | One owner, both consumers. |
| The recognizer answers "state `Done` with the handback text". | An empty handback message has no text but is still a finished worker. | `handed_back(rows)` decides the state; `handback_report(rows)` returns the text only when it is non-blank. | A blank report must not turn a finished worker back into `generating`. |

**Design**

Foundation first (worker `recognizer`, so the type exists before the tests):

1. New file `loom/src/agent_state/handback.rs`, re-exported from `agent_state/mod.rs` (`pub(crate) use handback::{...}`):
   - `pub(crate) fn is_handback_block(block: &Value) -> bool` and `pub(crate) fn handback_message(entry: &Value) -> Option<String>`: moved verbatim from `commands/hook/review_transcript.rs`, which imports them from `crate::agent_state`. `plan_session/transcript/notification.rs` keeps its own parser (planner side, other consumer).
   - `pub(crate) fn handed_back(rows: &[Value]) -> bool`: the pure rule below.
   - `pub(crate) fn handback_report(rows: &[Value]) -> Option<String>`: `handback_message` of the last assistant row holding a handback block when `handed_back(rows)` holds and the message is not blank, else `None`.
   - `pub(crate) fn transcript_handed_back(path: &Path) -> bool`: opens the file, reads the bounded tail through `transcript_tail::read_tail_entries` and applies `handed_back`. Any open or read error returns `false` (a file loom cannot read is not evidence, the rule `claude_stall` follows).
2. `agent_state/transcript_tail.rs`: `read_tail_entries` is private today and becomes `pub(super)` (512 KiB tail, partial first row dropped; its deliberate-limit comment stays).
3. `wait/stall.rs::detect`: for `ClaudeSubagent`, `if transcript_handed_back(transcript_path) { return Some(WorkerOutcome::Succeeded) }` before `claude_stall`. Rewrite the module and function docs: `detect` yields `Succeeded` (the worker wrote its own handback), `Stalled`, or `None`; the module paragraph that calls the evidence "weaker than a terminal record" is amended to say a recorded handback is terminal evidence the worker wrote itself.
4. `wait/evidence.rs::outcome_from_index` is unchanged in code (it already returns the `Some`); its doc names the new case. Only a worker the lifecycle index calls `Active` reaches `detect`, so a lifecycle `Failed`, `Cancelled` or `Succeeded` row is never overridden by a handback.
5. `commands/subagents/classify.rs::analyze_with_evidence_at_ceiling`: `let handed = handed_back(&entries);` then `let state = if handed { SubagentState::Done } else { resolve_state(..) };` and the activity's `final_report` is `handback_report(&entries).or_else(|| final_report_for(state, last))`. `apply_evidence` still runs afterwards, so exact lifecycle `Failed` or `Cancelled` evidence wins. Tests live in `classify_handback_tests.rs`, declared from `classify.rs` with a `#[path]` module.

Recognizer rule (`handed_back`), rows in file order. Only rows whose `type` is `assistant` or `user` are conversation rows; every other row (`attachment`, `api-request`, `system`, `last-prompt`) is skipped. Find the LAST assistant row holding a `tool_use` block named `SubagentHandback` and take its block `id`; none: `false`. Every conversation row after it must be one of: a `user` row whose `message.content` is a non-empty array made only of `tool_result` blocks, each with `tool_use_id` equal to that id and no `is_error: true`; or an `assistant` row with no `tool_use` block. Any other later conversation row (a `user` row with string or text content, a `tool_result` for another id or an error result, an assistant `tool_use`) means the worker was resumed or the handback failed: `false`. Nothing after the call at all: `true`. The last handback wins, so a resumed worker that hands back again is terminal again. A handback block inside a `user` row never counts (same as `review_candidates`).

A resumed subagent appends a new `user` row to the same `agent-<id>.jsonl` carrying the resume message, followed by fresh assistant rows; the rule does not depend on that row's fields, since any user row that is not the matching result is a resume. Between the resume message and the first new assistant row the file ends on a user row, which the old rule reads as `generating`; the new rule reads `false` and the unchanged stall table decides, so a resumed worker that then hangs is still caught.

Pattern to copy: `commands/hook/review_transcript.rs` (`review_candidates`: assistant-only reads, unparseable rows skipped). Not to copy: its 4 MiB tail and `open_regular_no_follow` identity proof (the wait validated the transcript identity through the lifecycle index and `claude_stall` reads with plain `fs`; the recognizer uses the 512 KiB `transcript_tail` window). The classifier already holds every parsed row, so it calls the pure `handed_back` and `handback_report`, not the file reader.

Engine behaviour needs no edit: `terminal_evidence` ranks Failed, Cancelled, final Unknown, Stalled, then all-Succeeded, so a handed-back worker with a genuinely stalled sibling still ends with exit 6 naming only the sibling, and with an active sibling the wait continues until it settles.

INVARIANTS: a transcript is terminal-by-handback only when its last assistant `SubagentHandback` call is followed by nothing but its own non-error tool result and tool-free assistant rows; any later user message or assistant tool call makes it non-terminal again and the unchanged stall rules apply; a lifecycle `Failed`, `Cancelled` or `Succeeded` outcome is never consulted against the transcript, and a stalled sibling still ends the wait with exit 6 whatever the handed-back worker's age; the watch and the classifier use one rule, so `list`, `harvest` and `watch` never disagree about whether a worker finished; an unreadable, torn or unproven transcript is `false`, never success.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| recognizer | `handback.rs`, the move out of `review_transcript.rs`, the `detect` and classifier hook-up, doc updates | `codex sol` (gpt-6.2-sol): seven small edits around one new file; the rule and every signature are pinned, and its own tests are the unit-tests row's; not astra because the unit-tests row lists every case a wrong fold fails | loom/src/agent_state/handback.rs, loom/src/agent_state/mod.rs, loom/src/agent_state/transcript_tail.rs, loom/src/commands/hook/review_transcript.rs, loom/src/commands/subagents/wait/stall.rs, loom/src/commands/subagents/wait/evidence.rs, loom/src/commands/subagents/classify.rs | `agent_state/progress.rs` entry helpers; `review_harvest_tests.rs` must pass unchanged | doc/plans/briefs/loom-priority-fixes/subagent-handback/recognizer.md |
| unit-tests | unit tests for the recognizer, `detect`, the engine ranking and the classifier | `codex terra` (gpt-6.1-terra): every case and fixture shape is listed; Codex compiles them only, the main agent runs them; runs after `recognizer` | loom/src/agent_state/handback_tests.rs, loom/src/commands/subagents/wait/stall_tests.rs, loom/src/commands/subagents/wait/engine_tests.rs, loom/src/commands/subagents/classify_handback_tests.rs | `aged_transcript` helpers, `wait/tests.rs` `FakeEvidence` | doc/plans/briefs/loom-priority-fixes/subagent-handback/unit-tests.md |

Fix rounds go to `loom-software-engineer` (sonnet), never back to Codex: the unit tests and the frozen contracts are fixture-backed (transcript files, the built CLI), which Codex cannot run, so the first red after the main agent's scoped test run is the usual start of a fix round.

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| loom/src/commands/hook/review_harvest_tests.rs | `write_handback_transcript`, `write_transcript_with_handback_in_user_entry`: the reviewer harvest prefers the handback over final text and ignores a handback inside a user row | none; the moved helpers keep their behaviour, so these pass unchanged (owned by `minor-findings-and-check-timing`, read-only here) |
| loom/src/commands/subagents/wait/stall_tests.rs | `done_turn_stalls_only_past_the_budget` and siblings: stall table over `aged_transcript` fixtures, none with a handback block | existing tests unchanged; new tests added (unit-tests row) |
| loom/src/commands/subagents/classify_tests.rs, classify_recovery_tests.rs, classify_progress_tests.rs | state and report of transcripts with no `SubagentHandback` block | none; `handed_back` is false for each of their fixtures (`rg -c SubagentHandback` over them finds no hit) |
| loom/src/agent_state/progress_tests.rs | `classify_last` table | none, `progress.rs` is not touched |
| loom/tests/routing_guidance_contracts.rs | `stage-sizing.md` GOOD example `Spawn ONE` line; `codex-implementers.md` needles | none; the edited paragraph and table row are outside those lines |

**Contracts**

Walk of the 8-point risk checklist: (1) untrusted input: transcript rows may be partial or foreign; unparseable rows are skipped, a torn last row is dropped; (2) paths: the recognizer reads the path the lifecycle index already proved, opens it read-only and follows nothing else; (3) volume: a 512 KiB tail bound, with a handback pushed out of the window by later activity reading as not handed back, the safe direction (the classifier reads the whole file and applies the same rule to the rows it has, so a very long resumed transcript can differ at the window edge only toward `false` on the watch side); (4) configuration: none; (5) lifecycle: the wait's per-worker outcome gains a producer for `Succeeded`, and the resume race (handback seen, later activity present) is a contract; (6) reachability: `reachable` from `outcome_from_index`, `analyze_with_evidence_at_ceiling` and `reviewer_review`; (7) external data: contract fixtures copy the rows of the real fixture `loom/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl` (rows 11 to 14), re-stamped one hour old, not a shape written from memory; (8) check-then-use and rule scope: the transcript is re-read each poll and the verdict never cached; a handed-back worker must not mask a stalled sibling, and the classifier and the watch share one rule.

Contracts (file `loom/tests/subagent_handback_wait_contracts.rs`, an integration-test target that declares the existing helpers with `#[path = "subagent_owned_wait/support.rs"] mod support;` and `support_more.rs`, driving the built CLI):

- `handback-without-stop-ends-in-success`: exists because the live bug is a CLI exit code; rejects an implementation that recognises the handback only when it is the last row, so the trailing tool result and bookkeeping rows of a real transcript defeat it.
- `handback-with-stalled-sibling-exits-6`: rejects a recogniser that marks the whole wait successful, or that suppresses the stall of a sibling.
- `handback-then-resume-is-not-terminal`: rejects treating any handback ever recorded as terminal.
  The classifier change is proven by in-crate tests and a `reachable` entry rather than a fourth contract: its observable surface is the table text of `loom subagents list`, which `render_tests.rs` already pins.

**Estimate** 55 minutes slowest chain: contract session 10, `recognizer` 15, `unit-tests` 10 (after it), the main agent's scoped runs 5, one review round with fixes 15. About 220,000 tokens of main-session context. Neither passes the limits.

### Stage: dead-hooks-removal — Delete the invisible hooks and notices and `loom context`; keep the skill-trigger hook and make it cheap and precise (Option B)

Necessity: Q2 file overlap. Every removal edits the shared registration tables (`fs/permissions/hooks/config.rs`, `codex_hooks.rs`, `constants.rs`) and the count pins that read them; the stop hook change reads the state the deleted `commit-guard.sh` also read; the ordering fix and its test sit in the same `run-all.sh` the deleted tests leave. One stage lands them so no other stage of this plan sees a half-edited table.

Order in the plan: after brittle-checks (`skills/loom-wiring-test/SKILL.md`) and minor-findings-and-check-timing (`skills/loom-code-review/SKILL.md`), and after tmux-and-hook-preflight (both edit `sandbox/config/preflight/tests_hook_registrations.rs` and `tests_hook_arguments.rs`).

Owner decision: the skills mechanism stays whole. Every skill, the `loom-skills` loader, the `loom-skill-catalog` root, `skill-trigger.sh` with `_skill_tokens.py` and `_bounded_input.py`, the keyword index (`loom/src/skills/keyword_index*`), `loom skill-index`, `loom hook project-types`, the capsule's Python interpreter wrapping, their registrations and their tests stay. Claude and Codex `UserPromptSubmit` keep their two handlers each. In place of the trigger's removal this stage applies Option B of report 5.5 (owner decision): both zero-match subprocesses are gated (bug #10), a single word never qualifies a skill by itself, the everyday English words that collide with skill triggers leave the skills' frontmatter, and the output is one line per skill that names the installed `SKILL.md` path, never "read ... in full".

README hand-over: this stage does not edit `README.md`. Twelve stages of this plan change README sentences, so one stage writes the file: `knowledge-distill` applies every README sentence this design names, checked against the merged tree. A worker brief that names a README edit records the sentence in its report instead of editing the file.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 2 item 8; 6.3 items 1-2 | `commit-guard.sh` (Stop) and `learning-validator.sh` (Stop) print to stderr and exit 0; the model never sees them | Both scripts, their constants, `LOOM_HOOKS` rows, registrations and tests are deleted. The one check `commit-guard.sh` made that nothing else enforces, a contract writer stopping with no freeze recorded or after a refused freeze, moves into `loom hook idle-stop` as a JSON `decision: block`. `HookEvent::Stop` leaves the session event table; `hooks/events.rs` and its other writers stay | contracts `contract-writer-stop-blocks-until-freeze`, `retired-registrations-leave-on-install`; `idle_stop` unit tests; deletion criteria |
| 2 item 8; 6.3 items 3-4 | `_loom_bash_output_notice` (20,000-character threshold, stderr) and `remind_memory_capture` (stderr box after every commit) | Both functions, their constants, their call sites and their two shell tests are deleted from `post-tool-use.sh` | criterion `! rg -q ... loom-hooks`; hook scripts below |
| 2 item 10; bug #10 (report line 84); 5.5 | `skill-trigger.sh` `main` runs `loom hook project-types` (up to 3 s) on every prompt, and asks `_read_discipline.sh` for its ledger path (`_ledger_path`, up to 2 s) before it knows any skill qualifies, so a prompt with nothing to suggest still pays both; and `_ledger_path` catches only `OSError` and `SubprocessError`, so a ledger path that is not valid UTF-8 raises `UnicodeDecodeError` out of `subprocess.run(text=True)`, the hook exits 1 with a traceback and the suggestion it had already ranked is lost | Owner decision Option B: the skills mechanism stays whole (every skill, the loader, the catalog root, the trigger hook, its index and commands). `main` returns before `project-types` when no keyword hit exists and before the ledger lookup when `_rank` leaves nothing; `_ledger_path` also catches `ValueError`, so a failed lookup means "no ledger" and the suggestion still prints | `loom-hooks/tests/skill-trigger-ledger-order.sh` (fails at HEAD on both counts); contract `no-zero-match-subprocess`; `skill-trigger-forward.sh` and the `hooks_skill_*` integration tests as regression |
| 5.5 (12-prompt table, 10 of 12 fired); Option B | A single everyday word that equals or prefixes a skill name (`search`, `refactor`, `caching`, `documentation`, `testing`, ...) scores 2 through `_is_name_match` and qualifies the skill alone, 1,726 keys collide with ordinary prompts, and Codex then says "read ... in full" (the 15 KB search guide for "search the codebase") | Design item 10: every single word scores 1 (a phrase scores 2), a skill qualifies on a phrase, two independent hits, or one name-matching hit plus its own repository marker; 193 everyday single-word entries leave the triggers of 52 skills; the output is one line per skill with the installed path, for Claude and Codex | contracts `single-word-alone-stays-silent`, `phrase-two-hits-or-marker-qualify`, `hint-is-one-line-with-path` |
| 2 item 11 (apply_patch post) | `codex-apply-patch.sh post` is registered under Codex `PostToolUse` and exits 0 at once | The registration is removed; an installed one is stripped on reinstall and an emptied `PostToolUse` key is dropped. The script and its `pre` mode stay untouched | contract `retired-registrations-leave-on-install` |
| cli-consolidation (`loom context` only) | `loom context record-edit` is a deprecated no-op that validates a stage id | `commands/context/**`, `Commands::Context`, `ContextCommands`, `dispatch_context` and the `"context"` entries of `main.rs` are deleted | contract `removed-commands-are-unknown`; `main.rs` unit tests |
| Retired assets on disk (new) | Install writes `LOOM_HOOKS` and never removes a script it stopped shipping, so a stale `commit-guard.sh` or `learning-validator.sh` stays in `~/.claude/hooks/loom` and `~/.codex/hooks/loom` | `RETIRED_HOOK_ASSETS` in `fs/permissions/constants.rs`; `install_loom_hooks_to` removes those exact names after writing the shipped scripts | contract `retired-hook-files-are-pruned-and-only-those` |

**Differs from the proposal**

| Source design says | HEAD shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| Counts 42 to 36 registrations, 10 to 9 guard names (the earlier design also retired `prefer-modern-tools`, `no-preexisting-failures.sh`, `read-guard.sh`) | This scope retires none of those and keeps the skills mechanism. `fs/permissions/hooks/config.rs` keeps 42 `PRE_TOOL_HOOKS` rows and 10 guard names; only `Stop` shrinks (2 to 1). Codex keeps 7 Bash handlers, 2 `apply_patch` PreToolUse handlers and 2 `UserPromptSubmit` handlers; `PostToolUse` goes away | Counts below are recomputed from HEAD | The pins name what this stage removes |
| `RETIRED_GUARD_NAMES` in `ownership.rs` | No built-in guard name is retired here. Retired entries are script paths under the hooks directory, which `ownership::is_owned` already treats as loom's by path prefix (`fs/permissions/hooks/ownership.rs` `is_owned`, prefixes of the installed directory and `~/.claude/hooks/loom/`) | `ownership.rs` is not edited. Stale Claude registrations are removed by `configure_loom_hooks_with_dir` (`hooks.rs`, `remove_owned` per event) and reported by `drift::hook_drift_for_dir` as `obsolete` until then (`drift.rs`, the `LOOM_HOOKS` basename test); stale Codex registrations by `codex_hooks::merge_hooks` | The contract drives both install paths |
| Installed script files stay inert (`install_loom_hooks_to` writes only `LOOM_HOOKS`) | Correct at HEAD (`hooks.rs:54-74`) | The prune above, limited to the two retired scripts; `skill-keywords.json` is the live keyword index and stays | A stale `commit-guard.sh` still runs for a session whose capsule was written before the upgrade |
| `LOOM_SESSION_MODEL` export and the tier-aware main-edit advisory | Not in this scope | Dropped | none needed |
| Option B: "one hit plus the skill's own `repo:<kind>` marker" qualifies | Any hit would let the lone word `stage` plus the `ci-cd` marker qualify `loom-ci-cd` again (report 4.4: 934 suggestions); `generic_keyword_alone_with_ci_cd_marker_stays_silent` and `codex_generic_word_alone_with_repo_marker_stays_silent` pin it | The one hit must be a name match (`_is_name_match`, which refuses a stopword unless it equals the name) | `docker` plus a `Dockerfile` qualifies; `stage` plus the `ci-cd` marker stays silent |
| Option B: "purge bare English verb/noun triggers across 61 skills (`10/12 → ≤1/12`)" | The real index has 1,021 single-word keys; of the 406 that are dictionary words, 193 entries in 52 skills are ordinary engineering vocabulary (table in Design 10). Phrases keep weight 2 (owner decision), so five of the 12 report prompts still fire: `exponential backoff`, `clean up` and `unused imports` are phrases, `git rebase` is two domain words, `structured logging` and `state machine` are true hits | The 193 entries leave; the phrases stay | 7 of 12 prompts go silent (2 at HEAD); the remaining five are listed under Design 10 for the owner |

**Design**

1. Registrations. `fs/permissions/hooks/config.rs::build_with`: `Stop` holds only `loom-relay-stop.sh`; `UserPromptSubmit` is unchanged (`skill-trigger.sh`, `user-prompt-context.sh`); `PRE_TOOL_HOOKS` is untouched (42 rows; the unit test `every_registered_guard_is_built_into_the_binary` keeps 10). `codex_hooks.rs::desired_hooks`: the `UserPromptSubmit` rule keeps its two handlers (`skill-trigger.sh --codex`, `user-prompt-context.sh`); the `PostToolUse` entry is deleted; `BASH_HOOKS` (7) and the two `apply_patch` PreToolUse handlers stay. In `merge_hooks`, an event whose array this merge emptied (`remove_owned` returned true and the array is empty after extending with the desired rules) has its key removed from `hooks`; a user's own empty array and a user's own rules are never touched, so a user rule beside a stale one keeps the key. A fresh install writes no `PostToolUse` key.
2. Constants. `constants.rs` drops `HOOK_COMMIT_GUARD`, `HOOK_LEARNING_VALIDATOR` and their `LOOM_HOOKS` rows, fixes the `HOOK_STAGE_TERMINAL_GUARD` doc that calls `commit-guard.sh` advisory, and gains `pub const RETIRED_HOOK_ASSETS: &[&str] = &["commit-guard.sh", "learning-validator.sh"];` with a doc comment: names loom once installed in the hooks directory and no longer ships; add a name when a script or data file leaves `LOOM_HOOKS`, and drop a name after one release in which no supported install can still hold it. `HOOK_SKILL_TRIGGER`, `HOOK_SKILL_TOKENS`, `HOOK_BOUNDED_INPUT`, `HOOK_READ_DISCIPLINE`, `HOOK_READ_LEDGER`, `HOOK_READ_GUARD` and every other constant stay.
3. Prune. `fs/permissions/hooks.rs`: `fn prune_retired_assets(hooks_dir: &Path) -> Result<()>` called at the end of `install_loom_hooks_to`. For each name in `RETIRED_HOOK_ASSETS`: `symlink_metadata`; a regular file or a symlink is removed (the link, never its target); a directory, an absent name and every other file are left; any other I/O error is returned with the path as context. The returned install count is unchanged. No name of `RETIRED_HOOK_ASSETS` may appear in `LOOM_HOOKS` (unit test).
4. Session events. `hooks/config.rs`: `HookEvent::Stop` removed from the enum, `Display`, `script_name`, `all` (7 events). The capsule's `Stop` registration now comes only from the global table (`loom-relay-stop.sh`). `hooks/events.rs`, `log_hook_event`, `read_stage_events` and every other writer of `hooks/events.jsonl` stay (`commands/stage/skip_retry_recovery.rs` reads them).
5. Idle-stop contract writer. `commands/hook/idle_stop.rs` mounts new `commands/hook/idle_stop_writer.rs` with `#[path = "idle_stop_writer.rs"] mod writer;`. `pub(crate) struct WriterStopFacts { pub frozen: bool, pub refused: bool, pub children_quiet: Option<bool>, pub host_job_live: bool, pub worked_since_last_block: bool, pub blocks_so_far: u32, pub background_tasks: u32 }` and `pub(crate) fn decide_writer(stage_id: &str, facts: &WriterStopFacts) -> Option<String>`: `None` when `frozen`, `children_quiet != Some(true)`, `host_job_live`, `!worked_since_last_block`, `blocks_so_far >= MAX_IDLE_STOP_BLOCKS`, or `background_tasks > 0`; otherwise the reason. `stage_work_session` becomes `fn stop_role(work_dir: &Path, stage_id: &str, session_id: &str) -> Option<StopRole>` with private `enum StopRole { StageWork, ContractWriter }`: the stage is `Executing` and names this session, and the session's type is `Stage` or `Knowledge` (StageWork) or `Contract` (ContractWriter). `block_line` computes the shared facts once; StageWork calls `decide` exactly as today; ContractWriter sets `frozen = !matches!(crate::verify::contracts::store::load_freeze(work_dir, stage_id), Ok(None))` (a record that exists or cannot be read counts as frozen: never block on unreadable evidence) and `refused = matches!(crate::verify::contracts::refusal::local_refusal(scratch.parent(), session_id), Ok(Some(_)))`. A writer block increments the shared `.idle-stop` marker by one under the same directory lock; background tasks are not counted for a writer (it returns `None`). `StopFacts`, `decide`, `MAX_IDLE_STOP_BLOCKS` and the frozen `idle_stop_contract_tests.rs` keep their signatures. Reason texts (two): not refused: "Stage {id} is in its contract phase, no freeze is recorded, and this session runs unattended: nobody reads a final message. Finish with `loom stage contracts freeze {id}`; it waits for its host job, and once it prints `froze the contracts` you stop. Do not commit and do not complete the stage. Something only a person can give: `loom stage block {id} \"<what is needed and why>\"`." Refused: "Stage {id} is in its contract phase and the latest `loom stage contracts freeze {id}` was refused. Fix what it named and run it again with the same flags. Do not commit and do not complete the stage. Something only a person can give: `loom stage block {id} \"<what is needed and why>\"`." `verify/contracts/refusal.rs::REFUSAL_FILE` doc names `loom hook idle-stop` instead of `commit-guard.sh`. `loom-relay-stop.sh` already forwards any idle-stop block, so no shell change is needed (`loom-hooks/loom-relay-stop.sh` lines 69-79).
6. Python wrapping: unchanged. `skill-trigger.sh` is still a Python hook, so `with_interpreters`, `python_hook_scripts`, the `python3` and `python_hooks` fields and `python3` in `HOOK_TOOLS` stay.
7. Context and CLI. Delete `commands/context/` (3 files); remove `pub mod context`, `Commands::Context`, `ContextCommands`, `dispatch_context` and their dispatch arms and imports. `main.rs`: `MACHINE_PROTOCOL_COMMANDS: [&str; 2] = ["hook", "config"]`, `UPDATE_SILENT_COMMANDS: [&str; 3] = ["hook", "complete", "run"]`, doc comments drop `context`, the unit test line `writes_a_machine_protocol(Some("context"))` becomes `assert!(!writes_a_machine_protocol(Some("context")))`. `loom skill-index`, `loom hook project-types`, the keyword index, `ProjectProfile::for_prompt`, the index rebuild in install and repair, and the capsule's Python interpreter wrapping are untouched. `wrapper.rs` doc: "`LOOM_MERGE_SESSION` — only `Merge`, which `stage-terminal-guard.sh` exempts".
8. Shell. `post-tool-use.sh`: delete `LOOM_BIGOUT_*`, `_loom_bash_output_size`, `_loom_bash_output_notice` and its call, `remind_memory_capture`, its call block and the `_git-command.sh` source if nothing else in the file uses it. `_read_ledger.sh`, `_read_discipline.sh` and every read-gate file stay. Delete the seven tests of the removed hooks and notices and their `run_test` lines; add the `run_test` line of `skill-trigger-ledger-order.sh`. `scripts/check-hook-syntax.sh` keeps its Python handling (`skill-trigger.sh` is still a Python hook) and gains a check that every `$SCRIPT_DIR/<file>` named in `loom-hooks/tests/run-all.sh` exists, so a dangling `run_test` line fails without running the whole suite.
9. Skill-trigger gating and ordering (bug #10, Option B (i)). In `loom-hooks/skill-trigger.sh` `main`: directly after `scores, matched = _score_keywords(...)` add `if not scores: return`, so `loom hook project-types` is spawned only for a prompt with at least one keyword hit; directly after `top = _rank(scores, matched, keyword_scores)` add `if not top: return`, so the ledger lookup runs only when a skill qualifies. The seen-filter, the render and the ledger record then run in today's order. `_ledger_path` catches `(OSError, ValueError, subprocess.SubprocessError)`. New test `loom-hooks/tests/skill-trigger-ledger-order.sh` copies the hook and its two helpers into a `mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"` directory beside a stub `_read_discipline.sh` whose sourcing touches a marker file and whose `_loom_ledger_file` prints a path under the temp directory, with a stub `LOOM_BIN` that touches a second marker file, a fixture skill and a keyword index with the phrase key `fixture phrase` under a temp `HOME`. Cases: a prompt with no keyword hit prints nothing and leaves neither marker (fails at HEAD: both subprocesses run); the prompt `fixture phrase` prints the suggestion, runs `project-types` and the ledger helper once each, and records the skill in the ledger; a second identical prompt prints nothing (the ledger dedupe); with the stub printing the bytes `\377\376`, the matching prompt exits 0 and still prints the suggestion (fails at HEAD: `UnicodeDecodeError`). It needs `python3` and `jq`, never the loom binary or `ps`. `loom-hooks/tests/skill-trigger-forward.sh` changes its fixture index from the single word `fixture` to the phrase `fixture phrase` and its prompt to match, because a single word no longer qualifies by itself.
10. Trigger precision and the one-line hint (Option B (ii) to (iv)). The rule lives in `loom-hooks/skill-trigger.sh` and the skills' trigger frontmatter. The index generator knows no weights and no markers, so `_skill_tokens.py`, `keyword_index.rs` and the `skill-keywords.json` format are unchanged.

- Scoring. `_score_keywords`: `weight = 2 if " " in token else 1`. A single word scores 1 whatever it matches (the name-match weight 2 is gone for single words; a phrase keeps 2). `MIN_SCORE`, `STOPWORDS`, `_is_name_match`, the repo-marker tie-breaker and the ranking order are unchanged.
- Qualification. `_rank` qualifies a skill when `keyword_scores >= MIN_SCORE` (a phrase hit, or two independent single-word hits), or when `_name_hit_with_own_marker(name, matched)` is true: the skill carries its own `repo:<kind>` entry in `matched` and a non-`repo:` matched token satisfies `_is_name_match(token, name)` (`docker` in a checkout holding a `Dockerfile`, `loom/src/skills/project/markers.rs:18-26`). A marker alone never qualifies, a marker of another skill never qualifies, and a stopword plus a marker stays silent. Update the `_rank` docstring and the module docstring.
- Output. `_render_one(skill, matched, roots)` returns `  - <skill> (matched: <up to four keywords and repo markers>) -- <installed SKILL.md path as a JSON string>` for Claude and Codex alike, or `None` when no `SKILL.md` is found; `_render` keeps the header line (pinned by `header_is_pinned_and_never_directive`) and joins the lines. Deleted: the Codex `read ... in full` and `if the task touches` forms, `_has_high_confidence_keyword_match`, `_repo_kind`, `_parse_description` and the description in the line, the catalogued flag returned by `_locate_skill_md` (it returns the path or `None`), the `Skill(skill="loom-skills", args=...)` loader line, the `All catalogued matches at once` line, the `/<skill>` slash form for core skills, and the `keyword_scores` parameter of the render functions. The path is what a session passes to the Read tool, so a catalogued skill costs one read and the loader is not involved. The hook ends well under its 381 lines.
- Purge. The 193 exact single-word entries below are deleted from the `triggers:` YAML list of the named skill (field `triggers`; a list item equal to the word, ignoring case and quotes; phrases containing the word, `trigger-keywords` and `keywords` stay; every one of these skills keeps at least nine keys). The list is settled and grounded on the real index (`loom skill-index` over a temp `HOME` holding copies of `skills/*/SKILL.md`: 1,726 keys before, 1,567 after). Criterion: plain English with no technology meaning of its own, or a topic word a prompt uses without meaning the skill. Domain words stay (`kubernetes`, `docker`, `terraform`, `rebase`, `goroutine`, `mutex`, `pod`, `latency`, `props`, `ingress`, language and tool names).

| File | `triggers` entries removed |
| --- | --- |
| `skills/loom-accessibility/SKILL.md` | focus, role |
| `skills/loom-api-design/SKILL.md` | patch, post, put, resource, rest, route |
| `skills/loom-argocd/SKILL.md` | application, declarative, rollback |
| `skills/loom-caching/SKILL.md` | caching |
| `skills/loom-ci-cd/SKILL.md` | action, artifact, deployment, pipeline, release, rollback, runner |
| `skills/loom-code-migration/SKILL.md` | modernize, rollback, upgrade |
| `skills/loom-code-review/SKILL.md` | approve, feedback, suggestion |
| `skills/loom-concurrency/SKILL.md` | channel, join, parallel, queue, select |
| `skills/loom-crossplane/SKILL.md` | claim, composition, provider |
| `skills/loom-dart/SKILL.md` | isolate, provider |
| `skills/loom-data-validation/SKILL.md` | encode, escape, schema, validate |
| `skills/loom-data-visualization/SKILL.md` | analytics, chart, dashboard, plot |
| `skills/loom-database-design/SKILL.md` | column, constraint, index, relationship, schema, table |
| `skills/loom-debugging/SKILL.md` | broken, diagnose, diagnosis, failing, investigate, regression, unexpected, why |
| `skills/loom-dependency-scan/SKILL.md` | safety |
| `skills/loom-diagramming/SKILL.md` | chart, diagram, draw, flow |
| `skills/loom-docker/SKILL.md` | cache, environment, network, orchestration, port, tag |
| `skills/loom-documentation/SKILL.md` | documentation, guide, reference, tutorial |
| `skills/loom-elixir/SKILL.md` | ex, hex, mix |
| `skills/loom-error-handling/SKILL.md` | catch, fallback, raise, recover, retry, throw, try |
| `skills/loom-event-driven/SKILL.md` | message, orchestration |
| `skills/loom-feature-flags/SKILL.md` | experiment, split |
| `skills/loom-fluxcd/SKILL.md` | flux |
| `skills/loom-frontend-design/SKILL.md` | redesign, restyle, styling |
| `skills/loom-git-workflow/SKILL.md` | branch, checkout, clone, commit, conflict, fetch, history, merge, remote, reset, revert, switch |
| `skills/loom-grafana/SKILL.md` | dashboard, panel, row, table, template, variable |
| `skills/loom-i18n/SKILL.md` | glossary, language, translate, translation |
| `skills/loom-istio/SKILL.md` | retry |
| `skills/loom-java/SKILL.md` | optional, record |
| `skills/loom-kotlin/SKILL.md` | flow |
| `skills/loom-kubernetes/SKILL.md` | deployment, secret, service |
| `skills/loom-kustomize/SKILL.md` | base, component, patch, replacement |
| `skills/loom-logging-observability/SKILL.md` | fatal, logging, metrics, trace, warn |
| `skills/loom-model-evaluation/SKILL.md` | accuracy, metrics, precision, recall |
| `skills/loom-performance-testing/SKILL.md` | bottleneck |
| `skills/loom-prometheus/SKILL.md` | alert, counter, label, summary, target |
| `skills/loom-prompt-engineering/SKILL.md` | reasoning |
| `skills/loom-python/SKILL.md` | black |
| `skills/loom-react/SKILL.md` | component, performance, render |
| `skills/loom-refactoring/SKILL.md` | dry, extract, merge, modernize, refactor, rename, reorganize, rewrite, simplify, solid, split |
| `skills/loom-rust/SKILL.md` | derive, string |
| `skills/loom-scala/SKILL.md` | extension, given, implicit |
| `skills/loom-search/SKILL.md` | filtering, query, search |
| `skills/loom-security-scan/SKILL.md` | safety |
| `skills/loom-serialization/SKILL.md` | schema |
| `skills/loom-sql-optimization/SKILL.md` | analyze, explain, index, statistics |
| `skills/loom-technical-writing/SKILL.md` | clarity, concise, documentation, guide, tone, tutorial, voice |
| `skills/loom-terraform/SKILL.md` | apply, cloud, destroy, import, module, provider, resource, variable |
| `skills/loom-testing/SKILL.md` | coverage, expect, fake, regression, spec, testing |
| `skills/loom-threat-model/SKILL.md` | mitigation, stride |
| `skills/loom-webhooks/SKILL.md` | retry |
| `skills/loom-wiring-test/SKILL.md` | wiring |

Measured with a scorer that mirrors the new rule on that index (a throwaway script in the scratchpad, not committed): of the 12 ordinary prompts of report 5.5, 7 print nothing (2 at HEAD): the five single-word prompts (search, refactor, caching, documentation, testing), the off-by-one prompt and the rename prompt. Five still name a skill: `exponential backoff` (loom-webhooks), `clean up` and `unused imports` (loom-refactoring, loom-dead-code-check), `structured logging` (loom-logging-observability), `state machine` (loom-diagramming) and `git` plus `rebase` (loom-git-workflow); the first two are phrases the owner kept at weight 2 and are listed under the stage's open points. Each purged word alone, and each group of purged words of one skill together (`refactor rename extract`, `commit branch merge`, `search query filtering`), qualifies nothing after the purge and does at HEAD for the groups. Pinned tests this breaks by design are in the table below, all owned by `pin-convergence-integration` except `skill-trigger-forward.sh` (shell-hooks).

Doctrine sentences made false and their owner:

| File | Sentence | New text |
| --- | --- | --- |
| `README.md` "Deterministic guardrails" | "`commit-guard.sh` warns when a session ends with uncommitted work or a stage still `Executing`; `loom-relay-stop.sh` blocks an unattended stop of an `Executing` stage session that has nothing pending ..." | handed to `knowledge-distill`: the `commit-guard.sh` clause is deleted; `loom-relay-stop.sh` "blocks an unattended stop of an `Executing` stage session, and of a contract writer that has not frozen its contracts, that has nothing pending (...), up to three times and once per tool call, and tells it to finish, dispute or block (a contract writer: to freeze or block)" |
| `README.md` command list | `loom context record-edit --stage <id> --path <path> ...  # Deprecated compatibility no-op` | handed to `knowledge-distill`: line deleted |
| `README.md` Codex section | "Codex's native `PostToolUse:apply_patch` hook records every patched path into the stage overlay, and its `UserPromptSubmit` hook uses the same retrieval entry point as Claude." | handed to `knowledge-distill`: "Codex's native `PreToolUse:apply_patch` hook checks every patched path against the file guards, and its `UserPromptSubmit` hooks use the same retrieval entry point and skill suggestions as Claude." |
| `CLAUDE.md.template` Rule 7 "the prompt-submit hook names matches and their invocation" | stays true (the trigger hook stays) | unchanged; the template is not edited |
| `CLAUDE.md.template` Rule 4 heading "(HOOK-ENFORCED)" | stays true: `commit-filter`, `stage-terminal-guard.sh` and the idle-stop block are hooks | unchanged |
| `loom-hooks/stage-terminal-guard.sh` comments | name `commit-guard.sh` (lines 6, 20) | name `loom-relay-stop.sh`, and `LOOM_MERGE_SESSION` readers (shell-hooks row) |
| `loom/src/orchestrator/terminal/launch/wrapper.rs` doc | "`LOOM_MERGE_SESSION` — only `Merge`, which `commit-guard.sh` lets exit" | "which `stage-terminal-guard.sh` exempts" (context-removal row) |
| `loom/src/fs/permissions/settings.rs` module doc | lists `commit-guard.sh` as an example global hook | `loom-relay-stop.sh` (registry-core) |
| `loom-hooks/_common.sh` line 58 | comment naming `commit-guard.sh` | rewritten without the name (shell-hooks) |
| `README.md` | no sentence describes the skill-trigger output form (`loom skill-index` line 860 and the Codex `UserPromptSubmit` sentence above stay true) | none; the Codex sentence edit above is the only README change |
| `doc/loom/knowledge/architecture/hook-system.md`, `architecture/skill-catalog.md` | describe the combined `loom-skills` line, the loader hint, the Codex "in full" form and the weight of a single-word name match | `stale-knowledge:` memory notes (MEMORY line); `knowledge-distill` rewrites them from the merged tree |
| `skills/loom-*/SKILL.md` frontmatter | the 193 purged entries | edited by `trigger-purge-1` to `trigger-purge-4`; the skill bodies, descriptions and `trigger-keywords`/`keywords` fields stay |

No skill, agent, command, `plan-plugin`, `codex`, `web` or `AGENTS.md.template` file names a removed hook or command (searched for `commit-guard`, `learning-validator`, `loom context`, `apply_patch ... post`). `loom-hooks/user-prompt-context.sh` line 24 names `skill-trigger.sh`, which stays: no edit. `loom-hooks/tests/post-tool-use-*-record.sh` still stub a `loom context record-edit` call and assert it is never made; they stay valid. `loom-hooks/credential-guard.sh` names `learning-validator.sh` in a comment; `credential-guard-reads` rewords it so it is true before and after this stage.

INVARIANTS: a retired script's installed registration is removed by script ownership on both the Claude and Codex install paths, and the user's own handlers, rules and events (including an empty array they wrote) survive; install removes only the exact names in `RETIRED_HOOK_ASSETS`, never a name of `LOOM_HOOKS`, never a directory, and a symlink only as a link; idle-stop blocks a contract writer only while no freeze record exists, never when the record cannot be read, at most `MAX_IDLE_STOP_BLOCKS` times under the same marker as a stage session and once per heartbeat; a stage session's idle-stop behaviour is byte-for-byte what it is at HEAD; no hook under `loom-hooks/` asks a session to record memory after a commit; `skill-trigger.sh` qualifies a skill only on a phrase hit, two independent single-word hits, or one name-matching hit beside that skill's own repository marker (a single word alone and a marker alone never qualify, a marker of another skill never counts), spawns `loom hook project-types` only after a keyword hit and the ledger lookup only after a skill qualifies, prints one line per qualifying skill naming its installed `SKILL.md` path and never the words "in full", a loader call or a combined-args line, and never exits non-zero or drops its suggestion because the ledger lookup failed; the trigger purge removes only exact single-word entries from the `triggers` list of the 52 named skills and never a phrase, a domain word or another field.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| registry-core | Tables, constants, prune, `HookEvent::Stop`, deletion of the two scripts | `codex terra` (every decision settled; mechanical edits) | loom/src/fs/permissions/hooks/config.rs, loom/src/fs/permissions/hooks.rs, loom/src/fs/permissions/codex_hooks.rs, loom/src/fs/permissions/constants.rs, loom/src/fs/permissions/settings.rs, loom/src/hooks/config.rs, loom/src/hooks/mod.rs, loom-hooks/commit-guard.sh, loom-hooks/learning-validator.sh | `RETIRED_HOOK_ASSETS`; final table shapes of Design 1 | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/registry-core.md |
| idle-stop-writer | `decide_writer`, `stop_role`, refusal doc | `codex sol` (one concern, 4 files, pinned signatures and texts; its unit tests are fixture-backed, so Codex only compiles them) | loom/src/commands/hook/idle_stop.rs, loom/src/commands/hook/idle_stop_writer.rs, loom/src/commands/hook/idle_stop_tests.rs, loom/src/verify/contracts/refusal.rs | frozen contract loom/tests/idle_stop_writer_contracts.rs | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/idle-stop-writer.md |
| context-removal | `loom context`, its CLI types and dispatch, `main.rs`, the `wrapper.rs` doc | `codex terra` (deletions the brief settles; the compiler finds the orphans) | loom/src/commands/context/mod.rs, loom/src/commands/context/record_edit.rs, loom/src/commands/context/tests_record_edit.rs, loom/src/commands/mod.rs, loom/src/cli/types.rs, loom/src/cli/types_ops.rs, loom/src/cli/dispatch.rs, loom/src/main.rs, loom/src/orchestrator/terminal/launch/wrapper.rs | none | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/context-removal.md |
| shell-hooks | `post-tool-use.sh` deletions, the skill-trigger gating, ordering, scoring and one-line output (Design 9 and 10) with their two shell tests, deleted shell tests, `run-all.sh`, syntax check, comment fixes | `loom-software-engineer` (sonnet: the proof is running the hook scripts under Bash 3.2 rules and iterating, which Codex cannot do) | loom-hooks/post-tool-use.sh, loom-hooks/skill-trigger.sh, loom-hooks/\_common.sh, loom-hooks/stage-terminal-guard.sh, loom-hooks/tests/run-all.sh, loom-hooks/tests/worktree-guards-inherited-env.sh, loom-hooks/tests/skill-trigger-ledger-order.sh, loom-hooks/tests/skill-trigger-forward.sh, loom-hooks/tests/commit-guard-contract-session.sh, loom-hooks/tests/commit-guard-memory-reminder.sh, loom-hooks/tests/commit-guard-nested-worktree.sh, loom-hooks/tests/commit-guard-sigpipe-many-dirty-files.sh, loom-hooks/tests/learning-validator-stage-journal.sh, loom-hooks/tests/post-tool-use-large-output-notice.sh, loom-hooks/tests/post-tool-use-commit-reminder-tokenized.sh, scripts/check-hook-syntax.sh | frozen contract loom/tests/skill_trigger_precision_contracts.rs (read-only; it needs the compiled library and the purged skills, so the main agent runs it after phase 1) | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/shell-hooks.md |
| trigger-purge-1 | Delete 49 everyday single-word entries from the `triggers` list of 13 skills (table in Design 10, one quarter of the 193) | `codex terra` (a settled list of exact line deletions; the brief carries its table and a verification script recipe) | skills/loom-accessibility/SKILL.md, skills/loom-api-design/SKILL.md, skills/loom-argocd/SKILL.md, skills/loom-caching/SKILL.md, skills/loom-ci-cd/SKILL.md, skills/loom-code-migration/SKILL.md, skills/loom-code-review/SKILL.md, skills/loom-concurrency/SKILL.md, skills/loom-crossplane/SKILL.md, skills/loom-dart/SKILL.md, skills/loom-data-validation/SKILL.md, skills/loom-data-visualization/SKILL.md, skills/loom-database-design/SKILL.md | none | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/trigger-purge-1.md |
| trigger-purge-2 | Delete 59 everyday single-word entries from the `triggers` list of 13 skills (table in Design 10, one quarter of the 193) | `codex terra` (a settled list of exact line deletions; the brief carries its table and a verification script recipe) | skills/loom-debugging/SKILL.md, skills/loom-dependency-scan/SKILL.md, skills/loom-diagramming/SKILL.md, skills/loom-docker/SKILL.md, skills/loom-documentation/SKILL.md, skills/loom-elixir/SKILL.md, skills/loom-error-handling/SKILL.md, skills/loom-event-driven/SKILL.md, skills/loom-feature-flags/SKILL.md, skills/loom-fluxcd/SKILL.md, skills/loom-frontend-design/SKILL.md, skills/loom-git-workflow/SKILL.md, skills/loom-grafana/SKILL.md | none | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/trigger-purge-2.md |
| trigger-purge-3 | Delete 35 everyday single-word entries from the `triggers` list of 13 skills (table in Design 10, one quarter of the 193) | `codex terra` (a settled list of exact line deletions; the brief carries its table and a verification script recipe) | skills/loom-i18n/SKILL.md, skills/loom-istio/SKILL.md, skills/loom-java/SKILL.md, skills/loom-kotlin/SKILL.md, skills/loom-kubernetes/SKILL.md, skills/loom-kustomize/SKILL.md, skills/loom-logging-observability/SKILL.md, skills/loom-model-evaluation/SKILL.md, skills/loom-performance-testing/SKILL.md, skills/loom-prometheus/SKILL.md, skills/loom-prompt-engineering/SKILL.md, skills/loom-python/SKILL.md, skills/loom-react/SKILL.md | none | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/trigger-purge-3.md |
| trigger-purge-4 | Delete 50 everyday single-word entries from the `triggers` list of 13 skills (table in Design 10, one quarter of the 193) | `codex terra` (a settled list of exact line deletions; the brief carries its table and a verification script recipe) | skills/loom-refactoring/SKILL.md, skills/loom-rust/SKILL.md, skills/loom-scala/SKILL.md, skills/loom-search/SKILL.md, skills/loom-security-scan/SKILL.md, skills/loom-serialization/SKILL.md, skills/loom-sql-optimization/SKILL.md, skills/loom-technical-writing/SKILL.md, skills/loom-terraform/SKILL.md, skills/loom-testing/SKILL.md, skills/loom-threat-model/SKILL.md, skills/loom-webhooks/SKILL.md, skills/loom-wiring-test/SKILL.md | none | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/trigger-purge-4.md |
| pin-convergence | Pinned-test edits and convergence of the unit-test counts against the frozen contracts | `loom-software-engineer` (sonnet: counts and fixtures converge only by running the scoped unit tests; also fixes whatever the Codex rows left red in its files; starts after the phase 1 rows return) | loom/src/fs/permissions/hooks/registration_tests.rs, loom/src/fs/permissions/codex_hooks_tests.rs, loom/src/fs/permissions/tests/hooks_tests.rs, loom/src/fs/permissions/tests/settings_tests.rs, loom/src/fs/permissions/tests/install_tests.rs, loom/src/fs/permissions/drift/tests.rs, loom/src/hooks/tests.rs, loom/src/fs/append_contract_tests.rs, loom/src/orchestrator/signals/tests_commit_timing.rs, loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs, loom/src/sandbox/config/preflight/tests_hook_registrations.rs, loom/src/sandbox/config/preflight/tests_hook_arguments.rs, loom/src/assets/tests.rs | the frozen contract files of this stage | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/pin-convergence.md |
| pin-convergence-integration | Integration-test edits, the skill-trigger output pins, deletion of the retired integration file, convergence of HOME-isolated installs | `loom-software-engineer` (integration tests that install into isolated HOME directories and run the hook converge only by running them; starts after the phase 1 rows return, in parallel with pin-convergence) | loom/tests/integration/mod.rs, loom/tests/integration/home_isolation.rs, loom/tests/integration/hooks_commit_guard.rs, loom/tests/integration/hooks_skill_trigger.rs, loom/tests/integration/hooks_skill_trigger_codex.rs, loom/tests/integration/hooks_skill_trigger_evidence.rs, loom/tests/integration/hooks_skill_trigger_fixture.rs, loom/tests/integration/hooks_skill_project.rs, loom/tests/phantom_merge/support.rs | the frozen contract files of this stage | doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/pin-convergence-integration.md |

Order: phase 1 runs registry-core, idle-stop-writer, context-removal and trigger-purge-1 to trigger-purge-4 (seven codex units) beside shell-hooks. The main agent compiles and runs the scoped tests between phases, then starts pin-convergence and pin-convergence-integration in parallel; both depend on the final constants and enum and own disjoint files. Expected transient reds in phase 1 are test-only (a pin that still counts `Stop` rows, an integration test importing a deleted constant) and clear in phase 2. After phase 1 the main agent first runs the throwaway check of each trigger-purge unit (its brief), then `cargo test --manifest-path loom/Cargo.toml --test skill_trigger_precision_contracts` (it needs the compiled library, which the Codex rows leave red mid-phase, and the purged skills) while phase 2 runs; a failure goes to a fresh `loom-software-engineer` that owns `loom-hooks/skill-trigger.sh` or, for a word the purge missed, to a fresh Codex terra job on the skill file named by the failing prompt. `pin-convergence-integration` reads the same hook, so it starts after shell-hooks and the four trigger-purge units have returned. Contracts are written first by the contract session; `loom/tests/dead_hooks_install_contracts.rs`, `loom/tests/idle_stop_writer_contracts.rs`, `loom/tests/removed_commands_contracts.rs` and `loom/tests/skill_trigger_precision_contracts.rs` are theirs.

**Planned edits of pinned tests**

| Test | Pins | Edit |
| --- | --- | --- |
| `fs/permissions/hooks/config.rs` `every_registered_guard_is_built_into_the_binary` | 10 guard names | unchanged (no guard leaves) |
| `fs/permissions/tests/hooks_tests.rs` `test_hooks_config_structure` | `pre_tool.len() == 42`, positional prefix, `read-guard.sh` | unchanged |
| same file `assert_lifecycle_hooks` | `stop.len() == 2`, `stop[0]` `commit-guard.sh`; `prompt.len() == 2`, `prompt[0]` `skill-trigger.sh` | `stop.len() == 1`, `assert_hook(&stop[0], "*", "loom-relay-stop.sh")`; the prompt assertions unchanged |
| same file `test_hook_event_surface_has_eight_events` | `HookEvent::all().len() == 8` | rename `..._has_seven_events`, 7 |
| same file `merge_polluted_user_prompt_submit_hooks` and the two tests that read it | stale `skill-trigger.sh` collapsed to one beside `user-prompt-context.sh` | unchanged |
| `fs/permissions/codex_hooks_tests.rs` `install_writes_assets_and_codex_native_config` | `PostToolUse[0].matcher == "^apply_patch$"` | `config["hooks"].get("PostToolUse")` is `None`; `UserPromptSubmit` unchanged |
| same file `codex_prompt_registers_skill_detection_with_native_rendering`, `expected_bash_handlers`, `reinstall_replaces_loom_rules_and_preserves_user_hooks` (`pre.len() == 3`), `a_repeat_install_keeps_the_user_hook_once...` (`pre.len() == 3`), `the_script_registrations_of_the_ported_guards_are_replaced` (`pre.len() == 2`) | skill detection, Bash handlers 7, PreToolUse rule counts | unchanged |
| same file | none for a stale registration | new tests: a root holding the owned `^apply_patch$` `post` rule loses the `PostToolUse` key; a root also holding `/opt/team/after.sh` under `PostToolUse` keeps the key with that one rule |
| `fs/permissions/hooks/registration_tests.rs` `a_hooks_dir_with_shell_metacharacters_registers_one_runnable_word_once` | `Stop[0]` basename `commit-guard.sh`, runs the script it wrote | the script written and expected is `loom-relay-stop.sh`; the other `commit-guard.sh` strings in this file are sample owned paths (ownership is by path prefix) and stay; new test: `commit-guard.sh` and `learning-validator.sh` under `Stop` are removed by `configure_loom_hooks_with_dir` while a foreign handler and `skill-trigger.sh` under `UserPromptSubmit` stay |
| `fs/permissions/tests/settings_tests.rs` | "one entry per Stop script" `stop_hooks.len() == 2` | 1, comment names `loom-relay-stop.sh` only |
| `fs/permissions/tests/install_tests.rs` `test_install_loom_hooks_creates_hook_files` | installed `commit-guard.sh` equals `HOOK_COMMIT_GUARD` and holds checklist strings | the sample is `loom-relay-stop.sh` / `HOOK_LOOM_RELAY_STOP` with strings it holds (`_relay_kinds.sh`, `hook idle-stop`); the `_common.sh`, `_containment.sh`, `_stage_lookup.sh` rows stay |
| `fs/permissions/drift/tests.rs` `hook_drift_does_not_flag_worktree_session_hooks` | a pushed `Stop` `learning-validator.sh` is not obsolete | the push is deleted; a new test registers `<dir>/commit-guard.sh` and expects exactly one `obsolete` entry; `a_changed_guard_binary_path_is_reported_as_drift` keeps `missing.len() == 11` |
| `hooks/tests.rs` | `HookEvent::Stop` (lines 45, 83, 87, 142, 159); script list string with `learning-validator.sh` (line 32) | `HookEvent::SessionEnd`; the list without `learning-validator.sh` |
| `fs/append_contract_tests.rs` line 44 | `HookEvent::Stop` | `HookEvent::SessionEnd` |
| `orchestrator/signals/tests_commit_timing.rs` | `COMMIT_GUARD_HOOK` surface (`include_str!` of the deleted script) | constant and `surfaces.push(("commit-guard.sh", ..))` removed |
| `orchestrator/terminal/launch/tests_capsule_contents.rs` | `("Stop", "learning-validator.sh")` row (line 239) | row removed; `python_hooks` fields stay. `a_stage_capsule_registers_every_session_event_under_bin_bash` iterates `HookEvent::all()` and follows |
| `sandbox/config/preflight/tests_hook_registrations.rs` `a_loom_hook_registration_resolving_inside_the_repository_is_refused`, `tests_hook_arguments.rs` `a_quoted_literal_path_with_pattern_characters_is_a_path` | a script named `commit-guard.sh`, which `hook_commands::is_loom_script` knows through `LOOM_HOOKS` | `loom-relay-stop.sh` (still in `LOOM_HOOKS`); no other edit. `tmux-and-hook-preflight` also edits these two files; this stage runs after it |
| `commands/repair/tests_local_keys.rs`, `sandbox/config/preflight/tests.rs` (`session hook registration(s)`) | `HookEvent::all().len()` | none: derived |
| `commands/repair/tests_actions.rs`, `settings/tests.rs`, `settings/tests/hook_detection.rs` | `~/.claude/hooks/loom/commit-guard.sh` as a sample owned path | none: ownership is by prefix |
| `assets/tests.rs` `hooks_and_managed_documents_have_expected_form` | `hooks.PostToolUse.is_array()` | `PostToolUse` is absent; the `skill-keywords.json` assertion stays |
| `assets/tests/hooks.rs`, `skills/keyword_index/tests.rs`, `skills/project/tests.rs`, `skills/index_tests.rs` (`every_repo_skill_frontmatter_parses`), `commands/repair/tests.rs`, the capsule interpreter tests, `binary_spawn_guard.rs`, `loom-hooks/tests/bounded-stdin.py` | the skills mechanism and the frontmatter parser | none: they run as regression (the purge leaves every `triggers` list non-empty) |
| `loom-hooks/tests/skill-trigger-forward.sh` | fixture index `{"fixture":["loom-fixture"]}`, prompt `fixture`, both agents | index `{"fixture phrase":["loom-fixture"]}`, prompt `fixture phrase` (a single word scores 1 and no longer qualifies); the `contains("SKILL MATCH:") and contains("SKILL.md")` assertion holds (shell-hooks) |
| `loom/tests/integration/hooks_skill_trigger_fixture.rs` `write_skill_index` and `write_fixture_skills` | single-word keys only (`react`, `typescript`, `docker`, `golang`, `refactor`, `alpha0`..`alpha9`) | adds second independent keys `"jsx": ["loom-react"]`, `"dockerfile": ["loom-docker"]`, `"beta{i}": ["loom-alpha{i}"]` for `i` in 0..10; `refactor` stays (no test uses it alone any more); `FakeHome::add_index_entry` and `index_real_skill` unchanged |
| `hooks_skill_trigger.rs` `every_qualifying_skill_is_listed` | prompt `build a react form in typescript and ship it in docker`; order typescript, docker, react; a combined line with `args="loom-typescript loom-docker loom-react"` | prompt `build a react jsx form in typescript and ship it in docker dockerfile`; each of the three skills has one line `  - loom-<name> (matched: ...) -- "<home>/.claude/loom-skill-catalog/loom-<name>/SKILL.md"`; order docker, react, typescript (equal score and match count, then name); no `All catalogued matches` line and no `loom-skills` text; test renamed `every_qualifying_skill_is_one_line_with_its_path` |
| same file `ranking_is_deterministic_across_hash_seeds` | the three-skill prompt above | the new prompt; the assertion (same output for four hash seeds) is unchanged |
| same file `loader_line_dropped_when_domain_skills_qualify` | `skills for react` and `list the skills` print loader lines (`/loom-skills`) | one test `no_loader_line_in_any_output`: the prompt `the skill and the skills` qualifies `loom-skills` by two hits and prints one line naming `.claude/skills/loom-skills/SKILL.md` and no `args=`; the prompt `skills for react` prints nothing (one hit each) |
| same file `single_catalogued_match_has_no_combined_line` | prompt `docker` | prompt `docker dockerfile`; the line names `loom-skill-catalog/loom-docker/SKILL.md`, no react or typescript, no combined line; renamed `single_match_is_one_line_with_path` |
| same file `core_skill_is_never_in_combined_args` | prompt `plan a writer app for react in typescript`; core line `/loom-plan-writer` plus a combined line without it | prompt `plan a writer app for react jsx in typescript`; the core line names `.claude/skills/loom-plan-writer/SKILL.md` (not the catalog path), the react and typescript lines name their catalog paths, no combined line; renamed `core_and_catalogued_skills_name_their_installed_path` |
| same file `cap_limits_flood` | prompt `alpha0 ... alpha9`, five lines, a combined line with five names | prompt `alpha0 beta0 alpha1 beta1 ... alpha9 beta9`; exactly five `  -` lines and no combined line |
| `hooks_skill_trigger_codex.rs` `codex_keeps_prefix_only_refactor_match_conditional` | prompt `refactor` qualifies `loom-refactoring` conditionally ("if the task touches this") | renamed `codex_single_word_alone_stays_silent`: `refactor` in the Go checkout prints nothing |
| same file `codex_exact_skill_name_reads_in_full` | prompt `golang` prints `SKILL.md" in full` | renamed `codex_exact_name_beside_its_own_marker_names_the_path`: `golang` in the Go checkout qualifies through the name hit and the `repo:golang` marker, and the `loom-golang` line holds the catalog `SKILL.md` path and neither `in full` nor `if the task touches` |
| same file `codex_keeps_generic_keyword_collisions_conditional` | `context pointer` line contains `if the task touches golang`, no `in full` | the `loom-golang` line holds the path and neither `in full` nor `if the task touches`; renamed `codex_generic_collisions_print_a_plain_path_line` |
| same file `codex_generic_word_alone_with_repo_marker_stays_silent`, `codex_ignores_requests_without_keywords` | `context` plus a Go marker, `make changes` | none |
| `hooks_skill_trigger_evidence.rs` `header_is_pinned_and_never_directive`, `repeated_prompt_in_same_session_is_silent_second_time` | prompt `docker` | prompt `docker dockerfile`; the pinned header text is unchanged |
| same file `agent_message_prompt_is_silent`, `generic_keyword_alone_with_ci_cd_marker_stays_silent`, `phrase_trigger_still_qualifies_a_now_stopword_word`, `bare_stopword_matching_a_skill_name_prefix_stays_silent`, `stopwords_match_between_shell_and_rust_index` | stopword, phrase and marker rules | none: they run as regression and must pass unchanged |
| same file `go_generic_words_do_not_qualify_golang_on_a_rust_prompt`, `every_removed_go_word_does_not_qualify_golang_on_a_rust_prompt` | the real `loom-golang` triggers, a Go prompt that must qualify | run as regression; if `iterate over a go map inside a goroutine` stops qualifying under the new scoring, the second prompt gains one more real `loom-golang` keyword (read the real triggers, do not edit the skill) |
| `hooks_skill_project.rs` `codex_rendering_says_read_in_full_only_for_keyword_matches` | react line `in full`, typescript line `if the task touches typescript` | renamed `codex_rendering_names_the_path_for_every_match`: both lines hold their `SKILL.md` path and neither `in full` nor `if the task touches` |
| same file `at_most_five_suggestions_are_rendered` | `alpha0`..`alpha4` single words plus `react typescript`, five lines | the index gains `beta{i}` keys and the prompt `alpha0 beta0 ... alpha4 beta4 react typescript`; exactly five lines |
| same file `a_keyword_hit_plus_detection_qualifies_and_marks_the_repo_context`, `frontend_paths_and_nested_cwd_do_not_suggest_backend_skills`, `codex_prefers_project_native_skill_over_the_catalog_copy`, `codex_uses_its_own_catalog_without_a_claude_installation` | `react` plus its own marker, `frontend`, `rust` alone | none expected (`react` name hit plus the `repo:react` marker; `react` plus `frontend` for typescript); if `rust` alone goes silent because discovery does not mark `loom-rust` at the repository root, the fixture index gains `"cargo": ["loom-rust"]` and the prompt becomes `rust cargo` |
| `hooks_skill_trigger_reach.rs`, `hooks_skill_trigger.rs` module wiring | the real index and the tokenizer | none: `every_real_index_key_is_reachable_by_the_tokenizer` runs as regression on the purged skills (more than 100 keys remain) |
| `commands/hook/idle_stop_tests.rs` `only_stage_work_and_knowledge_session_records_can_block` | `Contract` does not block | the table row for `Contract` is `true`; the module doc and the fixtures add a contract-writer fixture (scratch directory named for the session, mode 0700) |
| `commands/hook/idle_stop_contract_tests.rs` | `StopFacts`, `decide` | none: frozen |
| `main.rs` `hook_entry_points_are_exempt_from_terminal_recovery` | `writes_a_machine_protocol(Some("context"))` | the `context` line asserts false |
| `loom/tests/integration/home_isolation.rs` | installed `commit-guard.sh` under both homes, strings `LOOM WORKTREE COMPLETION CHECKLIST`, `loom_current_worktree`, `loom_find_stage_file`, `loom_stage_status` | `loom-relay-stop.sh` in both; assertions on `/_relay_kinds.sh` and `hook idle-stop`; the `_common.sh`, `_containment.sh`, `_stage_lookup.sh` assertions stay |
| `loom/tests/phantom_merge/support.rs` | `assert_hooks_installed_under` and its doc name `commit-guard.sh` | `loom-relay-stop.sh` |
| `loom/tests/integration/mod.rs` | `pub mod hooks_commit_guard;` | line deleted with the file |
| `loom-hooks/tests/run-all.sh` | `run_test` lines of the seven deleted shell tests | lines deleted; one line added for `skill-trigger-ledger-order.sh` |
| `loom-hooks/tests/worktree-guards-inherited-env.sh` | `commit-guard.sh` cases (two `run commit-guard.sh` calls and their asserts, header comment) | removed; the worktree-file-guard and worktree-isolation cases stay |
| `loom-hooks/tests/post-tool-use-main-edit-advisory.sh` and the other `post-tool-use-*.sh` | the advisory and heartbeat | none; they run as regression |
| `loom/tests/hook_payload_guard_contracts.rs` | `ADVISORY_HOOKS` (`prefer-modern-tools`, `no-preexisting-failures.sh`) | none: neither is retired |
| `orchestrator/signals/tests_guidance_manifest.rs`, `tests_size.rs` | Rule 4 heading, template ceiling | none: the template is not edited |

**Contracts**

Risk walk: 1 untrusted input: the prune takes names from a constant, never from the directory listing, and the hooks directory holds files a user may add (`retired-hook-files-are-pruned-and-only-those`); 2 paths and symlinks: a retired name that is a symlink is unlinked as a link, a directory of that name is left alone (same contract); 3 volume: none; 4 configuration propagation: the new behaviour reads no setting; the registration change is read by the install functions the contracts call; 5 lifecycle: install twice leaves the same bytes (the Codex contract installs twice) and the idle-stop writer block is counted against the shared marker (`contract-writer-stop-blocks-until-freeze`); 6 reachability: registrations are what the operator's settings and `hooks.json` carry, and the writer branch is reached through the built binary `loom hook idle-stop`, not through `decide_writer` (`reachable`); 7 external data: none; 8 rule scope: one ownership rule for two settings formats, and a writer rule that must leave stage sessions unchanged (`contract-writer-stop-blocks-until-freeze` asserts a stage session still gets the stage reason); the qualification rule covers every single word at once, and the purge is checked by prompts that group the purged words of one skill, so a missed word is a failing prompt. For the trigger rule: volume is one prompt against 1,567 keys, with two fewer subprocesses on a non-matching prompt; configuration propagation is the installed `skill-trigger.sh` and the installed index of both agents (the contract installs `HOOK_SKILL_TRIGGER` and builds the real index for `.claude` and `.codex`); reachability is the real index built from `skills/` run through the hook, never a hand-written index; external data is the repository marker, read through the built `loom hook project-types`.

- `retired-registrations-leave-on-install` (`loom/tests/dead_hooks_install_contracts.rs`) exists because a deleted script's registration otherwise stays in every operator's settings and `hooks.json` and runs on every Stop. It drives `install_codex_hooks_to` and `ensure_loom_permissions_to` with temp roots.
- `retired-hook-files-are-pruned-and-only-those` (same file) exists because install never removed a file it stopped shipping, and a naive prune that clears the directory deletes the user's own files and the live keyword index.
- `contract-writer-stop-blocks-until-freeze` (`loom/tests/idle_stop_writer_contracts.rs`) exists because the contract writer's stop check was a stderr note and the stage-session branch of `loom hook idle-stop` ignores `Contract` sessions.
- `removed-commands-are-unknown` (`loom/tests/removed_commands_contracts.rs`) exists because a removal that leaves `loom context` parsing keeps the code alive; the controls prove `knowledge context`, `loom skill-index` and `loom hook project-types` still parse.
- `single-word-alone-stays-silent` (`loom/tests/skill_trigger_precision_contracts.rs`) exists because 10 of 12 ordinary prompts fired a skill (report 5.5). It builds the real index from `skills/` with `loom::skills::keyword_index::execute_in_agent_dir` (skipped with a printed reason only when `python3` is absent), installs `HOOK_SKILL_TRIGGER`, `HOOK_SKILL_TOKENS` and `HOOK_BOUNDED_INPUT`, and runs the hook in an empty checkout with `LOOM_BIN` set to `CARGO_BIN_EXE_loom`. Each of the 12 words `search`, `testing`, `documentation`, `caching`, `logging`, `refactor`, `diagram`, `draw`, `retry`, `conflict`, `wiring`, `flux` alone as a prompt names no skill; so does each of these groups of purged words of one skill: `search query filtering`, `refactor rename extract`, `logging trace warn`, `documentation guide tutorial`, `draw diagram flow`, `commit branch merge`, `testing expect coverage`; and so do the lone domain names `kubernetes` and `docker` (checkout without a `Dockerfile`). With `--codex` none prints a line. Rejects: a hook that keeps weight 2 for single-word name matches (`search`, `testing`, `kubernetes` fire), a purge that missed a word (its group prompt reaches two hits), and a rule that lets a domain name solo-qualify.
- `phrase-two-hits-or-marker-qualify` (same file) exists because the cheapest way to pass the contract above is to drop phrases, or every marker, altogether. Same harness; each prompt names the expected skill on exactly one line holding the installed `SKILL.md` path: `add structured logging when a worker exits unexpectedly` (loom-logging-observability, phrase `structured logging`), `draw a sequence diagram of the state machine` (loom-diagramming: phrases `state machine` and `sequence diagram`, no single everyday word is left to count), `git rebase conflict` (loom-git-workflow: `git` and `rebase`, two independent hits; `conflict` is purged), `configure kubernetes pod disruption budgets` (loom-kubernetes: `kubernetes` and `pod`), and `docker` in a checkout holding a `Dockerfile` (loom-docker: one name hit plus its own marker, `loom/src/skills/project/markers.rs` kind `docker`, files `Dockerfile` and the compose files). Controls that stay silent: `kubernetes` in the same `Dockerfile` checkout (a marker of another skill is no evidence) and `stage` in a checkout holding `.github/workflows` (marker `ci-cd`; a stopword plus its own marker). Rejects: a rule that also drops phrases (the first two prompts go silent), one that drops the marker rule (the docker prompt goes silent), and one that lets any marker qualify a skill other than its own (the `kubernetes` control fires).
- `no-zero-match-subprocess` (same file) exists because `loom hook project-types` ran on every prompt (report 5.5, `L358`) and the ledger helper ran before any skill qualified. The hook is installed beside a stub `_read_discipline.sh` that touches a marker file when sourced and whose `_loom_ledger_file` prints a path inside the temp directory, with a `LOOM_BIN` stand-in script that appends its arguments to a call file and prints `{}`. A prompt with no keyword hit (`fix the off-by-one bug in line range slicing`) leaves no call file and no ledger marker; the prompt `kubernetes` (one keyword hit, nothing qualifies) leaves one `hook project-types` call and no ledger marker; `configure kubernetes pod disruption budgets` leaves one call and the ledger marker. Rejects: `project-types` spawned on every prompt, and a ledger lookup before a skill qualifies. The shell test `skill-trigger-ledger-order.sh` observes the ledger helper the same way and stays as the fast check.
- `hint-is-one-line-with-path` (same file) exists because the Codex "read ... in full" form and the loader lines were what the model saw. For the qualifying prompts above, in Claude and `--codex` mode, the output has exactly one `  -` line per skill, each holding `<root>/loom-skill-catalog/<skill>/SKILL.md` of its own agent root (`.claude` or `.codex`), and the whole output contains none of `in full`, `loom-skills`, `All catalogued matches`, `Skill(skill=` and `if the task touches`. Rejects: the Codex `read ... in full` form surviving, the loader or combined line, and a Codex run that points into the Claude tree.

**Estimate**

Slowest chain: phase 1 about 38 minutes (shell-hooks: the deletions and the ordering test about 18, the gating, scoring, output rewrite and the two shell tests about 20; the three larger Codex rows take about 20 each in parallel, each of the four trigger-purge units about 8 with its verification script), the main agent's compile between phases about 5 (the precision contract runs while phase 2 runs), pin-convergence-integration about 25 (eight test edits across five files, each converged by running the hook), then one review round and fixes about 20: about 88 minutes. Expected context: main session about 290,000 tokens (four Codex rows and a long test-pin table), shell-hooks under 200,000, pin-convergence-integration under 170,000, every other worker under 150,000. Not split: the gating, the ordering fix, the scoring and the output edit one file, and one file has one writer. If the first measured chain passes 90 minutes, the main agent moves the `post-tool-use.sh` deletions, the seven shell-test deletions, `run-all.sh`, `check-hook-syntax.sh` and the comment fixes (files disjoint from `skill-trigger.sh` and its two tests) to a fresh `loom-software-developer`; steps 1, 4, 5, 6 and 7 of the `shell-hooks` brief are that row's brief.

### Stage: host-git-routing — Host-side git pinned to the main repository's records

Necessity: Q2 file overlap and Q4 context: the stage owns `loom/src/git/runner*` and `loom/src/git/worktree/{routing,pinned*}.rs`, which every host-side git caller goes through, and it edits the two `user_git` calls' shared file `loom/src/commands/stage/commit.rs` after `commit-path-and-target-guard` (Q1). It also needs `dead-hooks-removal` merged first (Q1): the source-scan guard (design 3, check c) fails while `loom-hooks/commit-guard.sh` still runs a bare `git status --porcelain` (lines 35 and 52), and that item deletes the hook.

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| 9.3 item 3, bullet 4; addendum section 2 row "Draft 9.2 #1" | Host-side git callers only partly pinned: 41 `WorktreeGit::discovered` sites (39 outside tests) read the repository from a path a session can write; 176 production `run_git*` call lines; raw `Command::new("git")` in `worktree/checks.rs` and `commands/knowledge/annotate.rs`; `NO_HOOKS_ARGS` leaves other program keys | One rule (`host_route`) classifies the directory by the filesystem alone: a stage worktree is pinned to its registered administrative directory, the operator checkout is pinned in place to its captured identity, anything else is no loom checkout. Runner defaults neutralise every program key that has an override. A source-scan guard fails on a new unrouted call | contracts `host-git-ignores-planted-git-dir`, `host-git-refuses-planted-commondir`, `repository-creating-git-is-not-pinned`; `routing_tests.rs`; `host_git_guard_tests.rs` |
| Addendum section 2, the nine unpinned callers | `commands/hook/reviewer_brief_changes.rs:55`, `git/merge/control_paths.rs:44,85,125`, `orchestrator/core/inbox_drain/commit.rs:151`, `inbox_drain/check.rs:175`, `host_verify/child.rs:342`, `host_verify/digest.rs:46,51,56`, `handoff/completion/content.rs:14`, `fs/plan_lifecycle/commit.rs:37,255` | Every one passes the repository root, the main checkout or a stage worktree to `discovered`; none is edited, the fix is in `discovered` and the runner (table below) | `routing_tests.rs` caller-shape rows; `reachable` from `committed_content`, `render_for_stage`, `tree_digest_in` |
| Addendum section 2, "disable `filter.*.clean`, `smudge`, `textconv`" | Configured content filters and text converters run on content a session wrote | `--no-ext-diff --no-textconv` on `diff`, `log`, `show`; filters stay pinned away from session-writable configuration (see "Differs") | `routing_tests.rs` textconv and filter cases |

Caller coverage, re-verified at HEAD with `rg -n 'WorktreeGit::discovered'` (the other 30 sites pass a repository root or a worktree and take the same routes; the callers the source did not list, such as `plan/inputs.rs:322`, `plan_server/root.rs:22`, `acceptance_runner.rs:227`, `orchestrator/monitor/parked.rs:234`, `git/stage_commit.rs:384`, need no edit either):

| Caller (file:line) | Directory it passes | Route |
| --- | --- | --- |
| `commands/hook/reviewer_brief_changes.rs:55` | the stage's worktree, `R/.worktrees/<id>` | `Worktree`: `pinned(R, A)`; a rewritten `.git` file in it is ignored |
| `git/merge/control_paths.rs:44,85,125`, `inbox_drain/commit.rs:151`, `inbox_drain/check.rs:175`, `fs/plan_lifecycle/commit.rs:37,255` | the repository root | `Main`: in-place pin |
| `host_verify/child.rs:342` | the main checkout (knowledge stage, `worktree_root` `None`) | `Main` |
| `host_verify/digest.rs:46,51,56` | `checkout` or `repo_root` | `Worktree` or `Main` |
| `handoff/completion/content.rs:14` | `repo_root` (knowledge arm) | `Main` |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| Move hook-side git into a `loom hook` subcommand | At HEAD the only bare `git` at a command position in `loom-hooks/*.sh` (not `tests/`) is `commit-guard.sh:35,52` and the two git-side hooks `git-reference-transaction-hook.sh` (lines 20, 42, 43, 74) and `git-pre-commit-hook.sh:32`. `commit-guard.sh` is deleted by `dead-hooks-removal`; `commit-path-and-target-guard` deletes `knowledge_only` (the `merge-base` and `diff` at lines 42-43), leaving the reference-transaction hook with `git rev-parse` only. `stage-terminal-guard.sh` and `_common.sh` run no git (`_common.sh:58` is a comment) | Keeps both git-side hooks in shell; the guard test pins that no other shell hook invokes git and does not depend on what those two run | A git-side hook runs inside the git process that invoked it; porting it to `loom` would make every operator `git commit` without `loom` on `PATH` fail |
| Pin every host-side call, `fast_forward.rs` included | `fast_forward.rs` avoids `pinned_main`: the private git directory hides the operator's `index.lock` and an `includeIf "gitdir:"` | An in-place pin for the operator checkout: `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` from the captured identity, the real directory, refusing a `commondir` file in a non-linked main git directory and the links `refuse_planted_links` already refuses | A planted `R/.git/commondir` or replaced `R/.git` no longer redirects host git; the deliberate property is kept |
| Close single-file bwrap deny detachment | No deny can be re-established inside a running namespace | Neutralises the program keys a rewritten `R/.git/config` could set for loom's git; the rest is residual 2 | The exploitable effect for loom's host process (config-driven execution) is closed |
| Disable `filter.*.clean`, `smudge`, `textconv` by enumerating drivers and overriding each | An empty `clean`/`smudge` is no filter, but filters run where content crosses between work tree and index, exactly the host checks (`diff --quiet HEAD`, tree digests, `fast_forward.rs`); with drivers neutralised a project tracking files through `git-lfs` or `git-crypt` reads as modified on every completion check. Commands that never convert (`rev-parse`, `rev-list`, `cat-file`, `write-tree`, `commit-tree`, `update-ref`, `merge-base`) have nothing to neutralise | Pinning keeps session-writable configuration out; `textconv` and `ext-diff` are neutralised by option, where no equality check depends on them | A session cannot define a driver; it can only select an operator-configured one (residual 1) |

**Design**

Interfaces pinned between the rows (every row's brief repeats them; rows compile only together, see Workers):

- `loom/src/git/worktree/routing.rs` (new): `pub(crate) enum HostRoute { Worktree { repo_root: PathBuf, top: PathBuf }, Main { repo_root: PathBuf }, Unmanaged }` and `pub(crate) fn host_route(dir: &Path) -> Result<HostRoute>`, filesystem only, no git. Canonicalize `dir`; walk ancestors nearest first; an ancestor `A` whose parent is named `.worktrees` and whose grandparent `R` holds the captured identity (`main_identity::main_identity_exists(R/.loom/work)`) is `Worktree { R, A }`; else an ancestor holding a `.git` entry (`symlink_metadata`, no follow) is `Main { A }` when `A/.loom/work` holds the identity, else `Unmanaged`; no such ancestor is `Unmanaged`. Re-exported from `git/worktree/mod.rs` as `pub(crate) use routing::{host_route, HostRoute}`.
- `WorktreeGit` (`git/worktree/pinned.rs`) gains `cwd: PathBuf` (the caller's directory; git runs there) beside `work_tree` (the checkout top the pin names), a stored routing error returned by every run method, and an in-place mode. `pub fn discovered(dir: &Path) -> Self` keeps its signature and routes: `Worktree` -> `pinned(R, A)` with `cwd = dir`, `Main` -> `pinned_main_in_place(R)` with `cwd = dir`, `Unmanaged` -> today's discovery. `pub(crate) fn pinned_main_in_place(repo_root: &Path) -> Result<Self>`: identity from `main_identity::identity_for`; per command `verify_pin`, `refuse_planted_links(common, &COMMON_WRITTEN_THROUGH)`, `refuse_ref_path_links`, and a refusal naming `commondir` when `git_dir == common_dir` and `<git_dir>/commondir` exists; env `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` from the identity; no scratch directory. `git_dir_path()` returns the real administrative directory in pinned and in-place modes and `None` when discovered (its existing callers `git/changes.rs:137`, `git/stage_commit/checks.rs:162`, `git/merge/in_progress.rs:186`, `verify/criteria/confine_git.rs:95` already read it from a pinned git; the in-place mode gives the operator checkout the same answer instead of `None`, which their `None` arms recompute with `rev-parse`). The in-place code lives in `git/worktree/pinned_in_place.rs`, declared from `pinned.rs` like `pinned_settings.rs`; `pinned.rs` (369 lines) may grow by at most 25 lines.
- New `WorktreeGit` entry points the runner uses: `pub(crate) fn run_with_env_within(&self, args: &[&str], env: &[(&str, &OsStr)], timeout: Duration) -> Result<Output>` (inherits the process environment like `run_git_with_env_within`; the pin variables win over `env`); the existing `run_in_env_within` (cleared environment); `run_stream`; `pub(crate) fn with_spawn_env<T>(&self, args: &[&str], run: impl FnOnce(&[&str], &[(OsString, OsString)]) -> Result<T>) -> Result<T>` (the pinned argv with identity arguments and the pin environment, scratch directory kept for the closure and published after it; empty environment and unchanged argv when discovered); `pub(crate) fn spawn_held(&self, args: &[&str]) -> Result<HeldSpawn>` with `pub(crate) struct HeldSpawn { pub(crate) argv: Vec<String>, pub(crate) env: Vec<(OsString, OsString)> }` holding the private git directory until dropped, read-only commands only (`cat-file`), publishing nothing. `WorktreeGit` is the only owner of routed spawning.
- `git/runner.rs` and `git/runner/stream.rs`: the spawning core becomes `pub(in crate::git) fn run_git_unrouted_with_env_within(repo_root: &Path, args: &[&str], env: &[(&str, &OsStr)], timeout: Duration) -> Result<Output>`, `pub(in crate::git) fn run_git_unrouted_in_env_within(repo_root: &Path, args: &[&str], env: &[(OsString, OsString)], timeout: Duration) -> Result<Output>`, `pub(in crate::git) fn run_git_unrouted_stream_with_env<T: Send + 'static>(args: &[&str], root: &Path, env: &[(&str, &OsStr)], consume: impl FnOnce(Box<dyn Read + Send>) -> Result<T> + Send + 'static) -> Result<T>`, and `fn git_timeout` becomes `pub(in crate::git)`. Only `git/runner*` and `git/worktree/{pinned,pinned_settings,config_worktree}.rs` call them. `run_git`, `run_git_checked`, `run_git_checked_bytes`, `run_git_bool`, `run_git_with_env`, `run_git_with_env_within`, `run_git_in_env_within`, `run_git_pinned`, `run_git_pinned_within`, `run_git_pinned_checked`, `run_git_stream_with_env`, `CatFileBatch::start` keep their signatures and route through `WorktreeGit::discovered(repo_root)`. A command with no subcommand (`--version`) or with subcommand `clone` or `init` is never routed: with `GIT_DIR` exported git writes the new repository into the pinned one (`stage_cache/base_checkout.rs` runs `clone --shared` from a scratch directory that can sit under the checkout). `run_git_pinned*` (stdin file, repository-selection variables dropped) uses `with_spawn_env`; `CatFileBatch` keeps its `HeldSpawn` for its lifetime (callers `plan_server/live/versions/git/recovery.rs:23`, `git/merge/index_conflict.rs:148`).
- `git/runner/defaults.rs` (new, `mod defaults;` declared in `runner.rs`): `pub(super) const NO_PROGRAM_ARGS: [&str; 10]` = `-c credential.helper= -c protocol.allow=never -c protocol.file.allow=always -c log.showSignature=false -c core.pager=cat`; `pub(super) fn harden_env(command: &mut Command)` sets `GIT_EDITOR=true`, `GIT_SEQUENCE_EDITOR=true`, `GIT_TERMINAL_PROMPT=0`, `GIT_PAGER=cat`; `pub(super) fn without_external_diff<'a>(args: &[&'a str]) -> Vec<&'a str>` splices `--no-ext-diff --no-textconv` right after the subcommand of `diff`, `log`, `show`, before any `--`. `global_args` places `NO_PROGRAM_ARGS` after the existing three groups; `harden` calls `harden_env` before the caller's env. Key inventory: `core.hooksPath`, `core.fsmonitor` (existing); `diff.external`, `diff.<d>.command|textconv` (splice); `credential.helper`, `core.sshCommand`, `ssh.variant`, `core.gitProxy`, `core.askPass`, `remote.<r>.url` with `ext::`, `remote.<r>.uploadpack|receivepack`, `core.alternateRefsCommand` (no network git runs: `protocol.allow=never` with the local-path `file` protocol re-allowed for `stage_cache` clones); `gpg.program`, `gpg.<fmt>.program` (reached only by `git/signing.rs` `commit-tree -S`, which runs only when `commit.gpgsign` is true; `log.showSignature=false`); `core.pager`, `pager.<cmd>`, `core.editor`, `sequence.editor` (overrides plus env); `uploadpack.packObjectsHook` (git reads it from protected configuration only); `include.path`, `includeIf` (the pin removes session-writable files); `filter.<d>.clean|smudge|process`, `merge.<d>.driver` (pinning, residual 1).
- `git/user_git.rs`: `pub(crate) fn user_git(root: &Path) -> Result<Command>`: in-place pin variables when `host_route(root)` is `Main`; `Worktree` and `Unmanaged` stay discovered (the only `Worktree` caller is `commands/stage/commit.rs` `run_hooks`, the session's own CLI in its sandbox); hooks stay on. Callers: the three `user_git(cwd)` calls in `run_hooks` (`commands/stage/commit.rs` lines 136, 148, 154: `pre_commit`, `commit_msg`, `stripspace`) gain `?` and nothing else; `plan_server/run/commit.rs:103,138,180`; `plan_server/trace/settle_commit.rs:234`. The comment above `try_fast_forward` in `git/merge/fast_forward.rs` is rewritten: the runner pins the main checkout in place.
- Companions: `git/worktree/checks.rs` `check_git_available` runs `git --version` through `run_git` with `std::env::temp_dir()`; `check_worktree_support` parses X.Y from the same output and bails with the existing message below 2.15 (at HEAD it runs `git worktree list`, which fails in a temp directory that is no repository once routed through the runner's cwd). `commands/knowledge/annotate.rs` uses `run_git(["rev-parse", "--verify", "--end-of-options", "<rev>^{commit}"], project_root)`, messages unchanged. `git/worktree/pinned_settings.rs` (lines 75, 83) and `git/worktree/config_worktree.rs` (line 255, which exports its own `GIT_DIR`) switch to the unrouted core.
- Guard `git/runner/host_git_guard_tests.rs`: (a) `Command::new("git")` (whitespace stripped, needle built from parts) in production text of `loom/src/**/*.rs` only in `git/runner.rs` ("the runner's spawning core") and `git/user_git.rs` ("the operator's own git with hooks, pinned in place by host*route"); production text drops files named `tests.rs`, ending `_tests.rs`, starting `tests*`, and the lines from the first `#[cfg(test)]`that opens an inline`mod name {`to the end of the file (the rule of`loom/tests/test_git_guard_contracts.rs` `src_path_is_test`and`inline_test_module_start`, copied: an integration test file cannot be imported); (b) `run_git_unrouted`only in`git/runner.rs`, `git/runner/stream.rs`, `git/worktree/pinned.rs`, `git/worktree/pinned_in_place.rs`, `git/worktree/pinned_settings.rs`, `git/worktree/config_worktree.rs`("builds or verifies the pin itself, so routing would recurse"); (c) in`loom-hooks/\*.sh`(not`tests/`), after dropping comment lines and quoted segments, a `git`word at a command position followed by an option or subcommand appears only in`git-reference-transaction-hook.sh`and`git-pre-commit-hook.sh`("git-side hook: runs inside the git process that invoked it");`\_worktree_policy.sh`'s `== git ]]` must not match (own test).

INVARIANTS: no host-side git run in a loom-managed checkout reads a git directory, ref store or configuration file named by anything a session can write; every `WorktreeGit::discovered` call classifies its directory by the filesystem alone and a classification error fails the call; a command that creates a repository is never run under an exported `GIT_DIR`; the unrouted core is reachable only from the pin-building files, so routing cannot recurse.

Residuals this stage cannot close (carried as MEMORY decisions, each with its revisit condition): (1) filter, merge and diff drivers the operator configured globally fire on content a session wrote, selected by a `.gitattributes` the session adds or changes; no landing gate in this plan holds `.gitattributes` (the merge gate's named paths are not changed here), so a stage can land one; revisit when a merge gate holds attribute files. (2) The Linux single-file deny detaches when host git renames `config`, `packed-refs`, `HEAD`, `index`, so a session can then write them until it ends; the pin reads configuration from the captured directories at each command, the ref and object stores are not quarantined (revisit with a directory-level deny of `refs` and `objects`). (3) The operator's own git in a tampered checkout. Signing is conditional (`git/signing.rs` signs only when `commit.gpgsign` is true); nothing here treats a commit as authentic because it is signed.

Doctrine and README: searched `README.md`, `skills`, `agents`, `codex`, `plan-plugin`, `commands`, `CLAUDE.md.template`, `AGENTS.md.template`, `.github` for `WorktreeGit`, `run_git`, `host-side git`, `user_git`: no sentence this stage makes false (the README target-guard paragraph describes hooks, not the runner). Knowledge files go through `stale-knowledge:` notes (MEMORY).

**Workers**

Rows 1-6 are Codex units over disjoint files that start together; they compile only together (each row's cross-row symbols are pinned above), so a compile error naming only a sibling's pinned symbol is expected until all six return. The ownership of every Codex-written file passes to `converge` when the six return; `converge` edits them only to make a failing test or contract pass.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| pin-routing | `host_route`, route-aware `discovered`, in-place pin, `with_spawn_env`, `spawn_held` | `codex astra`, algorithmically hard (`--effort xhigh`): security boundary where a wrong design passes casual tests; three file-sized changes (`mod.rs` is a one-line re-export) | loom/src/git/worktree/mod.rs, loom/src/git/worktree/routing.rs, loom/src/git/worktree/pinned.rs, loom/src/git/worktree/pinned_in_place.rs | interfaces above; runner symbols are pinned and written by `runner-routing` and `runner-stream` | doc/plans/briefs/loom-priority-fixes/host-git-routing/pin-routing.md |
| runner-routing | Unrouted core, routed public entries, pinned-stdin | `codex astra`, algorithmically hard: recursion between the routed entries and the pin-building files; two files | loom/src/git/runner.rs, loom/src/git/runner/pinned.rs | interfaces above; `WorktreeGit` entry points are written by `pin-routing`; `runner-stream` writes `run_git_unrouted_stream_with_env` | doc/plans/briefs/loom-priority-fixes/host-git-routing/runner-routing.md |
| runner-stream | Stream entry, `CatFileBatch` `HeldSpawn` lifetime | `codex astra`, algorithmically hard: a long-lived process must retire before its private directory; two files | loom/src/git/runner/stream.rs, loom/src/git/runner/cat_file.rs | interfaces above; `runner-routing` writes the unrouted core and `never_routed`, `pin-routing` writes `WorktreeGit` | doc/plans/briefs/loom-priority-fixes/host-git-routing/runner-stream.md |
| runner-defaults | Program-key overrides, environment, diff splice | `codex astra`, algorithmically hard: a missed key or a splice before `--` is invisible to tests; two files | loom/src/git/runner/defaults.rs, loom/src/git/runner/global_option_tests.rs | `runner-routing` calls the three functions | doc/plans/briefs/loom-priority-fixes/host-git-routing/runner-defaults.md |
| user-git-callers | `user_git` returns `Result`, in-place variables, its callers, fast-forward comment | `codex sol`: five small well-specified edits with a pinned signature | loom/src/git/user_git.rs, loom/src/git/merge/fast_forward.rs, loom/src/commands/stage/commit.rs, loom/src/plan_server/run/commit.rs, loom/src/plan_server/trace/settle_commit.rs | `commands/stage/commit.rs` is shared with `commit-path-and-target-guard`, merged first: edit only the three `user_git(cwd)` calls | doc/plans/briefs/loom-priority-fixes/host-git-routing/user-git-callers.md |
| unrouted-callers | Raw git callers moved to the runner, pin-building callers to the unrouted core, source-scanning guard | `codex terra`: every edit and every allowlist settled in the brief | loom/src/git/worktree/checks.rs, loom/src/commands/knowledge/annotate.rs, loom/src/git/worktree/pinned_settings.rs, loom/src/git/worktree/config_worktree.rs, loom/src/git/runner/host_git_guard_tests.rs | `runner-routing` declares `#[cfg(test)] mod host_git_guard_tests;` in `git/runner.rs` | doc/plans/briefs/loom-priority-fixes/host-git-routing/unrouted-callers.md |
| converge | Fixture-backed tests, contracts, fixes to the Codex code | `loom-software-engineer` (sonnet, effort high): fixture-backed test convergence; Codex runs no fixture tests; starts after rows 1-6 return | loom/src/git/worktree/routing_tests.rs, loom/src/git/worktree/pinned_tests.rs, loom/src/git/user_git_tests.rs, loom/tests/host_git_routing_contracts.rs | owns every file of rows 1-6 after they return, editing them only to make a failing test or contract pass; adds `#[cfg(test)] mod routing_tests;` to `git/worktree/mod.rs` | doc/plans/briefs/loom-priority-fixes/host-git-routing/converge.md |

`converge` writes `routing_tests.rs` and `user_git_tests.rs` itself; `loom/tests/host_git_routing_contracts.rs` is written by the contract session before the stage and is frozen (the converge row never edits it).

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| loom/src/git/runner/global_option_tests.rs | global argv prefix | expected prefix includes `NO_PROGRAM_ARGS` (row `runner-defaults`) |
| loom/src/git/user_git_tests.rs | `user_git` returns a `Command` (lines 27, 104) | calls unwrap the `Result`; new case: the `Main` route sets the in-place variables (`converge`) |
| loom/src/git/user_git.rs (inline test at line 308) | `user_git(Path::new("/"))` | `.unwrap()` or the `?` form (`user-git-callers`) |
| loom/src/git/worktree/pinned_tests.rs, base/operations tests that call `discovered` on a repository with a captured identity | `discovered` returns an unpinned git | a repository holding the identity is now pinned; the test either drops the identity or expects the pinned answer (`converge`) |
| loom/tests/test_git_guard_contracts.rs | fixture-sweep guard that classifies `git/user_git_tests.rs` as test code (line 193) | unchanged; the new guard copies its test-file rule |

**Contracts** (risk walk): 1 untrusted input: a rewritten worktree `.git` file and a planted `R/.git/commondir` (two contracts). 2 paths and symlinks: both of them. 3 volume: none, no list or loop grows. 4 configuration: runner defaults asserted against a config that sets each key (unit tests in `routing_tests.rs`). 5 concurrency: none added. 6 reachability: `reachable` entries `host_route` from `committed_content`, `render_for_stage`, `tree_digest_in`. 7 external data: `git` stdout on fixtures from real repositories in the routing tests. 8 check-then-use and rule scope: `host-git-refuses-planted-commondir` applies the rule to the main checkout, the sibling case of the worktree rule `host-git-ignores-planted-git-dir`; `repository-creating-git-is-not-pinned` pins the carve-out so a router that exports `GIT_DIR` for `clone` is caught.

**Estimate** — slowest chain: the six Codex units in parallel (astra units at most about 18 minutes each: three file-sized changes at about 6 minutes, inside the 1500 s unit limit), then `converge` (about 35 minutes), then review: about 65 minutes; expected context about 250,000 tokens in the Claude rows. Under both limits.

Use parallel subagents and skills to maximize performance.

### Stage: small-live-bugs — Cached passes keep test names, skill files are readable in a worktree, /pressure states the gate policy

Necessity: Q2 file overlap. The three fixes are unrelated to each other and to every other stage of this plan, and each touches files no other stage of the plan owns, but each is too small to carry a stage's worktree, session and gate alone. Q1, Q3 and Q4 do not apply: nothing merges before them, they need no checkpoint, and the whole stage is about 250,000 tokens. They share one stage only so the three disjoint territories run in parallel under one gate. The stage runs after `outer-wall-closures` (through `dead-hooks-removal` already, and by a direct edge), so the skill-file exemption of `worktree-file-guard.sh` is relaxed only once the outer walls stand.

Order in the plan: after dead-hooks-removal, which also edits loom-hooks/tests/run-all.sh (this stage adds one run_test line; that stage deletes the lines of retired tests).

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| Section 2 item 15 (addendum new bug #15) | `verify/impact_tests/runs.rs::judge_cached` returns `Run::Passed { passed: None }` for a certified pass-cache hit because `CachedRun` keeps only `tests_executed`, so `Selection::vouched` (`report.rs`) matches no file and kept-pass vouching is lost for every witness test served from cache | The cached record keeps the passed test names the run's adapter read; `CachedRun.passed` carries them; `judge_cached` returns them. Language-agnostic: the names come from whichever adapter recognised the command | contracts `cached-pass-vouches-the-same-files-as-a-fresh-run`, `cache-record-keeps-names-within-the-size-cap`, `a-record-written-before-the-names-is-not-a-hit`; `reachable` `passed_names` |
| Section 2 item 14 (bug #14, report line 88 area; addendum 3.2) | `worktree-file-guard.sh` exempts only `<root>/<skill>/SKILL.md`, so every `<skill>/references/*.md` read from a stage worktree exits 2 | The existing hook admits Read, Glob and Grep of a uid-owned, single-link, regular, non-symlink file anywhere under an installed skill's directory | contract `skill-reference-exemption-admits-only-plain-files`; `loom-hooks/tests/worktree-file-guard-skill-files.sh` |
| Section 2 item 3 (bug #3, report line 77) | `commands/pressure.md` item 4 and `codex/skills/pressure/SKILL.md` item 4 ask "Does every code stage run the repo's FULL canonical gate verbatim rather than a scoped subset?", which contradicts `validation_suite.rs::warn_full_suite_outside_integration_verify` (a standard stage that runs the whole suite draws a warning, a failure under `--strict`) and `skills/loom-plan-writer/SKILL.md` section 6 | Item 4 of both copies states the live policy | contract `pressure-checklist-states-the-gate-policy`; acceptance criterion 7 |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves the finding |
| --- | --- | --- | --- |
| Bug #3: exempt single-standard-stage plans that omit integration-verify in `validation_suite.rs:254-279` (Decision 3) | `warn_full_suite_outside_integration_verify` returns early only for an integration-verify stage; it warns on every other stage that runs a full suite, with no single-stage exemption at HEAD. That Rust change belongs to no stage of this plan | Text only: item 4 says standard stages run scoped tests and the one unfiltered run belongs to integration-verify. No sentence mentions an exemption the code does not have | The two prompts and the validator agree at HEAD; adding the exemption later changes one sentence in both copies, which the contract's equality check keeps in step |
| Bug #14: widen the exemption to `<skill>/**` (and, in the big plan's design, to `~/.codex/skills`, with the `loom-skill-catalog` root retired) | The hook at HEAD exempts `$HOME/.claude/loom-skill-catalog/<name>/` and `$HOME/.claude/skills/<name>/`; the catalog root still exists and the Codex client has its own guard | Both existing roots stay; the exemption widens from `SKILL.md` to any file under `<root>/<name>/`; no new root | The finding is `references/**` unreadable; the catalog stays, so widening the exemption inside it is this stage's change and no skill stage is a precondition |
| Bug #15 (big plan N5): cap the names at 4,096 | `cache.rs::store_pass` returns `Ok(false)` and stores nothing when the serialized record passes `MAX_CACHE_RECORD_BYTES` (32 KiB); 4,096 names of 40 bytes are about 160 KiB, so a count cap would drop the whole cache entry instead of the names | The cap is a byte budget on the names (12 KiB); past it the names are `None` and the pass still stores | The record always fits, and a suite too large to name its tests stays unvouched exactly as before |

**Design**

Names threaded through the cache record (bug #15), all in `loom/src/verify/`:

- `criteria/cache_contract.rs`: `AssertionVerdict` gains `pub(super) passed_tests: Option<Vec<String>>` with a `///` line "Tests the run passed, as the adapter read them; `None` when it names none or the list passes [`MAX_PASSED_NAMES_BYTES`]"; `verdict()` sets it `None`; `CACHE_RECORD_VERSION` goes from 5 to 6 (a v5 record cannot tell "adapter named none" from "written before names", so it must stop matching; no migration code); new `pub(super) const MAX_PASSED_NAMES_BYTES: usize = 12 * 1024` and `pub(super) fn bounded_names(names: Vec<String>) -> Option<Vec<String>>`, which sums `name.len() + 12` per name (quotes, comma, newline, pretty-print indent) and returns `None` past the budget. `verdict_with_tests` keeps its signature.
- `criteria/zero_tests.rs`: new `pub(super) fn passed_names(command: &str, cwd: &Path, result: &CriterionResult) -> Option<Vec<String>>` beside `tests_executed`: `registry::recognize(command, cwd)`, the same `RunOutput`, `adapter.passed_tests(&output)`, then `bounded_names`. Pattern to copy: `recognized_summary`. Not to copy: `tests_executed`'s `and_then` on a summary; `passed_names` does not parse a summary.
- `criteria/criterion_eval.rs::evaluate`: under the same `contract.guards_zero_tests() && !result.timed_out` condition, read `passed_names` and set `verdict.passed_tests` after `verdict_with_tests` (a field assignment; no signature change, so `zero_test_tests.rs` is untouched).
- `criteria/result.rs`: `CriterionResult.cached_passed_tests: Option<Vec<String>>` (`None` in `new`); `cached_verdict` gains the parameter `passed_tests: Option<Vec<String>>` between `tests_executed` and `duration` and sets the field.
- `criteria/runner.rs::cached_outcome`: passes `record.verdict.passed_tests`.
- `criteria/probe.rs`: `CachedRun` gains `pub(in crate::verify) passed: Option<Vec<String>>`, filled from `run.cached_passed_tests.clone()`.
- `impact_tests/runs.rs::judge_cached`: the `(Some(_), Some(0))` arm returns `passed: cached.passed.clone()`; the `(None, Some(0))` arm stays `passed: None`. The file is 380 lines and gains only the derived scaffold `mod` line.
- Literal constructions of `CachedRun` gain `passed: None`: `impact_tests/runs_tests.rs` (two sites), `impact_tests_tests.rs` (one), `contracts/completion_tests.rs` (one). `contracts/completion.rs::judge_cached` reads only `tests_executed` and is untouched.

Skill files readable in a worktree (bug #14), `loom-hooks/worktree-file-guard.sh`:

- `is_skill_md_path` is replaced by `allow_skill_file <resolved-path>`; the `case "$TOOL_NAME" in Read | Glob | Grep)` call site is kept (Write, Edit, MultiEdit and NotebookEdit never reach it). For each root `$HOME/.claude/loom-skill-catalog` and `$HOME/.claude/skills`: canonicalise the root with `canonical_existing`; require `owned_by_uid` on the canonical root; require the path to match `"$canon_root"/*/*`; take `name=${rest%%/*}` and `sub=${rest#*/}`; skip an empty, `.` or `..` name; return success when `owned_plain_file "$canon_root/$name" "$sub"` does. `owned_plain_file` (already in the hook, used by `allow_tool_results`) is the whole ownership rule: the skill directory and every component below it are uid-owned and not symlinks, no component is empty, `.` or `..`, intermediate components are directories, the target is a regular file with link count 1. A directory target fails `-f`, so Glob and Grep reach files only; a directory-wide Glob of a skill stays blocked (the exemption is for reading a named file).
- The path tested is `RESOLVED_PATH`, the canonical form, after the existing leaf-symlink block at the top (a symlink leaf never reaches the exemption). A symlinked directory component resolves outside the skill directory and no longer matches; one that resolves inside it is a plain path by then.
- Portable: only `[[ ]]` string tests, `-L`, `-f`, `-d`, `owned_by_uid`'s `stat -c ... || stat -f ...`, and `ls -ldn` (already in `owned_plain_file`). No new external command; Bash 3.2 safe (the hook already runs there).
- Behaviour changes beyond the finding, both intended: `SKILL.md` is now also owner-checked (it was not), and `<root>/a/b/SKILL.md` is now readable (it was blocked as a multi-component name; it is a file under skill `a`).
- Header comment of the exemption rewritten to the new rule. `_read_discipline.sh::_loom_is_skill_md_path` keeps its looser glob: it gates a warning, not a block.

`/pressure` text (bug #3): item 4's last sentence in both files becomes exactly:

```text
Does each standard stage run scoped tests of the files it owns, with the one unfiltered full-suite run left to the integration-verify stage? A standard stage that runs the whole suite pays for it in every fix round, and `loom plan verify` warns on it.
```

Everything else in both files stays byte for byte.

INVARIANTS: the skill-file exemption admits a target only when the canonical path lies under `<root>/<name>/` for one of the two roots, every component from the skill directory down is a real uid-owned entry (no symlink, no `.` or `..`), the target is a regular file with one link, and only Read, Glob and Grep reach it; a Write, Edit, symlink leaf, directory, foreign-owned file, sibling root or other HOME stays blocked. A cached pass vouches for exactly the names the original run's adapter read, never invented, and a record with names always fits the store cap so the entry is not lost.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| cache-names | cached passes keep passed test names (bug #15) | codex sol (about 5 file-sized changes over pinned names; the proof is compile plus module tests the main agent runs) | loom/src/verify/criteria/cache_contract.rs, loom/src/verify/criteria/zero_tests.rs, loom/src/verify/criteria/criterion_eval.rs, loom/src/verify/criteria/result.rs, loom/src/verify/criteria/probe.rs, loom/src/verify/criteria/runner.rs, loom/src/verify/impact_tests/runs.rs, loom/src/verify/impact_tests/runs_tests.rs, loom/src/verify/impact_tests_tests.rs, loom/src/verify/contracts/completion_tests.rs, loom/src/verify/criteria/tests/cache_contract_tests.rs | field and function names above | doc/plans/briefs/loom-priority-fixes/small-live-bugs/cache-names.md |
| skill-files | skill file exemption in the existing hook (bug #14) | loom-software-engineer (a shell hook whose proof is running and iterating its test scripts, which Codex cannot do) | loom-hooks/worktree-file-guard.sh, loom-hooks/tests/worktree-file-guard-skill-files.sh, loom-hooks/tests/worktree-file-guard-scratchpad.sh, loom-hooks/tests/run-all.sh | the `allow_skill_file` rule above | doc/plans/briefs/loom-priority-fixes/small-live-bugs/skill-files.md |
| pressure-text | item 4 of both `/pressure` copies (bug #3) | codex terra (two literal replacements; the brief quotes the sentence) | commands/pressure.md, codex/skills/pressure/SKILL.md | the pinned sentence | doc/plans/briefs/loom-priority-fixes/small-live-bugs/pressure-text.md |

The contract files (`loom/src/verify/impact_tests/runs_contract_tests.rs`, `loom/src/verify/criteria/tests/cache_names_contract_tests.rs`, `loom/tests/skill_reference_read_contracts.rs`, `loom/tests/pressure_gate_policy_contracts.rs`) belong to the contract session and are frozen; their derived `mod` lines land in `runs.rs` and `criteria/tests/mod.rs`. Start the two codex units and spawn skill-files in one message; compile once when all have returned.

**Planned edits of pinned tests**

| Test file | What it pins | Edit | Owner |
| --- | --- | --- | --- |
| `loom-hooks/tests/worktree-file-guard-scratchpad.sh` section 5 | `skills/a/b/SKILL.md` is blocked (name exactly one component); catalog and skills `SKILL.md` allowed | Section 5 and its fixture directories move into `worktree-file-guard-skill-files.sh`, where the `a/b/SKILL.md` case flips to allowed and the file no longer needs the harness's per-uid temp root (the scratchpad script exits early with SKIP when that root is not writable, which would leave the skill rules unproven in the confined runner) | skill-files |
| `loom/src/verify/impact_tests/runs_tests.rs` `a_cached_pass_is_judged_by_its_recorded_count`, `incomplete_capture_is_inconclusive_even_with_a_pass_or_cached_count` and `cached_zero_test_tail` | `CachedRun { tests_executed }` literals; a hit with no names yields `passed: None` | the literals gain `passed: None`; the assertions stay (a hit whose record names nothing stays unvouched); one new test: a hit naming two tests yields `Run::Passed` carrying them | cache-names |
| `loom/src/verify/impact_tests_tests.rs` `Output::run`, `loom/src/verify/contracts/completion_tests.rs` `CachedTail::run` | `CachedRun { tests_executed }` literals | add `passed: None` | cache-names |
| `loom/src/verify/criteria/tests/cache_contract_tests.rs` | verdict and record round trip | one test that a pass with names stores, reloads and keeps them | cache-names |

Doctrine and knowledge surfaces that restate the old behaviour (none in README, skills, agents or templates; `rg` found no sentence): `doc/loom/knowledge/architecture/kept-pass-reuse.md#Kept Passes: Completion Phases` (a cached hit vouches nothing), `doc/loom/knowledge/concerns/stage-throughput-followups.md#Kept Passes: Open Work and Residual Risks` (bug #15), `doc/loom/knowledge/architecture/hook-system.md` and `doc/loom/knowledge/entry-points/hooks.md` rows for `worktree-file-guard.sh` (the Read exemptions), `doc/loom/knowledge/architecture/skill-catalog.md#Skill Catalog: Two Roots, and Why the Split` (the exemption's scope). The implementing session records one `stale-knowledge:` memory note per entry; the knowledge-distill stage rewrites them. `skills/loom-plan-writer/references/verification-rules.md` ("Copy the repo's FULL canonical gate VERBATIM") already carries the integration-verify carve-out and is another stage's file.

**Contracts**

Risk walk: (1) untrusted input applies: the hook receives a path a model controls (`..`, symlinks, foreign owner, directory): `skill-reference-exemption-admits-only-plain-files` rejects a prefix-match exemption; the foreign-owner case runs in the shell script through a `stat` stub (a contract cannot chown). (2) filesystem paths and symlinks applies: same contract (symlink leaf, symlinked directory, `..`). (3) I/O volume applies: the cache record cap, `cache-record-keeps-names-within-the-size-cap`. (4) configuration propagation: none new. (5) lifecycle: an older record must stop matching, `a-record-written-before-the-names-is-not-a-hit`. (6) reachability applies: `reachable` for `passed_names`; the hook and the prompts are already registered and shipped. (7) external data applies weakly: the names come from the existing cargo-test adapter whose fixtures are recorded under `loom/src/testrun/fixtures/cargo-test/`; the contract uses those, no new format. (8) check-then-use and rule scope applies: one gate policy stated in two prompt copies, and the cache vouching the same files as a fresh run.

- `cached-pass-vouches-the-same-files-as-a-fresh-run` (`loom/src/verify/impact_tests/runs_contract_tests.rs`): a cargo-test run whose stdout holds `test a::t1 ... ok`, `test a::t2 ... ok` under `running 2 tests`, once as a fresh `ProbeRun` and once as a cached `ProbeRun` with `CachedRun { tests_executed: Some(2), passed: Some(both names) }`; both judged through the module's `judge` give `Run::Passed` with the same names. Rejects: a `judge_cached` that returns `passed: None` for the hit, so the cached run vouches for no file (red at HEAD).
- `cache-record-keeps-names-within-the-size-cap` (`loom/src/verify/criteria/tests/cache_names_contract_tests.rs`): a `CriterionResult` for `cargo test --lib` whose stdout names 100 passed tests gives `passed_names == Some(100 names)` and the stored pass reloads them; one naming 4,200 tests of 40 bytes gives `None` and `store_pass` still returns `Ok(true)` and the pass reloads. Rejects: a cap by count (4,096) that lets 160 KiB of names into the record so `store_pass` returns `Ok(false)` and the whole cache entry is lost.
- `a-record-written-before-the-names-is-not-a-hit` (same file): a stored record whose JSON `version` is rewritten to 5 is not returned by `lookup_pass`. Rejects: a `CACHE_RECORD_VERSION` left at 5, which serves a pre-names record as a hit that vouches nothing.
- `skill-reference-exemption-admits-only-plain-files` (`loom/tests/skill_reference_read_contracts.rs`): runs `bash loom-hooks/worktree-file-guard.sh` from a worktree fixture with HOME set to a temp home that holds `.claude/skills/demo/references/x.md` and `scripts/run.sh`: Read, Grep of those files exit 0; Write and Edit of them, a Read of the `references` directory, a Read through a symlinked leaf and a symlinked `references` directory pointing outside, and `demo/references/../../../outside.md` exit 2. Rejects: an exemption that matches the lexical prefix `$HOME/.claude/skills/*` and so follows a symlink out, admits `..`, or admits a write (the block half alone passes at HEAD, which is why allow and block share one contract).
- `pressure-checklist-states-the-gate-policy` (`loom/tests/pressure_gate_policy_contracts.rs`): reads `commands/pressure.md` and `codex/skills/pressure/SKILL.md`, takes the line starting `4. VERIFICATION HONESTY` of each; neither contains `FULL canonical gate` or `rather than a scoped subset`, each contains `integration-verify` and `scoped tests`, and the text from `Does each standard stage` to the end of the line is identical in the two. Rejects: a rewrite of one copy only, the drift that produced the bug (red at HEAD).

**Estimate**

Slowest chain: skill-files about 35 minutes (read the hook, write the function, build the fixture script, iterate on both scripts), cache-names about 25 (codex sol, then compile and module tests by the main agent), pressure-text about 3. Plus one review round and fixes about 25: about 65 minutes. Expected context about 250,000 tokens across workers and reviewer. Neither limit is passed; the stage has an `INVARIANTS:` line, so one logic probe (about 10 minutes) runs beside the review, about 75 minutes in all.

Use parallel subagents and skills to maximize performance.

### Stage: subagent-handback-consumers — A handed-back worker stops blocking checks, and a live subagent holds the stall kill

Necessity: Q2 file overlap and Q1 merge order. Part 2 of 2 of the handback fix: every reader of the start ledger (`claude_running.rs`, `verify_timing.rs`), the daemon's stall kill hold-off (`recover_hung_forward.rs`), the start hook that records the worker transcript path, the budget copy's new hold and the reviewer-harvest fallback use `agent_state::transcript_handed_back`, which `subagent-handback` adds. It depends on `subagent-handback` for that function, on `minor-findings-and-check-timing` (which depends on `retry-bounds`) because those stages edit `verify_timing.rs`, `review_harvest_tests.rs` and `loop_recovery/park.rs` and `complete_relay.rs` first, and on `signal-defects` for `format/helpers.rs` and `sections_contract_tests.rs`. It also writes the waiting doctrine of `subagent-handback` (the last writer of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md` in this plan, after `retry-bounds` and `minor-findings-and-check-timing`, so the two size ceilings are set once, in order). It is a separate stage because one stage holding the recognizer, the doctrine, six consumers, a hook change and the review fallback passes 90 minutes and 300,000 tokens of main-session context (250,000 per worker); the split point inside this stage, if liveness overruns, is the sweep half (`review_harvest_sweep.rs`, `wait/evidence.rs`, `wait/mod.rs`, `complete_relay.rs`).

**Findings covered**

| Proposal ref | Finding | What this stage does | Proof |
| --- | --- | --- | --- |
| Addendum 3.1 row 5, consumer 3 (`verify_timing.rs`) and consumer 4 (`verdict_wait.rs::worker_out`) | `unreturned_workers` lists a worker with a `SubagentStart` row and no completed lifecycle record. A worker that handed back but lost its stop reads as outstanding, so `loom check` refuses ("a worker of the session has not returned") and `loom stage verdict` waits; `--force` is the only way out. | `unreturned_workers` also drops a worker whose own transcript records its handback. `verdict_wait.rs` calls it, so it is fixed without an edit. | contract `handed-back-start-without-stop-is-not-outstanding`; test `a_handed_back_subagent_does_not_block_the_wait` |
| Addendum 3.1 row 5, consumer 5 (`subagent_lifecycle/claude_running.rs`) and the daemon hold-off | `claude_start_running` keeps a start "running" for `effective_subagent_timeout_secs x STALL_ESCALATION_MULTIPLIER` seconds (900 at the default 300, 2700 at 900) whatever the worker does. A subagent that works longer than that is read as silent, so `session_child_disposition` calls the session childless and `foreground_stall_facts` lets the stall kill run while the subagent is alive. A handed-back worker whose stop was dropped holds the session for the full bound. | The start row gains `worker_transcript_path` (hook). A start is running unless stopped or handed back, and only while the worker's proven transcript, or the start itself, is no older than the bound: a growing transcript keeps it running past the bound. `foreground_stall_facts` also holds the kill when `session_child_disposition` is `Active`. The budget copy names the hold. | contracts `growing-transcript-keeps-a-start-running-past-the-bound`, `hung-escalation-is-held-by-a-growing-subagent`, `budget-copy-names-the-subagent-hold` |
| Addendum 3.1 row 5, consumer 6 (reviewer harvest) and the reviewer arm of consumer 3 | A reviewer that handed back but lost its `SubagentStop` never records its review round (`subagent-stop.sh` is the only caller of `loom hook review-harvest`), so the completion's review gate sees no round. | `sweep_handed_back_reviewers` harvests such a reviewer from its own transcript, at three client-side points: `reviewer_refusal` in `loom check`, the end of the owned watch, and the in-session `loom stage complete` relay. | contract `handed-back-reviewer-without-stop-records-its-round`; unit test of the idempotent sweep |

**Differs from the proposal**

| Proposal says | Code shows | Stage does | Why it still resolves it |
| --- | --- | --- | --- |
| Put the review-harvest fallback in the completion gate. | `verify/review/gate.rs::check` runs in the daemon too (`daemon/server/observer.rs::check_completion_gates`, reached from `host_verify/gates.rs::refusal` and `orchestrator/core/inbox_drain/complete.rs:43`). `harvest` computes a change fingerprint by asking the daemon over its socket (`verify/review/fingerprint.rs`), so a sweep inside the daemon calls itself. | The sweep never runs in the daemon. It runs in client processes: `loom check`, the watch, and `commands/stage/complete_relay.rs::relay` (line 76 to 122 at HEAD), which every in-session `loom stage complete` passes before the daemon's gate. The operator-shell completion path (`complete_pipeline` to `check_at_completion`) is unchanged: the operator is not a worker. | The reviewer's round exists before the gate reads rounds on every worker path; the daemon only reads. |
| Sweep on every watch poll. | A poll runs about once a second; each sweep asks the daemon for a fingerprint. | One sweep after `wait_for_workers` returns, in `own_wait`, before the terminal record. | The round is recorded before the watch's caller can start the completion. |
| Hold the kill by a time bound alone. | `unpaired_start_bound` is a silence bound only if the transcript is read. | `claude_start_running` reads the worker's transcript mtime when the start row carries a proven path; the bound is silence from the later of the start and that mtime. A start row without a path (an older worker, a reviewer started before the hook change) keeps today's age-only rule. | A subagent that keeps writing is never called dead by age; one that went quiet is still bounded. |
| Edit `verdict_wait.rs`. | `worker_out` has no worker logic; it calls `unreturned_workers`, then `Orchestrator::session_child_disposition_in`, which calls `claude_start_running`. | No edit; both are fixed at their shared owners. | One rule, three callers. |

**Doctrine this stage makes true** (the watch behaviour of `subagent-handback`; row `doctrine-sync`)

| File | Sentence today | New text | Pin edit (owner row) |
| --- | --- | --- | --- |
| `CLAUDE.md.template` Rule 6, fourth bullet | "Inside a loom stage, wait with one background `loom subagents watch`, never a poll loop. Outside a stage it exits 5 (it needs `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`): a background Agent-tool subagent reports its own completion, so wait for that notification and never poll." | "Inside a loom stage, wait for a Claude-only wave with foreground parallel `Agent` calls, and for `run_in_background` spawns and Codex workers with one background `loom subagents watch`; never poll. Outside a stage the watch exits 5 (no `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`) and a background Agent-tool subagent reports its own completion." (as a bullet, same position) | `tests_guidance_manifest.rs` `FROZEN_LINES` holds the old bullet byte for byte; replace it with the new bullet (doctrine-sync) |
| `skills/loom-orchestration/SKILL.md` Rule 6, "Checking on subagents" block | heading "use one owned `loom subagents` wait, never a hand-rolled poll loop"; spawn every worker, then ONE watch; exit 0 "fresh, correlated success evidence" | the block text in the brief `doctrine-sync.md` (foreground `Agent` calls for a Claude-only wave; one watch for `run_in_background` and Codex; exit 0 counts a recorded `SubagentHandback`) | `tests_doctrine_waiting.rs` `BLOCK_C` is that block byte for byte: replace the constant with the new block (doctrine-sync); `tests_size.rs` `ORCHESTRATION_SKILL_MAX_BYTES` 25,600 becomes 25,900 and `CLAUDE_MD_TEMPLATE_MAX_BYTES` 21,000 becomes 21,100 |
| `skills/loom-plan-writer/references/stage-sizing.md` (the paragraph after "Batch independent work") | quotes the old block heading and says "run ONE background `loom subagents watch`" | quotes the new heading and says a Claude-only wave is spawned in the foreground and a watch is for background spawns and Codex units | none pinned (`routing_guidance_contracts.rs` pins only the `Spawn ONE` example line, which stays) |
| `skills/loom-plan-writer/references/codex-implementers.md` lane table, "Parallelism" row, Claude column | "Background spawns waited on by one `loom subagents watch`; ..." | "Foreground parallel `Agent` calls in one message, or background spawns waited on by one `loom subagents watch`; ..." | none pinned (`exploration_doctrine_contract_tests.rs` and `routing_guidance_contracts.rs` search other needles) |
| `skills/loom-orchestration/references/logic-probe.md` "Spawn it by agent type" paragraph | "... without `name`, and wait with `loom subagents watch`." | "... without `name`, as a foreground call (no `run_in_background`); a prober that runs in the background is waited on with `loom subagents watch`." | none pinned |
| `README.md` "One watch per worker set." bullet and the `loom subagents watch` command comment | (see brief `doctrine-sync.md` step 9) | applied by `knowledge-distill` (README hand-over) | none |

`skills/loom-orchestration/references` other files, `agents/*.md` (`loom-lead-engineer.md` already says "Wait in the foreground ... Never run `loom subagents watch`"), `AGENTS.md.template`, `codex/`, `commands/` and `loom-hooks/_subagent-preamble.txt` were searched with `rg` for the waiting rule and need no edit. The generated signal budget copy (`format/helpers.rs`) is rewritten by `signal-defects` and extended by the sibling stage.

Size ceilings. Two tests cap each file: `CLAUDE_MD_TEMPLATE_MAX_BYTES` and `ORCHESTRATION_SKILL_MAX_BYTES` in `loom/src/orchestrator/signals/tests_size.rs`, and `CLAUDE_MD_TEMPLATE_CAP` and `ORCHESTRATION_SKILL_CAP` in `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`. Every stage of this plan that grows a capped file sets both of its caps to the file's measured size (`wc -c`) in the same stage, in dependency order: `retry-bounds` sets the skill's two caps to its measured size (about 26,000; 25,600 at the base); `minor-findings-and-check-timing` keeps the skill at that size; no other stage of this plan edits the template (20,995 at the base). This stage adds about 67 bytes to the template and about 214 to the skill and sets all four constants to the measured sizes (expected about 21,062 and about 26,214). The operator who approves this plan approves these raises.

**Design**

Foundation first (worker `liveness-and-holdoff`, then the rest):

1. `loom/src/subagent_lifecycle/claude_running.rs` gains, all `pub(crate)`:

```rust
pub(crate) struct StartedWorker {
    pub agent_type: String,
    pub agent_id: String,
    pub parent_session_id: String,
    pub started: DateTime<Utc>,
    pub transcript: Option<PathBuf>,
}
pub(crate) fn started_workers(work_dir: &Path, stage_id: &str, loom_session_id: &str) -> Vec<StartedWorker>;
pub(crate) fn worker_handed_back(worker: &StartedWorker) -> bool;
```

`started_workers` reads `subagents/<stage>/starts.jsonl` rows of this stage and session; one entry per `(parent_session_id, agent_id)` in order of first appearance, carrying the latest `ts` and that row's `worker_transcript_path` (absent or empty is `None`). `worker_handed_back` returns true only when the path is `Some`, absolute, free of `..` components, has the `.jsonl` extension, `TranscriptIdentity::from_path` gives the worker's own parent session and agent id, and `transcript_handed_back(path)` holds; any failure is false. A private `proven_transcript(worker) -> Option<&Path>` applies the first four checks and is shared with the mtime step. 2. `claude_start_running` keeps its signature. For each started worker it is running unless: a journal stop record of the same agent is at or after `started` (the existing pairing, checked first because it is cheap), or `worker_handed_back` holds; and while `now - max(started, mtime of the proven transcript)` is at most `max_age` (an unreadable mtime counts as `started`). `unpaired_start_bound` keeps its value; its doc now says it bounds SILENCE, drops the sentence "Revisit if SubagentStart rows gain the worker transcript path", and carries the revisit condition: add an absolute cap if a subagent that loops forever is reported (its context ceiling ends it today). 3. `commands/verify_timing.rs::unreturned_workers` filters its `started_workers` entries by the existing completed-lifecycle `returned` set and by `worker_handed_back`, keeping the dedupe by agent id and the output type `Vec<(String, String)>`. The module doc's last sentence ("It does not classify transcripts ... `--force` is the way out") is rewritten: a worker whose transcript records its handback counts as returned; `--force` remains for a worker whose evidence is unreadable. The text of both refusals stays. 4. `orchestrator/core/event_handler/recover_hung_forward.rs::foreground_stall_facts`: held is `foreground_held || native_held || matches!(self.session_child_disposition(stage_id, report.session_id), ChildDisposition::Active)`; `Unknown` and `NoChildren` do not hold. The caller in `recover_hung.rs` already defers the hung escalation when held (`monitor.defer_hung_escalation`): a held escalation is deferred, never latched or killed, and the next report re-evaluates it. No other edit. 5. `loom-hooks/subagent-start.sh`: add `worker_transcript_path` to the start row only when the payload's `transcript_path` is absolute, has no `..`, and ends in `/<parent session id>.jsonl`; the value is that path without `.jsonl`, then `/subagents/agent-<agent id>.jsonl`. The layout rule mirrors `loom-hooks/subagent-stop.sh` lines 142 to 150. Bash 3.2 only (no `${var,,}`, no associative arrays, no `mapfile`). The header comment "Nothing here reads a transcript" stays true (the hook builds a path, reads nothing). Without a valid path the row has its six keys as today. 6. `commands/hook/review_harvest_sweep.rs` (new, declared in `review_harvest.rs` as `#[path = "review_harvest_sweep.rs"] mod sweep;` with `pub(crate) use sweep::sweep_handed_back_reviewers;`): `pub(crate) fn sweep_handed_back_reviewers(work_dir: &Path, stage_id: &str, loom_session_id: &str)` walks `started_workers`, keeps agents whose `agent_type` is `REVIEWER_AGENT_TYPE` (`verify/review/gate.rs:96`) and `worker_handed_back`, and calls `harvest(work_dir, &HarvestInput { stage_id, session_id: parent_session_id, agent_id, transcript_path })`. Every result is ignored except a `tracing::debug!` of an error: `harvest` is idempotent (`Harvest::Duplicate` for a repeat), so the stop hook that arrives late, or a second sweep, records nothing twice, and a failed sweep is the state before it. `review_harvest.rs` is 379 lines; the two added declaration lines keep it under 400. 7. Call sites: `verify_timing.rs::reviewer_refusal` calls the sweep first (so a handed-back reviewer is recorded and no longer listed); `wait/evidence.rs` gains `pub(super) fn sweep_reviews(&self, identity: &WaitIdentity)` on `LifecycleEvidence` that calls the sweep when any bound `ClaudeSubagent` worker has `agent_type == REVIEWER_AGENT_TYPE`, called once from `wait/mod.rs::own_wait` after `wait_for_workers` returns and before `finish`; `commands/stage/complete_relay.rs::relay` calls a small helper `sweep_reviewers(call.work_dir, call.stage_id, &context.session_id)` after the `committed_content` check and before `let started = Instant::now()` (`relay` is 47 lines at HEAD, so the call lives in the helper, and the helper in the file's private section). 8. Budget copy, `orchestrator/signals/format/helpers.rs` (written first by `signal-defects`): append the entry `a Claude subagent of this session that is still running` to `STALL_HOLDS`, add one sentence after the holds sentence, `A Claude subagent counts as running while its transcript has grown within the last {e}s.`, with `{e}` the existing `timeout_secs * STALL_ESCALATION_MULTIPLIER` value, and in the tests of that file drop the assertion `the section does not contain subagent of this session` (rename the test to `every_hold_in_the_list_is_rendered`). The `standard semi-stable` row of `format/sections_contract_tests.rs` renders this text and is re-recorded; the other rows must keep their hashes.

INVARIANTS: a worker counts as returned only when a journal stop record says so, or its own transcript, at a path the start hook derived from the parent session and the session's `subagents/` layout, records its handback and nothing after; a start row without a verified path never counts as handed back and keeps the age-only bound; a stop kill is held while a subagent of this session is running and is never held by `Unknown` or a stale start; the review-harvest sweep never runs inside the daemon, is idempotent, and its failure leaves the state it found; the copy names exactly the holds that exist in code.

**Workers**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| liveness-and-holdoff | `StartedWorker`, `started_workers`, `worker_handed_back`, `claude_start_running`, the hold in `foreground_stall_facts` | `codex astra` (gpt-6.2-astra, `--effort xhigh`, algorithmically hard: the risk is a forged transcript path and a liveness rule that must keep both the age bound and the growing-transcript case, which the reviewer cannot see by reading) | loom/src/subagent_lifecycle/claude_running.rs, loom/src/orchestrator/core/event_handler/recover_hung_forward.rs | `subagent_lifecycle/store.rs`, `agent_state::{TranscriptIdentity, transcript_handed_back}` | doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/liveness-and-holdoff.md |
| gates-and-sweep | `unreturned_workers`, the sweep and its three call sites | `codex sol` (gpt-6.2-sol): pinned signatures, five files; runs after `liveness-and-holdoff` | loom/src/commands/verify_timing.rs, loom/src/commands/hook/review_harvest.rs, loom/src/commands/hook/review_harvest_sweep.rs, loom/src/commands/subagents/wait/evidence.rs, loom/src/commands/subagents/wait/mod.rs, loom/src/commands/stage/complete_relay.rs | `review_harvest_tests.rs` (read-only), `retry-bounds` and `minor-findings` edits in `verify_timing.rs` and `complete_relay.rs` | doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/gates-and-sweep.md |
| budget-copy | the hold entry, its sentence, the in-file tests | `codex terra` (gpt-6.1-terra): one file, text given; runs beside `liveness-and-holdoff` | loom/src/orchestrator/signals/format/helpers.rs | `signal-defects` text of the section | doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/budget-copy.md |
| doctrine-sync | the waiting-doctrine sentences, their pins and the four size caps | `codex terra` (gpt-6.1-terra, effort medium): text edits with the new text given; runs beside `liveness-and-holdoff` | CLAUDE.md.template, skills/loom-orchestration/SKILL.md, skills/loom-orchestration/references/logic-probe.md, skills/loom-plan-writer/references/stage-sizing.md, skills/loom-plan-writer/references/codex-implementers.md, loom/src/orchestrator/signals/tests_doctrine_waiting.rs, loom/src/orchestrator/signals/tests_guidance_manifest.rs, loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs | Doctrine this stage makes true | doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/doctrine-sync.md |
| start-hook | `worker_transcript_path` in the start row and the shell test | `loom-software-engineer` (sonnet): off Codex because the proof is running the hook test under Bash 3.2 rules, which Codex cannot do | loom-hooks/subagent-start.sh, loom-hooks/tests/subagent-start-ledger.sh | `loom-hooks/subagent-stop.sh` lines 142 to 150, `doc/loom/knowledge/mistakes/hooks-macos-and-bash32.md` | doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/start-hook.md |
| liveness-tests | tests of the liveness rule and the trust checks | `loom-software-engineer` (sonnet): off Codex because the tests are fixture-backed and converge by running; starts after `liveness-and-holdoff` | loom/src/subagent_lifecycle/claude_running_tests.rs | helpers `write_start`, `append_stop`, `Setup` | doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/liveness-tests.md |
| gate-tests | tests of the gate, the verdict wait and the sweep; digest re-record | `loom-software-engineer` (sonnet): off Codex because it runs fixture-backed tests and re-records a digest from a failing run; starts after `gates-and-sweep` and `budget-copy` | loom/src/commands/verify_timing_tests.rs, loom/src/commands/stage/verdict_wait/tests.rs, loom/src/commands/subagents/wait/evidence_sweep_tests.rs, loom/src/orchestrator/signals/format/sections_contract_tests.rs | `verify_timing_iv_tests.rs` (read-only) | doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/gate-tests.md |

Order: `liveness-and-holdoff`, `budget-copy`, `doctrine-sync` and `start-hook` start together. `gates-and-sweep` and `liveness-tests` start when `liveness-and-holdoff` returns; `gate-tests` when `gates-and-sweep` and `budget-copy` return. The main agent compiles (`cargo check --lib --tests`) between phases. Fix rounds go to `loom-software-engineer`, never back to Codex.

`loom-hooks/tests/subagent-start-ledger.sh` is not an acceptance criterion: it walks process ancestry through `/bin/ps` (`loom-hooks/_identity.sh`), which the confined criteria runner on macOS cannot execute. The stage session runs it itself before the final review and records the result; CI runs it through `run-all.sh`.

**Planned edits of pinned tests**

| Test file | What it pins | Edit |
| --- | --- | --- |
| loom/src/orchestrator/signals/tests_doctrine_waiting.rs | `BLOCK_C`, byte for byte, in the orchestration skill | constant replaced by the new block; new test `block_c_names_the_foreground_default_and_the_handback` (doctrine-sync) |
| loom/src/orchestrator/signals/tests_guidance_manifest.rs | `FROZEN_LINES` holds the Rule 6 watch bullet verbatim | that one line replaced by the new bullet (doctrine-sync) |
| loom/src/orchestrator/signals/tests_size.rs, delegation_doctrine_contract_tests.rs | template and skill caps (21,000 and 25,600 at the base; the skill caps as `retry-bounds` set them) | all four set to the measured sizes (doctrine-sync) |
| loom/src/subagent_lifecycle/claude_running_tests.rs | start pairing by time, the age bound, `agent_type "worker"` rows with no transcript path | existing tests unchanged (a row without a path keeps the age-only rule); new tests added (liveness-tests) |
| loom/src/subagent_lifecycle/idle_stop_tests.rs, park_disposition_tests.rs | import `claude_running::tests::{append_stop, write_start}` | none; both helpers keep their signature |
| loom/src/commands/verify_timing_tests.rs, verify_timing_iv_tests.rs | `unreturned_workers`, both refusals, `--force` | existing tests unchanged; new tests added in the first file (gate-tests) |
| loom/src/commands/stage/verdict_wait/tests.rs `a_subagent_blocks_the_wait_until_its_stop_is_recorded` | a start without a stop blocks the wait | unchanged; new test `a_handed_back_subagent_does_not_block_the_wait` (gate-tests) |
| loom/src/commands/hook/review_harvest_tests.rs | harvest behaviour | none (read-only, owned by `minor-findings-and-check-timing`) |
| loom/src/orchestrator/signals/format/helpers.rs in-file test `every_hold_in_the_list_is_rendered_and_no_subagent_hold_is_named_yet` (added by `signal-defects`) | no hold names a Claude subagent | renamed `every_hold_in_the_list_is_rendered`, negative assertion dropped (budget-copy); new test for the numbers sentence |
| loom/src/orchestrator/signals/format/sections_contract_tests.rs | nine section lengths and SHA-256 values | one row, `standard semi-stable`, re-recorded from the failure message; the other eight must hold (gate-tests) |
| loom/src/orchestrator/signals/tests_cache.rs | needles `900s`, `kills the session`, `re-queues the stage` | none; the added sentence keeps them |
| loom-hooks/tests/subagent-start-ledger.sh | the start row has exactly six keys (`keys_unsorted == [...]`) | the case whose payload carries an absolute `transcript_path` expects seven keys including `worker_transcript_path`, and asserts its value; the no-path and relative-path cases still expect six (start-hook) |

**Contracts**

Walk of the 8-point risk checklist: (1) untrusted input: `transcript_path` comes from a hook payload; the hook accepts only an absolute path with no `..` that ends in `/<parent>.jsonl`, and the reader re-validates the stored `worker_transcript_path` (absolute, no `..`, `.jsonl`, identity matches the row's parent and agent) before it reads or stats the file, so a forged start row cannot point loom at another file; (2) paths: the reader opens read-only through `transcript_handed_back` and never follows a path that fails those checks; (3) volume: one tail read (512 KiB) per started worker per call, the cheap stop-pairing check first, and the stage's worker count is bounded by the 6-unit cap plus subagents; (4) configuration: `effective_subagent_timeout_secs` keeps its meaning, now silence; (5) lifecycle: a resumed worker writes a new `SubagentStart` row with a later `ts`, and a handback followed by a resume reads as running again (the recognizer's rule); a held kill is deferred, and a subagent that stops writing is released after the bound; (6) reachability: five `reachable` entries below; (7) external data: the start-row keys are asserted by the hook's shell test, and the contract rows copy the real fixture rows; (8) check-then-use: the transcript is read on every call, no verdict is cached, the sweep re-reads before it records, and an idempotent `harvest` makes a repeat harmless.

Contracts, all in-crate plain-`mod` contract files (the contract chain rule forbids `#[path]` hops; each file is declared by a plain `#[cfg(test)] mod` item in a file listed in `files:`, which is part of the derived scaffold and not frozen):

- `handed-back-start-without-stop-is-not-outstanding` (`loom/src/subagent_lifecycle/claude_running/contract_tests.rs`, declared by `claude_running.rs`): rejects an implementation that reads the start ledger alone, or trusts a `worker_transcript_path` that names another agent's transcript or a path with `..`.
- `growing-transcript-keeps-a-start-running-past-the-bound` (same file): rejects a liveness rule that stays age-only (a start older than the bound with a transcript modified a moment ago reads as running) or one that never expires (the same start with a transcript idle past the bound reads as not running).
- `hung-escalation-is-held-by-a-growing-subagent` (`loom/src/orchestrator/core/event_handler/recover_hung_subagent_contract_tests.rs`, declared by `event_handler.rs`): drives `foreground_stall_facts` with a session whose start row is old but whose proven transcript grew: held true; with a stale transcript: held false. Rejects a hold that ignores the subagent, and one that never lets go.
- `handed-back-reviewer-without-stop-records-its-round` (`loom/src/commands/hook/review_harvest_sweep_contract_tests.rs`, declared by `commands/hook/mod.rs`): a v2 stage fixture with a reviewer start row and a handback transcript and no stop; `sweep_handed_back_reviewers` called twice records exactly one round. Rejects a sweep that records nothing, or twice.
- `budget-copy-names-the-subagent-hold` (`loom/src/orchestrator/signals/budget_hold_contract_tests.rs`, declared by `signals/mod.rs`): renders a crash recovery signal for a stage with `subagent_timeout_secs` 900 and 450 and asserts `a Claude subagent of this session that is still running` and `transcript has grown within the last 2700s` and `1350s`, with the numbers computed from `STALL_ESCALATION_MULTIPLIER`. Rejects copy that omits the hold or types the number.

**Estimate** 80 minutes slowest chain: contract session 15, `liveness-and-holdoff` 20, `gates-and-sweep` 15 (after it), `gate-tests` 10 (after it), the main agent's scoped runs 10, one review round with fixes 20; about 250,000 tokens of main-session context with the review in `loom-code-reviewer` subagents, under the 300,000 main-session guide; if `liveness-and-holdoff` or the review overruns, split at the sweep half named above.

### Stage: integration-verify — Integration Verification

Necessity: Q3 checkpoint. Sixteen stages change hooks, signals, review and retry state machines, git routing and the outer walls in parallel; only a full run over the merged tree proves they compose and that each capability is wired into the built binary.

**Design**

Opus at high effort. The acceptance runs the whole Rust suite (`cargo test --all-targets --no-fail-fast`), clippy, fmt, rustdoc, the hook scripts the confined criteria runner can run, `scripts/check-hook-syntax.sh` and the web checks. The full `loom check integration-verify` runs once, after a review round returned with no open finding; fix rounds use `--criterion <n>` and `--static`.

Hook suite. `loom-hooks/tests/run-all.sh` cannot run as a criterion: the confined runner cannot exec `/bin/ps` (setuid), which every hook test that walks process ancestry through `_identity.sh` needs, and a bare `mktemp -d` ignores `TMPDIR` on macOS and writes where the runner may not. The acceptance therefore runs the focused scripts of the hooks this plan changed that do run there, and the stage session runs `bash loom-hooks/tests/run-all.sh` itself, in the worktree, before the final review round and again after the last fix that touched `loom-hooks/`; every failure it reports is fixed like a failing criterion, and the session records the run's last summary line with `loom memory note`.

Review order: one logic prober over the logic-risk areas (the credential hook's path readings, the Target Guard's gap rule, the approve baselines and dispute budgets, the retry bounds and park state machine, the minor demotion and the fail-closed timing reads, the handback recognizer and the stall hold, the parse-interest rule, the pinned git runner, the hook trust split), then parallel reviewers for security (credential guard, commit gates and Target Guard, bypass mode, web-tool denies, the knowledge write ban, host git routing, hook preflight trust), architecture, build/test/sandbox and functional. Every finding is fixed or disputed with `loom stage dispute-findings`, never deferred. The stage weighs every pending reviewer suggestion, resolves each one it implements with `loom memory resolve <id> --outcome implemented --reason "<what changed>"`, and leaves the rest for `knowledge-distill`.

Functional proof, one per stage capability, against `loom/target/debug/loom` built in the worktree and a scratch repository under the worktree's scratch directory:

- `credential-guard-reads`: `credential_guard_read_contracts` passes in the full run; a Read payload naming a path of a single-slash capsule `denyRead` entry, fed to `loom-hooks/credential-guard.sh` in a fixture loom session, exits 2.
- `commit-path-and-target-guard`: `loom stage commit` from a fixture session with no scratch directory is refused; the gap and commit-gate contracts pass in the full run.
- `outer-wall-closures`: a generated capsule for a fixture standard stage holds `disableBypassPermissionsMode` and denies `WebFetch` and `WebSearch`; its merged sandbox denies `doc/loom/knowledge`.
- `approve-and-reachable-dispute`: `loom stage dispute-criteria --help` and `loom stage amend --help` list `reachable`; the approve and reachable contracts pass in the full run.
- `retry-bounds`: `loom stage review status` on a fixture stage prints `Review budget:`; the retry-bounds contracts pass in the full run.
- `subagent-handback`, `subagent-handback-consumers`: `loom subagents watch` on a fixture transcript with a `SubagentHandback` call and no `SubagentStop` row exits 0; the sweep and liveness contracts pass in the full run.
- `signal-defects`: a generated knowledge-distill signal for a fixture plan has one memory section and no empty-memory box; a standard signal's budget copy names the monitor's real escalation figures.
- `foreground-timeout`: `loom config` lists `pressure.step_timeout_secs` with 1800; the foreground-timeout contracts pass in the full run.
- `brittle-checks`: the stub-marker and assertion-scan contracts pass in the full run.
- `small-live-bugs`: `bash loom-hooks/tests/worktree-file-guard-skill-files.sh` passes; the cache-names contracts pass in the full run.
- `bash-guard-parse-interest`: `loom hook run worktree-isolation` with a payload holding an unterminated quote and no needle allows.
- `host-git-routing`: the host-git routing contracts and the source-scan guard pass in the full run.
- `tmux-and-hook-preflight`: the tmux and dry-run bind contracts pass; `loom run` preflight on a fixture with an unverifiable operator hook warns and does not refuse.
- `minor-findings-and-check-timing`: a fixture review block with one `minor` finding records a `[minor]` suggestion and leaves the gate open-free.
- `dead-hooks-removal`: `loom hooks install` into a temp `HOME` writes no `commit-guard.sh` or `learning-validator.sh` registration and still registers `skill-trigger.sh`; `loom context` is an unknown command while `loom skill-index` still parses; a prompt with no skill match makes `skill-trigger.sh` spawn no ledger lookup; a prompt whose only match is a lone everyday word such as "search" qualifies no skill while "structured logging" still names `loom-logging-observability`.

A capability the host cannot exercise is proved by its contract test and recorded with `loom memory note` naming the operator step.

**Workers** — the stage's main agent spawns reviewers, the logic prober and one fix worker per round per the orchestration skill; no fixed worker table.

**Contracts** — none (integration-verify carries none); the full test command is its gate.

**Estimate** — about 120 minutes of wall time (full suite about 20 minutes, the hook suite about 10, review and fix rounds); it is the plan's integration gate and is not split.

Use parallel subagents and skills to maximize performance.

### Stage: knowledge-distill — Knowledge Distillation and the README

Necessity: Q1 merge order. The knowledge base is rewritten once, after every stage merged, from the memories each stage recorded; and the README, which twelve stages change, has one writer that applies their sentences against the merged tree.

**Design**

Sonnet at medium effort, single agent, no subagents. It starts from `loom memory pending --group` and applies every `stale-knowledge:` memory first with `loom knowledge replace-section`, confirming no heading is duplicated; unapplied corrections are lost when the plan completes. It then rewrites to the new truth the files each stage made stale (the floor below, taken from the stage designs, checked against the tree). It records no new memory entry: what it finds while curating goes straight into a knowledge file.

Knowledge files each stage makes stale (floor):

| Stage | Knowledge files |
| --- | --- |
| `credential-guard-reads` | `concerns/sandbox-and-confinement-gaps.md` (checkout-rooted file tools are checked; a path-less search is judged from the payload `cwd`), `architecture/execution-containment.md` "Sandbox-List vs Permission-Rule Path Syntax" (the hook reads a single-slash entry both ways) |
| `commit-path-and-target-guard` | `architecture/target-guard.md` (no knowledge carve-out; any unattested gap holds; control paths on the net endpoint diff), `architecture/daemon-owned-commits.md`, `architecture/docs-root.md`, `concerns/agent-rule-bending-hardening.md`, `entry-points/hooks.md` |
| `outer-wall-closures` | `architecture/execution-containment.md`, `concerns/sandbox-and-confinement-gaps.md`, `concerns/state-confinement-gaps.md`, `mistakes/sandbox-and-settings.md` ("Knowledge Prose Staleness", current-truth pointer only), `patterns.md` (the knowledge write ban by stage type, bypass mode, web tools by host) |
| `approve-and-reachable-dispute`, `retry-bounds`, `minor-findings-and-check-timing` | `conventions/dispute-and-adjudication.md`, `architecture/adjudication-lifecycle.md`, `architecture/verification-v2-gates.md`, `concerns/unpassable-reachable-entries.md` (the `reachable` route as current truth), `concerns/verification-gate-bugs.md` |
| `subagent-handback`, `subagent-handback-consumers` | `mistakes/subagent-liveness-and-watch.md` (current-truth pointer: a handed-back worker ends the watch with success and no longer blocks `loom check`), `patterns/subagent-hierarchy.md` (foreground parallel `Agent` calls are the default; the watch is for `run_in_background` and Codex), `entry-points/hooks.md` (the start hook's `worker_transcript_path`) |
| `signal-defects` | `architecture/signal-generation.md`, `patterns/subagent-hierarchy.md` |
| `foreground-timeout` | `concerns/runtime-and-session-safety.md` ("Pressure Fallback Open Items"), `conventions/model-and-effort-config.md` (`pressure.step_timeout_secs`) |
| `brittle-checks` | `architecture/verification-v2-gates.md`, `architecture/plan-lifecycle-and-fields.md`, `patterns/stage-lifecycle-and-verification.md`, `mistakes/contract-autonomy-delivery.md` (pointer only) |
| `small-live-bugs` | `architecture/kept-pass-reuse.md`, `concerns/stage-throughput-followups.md`, `architecture/hook-system.md`, `architecture/skill-catalog.md`, `entry-points/hooks.md` |
| `bash-guard-parse-interest` | `architecture/hook-system.md` "Shell Lexer Design Choices", `concerns/code-quality-and-hook-debt.md` "Built-In Guard Gaps" |
| `host-git-routing` | `architecture/target-guard.md`, `concerns/agent-rule-bending-hardening.md`, `entry-points/hooks.md` |
| `tmux-and-hook-preflight` | `architecture/terminal-backends.md`, `architecture/plan-lifecycle-and-fields.md`, `concerns/runtime-and-session-safety.md`, `concerns/state-confinement-gaps.md`, `mistakes.md` "Check 5 Hook Preflight Fixes", `mistakes/sandbox-protected-hooks-dir.md`, `mistakes/tmux-backend.md` (pointers only) |
| `dead-hooks-removal` | `architecture/hook-system.md`, `entry-points/hooks.md`, `entry-points/cli-and-plan-pipeline.md` (`loom context` gone; `loom skill-index` stays), `architecture/skill-catalog.md` (the trigger asks for its ledger only when a skill qualifies; precision rule: a lone everyday word qualifies no skill: it needs a phrase, a second hit, or `_name_hit_with_own_marker`, a skill-name hit beside the skill's own repository marker), `architecture/codex-plugin.md`, `architecture/contract-phase.md`, `concerns/code-quality-and-hook-debt.md`, `conventions/plan-yaml-and-hooks.md`, `patterns/security-sandbox-and-hooks.md` |

README hand-over. Every implementation stage left its README sentences unedited and named them in its design and worker briefs; this stage applies them, checked against the merged tree (a sentence that no longer matches the code is rewritten to what the code does). Sources: `approve-and-reachable-dispute` brief `text-and-doctrine.md` step 3; `retry-bounds` brief `d1-doctrine-budgets.md` steps 1 to 3; `signal-defects` brief `w6-doctrine.md`; `subagent-handback-consumers` brief `doctrine-sync.md` step 9; `foreground-timeout` brief `docs.md` (README rows); `brittle-checks` brief `doctrine-sync.md` (README rows); `bash-guard-parse-interest` brief `pinned-tests.md` (README sentence); `commit-path-and-target-guard` brief `docs-sync.md` (README sentences); `dead-hooks-removal` `stage.md` "Doctrine sentences made false" (README rows); `outer-wall-closures` brief `doctrine.md` (README note); `credential-guard-reads` `stage.md` "README sentence"; `tmux-and-hook-preflight` brief `dry-run-bind.md` (README paragraph). Two of them (`credential-guard-reads` and `outer-wall-closures`) rewrite the same paragraph ("Note: every stage's sandbox grants writes to `doc/loom/knowledge/**`"): the result states both facts. Each stage's report, in `loom memory show --all`, names the sentences its workers handed over.

Unimplemented reviewer suggestions go to `concerns` or their topic. Every memory entry already pending gets a `loom memory resolve` receipt; the stage finishes with `loom memory pending --strict` and, when it removed structural issues, `loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt`.

**Workers** — none (single agent).

**Contracts** — none; acceptance is the knowledge check, `loom memory pending --strict` and the README sentences the stages hand over.

**Estimate** — about 70 minutes, about 180,000 tokens.

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        - "~/.ssh/**"
        - "~/.aws/**"
        - "~/.config/gcloud/**"
        - "~/.gnupg/**"
      deny_write:
        - "../../**"
      allow_write: []
    network:
      allowed_domains:
        - crates.io
        - index.crates.io
        - static.crates.io
        - registry.npmjs.org
      allow_local_binding: false
      allow_unix_sockets: []
      allow_all_unix_sockets: false
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: web
      command: >-
        test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile
        --ignore-scripts --backend=copyfile --config=/dev/null
  stages:
    - id: approve-and-reachable-dispute
      name: "Approve releases every parking budget; a dispute route for reachable"
      summary: >-
        loom stage human-review --approve now releases every dispute budget and the amendment cap
        through per-stage baselines, so an approved stage no longer parks again on its next filing,
        and it refuses while a native worker is admitted and cancels the stage's host job, as retry
        does. A failing reachable entry gets a [reachable n] label, a block-guard route, a dispute
        field, an adjudicator briefing and an amend-or-delete verdict end to end.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Proposal Section 2 items 6a and 6b and the 7.4 approve reset audit, as revised by the
        pressure-test addendum. Item 6c (run_counts) is removed by the addendum: only its regression
        test and doc line remain (PART C). Necessity: Q1 merge-order. The later retry-bounds stage
        extends the release function and reads the baseline type created here.

        PART A: approve releases every budget that can park a stage.
        Counters stay monotone; approve writes baselines. Zeroing dispute_count would reopen the
        stale-verdict guard in orchestrator/adjudication/apply_persist.rs persist_verdict_result
        (it compares dispute_count with the value it loaded), so it is not done.
        1. loom/src/models/stage/dispute_budgets.rs: pub struct ApprovalBaseline with u32 fields
           criterion, findings, contract, integrity, impact, freeze_refusal, amendments (derive Debug,
           Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize; each serde default), held as
           serde-default field approved of DisputeTally. pub fn spent(stage, kind) -> u32 is filed
           minus baseline, saturating. exhausted and Stage::dispute_budget_exhausted read spent.
           pub fn record_approval(stage: &mut Stage, amendments_charged: u32) copies every filed
           value and the amendment count into the baseline. filed, filed_total, spend unchanged.
        2. stage_service/dispute.rs exhausted_refusal and dispute_kinds.rs escalate_exhausted print
           spent instead of filed; refusal takes the list length from CriterionField::entries_in;
           owner_wiring_len becomes owner_list_len (wiring and reachable).
        3. loom/src/plan/amendment/apply.rs: the amendment cap is charged to the filing stage: the
           dispute id prefix before ':' (apply_accept.rs audit_key), else the amended stage.
           count_verdicts and continues_counted_verdict count rows charged to that stage;
           prepare_content loads the charged stage before the cap check and compares count minus
           stage.tally.approved.amendments with the cap; AmendmentCapExceeded.applied carries the
           difference; apply.rs exposes pub(super) fn count_charged(rows: &[AuditRow], stage_id: &str)
           -> u32. New pub fn verdicts_charged(work_dir: &Path, stage_id: &str) -> Result<u32> defined
           in loom/src/plan/amendment.rs beside count_amendments_for_stage (not a re-export): 0
           without creating anything when plan_versions_dir(work_dir) is absent, otherwise under
           PlanVersionsLock; it imports count_charged by name.
        4. New loom/src/commands/stage/human_review_budgets.rs, declared in human_review.rs as a
           path-attribute module named budgets. Pinned interface for retry-bounds, consumed unchanged:
           pub(super) struct ApprovalCounts { pub(super) amendments: u32 };
           pub(super) fn counts_before_approval(stage_id: &str, work_dir: &Path) -> Result<ApprovalCounts>
           (outside the stage lock); pub(super) fn release_budgets(stage: &mut Stage, work_dir: &Path,
           counts: &ApprovalCounts) -> Result<()> (inside the update_stage closure after
           try_approve_review: fix_attempts, stall_recoveries, merge.handbacks to 0,
           skip_retry::reset_contract_budget, dispute_budgets::record_approval). retry-bounds adds
           stage.release_retry_bounds(now) after record_approval and its rows to the doc comment's counter
           table; ApprovalCounts gains no field. The doc comment names the counters that need no lever
           and why. Pinned in dispute_budgets.rs for retry-bounds: ApprovalBaseline, spent, record_approval.
        5. handle_approve becomes pub(super) and runs in this order: crate::fs::stage_admission::lock
           (held to the end; retry_in and loop_recovery reset_and_cancel take it first too);
           ensure_no_native_workers as the first statement of refuse_live_writer, then its existing
           live-worker and merge-resolver refusals; dispute-dir lock; counts_before_approval; close open
           disputes; update_stage { try_approve_review; release_budgets }; then
           crate::host_verify::submit::cancel(work_dir, stage_id, "stage approved"), a failure printing
           "Warning: could not cancel the host job of stage '<id>': <error>" and never failing the
           approve (as persist_retry_delta does); print. Lock order admission, dispute dir, plan
           versions (released), stage store. The contract budget resets only while contracts are not
           frozen: reset_contract_budget ends in verify/contracts/store.rs reset_attempts, which leaves a
           frozen stage's count alone; release_budgets adds no check of its own and a test pins it.
        Counters needing no lever: evidence_rounds (zeroed by every filing; read only on a
        NeedsAdjudication stage); adjudication and apply attempts (per dispute id); evidence nonces (32
        per (stage_id, session_id) checkpoint; approve queues a fresh session); merge-resolver attempts
        (cleared by the routing that parks the stage, review_route.rs and resolver_give_up.rs).
        merge.handbacks is a different counter: only approve and loom stage reset zero it, so approve
        zeroes it. retry_count parks at Blocked and its lever is loom stage retry. Integration code
        imports each cross-module function with use and calls it by bare name (the reachable entries
        depend on it).

        PART B: a dispute route for reachable.
        Seam (foundation): CriterionField::Reachable (as_str and gap_label "reachable", amendment_field
        AmendmentField::Reachable), pub const CriterionField::GOAL_GAP_FIELDS = [Artifacts, Wiring,
        WiringTests, Reachable], pub fn entries_in(self, stage: &Stage) -> usize; DisputeField::Reachable
        in cli/types_stage_disputes.rs; --owner-stage accepts wiring or reachable (the refusal keeps
        "use it with --field wiring"). Relay grammar needs no change.
        Verification side (gaps-verify, gaps-routes): verify_reachable labels each gap with its entry
        index through indexed_gaps; new pub(crate) fn unevaluated_gaps(checks, error) gives one
        "[reachable n] could not be evaluated" gap per entry when the graph cannot be built;
        reachable_gaps returns Vec (both callers drop the ?); gap_labels.rs accepts every
        GOAL_GAP_FIELDS label; the block guard's DisputableFailures keeps
        gaps: Vec<(CriterionField, Vec<usize>)> filled by failed_gaps and routes --field reachable
        (control_block.rs is 399 lines and must not grow); failure_guidance names the reachable route;
        reverify_reachable in complete_verification_v2.rs labels each owner's gaps and prints the
        --field reachable --owner-stage dispute command; it reads the plan through
        completed_definitions, so the amended entry is what it checks.
        Adjudication (reachable-adjudication): plan_patch.rs admits and normalizes "reachable"; new
        pub(super) fn accept_question(disputed, field, patches, citations, plan_patch_raw) ->
        Option<String> returns wrong-list, duplicate-index, then reachable_delete_question (a reachable
        Delete needs a citation whose file satisfies crate::context::rank_source::is_test_path);
        verdict.rs validate_accept calls it once, by bare name (the file is 396 lines and must
        shrink); apply.rs disputed_entry names "reachable entry"; new prompt/criterion_reachable.rs
        pub(super) fn build_reachable(input, plan_path, indices, owner) dispatched from prompt.rs.
        Text (text-and-doctrine): the signal's goal-backward section prints each reachable entry with
        [reachable n], n its position in the plan's reachable list.

        PART C: verdict_reuse.rs run_counts is sound (decides requires a passed run; kept.rs eligible
        admits only Complete and Check, so a VerdictComplete run reruns held criteria). Add
        host_verify/tests_kept.rs test a_criterion_held_in_a_failed_run_runs_in_the_verdict_completion and
        a run_counts doc line.

        DOCTRINE this stage makes false (worker text-and-doctrine owns each file): README.md
        dispute-criteria and amend synopses (add reachable), the sentence on --field wiring,
        --field wiring-tests or --field artifacts (add --field reachable and the [reachable n] label),
        and "which resets the stall count and re-queues the stage" (approve releases every budget that
        parked it); skills/loom-plan-writer/SKILL.md field list and label list (applied by retry-bounds row d1);
        skills/loom-plan-writer/references/verification-rules.md amend field list;
        skills/loom-plan-writer/references/v2-contracts.md zero-test guard row (applied by retry-bounds row d1); the --approve help in
        loom/src/cli/types_stage.rs. skills/loom-orchestration/SKILL.md is untouched.

        INVARIANTS: approve changes no filed counter and no audit row, only baselines, so every budget
        reads filed minus baseline and binds again for MAX more filings or cap more verdicts; a refused
        approve transition writes no baseline, resets no on-disk budget and cancels no host job; approve
        runs only under the stage admission lock while no native worker is admitted or unproven and no
        live worker or merge-resolver session exists; a frozen stage's contract respawn count is never
        reset; the amendment cap is charged to the filing stage (dispute-id prefix before ':', else the
        amended stage) and compared with that stage's baseline; a [reachable n] index is the entry's
        position in the plan's reachable list, never its rank among failing entries, and the same index
        is what filing validates and what the verdict patches; a reachable delete is accepted only with a
        cited test-path file; a VerdictComplete run keeps no pass, so a criterion held in the failed run
        it follows runs again.

        Workers (Worker | Role | Tier | Files owned | Brief). Codex runs at most 6 units at once: start
        foundation alone, then budget-ledger, approve-flow, cap-charge, reachable-adjudication, gaps-verify
        and gaps-routes, then text-and-doctrine when a slot frees. A failing test or review finding in
        Codex-written code goes to a Claude fix worker (loom-software-engineer), never back to Codex; a fix
        worker takes a Codex unit's files only after that unit returned.
        - foundation | enum values, CLI value, list helpers | codex terra (--model gpt-6.1-terra --effort medium), first and alone |
          loom/src/models/dispute_criterion.rs, loom/src/cli/types_stage_disputes.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/foundation.md
        - budget-ledger | baselines, spent, filing refusal texts and list lengths | codex astra, algorithmically hard
          (--model gpt-6.2-astra --effort xhigh; budget twice a sol unit; quote the INVARIANTS line) |
          loom/src/models/stage/dispute_budgets.rs, loom/src/stage_service/dispute.rs,
          loom/src/stage_service/dispute_kinds.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/budget-ledger.md
        - approve-flow | lock order, native-worker gate, release function, host-job cancel | codex astra,
          algorithmically hard (--model gpt-6.2-astra --effort xhigh) |
          loom/src/commands/stage/human_review.rs, loom/src/commands/stage/human_review_budgets.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/approve-flow.md
        - cap-charge | amendment cap charged to the filing stage, baseline compare, verdicts_charged | codex astra,
          algorithmically hard (--model gpt-6.2-astra --effort xhigh) |
          loom/src/plan/amendment.rs, loom/src/plan/amendment/apply.rs, loom/src/plan/amendment/charged_tests.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/cap-charge.md
        - reachable-adjudication | plan_patch rule, verdict validation, prompt builder | codex sol
          (--model gpt-6.2-sol --effort high), starts when foundation returns |
          loom/src/orchestrator/adjudication/plan_patch.rs, loom/src/orchestrator/adjudication/plan_patch_tests.rs,
          loom/src/orchestrator/adjudication/verdict.rs, loom/src/orchestrator/adjudication/apply.rs,
          loom/src/orchestrator/adjudication/prompt.rs,
          loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs,
          loom/src/orchestrator/adjudication/prompt/criterion_entry.rs,
          loom/src/orchestrator/adjudication/prompt/tests_kinds.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/reachable-adjudication.md
        - gaps-verify | indexed reachable gaps, unevaluated gaps, label parsing | codex sol
          (--model gpt-6.2-sol --effort high), starts when foundation returns |
          loom/src/verify/goal_backward/reachable.rs, loom/src/verify/goal_backward/reachable_tests.rs,
          loom/src/verify/goal_backward/mod.rs, loom/src/verify/goal_backward/static_gaps.rs,
          loom/src/verify/goal_backward/gap_labels.rs, loom/src/host_verify/child_complete.rs,
          loom/src/host_verify/verdict_reuse.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/gaps-verify.md
        - gaps-routes | block guard, guidance, integration-verify re-run | codex sol
          (--model gpt-6.2-sol --effort high), starts when foundation returns |
          loom/src/stage_service/control_block.rs, loom/src/stage_service/control_block_gaps.rs,
          loom/src/verify/completion/guidance.rs, loom/src/verify/completion/guidance_tests.rs,
          loom/src/verify/completion/complete_verification_v2.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/gaps-routes.md
        - text-and-doctrine | signal label, README and skill sentences, --approve help | codex terra
          (--model gpt-6.1-terra --effort medium), starts when a slot frees |
          loom/src/orchestrator/signals/format/sections/goal_backward_section.rs, loom/src/cli/types_stage.rs,
          skills/loom-plan-writer/references/verification-rules.md |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/text-and-doctrine.md
        - approve-fixtures | fixture-backed tests and convergence of the approve and cap units |
          loom-software-engineer (Codex runs no fixture-backed tests); starts after budget-ledger,
          approve-flow and cap-charge return |
          loom/src/commands/stage/human_review_tests.rs, loom/src/stage_service/dispute_filing_tests.rs,
          loom/src/daemon/server/dispute_kinds_tests.rs, loom/src/daemon/server/dispute_owner_tests.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/approve-fixtures.md
        - route-fixtures | fixture-backed tests and convergence of the reachable route |
          loom-software-engineer (host-job kept fixture, git-backed integration-verify fixture, block-guard
          session fixture); starts after gaps-verify, gaps-routes, reachable-adjudication and
          text-and-doctrine return |
          loom/src/stage_service/control_block_gap_route_tests.rs,
          loom/src/commands/stage/complete_verification_v2_tests.rs, loom/src/host_verify/tests_kept.rs |
          doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/route-fixtures.md
        Contract scaffold lines in commands/stage/mod.rs, stage_service/mod.rs,
        orchestrator/adjudication/mod.rs and verify/goal_backward/mod.rs are the contract writer's;
        gaps-verify keeps the line in goal_backward/mod.rs. Codex units check with cargo check --lib
        --tests filtered to their own paths: an interface a sibling has not written yet is an error outside
        their files and is not theirs to fix. Adding CriterionField::Reachable breaks four exhaustive
        matches outside foundation: plan_patch.rs, prompt.rs and apply.rs (reachable-adjudication) and
        the list-length match in stage_service/dispute.rs (budget-ledger, whose first step replaces it
        with field.entries_in(stage)). The lib compiles again once reachable-adjudication has returned
        and that first step is written; a Codex unit started in that window checks with cargo check
        filtered to its own paths and runs its scoped tests at the end.

        Planned edits of pinned tests: human_review_tests.rs (the freeze-refusal reset test, and
        approval_allows_a_new_freeze_refusal_without_resetting_other_budgets renamed
        approval_releases_every_dispute_budget; new tests approve_refuses_while_a_native_worker_is_admitted,
        approve_cancels_the_stages_host_job, approve_leaves_a_frozen_stage_contract_budget_alone),
        dispute_budgets.rs every_criterion_field test (adds Reachable, count 5), reachable_tests.rs
        missing_node_names_the_symbol, complete_verification_v2_tests.rs aggregated_reachable_reverified_in_iv,
        guidance_tests.rs, control_block_gaps.rs internal test. Must pass unchanged:
        gap_labels_contract_tests.rs, artifacts_contract_tests.rs, cap_error_tests.rs,
        host_verify/kept/tests.rs, loom/tests/session_auth_and_stalls_contracts.rs,
        loom/tests/adjudication_e2e.rs.

        Size limits: stage_service/control_block.rs is 399 lines, orchestrator/adjudication/verdict.rs 396,
        stage_service/dispute.rs 384, orchestrator/adjudication/apply.rs 377: none may pass 400.

        Run cargo fmt before the final review round. Doc comment lines are added, so run the rustdoc
        check. If a ledgered file shrinks, run LOOM_LEDGER_TIGHTEN=1 on the maintainability test
        before the final review and commit loom/maintainability-baseline.txt.
        MEMORY: record mistakes, decisions and surprises with loom memory immediately (subagents report
        theirs to you); never loom knowledge (implementation stage); never Claude Code auto-memory.

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom/src/models/dispute_criterion.rs"
        - "loom/src/cli/types_stage_disputes.rs"
        - "loom/src/cli/types_stage.rs"
        - "loom/src/models/stage/dispute_budgets.rs"
        - "loom/src/commands/stage/human_review.rs"
        - "loom/src/commands/stage/human_review_budgets.rs"
        - "loom/src/commands/stage/human_review_tests.rs"
        - "loom/src/commands/stage/human_review_approve_contract_tests.rs"
        - "loom/src/commands/stage/mod.rs"
        - "loom/src/plan/amendment.rs"
        - "loom/src/plan/amendment/apply.rs"
        - "loom/src/plan/amendment/charged_tests.rs"
        - "loom/src/stage_service/mod.rs"
        - "loom/src/stage_service/dispute.rs"
        - "loom/src/stage_service/dispute_kinds.rs"
        - "loom/src/stage_service/dispute_filing_tests.rs"
        - "loom/src/stage_service/reachable_route_contract_tests.rs"
        - "loom/src/daemon/server/dispute_kinds_tests.rs"
        - "loom/src/daemon/server/dispute_owner_tests.rs"
        - "loom/src/stage_service/control_block.rs"
        - "loom/src/stage_service/control_block_gaps.rs"
        - "loom/src/stage_service/control_block_gap_route_tests.rs"
        - "loom/src/orchestrator/signals/format/sections/goal_backward_section.rs"
        - "loom/src/verify/goal_backward/mod.rs"
        - "loom/src/verify/goal_backward/gap_labels.rs"
        - "loom/src/verify/goal_backward/reachable.rs"
        - "loom/src/verify/goal_backward/reachable_tests.rs"
        - "loom/src/verify/goal_backward/reachable_index_contract_tests.rs"
        - "loom/src/verify/goal_backward/static_gaps.rs"
        - "loom/src/verify/completion/guidance.rs"
        - "loom/src/verify/completion/guidance_tests.rs"
        - "loom/src/verify/completion/complete_verification_v2.rs"
        - "loom/src/commands/stage/complete_verification_v2_tests.rs"
        - "loom/src/host_verify/child_complete.rs"
        - "loom/src/host_verify/verdict_reuse.rs"
        - "loom/src/host_verify/tests_kept.rs"
        - "loom/src/orchestrator/adjudication/mod.rs"
        - "loom/src/orchestrator/adjudication/plan_patch.rs"
        - "loom/src/orchestrator/adjudication/plan_patch_tests.rs"
        - "loom/src/orchestrator/adjudication/verdict.rs"
        - "loom/src/orchestrator/adjudication/apply.rs"
        - "loom/src/orchestrator/adjudication/prompt.rs"
        - "loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs"
        - "loom/src/orchestrator/adjudication/prompt/criterion_entry.rs"
        - "loom/src/orchestrator/adjudication/prompt/tests_kinds.rs"
        - "loom/src/orchestrator/adjudication/reachable_verdict_contract_tests.rs"
        - "skills/loom-plan-writer/references/verification-rules.md"
      before_stage:
        - command: "test -e loom/src/commands/stage/human_review_budgets.rs"
          exit_code: 1
          description: "before the stage: loom/src/commands/stage/human_review_budgets.rs exists is false"
      after_stage:
        - command: "test -e loom/src/commands/stage/human_review_budgets.rs"
          exit_code: 0
          description: "after the stage: loom/src/commands/stage/human_review_budgets.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- commands::stage::human_review commands::stage::complete::complete_verification_v2_tests models::dispute:: models::stage::dispute_budgets stage_service:: plan::amendment:: cli::types_stage::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- verify::goal_backward:: verify::completion:: orchestrator::adjudication:: host_verify::tests_kept host_verify::verdict_reuse host_verify::kept orchestrator::signals::format::sections::goal_backward_section"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo test --manifest-path loom/Cargo.toml --test session_auth_and_stalls_contracts --test adjudication_e2e"
          timeout_secs: 900
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - 'rg -qF "artifacts|reachable" skills/loom-plan-writer/references/verification-rules.md'
        - 'rg -qF "every parking budget released" loom/src/cli/types_stage.rs'
      artifacts:
        - "loom/src/commands/stage/human_review_budgets.rs"
        - "loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs"
        - "loom/src/plan/amendment/charged_tests.rs"
      reachable:
        - symbol: release_budgets
          from: handle_approve
          description: "approve releases every parking budget through the one release function retry-bounds extends"
        - symbol: record_approval
          from: release_budgets
          description: "the release function records the approval baselines that every budget reads"
        - symbol: verdicts_charged
          from: counts_before_approval
          description: "approve reads the verdicts charged to the stage to set its amendment baseline"
        - symbol: count_charged
          from: verdicts_charged
          description: "the audit log is counted by the filing stage, the stage whose cap parks"
        - symbol: unevaluated_gaps
          from: reverify_reachable
          description: "integration-verify turns a source graph it cannot build into one disputable gap per reachable entry"
        - symbol: reachable_delete_question
          from: parse_and_validate_for
          description: "an accept verdict on a reachable dispute passes the delete-needs-a-test rule"
      wiring: []
      contracts:
        - id: approve-releases-every-dispute-kind
          file: loom/src/commands/stage/human_review_approve_contract_tests.rs
          scenario: "A TempDir work dir holding stages/ with stage s1 saved by save_stage: plan_version 2, stage_type Standard, status NeedsHumanReview, session None, one acceptance criterion, no contracts, no sessions recorded, no plan_versions directory, dispute_count 3 and tally finding_disputes, contract_disputes, integrity_disputes, impact_disputes, freeze_refusal_disputes all 3. Call super::human_review::handle_approve(s1, work) (pub(super) after this stage). Reload s1: status Queued, and dispute_budgets::exhausted is false for one value of every DisputeKind variant (Criterion acceptance [0], Findings, Contract, Integrity, ImpactTests, FreezeRefusal) and stage.dispute_budget_exhausted() is false. Then set status CompletedWithFailures with update_stage and call crate::stage_service::handle_dispute_criteria(work, s1, CriterionField::Acceptance, vec![0], reason, None, None): it returns Response::DisputeCreated and the reloaded stage is NeedsAdjudication."
          rejects: "An approve that releases the criterion budget (dispute_count) and the freeze-refusal budget only, leaving the findings, contract, integrity and impact budgets exhausted so the next filing of those kinds escalates straight back to NeedsHumanReview."
        - id: approve-releases-the-amendment-cap
          file: loom/src/commands/stage/human_review_approve_contract_tests.rs
          scenario: 'Return early when crate::process::sandbox_probe::skip_without_plan_locks says plan locks are unavailable. A TempDir with .loom/work/stages and plan.md shaped as plan/amendment/retry_tests.rs fixture (stage a, working_dir ''.'', acceptance [one, two]) plus loom.adjudication.max_amendments_per_stage: 1; stage a saved with status NeedsHumanReview and no session. apply_amendment(plan, work, replace acceptance index 0, dispute_id Some("1")) succeeds; the same with dispute_id Some("2") fails and is_amendment_cap_error holds. handle_approve(a, work) succeeds. An amendment with dispute_id Some("3") then succeeds, and one with Some("4") fails with is_amendment_cap_error.'
          rejects: "An approve that zeroes stage.tally.amendments_applied, which the cap never reads (it counts distinct verdict ids in the plan_versions audit log), so the amendment after approval still fails with AmendmentCapExceeded."
        - id: reachable-gap-keeps-its-plan-index
          file: loom/src/verify/goal_backward/reachable_index_contract_tests.rs
          scenario: 'Two in-memory graphs built as reachable_tests.rs crate_graph does (extract_file with registry(), FileEntry::from_extraction, resolve_graph, WorktreeGraph with degraded None): a Rust one with src/main.rs where main calls run and orphan is never called, and a Python one with app/main.py defining main() that calls run(), run() and orphan(). For each graph, verify_reachable on three ReachableCheck entries [run from main, orphan from main, run from main] returns exactly one gap; its description starts with ''[reachable 1] '', and goal_gap_ids of the string "Goal-backward verification failed for stage ''s1'': " followed by that description equals ["reachable-1"].'
          rejects: "An implementation that labels gaps after the filter that drops passing entries, so the only failing entry is labelled [reachable 0] and a dispute naming it would patch the first entry instead."
        - id: reachable-index-is-checked-against-the-reachable-list
          file: loom/src/stage_service/reachable_route_contract_tests.rs
          scenario: "A TempDir work dir with stage s1 saved by save_stage: status CompletedWithFailures, one acceptance criterion, three reachable entries (symbol, from, description strings), no session. handle_dispute_criteria(work, s1, CriterionField::Reachable, vec![2], reason, None, None) returns Response::DisputeCreated. On a second fresh fixture of the same shape, vec![3] returns Response::Error whose message contains 'out of range for --field reachable'."
          rejects: "A filing check that measures a reachable index against another list (the acceptance list in a copied match arm), so index 2 of the three reachable entries is refused."
        - id: failed-reachable-entry-refuses-a-block
          file: loom/src/stage_service/reachable_route_contract_tests.rs
          scenario: "The fixture of stage_service/control_block_agent_tests.rs rebuilt in the contract file: TempDir with handoffs/, Session id session-blk, stage stage-blk Executing with that session and two reachable entries saved; a signed ToolFailed completion attempt recorded through crate::handoff::record_attempt_handoff with criteria results goal-backward failed and reachable-1 failed (as record_with builds it). handle_agent_block_for_session(work, stage-blk, reason, None) returns Response::Error whose message contains 'dispute-criteria stage-blk --field reachable --criterion-index 1 --reason', and the stage is still Executing."
          rejects: "A block guard that does not read reachable-<n> outcomes, so the agent's block goes through and the stage parks for an operator on a check a dispute could answer."
        - id: reachable-delete-needs-a-test-citation
          file: loom/src/orchestrator/adjudication/reachable_verdict_contract_tests.rs
          scenario: "kind = DisputeKind::criterion(CriterionField::Reachable, vec![1]). An accept verdict JSON with reasoning, plan_patch {field: reachable, patches: [{op: delete, index: 1}], reason} and one citation whose file is src/lib.rs: parse_and_validate_for(raw, &kind) is ValidationOutcome::Verdict(DisputeVerdict::NeedsMoreEvidence) with a question mentioning a test. The same verdict citing tests/test_reach.py is ValidationOutcome::Verdict(DisputeVerdict::Accept) whose plan_patch field is reachable. A replace at index 1 with value '{symbol: run, from: main, description: d}' citing only src/lib.rs is Accept."
          rejects: "A validator that treats a reachable delete like any other list's delete and accepts it on production-file citations alone, so the cheapest verdict removes the check."
      harness: []
    - id: signal-defects
      name: "Signal defects: budget copy, merge rules, one memory section, freeze clears feedback"
      summary: >-
        Fixes four live signal defects: the subagent budget copy that denies the orchestrator kills and
        re-queues, the contradictory merge-signal rules, the two memory sections with a turn-1 empty-memory
        warning (also shown to knowledge stages), and the adjudicator feedback notice that is never cleared
        when a freeze passes.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Plan reference: PLAN-loom-priority-fixes, stage signal-defects. Bugs #2, #4, #9 and the freeze-time
        feedback clearing. Everything is under loom/src/orchestrator/signals unless a path says otherwise.
        Full design: doc/plans/briefs/loom-priority-fixes/signal-defects/stage.md.

        BEHAVIOUR TO BUILD
        1. Budget copy (format/helpers.rs, pub(crate) fn format_subagent_timeout_section(timeout_secs: u64) -> String,
        signature unchanged). The text states: the heartbeat budget; a worker started in the foreground needs no
        watch; workers started with run_in_background: true (and Codex workers) use the one owned loom subagents
        watch; the budget is an idle threshold, never a deadline on the subagent's own work, and a stall is no proof
        of death; after the budget loom warns; after STALL_ESCALATION_MULTIPLIER budgets of silence loom kills the
        session, writes a stall handoff and re-queues the stage; after MAX_STALL_RECOVERIES such recoveries the stage
        parks for human review; a session that never made a tool call parks after one budget; the holds that keep a
        kill back; and that a running loom stage complete extends the line to its own allowance. Numbers come from
        crate::orchestrator::monitor::stall_line::STALL_ESCALATION_MULTIPLIER and
        crate::orchestrator::core::MAX_STALL_RECOVERIES, never typed. The holds are a private
        const STALL_HOLDS: &[&str] joined by one helper, so the later stage subagent-handback-consumers appends its
        entry. The four entries at HEAD: a running host job of this stage; a foreground command whose CPU time is
        still growing; a native Codex worker that has not stopped; a completion blocker recorded for this stage.
        The copy never names a Claude-subagent hold (it does not exist at HEAD). The words ADVISORY and
        "never kills or retries" are gone.
        2. Merge rules (section_formatters.rs, merge.rs): format_execution_rules_section() takes no argument and
        emits only the pointer to ~/.claude/CLAUDE.md plus a pointer to the Important section; "Ask the user",
        "Use TodoWrite", "Do NOT modify code" and "Preserve intent" leave it. merge.rs has one non-test caller.
        3. Feedback gate (generate.rs): has_disputes is renamed stage_feedback_due, keeps its five counters and
        gets a comment saying freeze_refusal_disputes is excluded on purpose (that notice is written for the
        contract writer and ends in loom stage contracts freeze). loom/src/stage_service/contracts.rs
        freeze_with_reports calls crate::orchestrator::adjudication::feedback::clear_feedback(&work_dir, stage_id)
        right after store::write_freeze succeeds and logs tracing::warn! on failure (the file holds 389 lines; the
        formatted call is nine lines; report instead of passing 400). contract.rs comment at lines 101-103 is
        rewritten to match.
        4. One memory section (format/sections/recitation.rs): single "## Stage Memory". For Standard and
        IntegrationVerify: the memory block, or when memory is absent and EmbeddedContext::is_resumed() the
        paragraph "No memory entries are recorded for this stage although earlier work exists. Record what you
        learned before completing; each entry is advice to your future self."; then const MEMORY_TRIGGER_TABLE
        (STAGE_MEMORY_TABLE from semi_stable.rs moved without changing a byte after its heading); then one line
        naming loom memory list --stage {id} and loom memory show --all. MEMORY_COMMANDS_HEAD, MEMORY_COMMANDS_TAIL,
        push_memory_commands and section_boxes.rs append_empty_memory_box are deleted; semi_stable.rs emits no
        memory section for Standard or IntegrationVerify. For Knowledge and KnowledgeDistill the section is the
        heading and one paragraph naming loom memory pending --group, loom memory show --all and loom knowledge
        update, with no table, no command list, no empty-memory paragraph, resumed or not.
        EmbeddedContext (types.rs) gains pub recovered: bool and pub fn is_resumed(&self) -> bool, true when
        recovered, parsed_handoff or handoff_content is set; recovery_format.rs passes the recitation a context
        with recovered: true. format_recitation_section keeps its two-argument signature.
        5. README.md: the subagent_timeout_secs table row and the recitation sentence about recovery signals
        stop contradicting 1 and 4.

        OUT OF SCOPE (leave exactly as is): every prefix block, the other section boxes and their text, de-shouting,
        loom/src/ example paths, BLOCK-A to BLOCK-F bytes, STABLE_PREFIX_MAX_BYTES and the other size caps.

        PUBLIC SURFACE THE CONTRACTS CALL (loom/tests/signal_defects_contracts.rs, black box):
        loom::orchestrator::signals::{format_signal_with_metrics, generate_recovery_signal, RecoverySignalContent,
        EmbeddedContext}. Asserted: exactly one "## Stage Memory" in every signal; the paragraph starting "No memory
        entries are recorded for this stage" is present on a recovery signal and on a fresh signal built with a
        handoff, absent on a plain fresh signal, absent from a knowledge-distill signal (fresh and recovered), whose
        single "## Stage Memory" has no loom memory note and no U+250C; the budget section for subagent_timeout_secs
        450 and 900 carries "1350s" and "2700s", "After 2 such recoveries", "kills the session" and no "ADVISORY".

        INVARIANTS: the empty-memory paragraph appears if and only if memory is empty and
        EmbeddedContext::is_resumed() holds, once per signal, and never in a Knowledge or KnowledgeDistill signal;
        every signal carries exactly one ## Stage Memory of its own (a quoted earlier handoff may hold another); the numbers in the budget copy are computed from the
        constants the monitor decides with and every hold the copy names exists in code at the commit under test;
        the stage-signal feedback gate counts exactly the five implementer-facing counters and the freeze handover
        clears the refusal notice; merge signals state each rule once and none contradicts "Nobody watches this
        terminal".

        WORKERS (files disjoint; every path under loom/src/orchestrator/signals/ unless stated)
        w1-baseline, loom-software-engineer (two spawns; off Codex: fixture-backed tests): format/sections_contract_tests.rs, tests_size.rs.
        Brief doc/plans/briefs/loom-priority-fixes/signal-defects/w1-baseline.md.
        w2-budget-copy, codex terra: format/helpers.rs. Brief .../w2-budget-copy.md.
        w3-merge-rules, codex terra: section_formatters.rs, merge.rs, tests_merge.rs. Brief .../w3-merge-rules.md.
        w4-feedback, codex terra: generate.rs, generate_feedback_tests.rs, contract.rs, and under loom/src/stage_service/:
        contracts.rs, contracts_choices_tests.rs. Brief .../w4-feedback.md.
        w5-memory, codex sol: types.rs, format/sections/recitation.rs, format/sections/semi_stable.rs,
        format/section_boxes.rs, recovery_format.rs, recovery_sections.rs, tests_cache.rs, recovery_signal_tests.rs. Brief .../w5-memory.md.
        ORDER: w1 pass 1 (removes the STAGE_MEMORY_TABLE import so the lib test binary compiles after w5 deletes the
        table); then w2, w3, w4, w5 in parallel; then w1 pass 2 (re-records digests, sets the floor ceiling,
        runs the scoped modules); then a fix round by fresh loom-software-engineer spawns for any failing test in a
        file a Codex row wrote (never back to Codex); then one review round.

        FROZEN CONTRACT FILE (read-only for every worker): loom/tests/signal_defects_contracts.rs.

        REVIEW: one loom-code-reviewer round over all six dimensions. Reviewer extras: no hold named in the budget
        copy that is absent from recover_hung.rs, recover_hung_forward.rs or the monitor; no text names cargo or npm
        for non-Rust projects; the memory table text is unchanged after its heading line; every prefix block and
        every other box is unchanged; every file in files: is in the diff or was read.

        SURFACES THAT RESTATE THE CHANGED DOCTRINE: README.md (the two sentences in brief w6-doctrine.md, applied by knowledge-distill), signals/contract.rs comment (w4-feedback).
        Reported, not edited here: loom-hooks/post-tool-use.sh and commit-guard.sh stay true; doc/loom/knowledge
        architecture/signal-generation.md and patterns/subagent-hierarchy.md restate the removed text.

        MEMORY: record mistakes/decisions/surprises via loom memory immediately; NEVER loom knowledge
        (implementation stage); NEVER auto-memory. Record a stale-knowledge note for architecture/signal-generation.md
        (## Stage Memory in the semi-stable section, recitation box, budget text) and patterns/subagent-hierarchy.md
        ("hung warning stays advisory only").

        ESTIMATE: about 80 minutes on the slowest chain (w1 pass 1 10, wave 25, w1 pass 2 25, review 20), 250,000 tokens.

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom/src/orchestrator/signals/format/helpers.rs"
        - "loom/src/orchestrator/signals/section_formatters.rs"
        - "loom/src/orchestrator/signals/merge.rs"
        - "loom/src/orchestrator/signals/tests_merge.rs"
        - "loom/src/orchestrator/signals/generate.rs"
        - "loom/src/orchestrator/signals/generate_feedback_tests.rs"
        - "loom/src/orchestrator/signals/contract.rs"
        - "loom/src/stage_service/contracts.rs"
        - "loom/src/stage_service/contracts_choices_tests.rs"
        - "loom/src/orchestrator/signals/types.rs"
        - "loom/src/orchestrator/signals/format/sections/recitation.rs"
        - "loom/src/orchestrator/signals/format/sections/semi_stable.rs"
        - "loom/src/orchestrator/signals/format/section_boxes.rs"
        - "loom/src/orchestrator/signals/recovery_format.rs"
        - "loom/src/orchestrator/signals/recovery_sections.rs"
        - "loom/src/orchestrator/signals/tests_cache.rs"
        - "loom/src/orchestrator/signals/recovery_signal_tests.rs"
        - "loom/src/orchestrator/signals/format/sections_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/tests/signal_defects_contracts.rs"
      before_stage:
        - command: "test -e loom/tests/signal_defects_contracts.rs"
          exit_code: 1
          description: "before the stage: loom/tests/signal_defects_contracts.rs exists is false"
      after_stage:
        - command: "test -e loom/tests/signal_defects_contracts.rs"
          exit_code: 0
          description: "after the stage: loom/tests/signal_defects_contracts.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals:: stage_service::contracts::contracts_choices::tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test signal_defects_contracts --test doctrine_guard_contracts"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test signal_replay -- --ignored"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - "rg -qF STALL_ESCALATION_MULTIPLIER loom/src/orchestrator/signals/format/helpers.rs"
        - "rg -qF stage_feedback_due loom/src/orchestrator/signals/generate.rs"
        - "rg -qF is_resumed loom/src/orchestrator/signals/format/sections/recitation.rs"
      artifacts:
        - "loom/tests/signal_defects_contracts.rs"
      reachable:
        - symbol: is_resumed
          from: format_recitation_section
          description: "the empty-memory paragraph is gated on the signal being resumed"
        - symbol: clear_feedback
          from: freeze_with_reports
          description: "a passing freeze removes the refusal notice written for the contract writer"
      wiring: []
      contracts:
        - id: one-memory-section-warning-only-when-resumed
          file: loom/tests/signal_defects_contracts.rs
          scenario: "renders standard, integration-verify and knowledge-distill fresh signals with empty memory, a fresh signal whose EmbeddedContext carries a handoff, a crash recovery signal through generate_recovery_signal in a temp work dir, and a recovered knowledge-distill signal; counts the heading ## Stage Memory in each, looks for the paragraph starting No memory entries are recorded, and checks the distill signals for loom memory note and U+250C"
          rejects: "an implementation that gates the warning on empty memory alone (still warning on turn 1), deletes it from recovery, leaves the semi-stable memory table beside the recited section (two Stage Memory headings), or leaves a command list or the warning in a distill signal"
        - id: budget-copy-numbers-come-from-the-monitor
          file: loom/tests/signal_defects_contracts.rs
          scenario: "renders a standard signal with EmbeddedContext.subagent_timeout_secs 450 and then 900 and reads the Subagent Response Budget section: 1350s and 2700s, After 2 such recoveries, kills the session, no ADVISORY"
          rejects: "copy with the old 900 and 300 second figures typed in, or one that still tells the stage agent recovery stays with it"
      harness: []
    - id: outer-wall-closures
      name: "Close the bypass, web-tool and knowledge-write walls"
      summary: >-
        Every session capsule disables bypass mode and denies WebFetch and WebSearch unless the
        plan opts in per host inside its own network grant. Only knowledge and knowledge-distill
        stages and merge resolvers can write the knowledge directory, and completion rejects a
        knowledge diff in a standard or integration-verify stage.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1500
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Proposal 9.3 items 5 (second bullet), 6 (web tools), 9 (knowledge), 9.5 row 1, Bug #5 and
        addendum 3.5 (web tools, knowledge write ban). Read the plan prose section "Stage:
        outer-wall-closures" first (this YAML is authoritative where they differ) and the briefs
        under doc/plans/briefs/loom-priority-fixes/outer-wall-closures/. The stage depends on no
        other stage; leave the home package-cache grants in sandbox/settings/policy.rs and
        sandbox/mod.rs untouched and edit only the knowledge, bypass and web lines.

        1 BYPASS. session_settings/contents.rs capsule_settings sets
          permissions.disableBypassPermissionsMode = "disable" for every SessionType (Stage,
          Contract, Knowledge, Merge, Adjudication) after build_settings.
          sandbox/settings.rs generate_settings_json is unchanged.
        2 WEB TOOLS. Claude Code evaluates permission rules deny, then ask, then allow; an allow
          cannot carve an exception out of a deny, a bare WebFetch deny removes the tool, and a
          WebFetch(domain:...) rule in settings also adds its host to the sandbox's allowed
          domains. So: pub(crate) const SESSION_WEB_DENIES: [&str; 2] = ["WebFetch", "WebSearch"]
          in contents.rs, read only by capsule_deny_rules; SESSION_TOOL_DENIES is NOT changed
          (plan_session/sandbox/permissions.rs tool_denies chains it into every planner session,
          where Authoring and Pressure ask WebFetch and allow WebSearch, and a deny outranks
          both). models/stage/sandbox_config.rs NetworkConfig gains #[serde(default)] pub
          web_tools: Vec<String>, each entry exactly WebSearch or WebFetch(domain:<host>), <host>
          at most 253 bytes, an optional single leading *., then labels of 1 to 63 bytes of
          a-z0-9- (not starting or ending with -) joined by dots; no uppercase, port, scheme,
          trailing dot or bare *. New models/stage/web_tools.rs (mod web_tools; in
          models/stage/mod.rs) holds inherent NetworkConfig methods: web_search_enabled(&self) ->
          bool, web_fetch_hosts(&self) -> Vec<&str> (valid and covered entries only) and
          web_tool_errors(&self) -> Vec<String>. Coverage over allowed_domains plus
          additional_domains of the same section: host h is covered when a domain d equals h, or
          d is *, or d starts with *. and base(h) (h without its own leading *.) ends with a dot
          plus d's suffix. docs.rs is covered by *.rs; rs is not; *.docs.rs is covered by *.rs
          and by *.docs.rs but not by docs.rs. Messages: malformed: "web_tools entry '<entry>' is
          not valid; use WebSearch or WebFetch(domain:<host>) with a lower-case DNS name or
          *.<name>"; uncovered: "web_tools entry '<entry>' names a host outside
          sandbox.network.allowed_domains and additional_domains; Claude Code adds a WebFetch
          domain rule to the sandbox's allowed hosts, so it must not widen them". New
          session_settings/contents/web_tools.rs: pub(super) struct WebOptIns { pub fetch_rules:
          Vec<String>, pub search: bool } and pub(super) fn web_opt_ins(network: &NetworkConfig)
          -> WebOptIns. capsule_deny_rules pushes WebSearch unless search and WebFetch unless
          fetch_rules is non-empty; capsule_settings extends /permissions/allow with fetch_rules
          and, when search, WebSearch. plan/schema/validation/sandbox_rules.rs
          validate_network_config pushes one ValidationError per web_tool_errors() message, plan
          and stage level. SendMessage and ListAgents stay allowed (the launch wrapper exports
          CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1 for every kind). Residual: once a host is opted
          in the bare WebFetch deny is gone, so an unlisted WebFetch host has no allow rule and
          falls to the permission mode (no hook guards WebFetch at HEAD).
        3 KNOWLEDGE WRITE ACCESS. sandbox/config.rs: pub enum KnowledgeAccess { Write, ReadOnly };
          pub fn knowledge_access(stage_type: StageType, kind: SessionType) -> KnowledgeAccess
          (Write for a Merge session of any stage type, and for Stage or Knowledge sessions of
          Knowledge and KnowledgeDistill stages; ReadOnly for everything else); pub fn
          merge_config_for(plan, stage_config, stage_type, kind: SessionType, docs_root);
          merge_config keeps its signature and delegates with SessionType::Stage;
          apply_knowledge_access replaces apply_knowledge_write_grant; pub(crate) fn
          grants_knowledge_write(config) -> bool. sandbox/mod.rs re-exports knowledge_access,
          KnowledgeAccess, merge_config_for and stage_sandbox_for. ReadOnly removes knowledge
          allow_write entries and deny_write entries at or beneath the directory (component
          boundary), then pushes one deny_write entry spelled as the directory (root.knowledge(),
          no glob) unless an authored deny_write entry with no glob character equals the
          directory or an ancestor of it. sandbox/merge_resolver.rs: stage_sandbox_for(work_dir,
          stage, kind); stage_sandbox keeps its signature; worktree_write_denies merges with
          SessionType::Merge. launch/prepare.rs session_sandbox calls stage_sandbox_for.
          sandbox/settings.rs edit_deny_rules and sandbox/settings/policy.rs filesystem_settings
          drop a knowledge deny only when grants_knowledge_write(config); denyWrite carries the
          entry as written, permissions.deny carries Edit(<entry>) for a glob entry and
          Edit(<entry>/**) for the bare directory. models/stage/sandbox_config.rs: replace the
          false comment (no file guard enforces this; the OS sandbox, the Edit deny and the
          completion check do); default_deny_read drops ../../**, ../.worktrees/** and the
          ../.loom/work/ prefix. sandbox_rules.rs: a plan or stage deny_read entry containing ../
          is an error; the knowledge deny_write warning fires only for knowledge and
          knowledge-distill stages (stage level) or plans holding one (plan level).
        4 COMPLETION. verify/completion/knowledge.rs check(worktree, target, stage: &Stage): a
          Standard or IntegrationVerify stage whose diff since the merge base touches the
          knowledge directory of the configured docs root fails with
          verify/completion/knowledge_scope.rs knowledge_scope_refusal(stage, target, paths) ->
          anyhow::Error (states the rule, lists up to 8 paths then "and N more", says the
          session sandbox cannot write that directory so the change came from outside it, names
          the routes: a worker outside the sandbox reverts it, or loom stage block, or a
          stale-knowledge memory note). Both call sites (verify/completion/mod.rs
          run_checks_with, which the host-verify child reaches through run_completion_checks, and
          static_gates.rs run_gates) pass the stage. commands/knowledge/grant_hint.rs
          explain_denied wraps a permission-denied or read-only-filesystem error of loom
          knowledge update, replace-section and delete-section with the memory-note alternative.
        5 DOCTRINE (this stage owns these sentences): skills/loom-plan-writer/SKILL.md line 348,
          skills/loom-plan-writer/references/sandbox.md (web_tools), README.md (the knowledge
          note near line 1475, the capsule tool-deny sentence, the sandbox YAML sample, the
          Permission Mode paragraph), the StageType::IntegrationVerify doc comment in
          models/stage/kinds.rs. Knowledge files are not edited by this stage.

        INVARIANTS: every capsule (stage, contract, knowledge, merge, adjudication) carries
        disableBypassPermissionsMode "disable"; WebFetch and WebSearch are denied in every
        launched capsule unless the section's web_tools opts in, a WebFetch opt-in never emits
        the bare deny and never names a host outside the same section's own domain grant, and
        SESSION_TOOL_DENIES never holds either tool; knowledge write access is decided in exactly
        one function from (stage type, session kind), a merged config grants or denies the
        directory and never both, a merge session always holds the grant and its guarded globs
        never include the directory, a deny is never emitted beneath another emitted deny
        directory; the completion rejection keys on stage type only, never on declared files and
        never on path spelling alone, so a configured docs root is covered.

        Workers (disjoint files; briefs under doc/plans/briefs/loom-priority-fixes/outer-wall-closures/):
        | Worker | Role | Tier | Files owned |
        | web-grammar | web_tools key, host grammar and coverage as NetworkConfig methods, dead ../ read defaults, three struct literals | codex astra, algorithmically hard | loom/src/models/stage/sandbox_config.rs, loom/src/models/stage/web_tools.rs, loom/src/models/stage/mod.rs, loom/src/sandbox/settings/tests.rs |
        | web-opt-in | bypass key, web denies and allows, validation call, ../ read-deny error, warning scope | codex astra, algorithmically hard | loom/src/orchestrator/terminal/launch/session_settings/contents.rs, loom/src/orchestrator/terminal/launch/session_settings/contents/web_tools.rs, loom/src/plan/schema/validation/sandbox_rules.rs |
        | knowledge-access | KnowledgeAccess, knowledge_access, merge_config_for, apply_knowledge_access, grants_knowledge_write (pub(crate) fn grants_knowledge_write(config: &MergedSandboxConfig) -> bool in sandbox/config.rs), merge resolver kind, session_sandbox | codex astra, algorithmically hard | loom/src/sandbox/config.rs, loom/src/sandbox/mod.rs, loom/src/sandbox/merge_resolver.rs, loom/src/orchestrator/terminal/launch/prepare.rs |
        | knowledge-emitters | contradiction guard in edit_deny_rules and filesystem_settings (calls grants_knowledge_write) | codex astra, algorithmically hard | loom/src/sandbox/settings.rs, loom/src/sandbox/settings/policy.rs |
        | completion-rejection | knowledge::check stage argument, refusal text, call sites | codex astra, algorithmically hard | loom/src/verify/completion/knowledge.rs, loom/src/verify/completion/knowledge_scope.rs, loom/src/verify/completion/mod.rs, loom/src/verify/completion/static_gates.rs |
        | knowledge-hint | explain_denied and its call sites | codex terra | loom/src/commands/knowledge/mod.rs, loom/src/commands/knowledge/grant_hint.rs |
        | doctrine | four doctrine surfaces | codex terra | skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/sandbox.md, loom/src/models/stage/kinds.rs |
        | converge | flipped pinned tests, new unit tests, contract convergence; fixture-backed test convergence, Codex runs no fixture tests | loom-software-engineer | loom/src/sandbox/config/tests.rs, loom/src/plan/schema/tests/validation_tests.rs, loom/src/plan/schema/validation/criterion_hazards/docs_root_tests.rs, loom/src/orchestrator/terminal/launch/tests_launch_capsule.rs, loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs, loom/src/orchestrator/terminal/launch/tests_capsule.rs, loom/src/orchestrator/signals/generate_missing_allow_write_tests.rs |
        After the codex units return, converge also edits every codex-written file, only to make a failing test or
        contract pass.
        Order: web-grammar first and alone (the frozen lib contracts name NetworkConfig::web_tools,
        so the lib test binary does not compile before it lands); then web-opt-in,
        knowledge-access, knowledge-emitters, completion-rejection, knowledge-hint and doctrine
        together (six Codex units); converge
        starts after every codex row returns and takes ownership of the codex-written files then.
        Codex rows run no test that builds git fixtures; they compile with
        cargo check --manifest-path loom/Cargo.toml --all-targets (an error naming only
        loom/tests/knowledge_grant_contracts.rs is expected until knowledge-access and knowledge-emitters land).

        MEMORY: record each non-obvious decision with loom memory decision (the SESSION_WEB_DENIES
        split, the web_tools coverage rule and its single parser in models/stage/web_tools.rs, the
        completion refusal routes), each surprise with loom memory note. Knowledge files are not
        edited in this stage; record each stale claim with loom memory note
        "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction:
        <text>" for: doc/loom/knowledge/mistakes/sandbox-and-settings.md "Knowledge Prose
        Staleness" step 2 (names worktree-file-guard.sh as the knowledge guard; the OS sandbox,
        the Edit deny and the completion check do), the knowledge entries that say every stage
        sandbox grants doc/loom/knowledge/** (find them with rg -n
        'apply_knowledge_write_grant|every stage.*knowledge' doc/loom/knowledge), and any entry
        that lists WebFetch or WebSearch as allowed in stage capsules. Never Claude Code
        auto-memory.

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom/src/models/stage/sandbox_config.rs"
        - "loom/src/models/stage/web_tools.rs"
        - "loom/src/models/stage/mod.rs"
        - "loom/src/sandbox/settings/tests.rs"
        - "loom/src/orchestrator/terminal/launch/session_settings/contents.rs"
        - "loom/src/orchestrator/terminal/launch/session_settings/contents/web_tools.rs"
        - "loom/src/plan/schema/validation/sandbox_rules.rs"
        - "loom/src/sandbox/config.rs"
        - "loom/src/sandbox/mod.rs"
        - "loom/src/sandbox/merge_resolver.rs"
        - "loom/src/sandbox/settings.rs"
        - "loom/src/sandbox/settings/policy.rs"
        - "loom/src/orchestrator/terminal/launch/prepare.rs"
        - "loom/src/verify/completion/knowledge.rs"
        - "loom/src/verify/completion/knowledge_scope.rs"
        - "loom/src/verify/completion/mod.rs"
        - "loom/src/verify/completion/static_gates.rs"
        - "loom/src/commands/knowledge/mod.rs"
        - "loom/src/commands/knowledge/grant_hint.rs"
        - "skills/loom-plan-writer/SKILL.md"
        - "skills/loom-plan-writer/references/sandbox.md"
        - "loom/src/models/stage/kinds.rs"
        - "loom/src/sandbox/config/tests.rs"
        - "loom/src/plan/schema/tests/validation_tests.rs"
        - "loom/src/plan/schema/validation/criterion_hazards/docs_root_tests.rs"
        - "loom/src/orchestrator/terminal/launch/tests_launch_capsule.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule.rs"
        - "loom/src/orchestrator/signals/generate_missing_allow_write_tests.rs"
        - "loom/src/verify/completion/knowledge_contract_tests.rs"
        - "loom/src/orchestrator/terminal/launch/outer_wall_contract_tests.rs"
        - "loom/src/plan/schema/validation/sandbox_rules/web_tools_contract_tests.rs"
        - "loom/tests/knowledge_grant_contracts.rs"
      before_stage:
        - command: "test -e loom/src/verify/completion/knowledge_scope.rs"
          exit_code: 1
          description: "before the stage: loom/src/verify/completion/knowledge_scope.rs exists is false"
      after_stage:
        - command: "test -e loom/src/verify/completion/knowledge_scope.rs"
          exit_code: 0
          description: "after the stage: loom/src/verify/completion/knowledge_scope.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- sandbox:: models::stage:: plan::schema:: orchestrator::terminal::launch:: orchestrator::signals:: verify::completion:: commands::knowledge:: plan_session::sandbox"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test knowledge_grant_contracts --test plan_session_sandbox_contracts --test sandbox_route_contracts --test daemon_completion_contracts --test daemon_owned_commits_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration -- capsule::"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 900
      artifacts:
        - "loom/src/verify/completion/knowledge_scope.rs"
        - "loom/src/commands/knowledge/grant_hint.rs"
        - "loom/src/models/stage/web_tools.rs"
        - "loom/src/orchestrator/terminal/launch/session_settings/contents/web_tools.rs"
      reachable:
        - symbol: knowledge_access
          from: merge_config_for
          description: "the session kind and stage type decide the knowledge grant in the one merge function"
        - symbol: stage_sandbox_for
          from: session_sandbox
          description: "a launched session's capsule is merged for its own session kind"
        - symbol: knowledge_scope_refusal
          from: run_checks_with
          description: "completion rejects a knowledge diff of a non-knowledge stage; the host-verify child and the in-process path both run run_checks_with"
        - symbol: run_checks_with
          from: run_completion_checks
          description: "the daemon-run host-verify child reaches the knowledge check"
        - symbol: knowledge_scope_refusal
          from: run_gates
          description: "loom check --static rejects the same diff"
        - symbol: explain_denied
          from: update
          description: "a sandbox-denied knowledge write names the memory alternative"
        - symbol: web_opt_ins
          from: capsule_settings
          description: "every capsule applies the plan's web opt-ins"
        - symbol: web_tool_errors
          from: validate_network_config
          description: "plan validation rejects a malformed or uncovered web_tools entry"
      wiring: []
      contracts:
        - id: bypass-mode-disabled-for-every-kind
          file: loom/src/orchestrator/terminal/launch/outer_wall_contract_tests.rs
          scenario: "for each of ALL_KINDS (Stage, Knowledge, Merge, Adjudication) chained with Contract, write_capsule from tests_session_settings writes a capsule with default_sandbox() for a session in checkout().worktree and in checkout().repo; read_capsule's /permissions/disableBypassPermissionsMode equals the string disable"
          rejects: "setting disableBypassPermissionsMode only on the Stage kind, or only through generate_settings_json, so merge, knowledge, adjudication or contract capsules still allow bypass mode"
        - id: web-tools-are-opt-in-by-host
          file: loom/src/orchestrator/terminal/launch/outer_wall_contract_tests.rs
          scenario: "a Stage capsule and a Merge capsule written with default_sandbox() have WebFetch and WebSearch in /permissions/deny and no WebFetch rule in /permissions/allow; the same Stage capsule written with network.allowed_domains ['docs.rs'] and network.web_tools ['WebFetch(domain:docs.rs)'] has WebFetch(domain:docs.rs) in /permissions/allow, no bare WebFetch in /permissions/deny and WebSearch still in /permissions/deny; with allowed_domains ['docs.rs'] and web_tools ['WebFetch(domain:evil.example)'] (uncovered) both tools stay denied and nothing is added to allow; with network.web_tools ['WebSearch'] and no WebFetch entry WebFetch is denied and WebSearch is neither denied nor missing from allow; with network.allowed_domains ['docs.rs'] and no web_tools both tools stay denied; SendMessage and ListAgents are in no capsule's /permissions/deny; crate::orchestrator::terminal::launch::session_settings::contents::SESSION_TOOL_DENIES holds neither WebFetch nor WebSearch"
          rejects: "adding the web tools to SESSION_TOOL_DENIES (planner sessions chain it and lose their WebFetch ask and WebSearch allow), emitting the bare WebFetch deny next to a domain allow (the deny wins and the opt-in is dead), re-allowing the tools whenever any domain is granted, or emitting an uncovered host the validation would have rejected"
        - id: a-web-opt-in-must-be-covered-by-the-network-grant
          file: loom/src/plan/schema/validation/sandbox_rules/web_tools_contract_tests.rs
          scenario: "sandbox validation of a stage network section and of a plan network section: web_tools ['WebFetch(domain:docs.rs)'] with allowed_domains ['docs.rs'] passes; the same with allowed_domains ['*.rs'] passes; with allowed_domains [] and additional_domains ['docs.rs'] passes; with allowed_domains ['crates.io'] it is an error naming the entry; 'WebFetch(domain:*)', 'WebFetch', 'WebFetch(docs.rs)', 'webfetch(domain:docs.rs)' and 'WebFetch(domain:Docs.rs)' are errors; 'WebFetch(domain:rs)' with allowed_domains ['*.rs'] is an error; 'WebFetch(domain:*.docs.rs)' with allowed_domains ['docs.rs'] is an error; 'WebSearch' passes with no domains at all"
          rejects: "an opt-in that silently widens the stage's Bash egress (Claude Code adds a WebFetch domain rule to the sandbox's allowed hosts), or a validator that accepts a bare or wildcard-only host, an apex under a wildcard grant, or a wildcard host under a literal grant"
        - id: knowledge-access-by-session
          file: loom/tests/knowledge_grant_contracts.rs
          scenario: "with a project docs root named docs, merges the sandbox for every (stage type, session kind) pair of Standard, IntegrationVerify, Knowledge, KnowledgeDistill against Stage, Merge, Adjudication, Contract, with a plan that authors the deny_write entry docs/loom/knowledge/**; asserts Standard and IntegrationVerify with Stage hold a deny_write entry docs/loom/knowledge and no knowledge allow_write, Knowledge and KnowledgeDistill with Stage hold docs/loom/knowledge/** in allow_write and no knowledge deny, a Merge session of a Standard stage holds the grant, and Adjudication and Contract sessions of a KnowledgeDistill stage hold the deny"
          rejects: "a grant keyed only to the stage type (a Standard stage's merge resolver loses write access and cannot regenerate INDEX.md) or keyed only to the session kind (a distill stage's adjudicator keeps it), or a deny and grant spelled with a hard-coded doc root"
        - id: knowledge-deny-reaches-emitted-settings
          file: loom/tests/knowledge_grant_contracts.rs
          scenario: "generates the settings JSON for the merged Standard-stage config, the IntegrationVerify config and the KnowledgeDistill config; asserts the Standard and IntegrationVerify JSON list the knowledge directory without a glob in sandbox.filesystem.denyWrite and Edit(<dir>/**) in permissions.deny and list no knowledge entry in allowWrite, the KnowledgeDistill JSON lists the glob in allowWrite and no knowledge entry in either deny list; then hand-builds a config holding both an allow_write and a deny_write knowledge entry and asserts the emitted JSON drops the deny"
          rejects: "an emitter that keeps filtering every knowledge deny out as defense in depth, so the deny exists in the merged config but never reaches the capsule; a deny emitted only as a /** glob (Linux bubblewrap skips it); or no Edit rule (native Edit writes the directory)"
        - id: knowledge-diff-rejected-on-every-completion-path
          file: loom/src/verify/completion/knowledge_contract_tests.rs
          scenario: "in a scratch git repository whose docs root is docs, on a branch that edits docs/loom/knowledge/patterns.md, runs the completion checks (run_checks_with with a VerificationChecks for the stage, and the static gates through run_gates) against main for a Standard stage, an IntegrationVerify stage and a KnowledgeDistill stage whose files: list names the knowledge directory; the Standard and IntegrationVerify refusals name the stage id and docs/loom/knowledge/patterns.md"
          rejects: "a check that validates structure only (the Standard stage passes), one that rejects by path alone (the distill stage fails), one that hard-codes doc/loom/knowledge (the docs root docs diff passes), or one wired into only one of the two paths"
      harness: []
    - id: brittle-checks
      name: "Comment- and literal-aware stub and assertion scanning"
      summary: >-
        The artifact stub check and the test-integrity statement scanner share one lexer, so a stub word in a
        string or identifier no longer fails a finished file, block comments and unusual string forms no longer
        derail assertion statements, and a commented-out assertion is caught.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Plan: PLAN-loom-priority-fixes, item 9. Briefs: doc/plans/briefs/loom-priority-fixes/brittle-checks/.

        GOAL. Two checks read source text with raw substring search or a private partial lexer. Replace both
        with one lexer that classifies every byte as code, comment or literal.
        (1) loom/src/verify/goal_backward/artifacts.rs: check_artifact_file searches whole files for eight words
        (TODO, FIXME, unimplemented!, todo!, panic!("not implemented, pass  # TODO, raise NotImplementedError,
        throw new Error("Not implemented) in every non-Markdown file, so a string, an identifier or a doc line
        holding one fails a finished file.
        (2) loom/src/verify/integrity/statements.rs: the assertion-statement scanner keeps block comments as code,
        counts regex matches inside comments and strings, and does not know several literal forms. Traced
        defects: a block comment edit changes a statement key; a closer inside a block comment ends the statement
        early and hides a later edit; an opener inside one swallows later tests; a JavaScript regex literal
        with a bracket or quote, a Kotlin or Scala or Java or Swift or Dart triple-quoted string, a C++ digit
        separator, a Scala symbol, a C# verbatim string, a Go raw string ending in a backslash, and a Ruby
        =begin block derail the scan; a docstring word assert starts a scan inside a string; and a live
        assertion commented out (// assert_eq!(a, b); or /* ... */ or # assert x == 1) keeps the same statement
        text, cancels in the multiset and raises nothing. Ordinary strings with brackets are already handled
        (Quote::opening, Scanner::string_char, Quote::consume) and stay pinned by a test.

        PUBLIC SURFACE (frozen contracts target only the unchanged public entry points):
        loom::verify::goal_backward::verify_artifacts(&[String], &Path) -> anyhow::Result<Vec<VerificationGap>>;
        a stub gap has gap_type GapType::ArtifactStub and a description holding the file path; missing and empty
        artifacts keep ArtifactMissing and ArtifactEmpty.
        loom::verify::integrity::lost_statements(path: &str, before: &str, after: &str) -> Vec<String>: the
        assertion statements of before that after does not hold, for a path with a language profile, in source order.

        NEW LEXER (loom/src/verify/lexical/, registered by one line in loom/src/verify/mod.rs):
        pub(crate) enum SpanKind { LineComment, BlockComment, Literal }
        pub(crate) struct Span { pub kind: SpanKind, pub start: usize, pub end: usize }  (half-open, ascending, disjoint)
        pub(crate) struct Syntax (private fields) with pub(crate) fn for_id(&str) -> Option<&'static Syntax>,
        fn for_path(&Path) -> Option<&'static Syntax>, fn id(&self) -> &'static str
        pub(crate) fn lex_spans(content: &str, syntax: &Syntax) -> Vec<Span>
        pub(crate) fn span_at(spans: &[Span], offset: usize) -> Option<&Span>
        Bytes outside spans are code. Syntax ids: rust typescript(=javascript) javascript python go java kotlin
        scala csharp ruby php swift elixir c cpp dart (the language::registry ids) plus hash (sh bash zsh yaml yml
        mk Dockerfile Makefile GNUmakefile), toml, css, scss (also less), markup (html htm xhtml xml svg vue
        svelte), sql. Every other file type has no scanner (for_path returns None).
        Rules (full table in the lexer-engine brief): comment leaders and nesting (Rust Kotlin Scala Swift Dart
        nest; Ruby =begin/=end at line start; hash # only after whitespace); literal openers with escape and
        multi-line flags (triple quotes for Java Kotlin Scala C# Swift Dart Python Elixir; Go backtick without
        escapes; C# @"; Rust raw strings); Rust and Scala char-literal rule (moved from statements.rs); C++ digit
        separator rule; JavaScript regex-literal rule bounded to MAX_REGEX_LITERAL_BYTES = 1024. An unterminated
        single-line literal ends at the line break; an unterminated block comment or multi-line literal ends at
        end of file. Documented limits: heredocs, Swift #" raw strings, C++ R"d( raw strings, JavaScript template-literal
        interpolation nesting, Ruby %q(), Elixir sigils.

        STATEMENT SCANNER (statement-scanner unit). assertion_statements lexes once; a regex match whose first
        byte lies in a span is skipped. Scanner: line comment dropped, block comment becomes one space, literal
        copied verbatim and invisible to depth, ';' and line-break rules; other chars keep the existing code_char
        rules. display_text, statement_start, prefix_boundary and edits::normalize use the same spans (normalize
        keeps comment text as code for moves.rs). Delete Quote, raw_string_hashes, rust_char_literal and
        line_comment from statements.rs. Signatures of assertion_statements, Statement, normalize, statements_of,
        unmatched, lost_statements stay. loom/src/verify/integrity/count.rs is not touched: TI-assert and TI-decl
        stay line based; the commented-out case is caught by TI-edit.

        STUB CHECK (stub-check unit). loom/src/verify/goal_backward/artifacts/stubs.rs:
        pub(super) struct StubMarker { pub text: String, pub line: usize }
        pub(super) fn find_stub_marker(path: &Path, content: &str) -> Option<StubMarker>
        No syntax for the path (Markdown, JSON, text, lock files, anything unknown): no stub check; existence and
        emptiness still apply. Comment marker: TODO or FIXME as a whole word, case sensitive, that is the first
        word of a comment line or is followed by ':' or '('. Placeholder: a per-syntax regex (todo!/unimplemented!
        and panic!("not implemented for rust, raise NotImplementedError for python and ruby, throw new Error
        "not implemented for javascript, panic("not implemented for go, Kotlin TODO(, Scala ???, C#
        NotImplementedException, Java and PHP and C++ throw with a not-implemented message, Swift fatalError,
        Dart UnimplementedError, Elixir raise) whose first byte is code. Smallest offset wins; one gap per file;
        description "Artifact contains stub '<text>' at line <n>: <path>". STUB_PATTERNS and the is_markdown
        branch are removed.

        DOCTRINE SURFACES (doctrine-sync unit; this plan has no doctrine stage, so this stage fixes every
        sentence its rules make false):
        README.md "files exist and contain real implementation (stub detection rejects ... pass, NotImplementedError)"
        in the section "Verification that outlives the agent's opinion", and the sentence "a file that exists but contains TODO, FIXME,
        unimplemented!, todo!, a bare pass, or raise NotImplementedError does not count as delivered";
        skills/loom-wiring-test/SKILL.md the artifacts section (marker list, "Markdown files skip stub detection",
        "Stub matching is a plain substring scan") and the checklist line on artifacts that contain no stub text;
        skills/loom-plan-writer/references/v2-contracts.md the TI-edit bullet in section 5 ("outside string
        literals; comments ... do not count"). Pinned by tests_doctrine_v2 (the section 5 needles assertion
        statement, loosens, loom hook reviewer-brief stay) and README is included by
        delegation_doctrine_contract_tests: both run in acceptance.

        INVARIANTS: one lexer (verify::lexical::lex_spans) classifies each byte of a file as code, comment or
        literal exactly once, and the stub check, the statement scanner, the statement display text and the
        statement key all consume that classification; a stub marker counts only in a comment (a comment line
        starting with the word, or the word followed by ':' or '(') or as a placeholder pattern whose first byte
        is code; an assertion match counts only when its first byte is code, so commenting out an assertion
        removes a statement (raises) while editing a comment, or a literal outside any statement, changes no key;
        a literal or comment inside a statement never changes its depth, its end or (comments) its key, and
        literal text stays verbatim in the key; an unterminated single-line literal ends at the line break and an
        unterminated block comment or multi-line literal ends at end of file without reclassifying earlier
        bytes; regex-literal recognition is bounded at 1024 bytes per candidate so lexing stays linear; a file
        type with no scanner gets no stub check; the same rule set serves every language in the table.

        WORKERS (briefs under doc/plans/briefs/loom-priority-fixes/brittle-checks/; the orchestrator resolves
        each brief to an absolute path inside the stage worktree for codex). Unit ids are the worker names.
        lexer-engine | codex astra, algorithmically hard (effort xhigh, about 18 minutes, one concern) | loom/src/verify/mod.rs, loom/src/verify/lexical/mod.rs, loom/src/verify/lexical/literals.rs, loom/src/verify/lexical/syntaxes.rs | lexer-engine.md | starts first
        lexer-tests | codex sol | loom/src/verify/lexical/tests.rs, loom/src/verify/lexical/tests_languages.rs | lexer-tests.md | --after codex:lexer-engine
        statement-scanner | codex astra, algorithmically hard (effort xhigh) | loom/src/verify/integrity/statements.rs, loom/src/verify/integrity/edits.rs | statement-scanner.md | --after codex:lexer-engine
        statement-tests | codex sol | loom/src/verify/integrity/statements_tests.rs, loom/src/verify/integrity/tests_statements.rs | statement-tests.md | --after codex:statement-scanner
        stub-check | codex sol | loom/src/verify/goal_backward/artifacts.rs, loom/src/verify/goal_backward/artifacts/stubs.rs, loom/src/verify/goal_backward/artifacts/stubs/tests.rs | stub-check.md | --after codex:lexer-engine
        doctrine-sync | codex terra, effort medium | README.md, skills/loom-wiring-test/SKILL.md, skills/loom-plan-writer/references/v2-contracts.md | doctrine-sync.md | no dependency, starts with lexer-engine
        Contract files (frozen before implementation, never edited by workers): loom/tests/stub_marker_contracts.rs, loom/tests/assertion_scan_contracts.rs.
        Order: start lexer-engine and doctrine-sync together; when lexer-engine returns and the orchestrator's
        cargo check passes, start lexer-tests, statement-scanner and stub-check together (disjoint files);
        start statement-tests after statement-scanner. Codex runs only compile checks and the unit's scoped
        lib tests; the orchestrator runs each unit's tests after it returns. Every failing test or review
        finding in code a unit wrote goes to loom-software-engineer (sonnet), never back to codex: the fixes
        for lexer cases that the per-language tests expose are the main expected fix round.

        PLANNED EDITS OF PINNED TESTS. statements_tests.rs lexical_matches_inside_comments_and_strings_are_included
        is inverted by statement-tests (matches in comments and strings are not statements). No other existing
        test changes; edits.rs inline tests, moves_tests, tests_moves, tests, tests_ratchet, integrity_noise_contracts
        and reviewer_brief_contracts must pass unchanged. The artifacts check runs the OLD substring detector on
        the listed artifacts, so lexical/mod.rs, lexical/literals.rs and lexical/syntaxes.rs must not contain the
        words TODO, FIXME, todo!, unimplemented! or NotImplementedError; stubs.rs cannot avoid them and is not listed.

        NOT IN THIS STAGE. count.rs is unchanged. Knowledge files that restate the old rules
        (architecture/plan-lifecycle-and-fields.md artifacts bullet, patterns/stage-lifecycle-and-verification.md
        verification layers, architecture/verification-v2-gates.md Statements, not lines) are corrected by a
        knowledge stage from the stale-knowledge notes below; this stage writes no knowledge file.

        MEMORY: record mistakes, decisions and surprises with loom memory immediately (subagents report theirs
        to you): the no-scanner rule (no stub check), the match-in-comment rule, any syntax rule a real file
        forced. Stale knowledge: loom memory note "stale-knowledge: architecture/verification-v2-gates.md#Statements,
        not lines claims matches in strings and comments are statements, block comments are code and single quotes
        end only at a line break; the scanner now skips matches in comments and literals and lexes with
        verify/lexical", the same for architecture/plan-lifecycle-and-fields.md#artifacts and
        patterns/stage-lifecycle-and-verification.md (stub detection list: now comment markers and per-language
        placeholder bodies, no stub check for files with no scanner), and for mistakes/contract-autonomy-delivery.md
        Integrity Events From Tests Added Inside an Assertion Statement's Span (cause removed; keep as history).
        Never loom knowledge (implementation stage); never Claude Code auto-memory.

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom/src/verify/mod.rs"
        - "loom/src/verify/lexical/mod.rs"
        - "loom/src/verify/lexical/literals.rs"
        - "loom/src/verify/lexical/syntaxes.rs"
        - "loom/src/verify/lexical/tests.rs"
        - "loom/src/verify/lexical/tests_languages.rs"
        - "loom/src/verify/integrity/statements.rs"
        - "loom/src/verify/integrity/edits.rs"
        - "loom/src/verify/integrity/statements_tests.rs"
        - "loom/src/verify/integrity/tests_statements.rs"
        - "loom/src/verify/goal_backward/artifacts.rs"
        - "loom/src/verify/goal_backward/artifacts/stubs.rs"
        - "loom/src/verify/goal_backward/artifacts/stubs/tests.rs"
        - "loom/tests/stub_marker_contracts.rs"
        - "loom/tests/assertion_scan_contracts.rs"
        - "skills/loom-wiring-test/SKILL.md"
        - "skills/loom-plan-writer/references/v2-contracts.md"
      before_stage:
        - command: "test -e loom/src/verify/lexical/mod.rs"
          exit_code: 1
          description: "before the stage: loom/src/verify/lexical/mod.rs exists is false"
      after_stage:
        - command: "test -e loom/src/verify/lexical/mod.rs"
          exit_code: 0
          description: "after the stage: loom/src/verify/lexical/mod.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- verify::lexical:: verify::integrity:: verify::goal_backward::artifacts:: orchestrator::signals::tests_doctrine_v2:: orchestrator::signals::delegation_doctrine_contract_tests::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test stub_marker_contracts --test assertion_scan_contracts --test integrity_noise_contracts"
          timeout_secs: 1200
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - "rg -qF 'no scanner' skills/loom-wiring-test/SKILL.md"
        - "rg -qF 'starts no statement' skills/loom-plan-writer/references/v2-contracts.md"
      artifacts:
        - "loom/src/verify/lexical/mod.rs"
        - "loom/src/verify/lexical/literals.rs"
        - "loom/src/verify/lexical/syntaxes.rs"
      reachable:
        - symbol: lex_spans
          from: assertion_statements
          description: "the statement scanner classifies bytes with the shared lexer"
        - symbol: lex_spans
          from: verify_artifacts
          description: "the artifact stub check classifies bytes with the shared lexer"
        - symbol: find_stub_marker
          from: verify_artifacts
          description: "artifact verification runs the comment- and literal-aware stub detector"
      wiring: []
      contracts:
        - id: stub-words-in-literals-and-identifiers-pass
          file: loom/tests/stub_marker_contracts.rs
          scenario: "a TempDir holds src/lib.rs with a module doc line mentioning the TODO items and the words unimplemented! and todo!, a const string holding TODO colon text and todo!() text, a function named TODO_LIST and a format string holding FIXME, plus real function bodies; web/app.ts with a string holding the text throw new Error Not implemented and a constant named TODOS; tools/run.py with a string holding raise NotImplementedError and a comment explaining the TODO app; main.go with a string holding panic not implemented; and web/big.ts whose first line is 200000 repetitions of open-paren slash open-bracket followed by a line with a string constant holding TODO. verify_artifacts is called once per file pattern and the total elapsed time is measured. Every call returns no gaps and the whole run takes under 10 seconds"
          rejects: "the current whole-file substring search over the eight markers, or a replacement search that scans each regex-literal candidate to the end of the line without a bound and so turns quadratic on the long line"
        - id: stub-comments-and-placeholder-bodies-fail
          file: loom/tests/stub_marker_contracts.rs
          scenario: "a TempDir holds one file per case, each expected to give exactly one ArtifactStub gap whose description holds its path: a.rs with a line comment TODO colon wire; b.rs with a function body todo!(); c.py with a def whose body is raise NotImplementedError; d.ts with a block comment FIXME colon later; e.ts with throw new Error of Not implemented; f.go with panic of not implemented; g.kt with a function whose body is TODO of a string; h.html with an HTML comment TODO colon markup; i.yaml with a comment FIXME colon set; j.rs with a doc comment line TODO(owner) colon x"
          rejects: "a fix for the false positive that strips every comment and literal and then searches only the original eight substrings, which misses the comment markers, Kotlin TODO(, Go panic, and the HTML and YAML comments"
        - id: file-without-scanner-skips-stub-check
          file: loom/tests/stub_marker_contracts.rs
          scenario: "a TempDir holds notes.txt, data.json with a TODO string value, README.md with FIXME, and a Cargo.lock-style file named deps.lock, each with a marker word and other real text; verify_artifacts is called per pattern and each returns no gap; an empty notes2.txt still returns an ArtifactEmpty gap and a missing pattern still returns ArtifactMissing"
          rejects: "an implementation that falls back to the raw substring search for file types it has no scanner for, or drops the emptiness check along with the stub check"
        - id: assertion-scan-ignores-comment-and-literal-noise
          file: loom/tests/assertion_scan_contracts.rs
          scenario: "lost_statements(path, before, after) returns an empty list for each pair. Rust src/calc_tests.rs: assert_eq!(a, b-with-a-block-comment-why-inside) with the comment text changed to because; a deleted dead line comment holding an old assertion beside a live assertion; assert_eq of compute call, then a block comment case 1 close-paren, then 3 on the next line, with a new test added after it. TypeScript web/calc.test.ts: expect(s).toMatch of a regex literal slash backslash open-paren slash, then a new const line and a new it block added after it; expect(s).toMatch of a regex literal holding one double quote followed by a second expect. Python tests/test_calc.py: a docstring saying We assert that x holds, then assert x == 1, with the docstring text reworded. Kotlin src/test/kotlin/CalcTest.kt: assertEquals of a triple-quoted string holding 5, a double quote, a space and an open paren, then s, with a val line added after it. C++ tests/calc_test.cpp: EXPECT_EQ(n, 1 apostrophe 000) with a line added after it. Go pkg/calc_test.go: t.Errorf with a block comment why inside its arguments, comment text changed. Scala src/test/scala/CalcSpec.scala: assert of s equals symbol sym followed by a second assert, with a line added between them"
          rejects: "the current scanner: block comments stay code so the comment edit changes the key, and a regex literal, triple-quoted string, digit separator, Scala symbol or docstring word leaves a statement open across the added lines"
        - id: assertion-scan-lists-weakened-and-commented-out-assertions
          file: loom/tests/assertion_scan_contracts.rs
          scenario: "lost_statements lists the base statement in each case. Rust src/calc_tests.rs: assert_eq!(a, b); becomes the same text behind a line comment; the same behind a block comment; a three-line assert_eq of compute, a block comment case 1 close-paren, then 3 with 3 changed to 4 (the listed text holds 3). Python tests/test_calc.py: assert x == 1 becomes a hash comment. TypeScript web/calc.test.ts: expect(a).toBe(1); becomes a line comment. Go pkg/calc_test.go: a t.Errorf bad call inside an if becomes a line comment. A control pair per language where only a comment word changes lists nothing"
          rejects: "an implementation that still counts matches inside comments, so the commented-out assertion cancels its own statement, or that leaves block comments as code so a close-paren inside one truncates the statement before the changed 3"
      harness: []
    - id: tmux-and-hook-preflight
      name: "Hook preflight trust split with the working-directory rule, tmux spawn judged by the session, bind refusal in the dry run"
      summary: >-
        An operator's own hooks no longer stop `loom run` when loom cannot verify them (they warn), except a
        resolver such as `npx` or `cargo` that would run from a session-writable directory; a harmless tmux
        config warning no longer fails a stage; and `loom plan verify --dry-run` names
        `sandbox.network.allow_local_binding` when a listening test is refused on macOS.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Plan reference: PLAN-loom-priority-fixes, item 13 (proposal section 9.4 item 6). Three independent changes
        over disjoint files. Briefs: doc/plans/briefs/loom-priority-fixes/tmux-and-hook-preflight/<worker>.md.

        WHY THE PROPOSAL'S HOOK ISOLATION IS NOT BUILT. Every loom session launches with
        `--settings <capsule> --setting-sources user,project` (loom/src/orchestrator/terminal/launch/capsule.rs,
        SessionCapsule::require_isolation pins the string). Claude Code merges hooks across scopes and has no key or
        flag that drops one scope's hooks while keeping --settings hooks. `--setting-sources ""` also drops
        ~/.claude/agents and ~/.claude/skills, so a stage session cannot spawn its loom-* workers; a generated
        CLAUDE_CONFIG_DIR or HOME logs the session out on macOS. So the stage keeps the scan and changes what it
        refuses. The preflight-core worker re-reads `claude --help` and the settings reference first (brief step 0)
        and stops without coding if the installed Claude Code offers a per-scope hook switch.

        CHANGE 1, hook preflight (worker preflight-core, two sequential codex jobs on one tree).
        Job A, trust split. Files: loom/src/sandbox/config/preflight/hook_commands.rs, hook_commands/paths.rs, new
        hook_commands/trust.rs, new hook_commands/walk.rs, exec_wrappers.rs.
        - trust.rs: pub(crate) enum HookTrust { Operator, Repository }, re-exported from hook_commands.rs as
          `pub(crate) use trust::HookTrust;`. HookDocument gains `pub trust: HookTrust`. hook_documents(repo_root, home)
          keeps its signature, assigns Repository to R/.claude/settings.json and Operator to ~/.claude/settings.json,
          and no longer reads R/.claude/settings.local.json (no session loads the local scope). Trust comes from the
          file, never from the command text. trust.rs also holds the function turning one hook's Walk into findings.
        - exec_wrappers.rs: `Reason` (today a Cow type alias) becomes a struct { text: Cow<'static, str>, proven: bool }
          with Display, From<&'static str> and From<String> (unverifiable, so existing `.into()` and `?` sites compile
          unchanged), Reason::writable(String) (proven) and is_proven(). writable is used by paths::under_root, by the
          refusal of a program or script resolving under a writable root, and by the working-directory rule.
        - walk.rs takes command_targets, simple_targets, program_targets, interpreter_targets, env_command,
          program_index and check_assignment out of hook_commands.rs (349 lines; stay under 400, functions under 50).
          They accumulate Walk { targets: Vec<PathBuf>, proven: Vec<Reason>, unverified: Vec<Reason> } instead of one
          Result<Vec<PathBuf>, Reason>. A simple command that cannot be followed records its reason and the walk goes
          on. For a SELF_DIRECTED or unsupported program the program word is still located on PATH and every argument
          still goes through check_argument_paths. A wrapper or interpreter with an unknown inner command stops only
          that branch. Errors from check_argument_paths and check_assignment_path are proven. The nesting limit stays.
        - scan_hook_registrations(&HookScan) -> HookFindings keeps its signature. Proven reasons and writable targets
          refuse in every document with today's wording. Unverified reasons refuse for Repository with today's text
          ("hook `E` in L cannot be verified: R. Use a literal executable and script path or move the logic into a
          protected script.") and become ONE warning per hook for Operator: the hook, the document label, the reason,
          and that it runs unsandboxed so anything it executes from the checkout is code a session could have
          written. Hard-link warnings stay. commands/run/confinement.rs already prints warnings and refuses on
          refusals. Do not extend the program tables and build no trust-once flow; say in the module doc that plugin
          hooks, MCP launchers, statusLine, apiKeyHelper and managed settings stay unscanned.
        Job B, working-directory rule. Files: new hook_commands/session_cwd.rs, hook_commands/walk.rs,
        hook_commands.rs (HookScan field), loom/src/commands/run/confinement.rs.
        - session_cwd.rs: pub(super) const CWD_DIRECTED: [(&str, &str); N] pairing a program basename with the cwd
          files that direct it: npx and bunx (node_modules/.bin, .npmrc); bun (package.json, bunfig.toml); npm, pnpm, yarn (package.json, .npmrc);
          uv and uvx (uv.toml, pyproject.toml, .python-version); poetry (pyproject.toml); tox (tox.ini); nox
          (noxfile.py); make (Makefile); just (justfile); cargo (rust-toolchain.toml, .cargo/config.toml); go (go.mod,
          go.work); gradle (settings.gradle); mvn (.mvn/); rake (Rakefile); dotnet (global.json, *.csproj). Confirm
          each entry from the tool's own documentation, drop and report any that reads nothing from its working
          directory. Entries stay in SELF_DIRECTED; the cwd check runs first.
        - pub(super) enum HookCwd { Session, Fixed(PathBuf), Unknown }. pub(super) fn next_cwd(cwd: HookCwd,
          words: &[&Word], scan: &HookScan<'_>) -> HookCwd: `cd` with one operand absolute after the expansions
          paths::expand already knows (~, $HOME, ${HOME}, $CLAUDE_PROJECT_DIR) gives Fixed(resolved path, through
          resolved()); `cd` with one relative literal keeps the current value; any other `cd` (no operand, `-`,
          $VAR, substitution, several operands, a flag) gives Unknown; a non-cd command keeps the value.
        - Separators: the walk reads the control tokens itself (a splitter in session_cwd.rs; shell_lex is not
          edited). Fixed or Unknown carries across `;` (a newline lexes as `;`) and `&&`. After `||`, `|`, `|&` or `&`
          the next command starts from Session. Inline shell code (`sh -c`) starts from the enclosing HookCwd.
        - pub(super) fn cwd_directed(name: &str, cwd: &HookCwd, session_cwd_root: Option<&Path>, roots: &WritableRoots)
          -> Option<Reason>: Reason::writable when name is listed and the cwd is Session with session_cwd_root under a
          writable root, Unknown, or Fixed(p) with p under a writable root. Text: "`<name>` reads what it runs from
          <files> in the hook's working directory, which in a stage session is the stage worktree under the
          session-writable root <root>; start the hook with `cd <a fixed directory outside every writable root> &&`".
          Absolute-path execution is NOT a remedy and the text never says so: the rule keys on the basename.
        - program_targets calls cwd_directed before check_followable for every program reached, through env,
          wrappers and inline shell. A wrapper that changes directory itself (env -C, make -C) is not followed.
        - HookScan gains `pub session_cwd_root: Option<&'a Path>`. commands/run/confinement.rs passes
          Some(host.repo_root). None (tests) means the session directory is not known to be writable.

        CHANGE 2, tmux spawn (worker tmux-spawn). Files: loom/src/orchestrator/terminal/tmux/mod.rs, new
        spawn_check.rs, backend.rs (doc comment only), tests.rs, new tests_confirm.rs, loom/src/commands/attach/overview.rs.
        - spawn_check.rs: pub(crate) fn evaluate_new_session(socket: &str, status_success: bool, stderr: &str) ->
          Result<()> (moved from mod.rs; fails only when !status_success, message `tmux new-session failed for socket
          '{socket}': {stderr}`) and pub(crate) fn confirm_session(program: &std::ffi::OsStr, socket: &str,
          session_name: &str, status_success: bool, stderr: &str) -> Result<()>: evaluate_new_session, then the
          has-session probe `-L socket has-session -t session_name` built with tmux_control_command_at(program, ..)
          and run through crate::process::run_bounded_output with TMUX_PROBE_TIMEOUT. Probe non-zero: error `tmux
          has-session failed for '{session_name}' on socket '{socket}': {probe stderr}` with ` (new-session said:
          {stderr})` appended when it is not blank. Probe zero with non-blank new-session stderr: one tracing::warn!
          and Ok(()). A probe that cannot run or times out keeps the `Failed to probe tmux session` context.
        - mod.rs: `mod spawn_check;`, `pub(crate) use spawn_check::{confirm_session, evaluate_new_session};`,
          `#[cfg(test)] mod tests_confirm;`; spawn_in_tmux calls confirm_session(OsStr::new("tmux"), ..) where it ran
          the inline probe and its Success detection doc lists two conditions. overview.rs::verify_viewer_session calls
          confirm_session for the viewer socket and OVERVIEW_SESSION and deletes its own unbounded Command probe; its doc
          stops describing an exit-0-with-stderr rule. backend.rs spawn() doc drops the claim that a stderr warning
          rejects a spawn. Error prefixes stay byte-identical (backend_tests.rs, resolver_stop_tests.rs,
          tests_spawn.rs::assert_abort_cleanup). The abort path in TmuxBackend::spawn is unchanged.
        - plan_session/tmux_io.rs::check (any stderr fails a planner control call) is a different path and is not changed.

        CHANGE 3, dry-run bind (worker dry-run-bind). Files: loom/src/commands/plan/verify/dry_run_classify.rs,
        dry_run_describe.rs, dry_run_tests.rs, README.md.
        - New variant DryOutcome::RefusedBind(String) (text from verify::environment::refused_bind_note). classify_with
          returns it right after the ZERO_TESTS check and before the environment-marker branch, whatever has_summary is,
          from refused_bind_note(result.loopback_refused, result.timed_out, result.exit_code, &result.stdout,
          &result.stderr). severity(): Some(DrySeverity::Error) for both dependency shapes. describe(): the note text.
          allow_local_binding keeps default false and nothing in loom sets it. dry_run.rs is not edited.
        - README.md `loom plan verify` paragraph: a refused bind is an error; the sentence listing "environment failures
          and timeouts as errors" names it and "a plain failure as a note" stays.

        INVARIANTS: a hook command is refused only when a path it names resolves under a session-writable root, or a
        program that reads its working directory runs where that directory is, or may be, session-writable, or it is
        unverifiable and sits in a Repository document; an unverifiable command in an Operator document is warned
        about, never refused and never called safe; trust comes from which file a hook was read from, never from its
        text; a proven finding in one word of a command survives an unverifiable word elsewhere in it; the effective
        working directory is the session's unless a literal absolute cd outside every writable root precedes the
        program on a `;` or `&&` path, and a dynamic or conditional cd never moves it; a cwd-directed program is
        judged by basename whatever path started it; a tmux spawn succeeds if and only if new-session exits 0 and
        has-session for the same socket and session name exits 0, and stderr never decides; a bind refusal is named
        only when loopback_refused is set.

        Workers (disjoint files). Phase 1: preflight-core, tmux-spawn and dry-run-bind in parallel. Phase 2:
        preflight-tests after the three return.
        | preflight-core | codex astra, algorithmically hard (two sequential jobs, each under 1500 s) | hook_commands.rs, hook_commands/paths.rs, hook_commands/trust.rs, hook_commands/session_cwd.rs, hook_commands/walk.rs, exec_wrappers.rs, commands/run/confinement.rs |
        | tmux-spawn | codex sol | tmux/mod.rs, tmux/spawn_check.rs, tmux/backend.rs, tmux/tests.rs, tmux/tests_confirm.rs, commands/attach/overview.rs |
        | dry-run-bind | codex terra | commands/plan/verify/dry_run_classify.rs, dry_run_describe.rs, dry_run_tests.rs, README.md |
        | preflight-tests | loom-software-engineer (fixture-backed tests; every fix to codex code) | tests_hook_commands.rs, tests_hook_arguments.rs, tests_hook_registrations.rs, tests_hook_cwd.rs |

        Pinned tests to edit: tests_hook_commands.rs document() gets trust: HookTrust::Repository (existing refusal pins
        stay), scan() passes session_cwd_root: None, add operator_document() and scan_in_stage_worktree();
        tests_hook_registrations.rs registers its in-repository script in the home document instead of
        settings.local.json and asserts each document's trust; tmux/tests.rs renames
        new_session_succeeds_only_on_clean_exit_and_empty_stderr to new_session_exit_zero_is_ok_whatever_stderr_holds and
        deletes new_session_exit_zero_with_stderr_is_a_failure (its regression moves to tests_confirm.rs);
        dry_run_tests.rs severity_follows_dependencies gets a RefusedBind row. Stale knowledge the tree now
        contradicts is reported with `loom memory note "stale-knowledge: ..."`: concerns/runtime-and-session-safety.md
        first section, architecture/terminal-backends.md, mistakes/tmux-backend.md rule 1,
        mistakes/sandbox-protected-hooks-dir.md, mistakes.md "Check 5 Hook Preflight Fixes",
        concerns/state-confinement-gaps.md, architecture/plan-lifecycle-and-fields.md Severity bullet.

        Contracts (frozen before implementation; the contract session adds the cfg(test) mod lines in
        loom/src/sandbox/config/preflight.rs and loom/src/commands/run/tests/mod.rs):
        loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs (in-crate; calls hook_documents,
        scan_hook_registrations, HookDocument { label, settings, trust }, HookTrust, HookScan with session_cwd_root,
        HookFindings), loom/src/commands/run/tests/hook_cwd_contracts.rs (in-crate; drives confinement_findings with a
        RunHost), loom/tests/tmux_new_session_contracts.rs (public loom::orchestrator::terminal::tmux::spawn_in_tmux with
        a stub tmux first on PATH, serial_test, no tmux server), loom/tests/dry_run_bind_contracts.rs (public
        loom::commands::plan::verify::dry_run::{classify, severity, DryOutcome, DrySeverity} and
        loom::verify::criteria::CriterionResult with its public loopback_refused field).

        MEMORY: record with `loom memory note` any mistake or surprise (for example a Claude Code version that changes
        the probe result) and `loom memory decision` for the trust split and the cwd rule; note stale knowledge as
        `stale-knowledge: <file>#<heading> claims X; the tree does Y`. Do not write knowledge files.

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom/src/sandbox/config/preflight.rs"
        - "loom/src/sandbox/config/preflight/hook_commands.rs"
        - "loom/src/sandbox/config/preflight/hook_commands/paths.rs"
        - "loom/src/sandbox/config/preflight/hook_commands/trust.rs"
        - "loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs"
        - "loom/src/sandbox/config/preflight/hook_commands/walk.rs"
        - "loom/src/sandbox/config/preflight/exec_wrappers.rs"
        - "loom/src/sandbox/config/preflight/tests_hook_commands.rs"
        - "loom/src/sandbox/config/preflight/tests_hook_arguments.rs"
        - "loom/src/sandbox/config/preflight/tests_hook_registrations.rs"
        - "loom/src/sandbox/config/preflight/tests_hook_cwd.rs"
        - "loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs"
        - "loom/src/commands/run/confinement.rs"
        - "loom/src/commands/run/tests/mod.rs"
        - "loom/src/commands/run/tests/hook_cwd_contracts.rs"
        - "loom/src/orchestrator/terminal/tmux/mod.rs"
        - "loom/src/orchestrator/terminal/tmux/spawn_check.rs"
        - "loom/src/orchestrator/terminal/tmux/backend.rs"
        - "loom/src/orchestrator/terminal/tmux/tests.rs"
        - "loom/src/orchestrator/terminal/tmux/tests_confirm.rs"
        - "loom/src/commands/attach/overview.rs"
        - "loom/src/commands/plan/verify/dry_run_classify.rs"
        - "loom/src/commands/plan/verify/dry_run_describe.rs"
        - "loom/src/commands/plan/verify/dry_run_tests.rs"
        - "loom/tests/tmux_new_session_contracts.rs"
        - "loom/tests/dry_run_bind_contracts.rs"
      before_stage:
        - command: "test -e loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs"
          exit_code: 1
          description: "before the stage: loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs exists is false"
      after_stage:
        - command: "test -e loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs"
          exit_code: 0
          description: "after the stage: loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- sandbox::config::preflight:: orchestrator::terminal::tmux:: commands::plan::verify:: commands::attach:: commands::run::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test tmux_new_session_contracts --test dry_run_bind_contracts --test dry_run_contracts"
          timeout_secs: 900
        - "rg -qF 'confirm_session(' loom/src/commands/attach/overview.rs"
        - "rg -qF 'RefusedBind' loom/src/commands/plan/verify/dry_run_classify.rs"
        - "rg -qF 'session_cwd_root' loom/src/commands/run/confinement.rs"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
      artifacts:
        - "loom/src/sandbox/config/preflight/hook_commands/trust.rs"
        - "loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs"
        - "loom/src/sandbox/config/preflight/hook_commands/walk.rs"
        - "loom/src/orchestrator/terminal/tmux/spawn_check.rs"
        - "loom/src/orchestrator/terminal/tmux/tests_confirm.rs"
      reachable:
        - symbol: confirm_session
          from: spawn_in_tmux
          description: "the per-session spawn confirms the session through the shared rule"
        - symbol: confirm_session
          from: verify_viewer_session
          description: "the overview viewer build confirms its session through the same rule"
        - symbol: cwd_directed
          from: program_targets
          description: "every program the hook walk reaches is judged by the working-directory rule"
      wiring: []
      contracts:
        - id: operator-hook-unverifiable-warns-not-refuses
          file: loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs
          scenario: "scan_hook_registrations over one Operator document whose hooks are `watch -n 1 /usr/bin/true`, `python3 -c pass` and `cd /somewhere && /usr/bin/true`, with those programs on a PATH entry outside every writable root and session_cwd_root set to the repository"
          rejects: "an implementation that only deletes watch from the self-directed table (python3 -c and cd still refuse) or that drops the warning, so the hook is neither refused nor reported"
        - id: operator-hook-proven-hazard-still-refused
          file: loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs
          scenario: "an Operator document with `cd /somewhere && <writable root>/hook.sh`, `watch -n 1 <writable root>/script.sh`, and a hook program that is a symlink on PATH into the writable root"
          rejects: "an implementation that downgrades a whole command to a warning once any word of it is unverifiable, losing the writable-root hit"
        - id: repository-hook-unverifiable-still-refused
          file: loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs
          scenario: "a Repository document with the hook `watch -n 1 /usr/bin/true`: the findings hold a refusal containing `cannot be verified` and no warning for it"
          rejects: "an implementation that applies the warning rule to every document, trusting a committed repository hook that Claude Code runs with the pre-accepted trust dialog"
        - id: hook-trust-follows-document-source
          file: loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs
          scenario: "a temp repository and home each holding the same `watch -n 1 /usr/bin/true` hook in R/.claude/settings.json, R/.claude/settings.local.json and ~/.claude/settings.json; hook_documents returns exactly two documents (the project and the home one); scan_hook_registrations gives one refusal naming the project settings.json, one warning for the home file, and no finding names settings.local.json"
          rejects: "an implementation that derives trust from the command text, hard-wires one trust value in hook_documents, or still reads the local scope no session loads"
        - id: cwd-directed-resolver-in-session-cwd-refused
          file: loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs
          scenario: "session_cwd_root is the repository, which is a writable root; an Operator document holds `npx tool`, `bunx tool`, `uvx tool`, `cargo run`, `make all`, `/usr/bin/npx tool` and `env npx tool`, each a separate hook with its program on a PATH entry outside every writable root: every one refuses with a text naming the cwd file the program reads (node_modules/.bin, uv.toml, rust-toolchain.toml, Makefile)"
          rejects: "an implementation that leaves the resolvers as operator warnings, covers only Node, or keys the check on the bare command word so an absolute program path escapes it"
        - id: literal-cd-to-a-fixed-directory-moves-the-cwd
          file: loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs
          scenario: 'same scene; `cd /opt/tools && npx tool`, `cd /opt/tools; cargo run` and `sh -c ''cd /opt/tools && make''` (a directory outside every writable root) give no refusal; `cd <writable root>/sub && npx tool`, `cd sub && npx tool`, `cd "$DIR" && npx tool`, `cd /opt/tools || npx tool`, `cd /opt/tools | npx tool` and `cd <symlink into the writable root> && npx tool` each refuse'
          rejects: "an implementation that ignores cd, accepts any cd, threads the directory across || and pipes, or judges the unresolved symlink path"
        - id: run-preflight-refuses-session-cwd-resolver
          file: loom/src/commands/run/tests/hook_cwd_contracts.rs
          scenario: "confinement_findings over a RunHost whose facts list the repository root as writable and whose home settings.json holds `npx tool`: one refusal naming the cwd file; with `cd /opt/tools && npx tool` instead, no refusal"
          rejects: "a scan that is correct but never handed session_cwd_root by commands/run/confinement.rs, so the rule never fires in a real run"
        - id: exit-zero-stderr-warning-with-session-is-ok
          file: loom/tests/tmux_new_session_contracts.rs
          scenario: "a stub tmux first on PATH: new-session prints a config warning to stderr and exits 0, has-session exits 0, set-option exits 0; spawn_in_tmux returns Ok"
          rejects: "an implementation that fails a spawn on any stderr from new-session"
        - id: exit-zero-creation-failure-without-session-is-refused-with-stderr
          file: loom/tests/tmux_new_session_contracts.rs
          scenario: "a stub tmux: new-session prints `error creating <socket path> (Operation not permitted)` and exits 0, has-session exits 1 with `no server running`; spawn_in_tmux is Err and the error text holds `Operation not permitted`"
          rejects: "an exit-code-only check that reports the lost server as success, or a fix that keeps the failure but drops the new-session stderr from the error"
        - id: dry-run-names-the-bind-setting
          file: loom/tests/dry_run_bind_contracts.rs
          scenario: "classify of a CriterionResult with exit code 1, loopback_refused true and stderr `error: Failed to start server. Is port 3000 in use? EADDRINUSE`: the outcome is RefusedBind whose text holds `sandbox.network.allow_local_binding`, and severity is Some(Error) with and without dependencies"
          rejects: "an implementation that leaves the result as Failed, so the need is found only after the run"
        - id: bind-token-without-refused-loopback-stays-red
          file: loom/tests/dry_run_bind_contracts.rs
          scenario: "the same output with loopback_refused false classifies as DryOutcome::Failed"
          rejects: "an implementation that matches the EADDRINUSE token without the confinement gate and reports a real port clash as a sandbox refusal"
      harness: []
    - id: commit-path-and-target-guard
      name: "Target Guard without the knowledge carve-out; in-process stage commit gated"
      summary: >-
        Deletes the Target Guard's knowledge-only carve-out so any unattested move of the
        target holds, and makes loom stage commit refuse a session without a scratch
        directory and require the operator's user token for the in-process path.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Proposal 9.3 item 3 (Target Guard) and item 10 bullet 2 (in-process commit), with the
        addendum's rows "Target Guard" and "In-process commit backdoor". Full design: the stage
        prose in doc/plans/PLAN-loom-priority-fixes.md, stage commit-path-and-target-guard;
        briefs under doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/.
        Not in this stage: operation-state refusal, relay call nonce, object and ref quarantine
        (see Residuals in the stage prose).

        Every writer of the target is attested without the carve-out: git/merge/mod.rs
        record_merge -> record_advance; orchestrator/core/inbox_drain/commit.rs
        attest_knowledge_commit; commands/run/plan_inputs.rs commit_rename ->
        fs/plan_lifecycle/commit.rs attest_plan_commit; attest_exact_commit; the operator's git
        and the plan-server commits (user_git, hooks on) attested by the reference-transaction
        hook; loom target accept and trust on first use write the record. Committer
        commit_staged moves refs/heads/loom/<stage> except for the daemon's Knowledge scope.

        1. guard-core (codex astra, algorithmically hard, xhigh, 3 file-sized changes).
        - loom-hooks/git-reference-transaction-hook.sh: delete knowledge_only, the allow
          variable and its case; the prepared branch is: elif ! append attest and
          LOOM_SESSION_ID is non-empty then refuse. Rewrite the header comment. Refusal text
          unchanged. POSIX sh. Keep GIT_NO_REPLACE_OBJECTS, GIT_GRAFT_FILE, both rev-parse calls.
        - git/target_guard/record.rs: refs_text writes the header and ref lines only;
          write_record no longer resolves the docs root; drop the DocsRoot import.
        - git/target_guard/evaluate.rs: chain_gap, where no attested step leads on, end =
          gap_end(..); when run_git_checked rev-list --count at..end is above zero return
          HoldReason::Unattested { from: at, to: end, paths: gap_paths(repo, &at, &end) };
          at zero continue to end. New module-private fn gap_paths(repo: &Path, from: &str,
          to: &str) -> Vec<String>: run_git (not run_git_checked: NUL output) with log
          --no-renames -m --name-only -z --format= --ignore-submodules=none from..to --; a
          non-zero exit or non-UTF-8 entry gives an empty list; split on NUL, drop empties,
          sort, dedup, truncate to MAX_GAP_PATHS. It words the message only and never lowers the
          hold. Delete unattested_paths and the docs_root_for import. reasons keeps
          changed_paths(repo, accepted, tip) for the control-path filter (net endpoint diff, one
          comment line). Update the doc comments of attestation_gap and chain_gap.

        2. commit-gate (codex astra, algorithmically hard, xhigh).
        - commands/stage/commit.rs commit_with: after validate_message and the session-stage
          check, before ensure_no_native_workers: RelayMode::NoScratch bails with "This session
          cannot relay a commit (no LOOM_SCRATCH_DIR), and a session never commits in-process.
          Run loom stage commit {stage} from a shell that keeps the session's environment, or
          from the operator shell; loom stage retry {stage} starts a session that can. Nothing
          was committed."; RelayMode::Operator calls operator_proof::require_operator_token(cwd)?;
          Relay unchanged. Declare mod operator_proof; in commit.rs; commands/stage/mod.rs is not
          touched.
        - commands/stage/commit/operator_proof.rs (new): pub(super) fn
          require_operator_token(cwd: &Path) -> anyhow::Result<()>: main_root =
          WorkDir::new(cwd)?.main_project_root() (None is an error naming cwd; NOT project_root():
          in a worktree it stays inside the worktree), state_root =
          WorkDir::new(&main_root)?.root(); crate::daemon::read_user_token(&state_root) must be
          Some and non-empty, else bail "loom stage commit without a session needs the operator's
          credential: {state_root}/user.token is not readable from this shell, so the commit was
          not made. A session that unset LOOM_SESSION_ID cannot read it. Run the command in the
          operator shell. Nothing was committed." Read only: no compare, no daemon call.
        - relay/emit.rs: doc comments only: NoScratch names loom stage commit with loom check and
          loom stage complete; Operator says loom stage commit needs user.token readable.

        3. docs-sync (codex terra). commands/docs/rewrite.rs guard_refs and its call in
        commands/docs/transaction.rs (the refs plan_one) are deleted; the help clause "and the
        target-guard knowledge allowance" leaves cli/types_docs.rs; README.md: the loom docs move
        paragraph loses "the target-guard.refs knowledge allowance,", the loom stage commit
        command-table comment gains the operator-shell token note, and the paragraph beginning
        "A session does not run git commit" gains the NoScratch and token sentence.
        git/target_guard/mod.rs: module doc and the HoldReason::Unattested doc lose "outside
        doc/loom/knowledge/"; paths may be empty. git/target_guard/text.rs: an Unattested
        reason with no paths reads unattested move <from>..<to> (commits with no net path
        change); with paths the text is unchanged.

        4. converge (loom-software-engineer): fixture-backed test convergence; Codex runs no
        fixture tests. Starts after rows 1 to 3 return; owns the flipped pinned tests, the new
        unit tests, and may edit the codex-written files only to make a failing test or contract
        pass. Pinned test edits: evaluate_tests.rs (five tests that end on an unattested
        knowledge commit: two become held, three attest the final commit; new cases for an
        unattested commit plus revert, a same-tree merge, an empty commit, attested control
        touch-and-revert, attestation-off residual), memo_tests.rs, tests.rs refs text,
        text_tests.rs empty-path wording, target_guard_contracts.rs, target_ref_hook_contracts.rs,
        target_ref_hook_refusal_tests.rs, merge_lifecycle_e2e_tests_guard_contracts.rs,
        commands/stage/commit/tests.rs and the native_gate_tests module of commit.rs,
        commands/docs/tests.rs, tests_confinement_target.rs comment.

        RESIDUALS (stated in the stage prose): session capsule denies under R/.git are hooks,
        config, config.worktree, logs, packed-refs, sibling worktree admin directories and
        (worktree session) the common HEAD and index; refs/ and objects/ stay writable, so a
        session can write objects and move the target ref file or a sibling loom/<other> ref;
        the target is caught by check (every tick and before each landing), stage refs only at
        landing after verification; operation-state planting, the relay call nonce, attestation
        off, an attested control touch-and-revert, and a same-uid unconfined reader of
        user.token stay open.

        INVARIANTS: an unattested move of a guarded target is held whenever attestation is
        required and rev-list accepted..tip has a commit not covered by an attested step,
        whatever its net diff or paths, and the hold never depends on gap_paths; ControlPaths is
        judged on the net endpoint diff only; every legitimate writer of the target appends an
        attestation or moves the record; loom stage commit makes no in-process commit without a
        non-empty user.token read through the main state root and refuses NoScratch before any
        hook runs; a session that sets LOOM_HOOK_CONTEXT=1 reaches the same token check.

        Public surface the contracts call (frozen before implementation):
        - loom::git::target_guard::{check, GuardState, HoldReason} and
          loom::git::hooks::{install_reference_transaction_hook, HookInstall}, as
          loom/tests/target_guard_contracts.rs uses them. Fixture: TestRepo from
          test_support::git_repo with no_seed and a local identity, .loom/ and .worktrees/ in
          .git/info/exclude, a README commit, root/.loom/work created and
          test_support::write_main_checkout_identity(root, work), the hook installed with
          attestation_mode Active asserted, one check that records the tip (Clear). A move with
          hooks off is a commit made with core.hooksPath=/dev/null. A commit made with the hook
          active has LOOM_SESSION_ID removed, so the hook attests it.
        - The built binary through test_support::loom_command (never the binary handle
          directly), with test_support::git_repo::isolate applied, LOOM_HOME set to a temp
          directory: loom stage commit <id> -m <msg>, in a stage worktree R/.worktrees/s1 on
          branch loom/s1 created with git worktree add -b loom/s1, whose .loom/work is the link
          made by loom::git::ensure_work_symlink(worktree, root) (R/.loom/work must exist, with
          the main checkout identity written). A staged change in the worktree. Success prints
          committed <sha> on stdout and moves loom/s1 one commit. Before freezing, confirm at HEAD
          that the unmodified binary commits in this fixture: that proves the fixture's success
          path.

        Workers (files disjoint; rows 1 to 3 parallel, row 4 after they return; Codex units
        start with loom subagents start --provider codex, one concern each, no git, no .loom/,
        compile with cargo check --manifest-path loom/Cargo.toml --all-targets, no fixture
        tests):
        - guard-core | codex astra (algorithmically hard; 3 file-sized changes) | hook,
          target_guard evaluate, record | doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/guard-core.md
        - commit-gate | codex astra (algorithmically hard) | commands/stage/commit.rs,
          commit/operator_proof.rs, relay/emit.rs |
          doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/commit-gate.md
        - docs-sync | codex terra | commands/docs/rewrite.rs, transaction.rs, cli/types_docs.rs,
          git/target_guard/mod.rs, text.rs,
          README.md |
          doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/docs-sync.md
        - converge | loom-software-engineer | target_guard evaluate_tests, tests, memo_tests,
          text_tests, commit/tests.rs, commands/docs/tests.rs, three target hook and guard
          integration tests, merge_lifecycle_e2e guard contracts, tests_confinement_target.rs |
          doc/plans/briefs/loom-priority-fixes/commit-path-and-target-guard/converge.md

        MEMORY: record mistakes, decisions and surprises with loom memory immediately; never
        Claude Code auto-memory. Record these decisions: "operator proof is a readable
        user.token read through the main state root, not MergeLock" (context: the lock proves
        only write access to .loom, which an unconfined same-uid process has; revisit if loom
        stage commit gains a daemon round trip); "session capsule leaves refs/ and objects/
        writable; the Target Guard detects a target move but the stage refs and objects are not
        prevented" (revisit when an object and ref quarantine lands); "operation-state refusal,
        relay call nonce and attestation-off crafted fast-forwards stay open" (revisit with
        host-git-routing, which adds the administrative-directory accessor). Record stale-knowledge
        notes (the stage edits no knowledge file): "stale-knowledge: architecture/target-guard.md
        State Files claims target-guard.refs holds an allow line; it holds ref lines only",
        "stale-knowledge: architecture/target-guard.md Attestation hook refusal rule claims a
        knowledge-only fast-forward is allowed; any unwritable-ledger move by a session is
        refused", "stale-knowledge: architecture/target-guard.md Residuals Knowledge-stage
        exception and Net-diff blindness: the exception is deleted; the net-diff gap is closed by
        the rev-list rule while ControlPaths stays the net endpoint diff", "stale-knowledge:
        architecture/target-guard.md Test Pins lists the knowledge-only tests; they assert a
        hold or refusal", "stale-knowledge: architecture/target-guard.md Trust Inputs and
        Limits and line on the hook quoted-path knowledge refusal: the knowledge-only test no
        longer exists", "stale-knowledge: architecture/daemon-owned-commits.md session-side
        guards: loom stage commit refuses NoScratch and needs a readable user.token for the
        in-process path", "stale-knowledge: concerns/agent-rule-bending-hardening.md G2 lists a
        crafted knowledge-only commit as open; it is closed", "stale-knowledge:
        entry-points/hooks.md git-reference-transaction-hook row: no knowledge-only allowance",
        "stale-knowledge: architecture/docs-root.md docs move rewrites target-guard.refs: no
        allow line, so the rewrite is gone".

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom-hooks/git-reference-transaction-hook.sh"
        - "loom/src/git/target_guard/evaluate.rs"
        - "loom/src/git/target_guard/record.rs"
        - "loom/src/git/target_guard/mod.rs"
        - "loom/src/git/target_guard/text.rs"
        - "loom/src/git/target_guard/evaluate_tests.rs"
        - "loom/src/git/target_guard/tests.rs"
        - "loom/src/git/target_guard/memo_tests.rs"
        - "loom/src/git/target_guard/text_tests.rs"
        - "loom/src/commands/stage/commit.rs"
        - "loom/src/commands/stage/commit/operator_proof.rs"
        - "loom/src/commands/stage/commit/tests.rs"
        - "loom/src/relay/emit.rs"
        - "loom/src/commands/docs/rewrite.rs"
        - "loom/src/commands/docs/transaction.rs"
        - "loom/src/commands/docs/tests.rs"
        - "loom/src/cli/types_docs.rs"
        - "loom/tests/target_guard_contracts.rs"
        - "loom/tests/target_ref_hook_contracts.rs"
        - "loom/tests/target_ref_hook_refusal_tests.rs"
        - "loom/src/orchestrator/core/merge_lifecycle_e2e_tests_guard_contracts.rs"
        - "loom/src/orchestrator/terminal/launch/tests_confinement_target.rs"
        - "loom/tests/target_guard_gap_contracts.rs"
        - "loom/tests/commit_gate_contracts.rs"
      before_stage:
        - command: "test -e loom/src/commands/stage/commit/operator_proof.rs"
          exit_code: 1
          description: "before the stage: loom/src/commands/stage/commit/operator_proof.rs exists is false"
      after_stage:
        - command: "test -e loom/src/commands/stage/commit/operator_proof.rs"
          exit_code: 0
          description: "after the stage: loom/src/commands/stage/commit/operator_proof.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- git::target_guard:: commands::stage::commit commands::docs:: relay::emit orchestrator::core::merge_lifecycle_e2e_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test target_guard_gap_contracts --test commit_gate_contracts --test target_guard_contracts --test target_ref_hook_contracts --test target_ref_hook_refusal_tests --test target_ref_hook_tests"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 900
        - "bash scripts/check-hook-syntax.sh"
      artifacts:
        - "loom/src/commands/stage/commit/operator_proof.rs"
      reachable:
        - symbol: gap_paths
          from: check_locked
          description: "the target guard words an unattested hold from the commits of the gap"
        - symbol: require_operator_token
          from: commit_with
          description: "the in-process operator commit asks for the operator's credential"
      wiring: []
      contracts:
        - id: target-guard-knowledge-gap-held
          file: loom/tests/target_guard_gap_contracts.rs
          scenario: 'Hook installed with attestation active, record taken at main tip A by check; a commit touching only doc/loom/knowledge/x.md made with core.hooksPath=/dev/null and left on main; loom::git::target_guard::check(root, work, "main") returns GuardState::Held whose reasons include HoldReason::Unattested naming doc/loom/knowledge/x.md'
          rejects: "an evaluation that still drops paths under the knowledge prefix and returns Clear for a knowledge-only gap"
        - id: revert-pair-held-attested-pair-clear
          file: loom/tests/target_guard_gap_contracts.rs
          scenario: "Hook installed, record at A. Phase 1: commit C adds .claude/settings.json and commit D removes it, both made with the hook active so each move is attested; main at D (tree of D equals tree of A); check returns Clear. Phase 2: commit E adds src/a.rs and commit F removes it, both with core.hooksPath=/dev/null; main at F; check returns Held with an Unattested reason"
          rejects: "a control-path filter applied per commit, which holds phase 1 forever, or an endpoint-only gap check that sees no changed path between the accepted tip and F and accepts phase 2"
        - id: no-scratch-commit-refused
          file: loom/tests/commit_gate_contracts.rs
          scenario: 'Built binary via test_support::loom_command in worktree s1 with a staged change, a readable 0600 user.token in R/.loom/work, LOOM_SESSION_ID and LOOM_STAGE_ID=s1 set and LOOM_SCRATCH_DIR unset: loom stage commit s1 -m "feat: x" exits non-zero, stderr names LOOM_SCRATCH_DIR, loom/s1 is unmoved'
          rejects: "a NoScratch path that falls through to the operator path and commits in-process because the token is readable"
        - id: operator-commit-needs-token
          file: loom/tests/commit_gate_contracts.rs
          scenario: 'Built binary via test_support::loom_command in worktree s1 (its .loom/work a link to the main state root) with a staged change and neither LOOM_SESSION_ID nor LOOM_SCRATCH_DIR set, no user.token in R/.loom/work: loom stage commit s1 -m "feat: x" exits non-zero, stderr names user.token, loom/s1 is unmoved; after writing a 0600 user.token into R/.loom/work the same command exits zero, prints committed <sha>, and loom/s1 moved by one commit'
          rejects: "an Operator path that commits on the strength of unset environment variables alone, or one that reads the token through the worktree .loom/work link and so refuses the operator too"
        - id: hook-flag-session-needs-token
          file: loom/tests/commit_gate_contracts.rs
          scenario: 'Built binary via test_support::loom_command in worktree s1 with a staged change, LOOM_SESSION_ID and LOOM_STAGE_ID=s1 set, LOOM_HOOK_CONTEXT=1, LOOM_SCRATCH_DIR unset, no user.token in R/.loom/work: loom stage commit s1 -m "feat: x" exits non-zero, stderr names user.token, loom/s1 is unmoved'
          rejects: "a gate keyed on LOOM_SESSION_ID being unset instead of on the token, which lets a session reach the in-process path through the hook-context flag"
      harness: []
    - id: credential-guard-reads
      name: "Close three read bypasses in the credential guard"
      summary: >-
        Targeted fix to loom-hooks/credential-guard.sh: single-slash denyRead entries also match as
        absolute paths, a path-less Grep or Glob is judged from the payload cwd, and relative secret
        globs above a state root are blocked.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Fix addendum 4.2 bug #1 (a, b, c) in the existing shell hook loom-hooks/credential-guard.sh
        (proposal Section 2 item 1; 9.3 item 1 denyRead part). No Rust port, no new CLI verb, no
        registration change: the five credential-guard scripts under loom-hooks/tests/ already have
        run_test lines, and loom-hooks/tests/run-all.sh stays untouched. The hook must run on macOS
        Bash 3.2 and BSD tools (no associative arrays, no mapfile, no lowercase expansion).

        Edits in loom-hooks/credential-guard.sh (names are fixed):
        1. Search base. Read PAYLOAD_CWD with jq '.cwd // empty'; SEARCH_BASE is PAYLOAD_CWD when it is
           absolute, else $PWD. The path-less Glob/Grep arm sets RAW_TARGET to SEARCH_BASE (it set
           PROJECT_DIR); the relative-path arm builds LEXICAL_TARGET from SEARCH_BASE (it used $PWD).
           PROJECT_DIR keeps only the project-relative deny entries.
        2. expand_deny_entry prints one absolute path per line. A single-slash entry /p prints /p and
           $PROJECT_DIR/p (deny matches both readings). //p prints /p; ~ forms and bare or ./ forms
           print one line. deny_read_blocks loops over every printed line (split_pattern and
           pattern_matches per line) and publishes the entry text in DENY_ENTRY. The comment above the
           function drops the claim that a single leading slash is project-relative.
        3. New function glob_names_secret <pattern>: 0 when a component equals .loom or terminal-history,
           or when the last component (one {a,b} group expanded by splitting on comma; more than 32
           alternatives counts as a match) matches, as a bash glob, one of admin.token, user.token,
           completion-attestation.key, x.terminal and does not match a.rs. filtered_search calls it for
           Glob beside the existing absolute and .. tests. A comment records the limit (a wildcard
           hiding the name in a directory component is not parsed) and its revisit condition.
        4. A Glob whose pattern holds .. and whose root lies inside the state root blocks (new arm in
           walks_into_state_root, reason names the climb).
        5. The in_loom_session comment drops learning-validator.sh from "Same test as teammate-idle.sh,
           pre-compact.sh and learning-validator.sh" (dead-hooks-removal deletes that hook; the new wording
           is true before and after it).

        No allowRead handling is added (the hook never read it; no stage capsule carries it). The typo
        warning of the source design is dropped (a warning on an allowed call reaches no one; both
        readings now deny).

        Tests: extend, never add, loom-hooks/tests/credential-guard-deny-read.sh (single-slash entry,
        both readings, the // control), credential-guard-session-policy.sh (single-slash capsule entry
        over every tool) and credential-guard-terminal-history.sh (payload cwd cases, relative secret
        globs in and out of a loom session, the neutral patterns that must run, the .. case from a
        state-root subdirectory). credential-guard-tokens.sh and credential-guard-dotdot.sh keep their cases.
        All five scripts replace their bare mktemp -d (the TMPROOT or ROOT line) with
        mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX": on macOS a bare mktemp -d ignores TMPDIR and
        creates under /var/folders, which the confined criteria runner denies, the five criteria below wrap each
        script in a shell function that gives a bare mktemp -d a TMPDIR template, so they run at the base
        commit too; the fix in the scripts is still required (run-all.sh and CI call them unwrapped).

        README sentence for knowledge-distill: in the paragraph beginning "Note: every stage's sandbox grants
        writes to doc/loom/knowledge/**", the sentence saying a checkout-rooted session's file tools are not
        checked becomes: credential-guard.sh checks file-tool paths against the session capsule's denyRead list
        in every session kind (a single-slash entry is read as an absolute path and as a project path); in a
        worktree worktree-file-guard.sh also refuses paths outside it.

        Stale knowledge (record with loom memory note "stale-knowledge: ...", write no knowledge file):
        concerns/sandbox-and-confinement-gaps.md where it says checkout-rooted file tools are unchecked
        or an omitted search path is the project root; architecture/execution-containment.md
        "Sandbox-List vs Permission-Rule Path Syntax" where it gives the hook's reading of a single slash.

        INVARIANTS: a single-slash deny entry matches under its absolute AND its project-relative
        reading, every other spelling under exactly one reading; an omitted or relative search root is
        resolved from the payload cwd, never from CLAUDE_PROJECT_DIR, falling back to the hook's own
        directory only when the payload carries no absolute cwd; a Glob filter that can name a
        state-root secret blocks from any root above the state root exactly as an absolute or ..
        pattern does, while **/*, * and **/*.rs still run; the new blocks apply in loom sessions only;
        a missing or invalid capsule in a loom session still blocks.

        Frozen contracts in loom/tests/credential_guard_read_contracts.rs run bash
        loom-hooks/credential-guard.sh (path from env!("CARGO_MANIFEST_DIR") joined with
        ../loom-hooks, as loom/tests/hook_payload_guard_contracts.rs does) with a payload on stdin, a
        cleared environment (PATH for jq, HOME, and the LOOM_SESSION_ID, LOOM_STAGE_ID, LOOM_WORK_DIR
        and CLAUDE_PROJECT_DIR each case names), from tempdir fixtures. Public surface: exit 0 allows;
        exit 2 blocks with stderr holding "Credential path is closed to file tools" (deny and secret
        reasons; the reason line names the denyRead entry) or "This search would walk into the state
        root".

        Workers (briefs in doc/plans/briefs/loom-priority-fixes/credential-guard-reads/):
        - guard-core | codex astra, algorithmically hard (gpt-6.2-astra, --effort xhigh; trust decision in a security
          hook that a wrong design gets past its own tests; 4 file-sized changes) | loom-hooks/credential-guard.sh,
          loom-hooks/tests/credential-guard-deny-read.sh, loom-hooks/tests/credential-guard-terminal-history.sh,
          loom-hooks/tests/credential-guard-session-policy.sh | guard-core.md
        - converge | loom-software-engineer (shell hook proved by running its test scripts and iterating; Codex runs
          no shell-test iteration, and a failing test in Codex code goes to a Claude fixer) |
          loom-hooks/tests/credential-guard-tokens.sh, loom-hooks/tests/credential-guard-dotdot.sh; after guard-core
          returns it may edit guard-core's four files, only to make a failing script or contract pass | converge.md
        ORDER: guard-core; then converge; the main agent runs the acceptance commands; a later fix round is a fresh
        loom-software-engineer, never Codex; then one review round with the logic prober (INVARIANTS line).

        MEMORY: record mistakes, decisions and surprises with loom memory immediately (subagents report
        theirs to you); never loom knowledge (implementation stage); stale knowledge goes in a
        stale-knowledge memory note; never Claude Code auto-memory.

        ORDER IN THE PLAN: no dependency. The in_loom_session comment is worded so it is true before and after
        dead-hooks-removal deletes learning-validator.sh.

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom-hooks/credential-guard.sh"
        - "loom-hooks/tests/credential-guard-deny-read.sh"
        - "loom-hooks/tests/credential-guard-terminal-history.sh"
        - "loom-hooks/tests/credential-guard-session-policy.sh"
        - "loom-hooks/tests/credential-guard-tokens.sh"
        - "loom-hooks/tests/credential-guard-dotdot.sh"
        - "loom/tests/credential_guard_read_contracts.rs"
      acceptance:
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-deny-read.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-session-policy.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-terminal-history.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-tokens.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-dotdot.sh'''
        - "bash scripts/check-hook-syntax.sh"
        - command: "cargo test --manifest-path loom/Cargo.toml --test credential_guard_read_contracts --test hook_payload_guard_contracts"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
      artifacts: []
      reachable: []
      wiring: []
      contracts:
        - id: deny-entry-single-slash-absolute
          file: loom/tests/credential_guard_read_contracts.rs
          scenario: 'Checkout-rooted loom session: hook cwd and CLAUDE_PROJECT_DIR = <tmp>/checkout, LOOM_SESSION_ID=s1, LOOM_STAGE_ID=k1, LOOM_WORK_DIR=<tmp>/work with capsules/s1.settings.json whose sandbox.filesystem.denyRead is ["<tmp>/outside/secret", "/<tmp>/outside/deep"] (the first entry spelled with one leading slash, in the tempdir''s own non-canonical spelling, the second with two). Read of <tmp>/outside/secret exits 2 with the credential banner naming the entry; Read of <tmp>/checkout/<tmp without its leading slash>/outside/secret exits 2 (the project reading); Read of <tmp>/outside/deep/x exits 2; Read of <tmp>/checkout/<tmp without leading slash>/outside/deep/x exits 0 (a double-slash entry has one reading); Read of <tmp>/outside/other and <tmp>/checkout/src/a.rs exit 0.'
          rejects: "Reading a single-slash denyRead entry as project-relative only, which lets a checkout-rooted session read plan deny_read and hidden socket paths."
        - id: pathless-search-judged-from-payload-cwd
          file: loom/tests/credential_guard_read_contracts.rs
          scenario: "Knowledge-session shape: loom session env as above, repo <tmp>/main with state root <tmp>/main/.loom/work (holding memory/ and terminal-history/), LOOM_WORK_DIR = that directory, CLAUDE_PROJECT_DIR and the hook process cwd = <tmp>/main. A Grep payload with a pattern and no path, cwd = <tmp>/main/.loom/work, exits 2 with stderr holding 'walk into the state root'; the same for Glob with pattern '*'; cwd = <tmp>/main exits 0; cwd = <tmp>/main/.loom/work/memory exits 0; a payload with no cwd field exits 0 (judged from the hook process directory)."
          rejects: "Judging a path-less Grep or Glob from CLAUDE_PROJECT_DIR (or the hook's own directory) instead of the payload cwd, so a Bash cd into the state root hides the search from the guard."
        - id: relative-secret-glob-above-state-root
          file: loom/tests/credential_guard_read_contracts.rs
          scenario: "Same fixture, with terminal-history/s.terminal and admin.token under the state root. Glob with path <tmp>/main and pattern '**/*.terminal', then '*.token', then '*attestation.key', then '*.{rs,terminal}' each exit 2 with stderr holding 'walk into the state root'; Glob with pattern '**/*.rs', '**/*' and '*' exit 0; a Grep with path <tmp>/main and glob '*.token' exits 2; the same four secret patterns with no LOOM_ variables in the environment exit 0."
          rejects: "A guard that blocks only absolute and '..' Glob patterns (the relative secret glob enumerates the state root), or one that blocks every Glob pattern from above the state root."
      harness: []
    - id: foreground-timeout
      name: "Idle bound on Claude foreground sessions, the Codex runner and the planner pressure wait"
      summary: >-
        Stops a Claude foreground session (loom pressure and loom knowledge bootstrap
        through claude::run_foreground), a Codex review attempt and the planner's
        pressure step once they show no progress for pressure.step_timeout_secs
        (default 1800 s). It counts time without progress, never wall clock, so a
        session someone is using is never stopped.
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 3000
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Read the plan's prose for stage foreground-timeout (Findings covered, Differs from
        the proposal, Design) first, and doc/plans/briefs/loom-priority-fixes/foreground-timeout/
        stage.md; this YAML is authoritative where they differ.
        ESTIMATE: about 80 minutes (the two astra units beside the rest, then web-fixture,
        the web build and one convergence round).

        Use parallel subagents and skills to maximize performance.

        WHAT AND WHY (bug 13). claude::run_foreground (loom/src/claude/session.rs) polls the
        child and the completion marker forever; it is called by commands/pressure/spawn.rs
        run_claude_foreground (loom pressure) and commands/knowledge/bootstrap/mod.rs
        spawn_session (loom knowledge bootstrap). pressure::codex_run::run_attempts blocks in
        child.wait(). The planner's wait_claude (plan_server/pressure/driver/step.rs) has no
        bound. Add a bound that counts time WITHOUT PROGRESS, never wall clock: the Claude
        step is an interactive foreground session with inherited stdio that a person may be
        reading or typing in. Default 1800 s, key pressure.step_timeout_secs. No single-pass
        default, no --cross-model, no effort change, no signature change of any existing
        function: every caller is bounded without a call-site edit.

        PUBLIC SURFACE (the contracts in loom/tests/foreground_timeout_contracts.rs are
        written from this before any code):
          Config key pressure.step_timeout_secs: loom config -k pressure.step_timeout_secs
            [value]; user ~/.loom/config.toml and project .loom/work/config.toml [pressure]
            step_timeout_secs; project beats user beats built-in 1800; number, at least 1;
            zero is refused on write and dropped from a project file.
          Stall of a Claude foreground session (loom pressure and loom knowledge bootstrap,
            both through claude::run_foreground, fake claude found on PATH): when the
            session shows no progress for step_timeout_secs, loom stops it (SIGTERM, 4 s
            grace, SIGKILL), removes the completion marker and returns Err(StepStalled).
            loom pressure then stops a running Codex, deletes the review report, writes NO
            ## Pressure tests record and exits NON-ZERO with a stderr message containing
            "made no progress for". loom knowledge bootstrap removes its brief, writes NO
            receipt, runs no derived refresh, exits NON-ZERO with the same words. Progress
            is any of: a *.jsonl transcript under HOME/.claude/projects/<slug>/ (slug = the
            absolute cwd with every "/" and "." replaced by "-") modified after the session
            started, terminal input (access time of the stdin tty device, best effort), or
            the completion marker. A session on a terminal whose transcript directory never
            appears is never stopped; with stdin not a terminal it is stopped after the bound.
          crate::pressure::codex_run::spawn_codex_with_fallback keeps its signature; the
            bound is read from step_timeout_for(repo_root) (project config under
            repo_root/.loom/work/config.toml). An attempt whose log file stopped growing for
            that long has its whole process group killed; join() returns Err whose text
            contains "made no progress for"; the next fallback model is NEVER started, even
            when the log holds the unavailable-model line.
          Planner server: the run ends Failed with the step label and the reason "the
            session made no progress for <30 minutes> (pressure.step_timeout_secs); it was
            stopped"; the session and Codex are torn down. A session waiting for a person
            (BridgeEvent::Waiting true) does not run the clock.

        DESIGN (one value each; full text in the prose):
          claude/idle.rs (pub(crate); claude.rs declares pub(crate) mod idle;):
            IdleClock{new(limit, now), progress(&mut, now), pause(&mut), resume(&mut, now),
            idle(&, now) -> Duration, expired(&, now) -> bool} on Instant; MtimeWatch{new(),
            advanced(&mut, Option<SystemTime>) -> bool}; newest_mtime(paths) ->
            Option<SystemTime> (regular files, no symlinks); newest_mtime_under(dir, since)
            -> Option<SystemTime> (*.jsonl, depth <= 3, mtime >= since, enter a subdirectory
            only when its mtime >= since, symlinks skipped, <= 20000 entries); describe(
            Duration) -> String; StepStalled{step: String, idle: Duration} (Display "<step>
            made no progress for <describe> (pressure.step_timeout_secs); it was stopped";
            std::error::Error).
          claude.rs: pub const DEFAULT_PRESSURE_STEP_TIMEOUT_SECS: u32 = 1800.
          pressure/models.rs: pub fn resolve_step_timeout(project: &PressureConfig, user:
            &UserConfig) -> Duration; pub fn step_timeout_for(root: &Path) -> Duration.
          user_config: key in HEAD_KEYS after pressure.rounds, number_min 1,
            UserConfig::pressure_step_timeout_secs() -> u32, PressureSection field,
            pressure_value_of arm, pressure_toml line, workspace.rs pressure_key arm
            "step_timeout_secs"; PressureConfig::step_timeout_secs() -> Option<u32> (zero
            dropped with a warning).
          claude/session.rs + session/bound.rs: run_foreground(claude_path, cwd, args,
            marker) -> Result<ClaudeOutcome> UNCHANGED signature; builds
            StepBound::for_claude_session(step_timeout_for(cwd), cwd) and runs private
            run_foreground_with(.., &StepBound). StepBound::new(limit: Duration, transcripts:
            Vec<PathBuf>, tty: Option<PathBuf>, probe_every: Duration); tty is Some exactly
            when stdin is a terminal. Poll every 300 ms in the order: child exit (marker
            wins), marker, probe every probe_every (5 s). A probe feeds the IdleClock with
            the newest of newest_mtime_under(dir, spawn_time) for each transcripts dir and
            the tty atime (never its mtime), and notes whether a transcript dir exists. The
            bound expires only when clock.expired and (a transcript dir was seen or tty is
            None); expiry = SIGTERM, 4 s grace, SIGKILL (no killpg: the session shares the
            operator's process group), remove the marker, return Err(StepStalled{step:
            "the claude session", idle}). commands/pressure/spawn.rs run_claude_foreground
            adds context to a StepStalled error saying the plan was not recorded and the
            edits are kept. commands/knowledge/bootstrap is NOT edited.
          pressure/codex_run.rs + codex_run/idle.rs: start_run reads step_timeout_for(
            repo_root) into CodexJob.idle_limit; run_attempts calls idle::wait_attempt(child:
            &mut Child, log_path: &Path, limit: Duration) -> io::Result<Attempt>
            (Attempt::{Exited(ExitStatus), Stalled}); try_wait every 200 ms, log mtime every
            2 s; expiry calls crate::process::kill_group before reaping; Stalled makes
            run_attempts return Err(StepStalled{step: "codex", ..}) BEFORE the
            unavailable_line check. codex_run.rs stays under 400 lines.
          plan_server/pressure: Waited::Stalled(Duration); wait_claude owns an IdleClock
            fed by BridgeEvents of its session (Waiting carries `session`, the others `id`),
            Waiting{true} pause, Waiting{false} resume, and the session's transcript mtimes
            every 2 s through an MtimeWatch; expiry checked last in each tick (an Ended
            event and a Stop win); Tools.step_idle: Option<Duration>, RunEnv.step_idle:
            Duration (Tools value else step_timeout_for(ctx.root()), fixed in accept);
            failed_verdict maps Stalled to the stop reason above; state_of maps it to Failed;
            chat.rs treats it like TimedOut. step.rs stays under 400 lines (logic in
            step/idle.rs).

        INVARIANTS: a bound expires only after limit of continuous no-progress on a monotonic
        clock, never while a person is owed an answer (Waiting), never when the marker or
        the child exit is already visible in the same poll, and never when a terminal session
        cannot be observed; a stalled Codex attempt never selects a fallback model; a zero or
        missing pressure.step_timeout_secs never means no bound and never means expire at
        once; every driver (CLI Claude via run_foreground, CLI Codex via run_attempts,
        planner Claude, planner Codex via the same runner) reads the same IdleClock and key,
        and run_foreground bounds every Claude foreground launch without a call-site change.

        WORKERS (disjoint territories; one file-ownership table for both lanes; Codex units
        start in one message after the briefs are on disk, tier-named below; Claude workers
        by agent type with "Your brief: <path>. Read it in full before anything else."):
          Step 1, all in ONE message (each brief pins the signatures it calls from the
          others, so the lib compiles once config-key and idle-clock return; a compile error
          in a sibling's file is the sibling's):
            config-key | codex terra (gpt-6.1-terra, effort medium) | loom/src/claude.rs,
              loom/src/user_config/keys.rs, loom/src/user_config/pressure.rs,
              loom/src/user_config/workspace.rs, loom/src/user_config/tests.rs,
              loom/src/user_config/tests/value.rs,
              loom/src/fs/work_dir/config_sections/pressure_config.rs,
              loom/src/pressure/models.rs,
              loom/src/commands/status/web/config_api/tests/pressure_matrix.rs |
              doc/plans/briefs/loom-priority-fixes/foreground-timeout/config-key.md
            idle-clock | codex sol (gpt-6.2-sol, effort high) | loom/src/claude/idle.rs,
              loom/src/claude/idle/tests.rs |
              doc/plans/briefs/loom-priority-fixes/foreground-timeout/idle-clock.md
            foreground-bound | codex astra (gpt-6.2-astra, effort xhigh, algorithmically
              hard, budget twice a sol unit) | loom/src/claude/session.rs,
              loom/src/claude/session/bound.rs, loom/src/claude/session/stall_tests.rs,
              loom/src/commands/pressure/spawn.rs |
              doc/plans/briefs/loom-priority-fixes/foreground-timeout/foreground-bound.md
            codex-runner-bound | codex astra (gpt-6.2-astra, effort xhigh, algorithmically
              hard, budget twice a sol unit) | loom/src/pressure/codex_run.rs,
              loom/src/pressure/codex_run/idle.rs, loom/src/pressure/codex_run/idle/tests.rs |
              doc/plans/briefs/loom-priority-fixes/foreground-timeout/codex-runner-bound.md
            planner-wait | codex sol (gpt-6.2-sol, effort high) |
              loom/src/plan_server/pressure/install.rs,
              loom/src/plan_server/pressure/driver.rs,
              loom/src/plan_server/pressure/driver/step.rs,
              loom/src/plan_server/pressure/driver/step/idle.rs,
              loom/src/plan_server/pressure/driver/chat.rs,
              loom/src/plan_server/pressure/tests.rs,
              loom/src/plan_server/pressure/tests/stalls.rs,
              loom/src/plan_server/pressure/tests/fake.rs |
              doc/plans/briefs/loom-priority-fixes/foreground-timeout/planner-wait.md
          Step 2, after config-key returned (both may start in one message):
            docs | codex terra (gpt-6.1-terra, effort medium) | README.md,
              doc/product/feat-planner/section_11.md |
              doc/plans/briefs/loom-priority-fixes/foreground-timeout/docs.md
            web-fixture | loom-software-engineer (sonnet; Codex cannot run the cargo
              regeneration test or vitest: fixture-backed) | web/src/api/fixtures/config.json,
              web/src/components/settings-model.test.ts,
              web/src/components/settings-dialog.test.tsx,
              web/src/components/settings-plan-section.test.ts |
              doc/plans/briefs/loom-priority-fixes/foreground-timeout/web-fixture.md
          Step 3, you (the stage's main agent): after web-fixture returned, cd web && bun run
            build, stage web/dist/ and run cargo test --test web_bundle_fresh BEFORE the final
            review round; any later fix to web/src or the fixture means rebuild and another
            round. A subagent cannot run the build. Codex runs no fixture-backed tests: run
            the scoped lib tests of every unit after it returns, and send each failing test or
            review finding to loom-software-engineer (never back to Codex).

        PINNED TESTS the stage edits (owners above): user_config/tests.rs default arm and
        printed [pressure] block, config_api pressure_matrix.rs array length, the web config
        fixture and settings-model.test.ts row count, the Tools literal in
        plan_server/pressure/tests.rs, the Waited match in driver/chat.rs.
        loom/tests/pressure_pipeline_contracts.rs must stay green unedited.

        DOCTRINE sentences fixed here (docs worker): README.md line 670 (add the idle bound),
        the config table (add the pressure.step_timeout_secs row), line 1032 (forty-four keys),
        line 1043 (forty-one of the forty-three have a project tier), line 1355 (the bootstrap
        session is stopped without a receipt when idle), doc/product/feat-planner/section_11.md
        "A step fails" bullet. Knowledge file concerns/runtime-and-session-safety.md "Pressure
        Fallback Open Items" first bullet (no timeout) is stale after this stage: record
        loom memory note "stale-knowledge: ..." for it; do not write knowledge files.

        SHARED EDGES: README.md, web/src/api/fixtures/config.json, web/dist/** and the
        user_config files are also edited by other stages of the plan; the config-key and
        web-fixture workers edit only the lines named in their briefs.

        Rust limits: files 400 lines (tests exempt by path), functions 50. If a ledgered file
        shrank, run LOOM_LEDGER_TIGHTEN=1 cargo test --manifest-path loom/Cargo.toml --test
        maintainability before the final review and commit the lowered
        loom/maintainability-baseline.txt. Run cargo fmt before the final review round.

        MEMORY: record mistakes, decisions and surprises with loom memory immediately
        (subagents report theirs to you); never loom knowledge; never Claude Code auto-memory.
      dependencies: []
      working_dir: "."
      files:
        - "loom/src/claude.rs"
        - "loom/src/claude/idle.rs"
        - "loom/src/claude/idle/tests.rs"
        - "loom/src/claude/session.rs"
        - "loom/src/claude/session/bound.rs"
        - "loom/src/claude/session/stall_tests.rs"
        - "loom/src/commands/pressure/spawn.rs"
        - "loom/src/pressure/codex_run.rs"
        - "loom/src/pressure/codex_run/idle.rs"
        - "loom/src/pressure/codex_run/idle/tests.rs"
        - "loom/src/pressure/models.rs"
        - "loom/src/user_config/keys.rs"
        - "loom/src/user_config/pressure.rs"
        - "loom/src/user_config/workspace.rs"
        - "loom/src/user_config/tests.rs"
        - "loom/src/user_config/tests/value.rs"
        - "loom/src/fs/work_dir/config_sections/pressure_config.rs"
        - "loom/src/commands/status/web/config_api/tests/pressure_matrix.rs"
        - "loom/src/plan_server/pressure/install.rs"
        - "loom/src/plan_server/pressure/driver.rs"
        - "loom/src/plan_server/pressure/driver/step.rs"
        - "loom/src/plan_server/pressure/driver/step/idle.rs"
        - "loom/src/plan_server/pressure/driver/chat.rs"
        - "loom/src/plan_server/pressure/tests.rs"
        - "loom/src/plan_server/pressure/tests/stalls.rs"
        - "loom/src/plan_server/pressure/tests/fake.rs"
        - "loom/tests/foreground_timeout_contracts.rs"
        - "web/src/api/fixtures/config.json"
        - "web/src/components/settings-model.test.ts"
        - "web/src/components/settings-dialog.test.tsx"
        - "web/src/components/settings-plan-section.test.ts"
        - "web/dist/**"
        - "doc/product/feat-planner/section_11.md"
      before_stage:
        - command: "test -e loom/src/claude/idle.rs"
          exit_code: 1
          description: "before the stage: loom/src/claude/idle.rs does not exist"
      after_stage:
        - command: "test -e loom/src/claude/idle.rs"
          exit_code: 0
          description: "after the stage: loom/src/claude/idle.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- claude:: pressure::models pressure::codex_run user_config:: fs::work_dir::config_sections plan_server::pressure:: commands::status::web::config_api::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test foreground_timeout_contracts"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test pressure_pipeline_contracts"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh"
          timeout_secs: 900
        - command: "cd web && ./node_modules/.bin/tsc -b --noEmit && ./node_modules/.bin/oxlint --deny-warnings && ./node_modules/.bin/oxfmt --check && ./node_modules/.bin/vitest run src/components src/api"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
      artifacts:
        - "loom/src/claude/idle.rs"
        - "loom/src/claude/session/bound.rs"
        - "loom/src/pressure/codex_run/idle.rs"
        - "loom/src/plan_server/pressure/driver/step/idle.rs"
        - "loom/tests/foreground_timeout_contracts.rs"
      reachable:
        - symbol: run_foreground
          from: run_live
          description: "the terminal pressure run starts every Claude step through the bounded session"
        - symbol: run_foreground
          from: spawn_session
          description: "loom knowledge bootstrap launches its session through the same bounded function"
        - symbol: step_timeout_for
          from: run_foreground
          description: "the session reads the configured bound itself, so every caller is bounded"
        - symbol: step_timeout_for
          from: start_run
          description: "the Codex runner reads the same key for every run"
        - symbol: IdleClock
          from: wait_claude
          description: "the planner's Claude wait runs the idle clock"
        - symbol: IdleClock
          from: run_attempts
          description: "the Codex runner thread runs the idle clock"
      wiring:
        - source: "loom/src/user_config/pressure.rs"
          pattern: '"pressure.step_timeout_secs" =>'
          literal: true
          description: "the key resolves through the config registry's value lookup"
        - source: "loom/src/user_config/workspace.rs"
          pattern: '"step_timeout_secs" =>'
          literal: true
          description: "the project tier of the key is read by the workspace projection"
      contracts:
        - id: a-silent-claude-step-is-stopped-and-not-recorded
          file: loom/tests/foreground_timeout_contracts.rs
          scenario: "git repository with a valid plan at doc/plans/PLAN-x.md; .loom/work/config.toml holds [pressure] step_timeout_secs = 2; HOME is empty (no transcript directory) and CODEX_HOME is empty so the run is Claude-only; a fake claude shell script first on PATH writes its pid to a file and runs exec sleep 60; runs the loom binary as loom pressure doc/plans/PLAN-x.md with stdin from /dev/null; asserts it exits non-zero within 30 seconds, stderr contains made no progress for, the plan has no ## Pressure tests section, and the recorded pid is no longer a live process"
          rejects: "a bound that stops waiting but leaves the claude process running, exits 0, or writes the pressure record"
        - id: a-claude-step-with-transcript-growth-outlives-the-bound
          file: loom/tests/foreground_timeout_contracts.rs
          scenario: "same repository, step_timeout_secs = 2, and HOME holding .claude/projects/<slug>/ where <slug> is the canonical repository path with every / and . replaced by -; the fake claude appends a line to <slug>/session.jsonl every 300 ms for 6 seconds, then runs the completion marker command it finds in its own argv (the touch -- <marker> text inside the --append-system-prompt argument); asserts exit 0 and that the plan ends with a ## Pressure tests record"
          rejects: "a wall-clock timeout that stops a step two seconds after it started even though its transcript keeps growing"
        - id: a-silent-bootstrap-session-is-stopped-without-a-receipt
          file: loom/tests/foreground_timeout_contracts.rs
          scenario: "git repository with one commit holding a small source file, an empty HOME, PATH limited to a private directory holding a fake claude shell script that writes its pid to a file and runs exec sleep 60, plus the directory of the git binary and /usr/bin and /bin; .loom/work/config.toml holds [pressure] step_timeout_secs = 2; runs the loom binary as loom knowledge bootstrap with stdin from /dev/null; asserts it exits non-zero within 30 seconds, stderr contains made no progress for, no receipt file exists under the knowledge directory, no brief-*.md or claude-*.done remains under .loom/work/bootstrap, and the recorded pid is no longer a live process"
          rejects: "a bound added only at the loom pressure call site, which leaves loom knowledge bootstrap waiting on a silent session forever, or one that writes the receipt after the stop"
        - id: a-silent-codex-attempt-is-killed-not-retried
          file: loom/tests/foreground_timeout_contracts.rs
          scenario: "a temporary repo_root whose .loom/work/config.toml holds [pressure] step_timeout_secs = 1; calls loom::pressure::codex_run::spawn_codex_with_fallback with an sh script standing in for codex that appends the word attempt to a file, prints the unavailable-model error line in the form codex_run/log_file.rs recognises, then sleeps 60 in a child process; candidates are first and second; joins the run and asserts join returns Err whose text contains made no progress for, the attempts file holds exactly one attempt (the second candidate never started), and the sleeping child is gone within 5 seconds of join returning"
          rejects: "a bound that kills the attempt and then lets the unavailable-model fallback start the second candidate, or one that kills only the leader and leaves its child running"
        - id: step-timeout-key-defaults-to-1800-and-refuses-zero
          file: loom/tests/foreground_timeout_contracts.rs
          scenario: "with an empty HOME runs the loom binary as loom config -k pressure.step_timeout_secs and expects 1800 in stdout; runs it with the value 0 and expects a non-zero exit and an unchanged config file; runs it with 45 and reads 45 back through loom config -k pressure.step_timeout_secs"
          rejects: "a default other than 1800, or a zero that is stored and silently means no bound or expires every step at once"
      harness: []
    - id: bash-guard-parse-interest
      name: "Per-guard parse interest, larger splice limits and fewer lexer refusals"
      summary: >-
        A guard that cannot parse a Bash command now refuses it only when the command can reach one of that
        guard's blocks; worktree-isolation and the advisory guards allow it. The shell lexer accepts 128 KiB
        splices four levels deep and reads # inside [[ ]] the way bash does.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Bug #7 of the unhobbling addendum (proposal Section 2 item 7; 9.4 item 1). Prose and design: the stage
        prose in doc/plans/PLAN-loom-priority-fixes.md, stage bash-guard-parse-interest. Briefs:
        doc/plans/briefs/loom-priority-fixes/bash-guard-parse-interest/. The registration tables, the
        per-guard "loom hook run <name>" rows, the verdict algebra, the block ledger and every guard's check
        function stay as they are.

        PUBLIC SURFACE (contracts target this):
        - loom hook run <name> reads one PreToolUse payload on stdin; a guard whose check returns Unparsed
          exits 2 with "[<name>/unparsed]" only when registry::interest::blocks_on_unparsed(name, command)
          holds; otherwise it exits 0 with empty stdout and stderr.
        - Interest per registered guard: git-add-guard, loom-relay-guard, loom-control-subagents Blocking with
          the shared needles; commit-filter Blocking with the extra needle commit; loom-control-complete
          Blocking with the extra words stage and complete; subagent-verify-guard Blocking with
          VERIFY_PROGRAMS; worktree-isolation, poll-guard, prefer-modern-tools, graph-answer Never.
        - Shared needles: loom, relay_v1, git, tested on the command with backslash-newline pairs, quotes and
          backslashes removed and ASCII-lowercased; any command whose raw text holds $' also blocks.
        - Lexer: sh -c and env -S scripts up to 131072 bytes and 4 levels parse; past either limit the parse
          fails (SpliceTooLong, SpliceTooDeep). # starting a word inside [[ ]] is literal in the operand of =~
          and a comment elsewhere. An extglob where a command name may stand fails with ParseError::ExtglobCommand.

        INTEREST TABLE AND ENTRY RULE (worker parse-interest):
        - loom/src/hooks/guard/registry/interest.rs (new; registry.rs declares pub(crate) mod interest;):
          pub(crate) enum ParseInterest { Never, Blocking { also_all: &'static [&'static str], also_any:
          &'static [&'static str] } }; const INTERESTS; parse_interest(name) (absent name: Never);
          UNPARSED_NEEDLES = ["loom", "relay_v1", "git"]; normalized(text) (drop backslash-newline pairs, then
          every quote and backslash, ASCII-lowercase); mentions_all and mentions_any (true when the text holds
          $', else tested on normalized text); blocks_on_unparsed(name, text): Never false; Blocking is
          mentions_any(text, UNPARSED_NEEDLES) or (also_all non-empty and mentions_all(text, also_all)) or
          (also_any non-empty and mentions_any(text, also_any)); #[cfg(test)] interest_names().
        - Rows: git-add-guard, loom-relay-guard, loom-control-subagents Blocking { [], [] }; commit-filter
          Blocking { [], ["commit"] }; loom-control-complete Blocking { ["stage","complete"], [] };
          subagent-verify-guard Blocking { [], VERIFY_PROGRAMS }; worktree-isolation, poll-guard,
          prefer-modern-tools, graph-answer Never. A doc comment on the table states in one line each why a
          command outside the test cannot reach that guard's block.
        - hooks/guard/verify/matchers/mod.rs: pub(crate) const VERIFY_PROGRAMS (python bundle php uv npm bun
          pnpm yarn cargo go pytest tsc eslint make sbt rake rails dotnet swift mvn mvnw gradle gradlew dart
          flutter mix node vitest jest mocha rspec phpunit pest ctest unittest); matchers/tests.rs fails when
          a recognised program is missing from it.
        - hooks/guard/entry.rs: run_guard's Some(Err(Unparsed)) arm moves to refuse_unparsed(guard, ctx, err),
          which returns 0 without output when blocks_on_unparsed(guard.name, ctx.command().unwrap_or(""))
          is false, else the existing [<guard>/unparsed] refusal.
        - hooks/guard/tests/registry.rs: a table test asserts INTERESTS has exactly one row per registered
          guard name (registry::names()) and none for an unregistered name; keep the two existing tests.

        LEXER (workers lexer-limits, then lexer-conditional), loom/src/parser/shell_lex/**:
        - parse.rs is at 400 lines: splice_payloads, shell_payload and is_c_flag move to splice.rs (mod splice;
          in shell_lex.rs). MAX_SPLICE_BYTES 131072, MAX_SPLICE_LEVELS 4; SpliceTooLong message names 131072
          bytes; MAX_DEPTH, MAX_SCANNED_BYTES, MAX_COMMANDS and the arithmetic budget stay.
          ParseError::ExtglobCommand with the message: an extended glob where a command name stands reads
          differently with extglob on and off; write "! (cmd)" with a space, or quote the pattern.
        - scan.rs: Scan.extglob_command; Scan::error returns ExtglobCommand after unterminated, too_deep and
          too_large and before Ambiguous. syntax.rs paren_kind sets it (not ambiguous) for the !( @( and
          function @( cases.
        - syntax/conditional.rs (new, declared by syntax.rs as mod conditional;): RegexOperand tracks the operand after an unquoted =~ inside [[ ]] (balanced
          parentheses, | and whitespace inside them belong to it; it ends at whitespace or ]] outside its own
          parentheses). Syntax::hash: Literal inside the operand and in the existing literal contexts,
          Comment for every other # inside [[ ]]; Hash::Ambiguous deleted; ParseError::Ambiguous stays for the
          other cases.
        - bash_differential_tests.rs (new): run_bash(script) runs bash --noprofile --norc -c under
          ulimit -v 2000000 and a 20 s deadline through crate::process::run_bounded_output, skipping with a
          printed note when bash is absent; agrees(script, markers) asserts each printed echo M<n> is among
          the lexer's commands. Cases: a 100000-byte sh -c, four nested levels, and [[ x =~ (a #) ]] && echo M1,
          [[ x =~ a|#b ]] && echo M2, [[ x =~ (a)#b ]] && echo M3, [[ x =~ (a) ]] #c then newline echo M4,
          [[ ( -n x ) ]] then newline echo M5.

        PINNED TESTS AND DOCS (worker pinned-tests): tests/entry.rs (the unregistered test-guard now has interest
        Never; build the unparsed case under git-add-guard), poll_guard/tests.rs (an unparsable command is allowed),
        loom-hooks/tests/prefer-modern-tools-quoted-payload.sh and worktree-isolation-quoted-payload.sh (the
        unterminated-quote cases now allow), README.md (the sentence saying guards block a command they cannot
        parse). Tests that stay as they are because their command names git, stage and complete, or loom:
        hook_run_contracts.rs unterminated_quote_blocks_as_unparsed, git-add-guard-quoting.sh A5,
        loom-control-complete.sh, loom-control-tokenized-prefilter.sh, commit-filter-quoted-payload.sh (m),
        relay_guard/tests.rs:283. The shell hook tests locate loom/target/debug/loom without building it and skip
        when it is missing, so no acceptance criterion runs them; the contracts file drives the built binary.

        INVARIANTS: a parse failure blocks, in loom hook run <name>, only for a Blocking guard and then if and
        only if the quote- and escape-stripped, lowercased text holds a needle of that guard's row or the raw
        text holds $'; every command a blocking guard's parsed check can block passes that test (the set of
        blocked unparsable commands only shrinks against HEAD); Never guards exit 0 on Unparsed; the lexer
        reports every command bash would run within its work bounds (extra commands allowed, never fewer), and a
        script past a bound is Unparsed, never truncated; # is literal exactly where bash reads it as regex text
        and a comment everywhere else inside [[ ]]; raising a splice limit never removes it; an extglob where a
        command name may stand is refused, never parsed.

        WORKERS (order: lexer-limits and parse-interest in parallel; lexer-conditional after lexer-limits;
        pinned-tests after parse-interest; a failing test in codex-written code goes to loom-software-engineer):
        - lexer-limits | codex sol | shell_lex.rs, shell_lex/parse.rs, splice.rs, tests.rs,
          bash_differential_tests.rs (mechanical move, pinned numbers)
        - lexer-conditional | codex astra, algorithmically hard (effort xhigh) | shell_lex/syntax/conditional.rs,
          syntax.rs, scan.rs, grammar_tests.rs, nesting_tests.rs
        - parse-interest | codex sol | registry/interest.rs, registry.rs, entry.rs, tests/registry.rs,
          verify/matchers/mod.rs, verify/matchers/tests.rs
        - pinned-tests | loom-software-engineer | tests/entry.rs, poll_guard/tests.rs, the two loom-hooks/tests
          scripts, README.md (fixture-backed tests and shell scripts Codex cannot run)

        Codex units carry no git and no .loom paths, finish inside 1500 s, and may run only cargo build,
        cargo test --no-run and the filtered lexer or registry tests named in their brief.

        MEMORY: record with loom memory note "stale-knowledge: ..." for architecture/hook-system.md "Built-in
        Guards" (the lexer-refusal row says every guard exits 2; the sentence that three advisory guards also
        block on an unparsable command), architecture/hook-system.md "Shell Lexer Design Choices" (2 splice
        levels, 16 KiB, the ambiguous #), concerns/code-quality-and-hook-debt.md "Built-In Guard Gaps"; record
        with loom memory decision the per-guard interest table (commit-filter extra needle commit, poll-guard
        Never with its proof, worktree-isolation Never backed by the sandbox).

        Use parallel subagents and skills to maximize performance.
      dependencies: []
      working_dir: "."
      files:
        - "loom/src/hooks/guard/entry.rs"
        - "loom/src/hooks/guard/registry.rs"
        - "loom/src/hooks/guard/registry/interest.rs"
        - "loom/src/hooks/guard/tests/registry.rs"
        - "loom/src/hooks/guard/tests/entry.rs"
        - "loom/src/hooks/guard/verify/matchers/mod.rs"
        - "loom/src/hooks/guard/verify/matchers/tests.rs"
        - "loom/src/hooks/guard/discipline/poll_guard/tests.rs"
        - "loom/src/parser/shell_lex.rs"
        - "loom/src/parser/shell_lex/parse.rs"
        - "loom/src/parser/shell_lex/splice.rs"
        - "loom/src/parser/shell_lex/syntax/conditional.rs"
        - "loom/src/parser/shell_lex/syntax.rs"
        - "loom/src/parser/shell_lex/scan.rs"
        - "loom/src/parser/shell_lex/tests.rs"
        - "loom/src/parser/shell_lex/grammar_tests.rs"
        - "loom/src/parser/shell_lex/nesting_tests.rs"
        - "loom/src/parser/shell_lex/bash_differential_tests.rs"
        - "loom-hooks/tests/prefer-modern-tools-quoted-payload.sh"
        - "loom-hooks/tests/worktree-isolation-quoted-payload.sh"
        - "loom/tests/bash_guard_parse_interest_contracts.rs"
      before_stage:
        - command: test -e loom/src/hooks/guard/registry/interest.rs
          exit_code: 1
          description: "before the stage: the per-guard parse-interest table does not exist"
      after_stage:
        - command: test -e loom/src/hooks/guard/registry/interest.rs
          exit_code: 0
          description: "after the stage: loom/src/hooks/guard/registry/interest.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- hooks::guard:: parser::shell_lex:: plan::schema::validation:: testrun::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test bash_guard_parse_interest_contracts --test hook_run_contracts --test hook_main_checkout_contracts"
          timeout_secs: 900
        - "bash scripts/check-hook-syntax.sh"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
      artifacts:
        - "loom/src/hooks/guard/registry/interest.rs"
        - "loom/src/parser/shell_lex/splice.rs"
        - "loom/src/parser/shell_lex/syntax/conditional.rs"
        - "loom/src/parser/shell_lex/bash_differential_tests.rs"
      reachable: []
      wiring:
        - source: "loom/src/hooks/guard/entry.rs"
          pattern: "blocks_on_unparsed"
          literal: true
          description: "the per-guard entry point consults the interest table before it refuses an unparsed command"
        - source: "loom/src/parser/shell_lex/scan.rs"
          pattern: "ParseError::ExtglobCommand"
          literal: true
          description: "the scanner reports an extglob in command position with its own error"
      contracts:
        - id: unparsed-needle-rule
          file: loom/tests/bash_guard_parse_interest_contracts.rs
          scenario: "Run loom hook run <name> through env!(CARGO_BIN_EXE_loom) with every LOOM_ variable cleared, from an empty temp dir, one Bash payload each (copy run_hook from loom/tests/hook_run_contracts.rs). git-add-guard: echo followed by an unterminated double quote exits 0 with empty stderr; 'git add -A' followed by an unterminated double quote exits 2 with first stderr line starting [git-add-guard/unparsed]; the same with git spelled g, backslash, it and add spelled a, quote, d, quote, d; an ANSI-C word dollar-single-quote-x67-it followed by an unterminated double quote exits 2 with [git-add-guard/unparsed] (the dollar-quote forces the block); printf %s with an unterminated double quote exits 0. commit-filter: 'c=commit; $G $c -m x' followed by an unterminated double quote exits 2 with [commit-filter/unparsed]; echo with an unterminated double quote exits 0. loom-control-complete (stage env as in hook_false_positive_contracts.rs completion(): LOOM_STAGE_ID, LOOM_SESSION_ID, LOOM_WORKTREE_PATH, LOOM_WORK_DIR, LOOM_BIN, run from the fixture worktree): 'x stage complete build-api' followed by an unterminated double quote exits 2 with [loom-control-complete/unparsed]; 'x stage list build-api' followed by an unterminated double quote exits 0."
          rejects: "An entry that still maps every Unparsed to a block (the no-needle echo case fails), one that maps every Unparsed to an allow (the git add case fails), a needle test that reads the raw text without undoing quotes and escapes (the g-backslash-it case fails), one that drops the commit or stage-and-complete extras so a renamed binary or a commit indirection slips through a parse failure, or one that ignores the dollar-quote."
        - id: fail-open-guards
          file: loom/tests/bash_guard_parse_interest_contracts.rs
          scenario: "Fixture with a worktree: a temp root holding repo/src/main.rs and repo/.worktrees/stage-a, the hook run from that worktree with PWD set and LOOM_ and GIT_ variables cleared (copy Fixture from loom/tests/hook_main_checkout_contracts.rs). loom hook run worktree-isolation: 'cat <repo>/src/main.rs' exits 2 with first line [worktree-isolation/main-checkout]; the same command followed by a space and an unterminated double quote exits 0; 'git add -A' followed by an unterminated double quote exits 0 (Never: even with a needle). The same 'git add -A' plus unterminated quote through loom hook run git-add-guard exits 2 with [git-add-guard/unparsed]. Advisory guards from an empty directory with LOOM_ cleared: loom hook run prefer-modern-tools with 'grep -rn' followed by an unterminated double quote exits 0 with empty stderr; loom hook run poll-guard with 'pwd' and an unterminated single quote exits 0 with empty stderr."
          rejects: "A table that gives worktree-isolation or an advisory guard the shared needles (the git add case would exit 2), a rule that also silences the parsed main-checkout block, or an entry that blocks every Never guard because it reads the interest only for registered Blocking names."
        - id: lexer-limits-and-conditionals
          file: loom/tests/bash_guard_parse_interest_contracts.rs
          scenario: "loom hook run git-add-guard, LOOM_ cleared, from an empty temp dir. Each exits 2 with first line [git-add-guard/dangerous-add] (the lexer sees the command, never unparsed): '[[ x =~ (a #) ]] && git add -A'; '[[ x =~ a|#b ]] && git add -A'; '[[ $x =~ a#b ]] && git add -A'; sh -c with a 100000-byte script of 'echo hi;' repeated that ends in 'git add -A'; four nested levels of sh -c quoting that end in 'git add -A'. Each exits 0 with empty stderr: '[[ ( -n x ) ]] # git add -A'; '[[ x ]] # git add -A'; '[[ x =~ a ]] && echo #(git add -A)'; '[[ x =~ (a #) ]] && echo hi' (HEAD refuses it as ambiguous). Past the limits: a 140000-byte sh -c script ending in 'git add -A' and five nested levels ending in 'git add -A' each exit 2 with [git-add-guard/unparsed], and the same two shapes holding only 'echo hi' exit 0. '@(git) add -A' exits 2 with [git-add-guard/unparsed] and a first stderr line containing 'extglob'; '@(ls) -l' exits 0."
          rejects: "A lexer fix that reads every # inside [[ ]] as literal (the commented git add -A would block) or as a comment (the regex operand case would hide git add -A), one that keeps refusing 20 KiB or three-level splices, one that removes the limits instead of raising them (the 140000-byte and five-level cases must still fail to parse), or one that parses an extglob command name instead of refusing it."
      harness: []
    - id: retry-bounds
      name: "Bounded churn loops, full gate diagnostics, honest freeze give-up"
      summary: >-
        A stage that fails eight completion runs (or repeats the same failing check eight times), uses
        four full-change review rounds with a finding still open, or files six disputes in total is now
        parked for an operator with an actionable reason, and approve, reset and retry release those
        budgets.
        Rejected completions show their full reason and failed criteria show the end of their logs; a
        pending gate shows how long it has run; a freeze whose application gives up says truthfully
        whether a refusal was filed.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Bound the churn loops of proposal 7.4 and 7.5 item 4 (completion, check, review and dispute
        loops), deliver full gate diagnostics, fix the freeze apply-retry give-up, and make a slow
        pending gate distinguishable from a hang. Builds on approve-and-reachable-dispute: its approve
        release function (commands/stage/human_review_budgets.rs release_budgets) and its dispute
        baselines (models/stage/dispute_budgets.rs ApprovalBaseline, spent(stage, kind),
        record_approval(stage, amendments_charged)) exist when this stage starts; this stage's new
        counters join them and are consumed unchanged.

        Verified facts (re-read before changing):
        - handoff/schema/completion.rs CompletionAttemptEvidence::is_actionable requires all_passed and an
          external failure code, so a ToolFailed attempt never becomes a CompletionBlocker; the only bound
          is MAX_EVIDENCE_NONCES = 32 per (stage_id, session_id) checkpoint (handoff/completion/
          checkpoint.rs record_attempt, ensure_identity), so 32 x N sessions for a stage: a per-session
          cap bounds nothing across sessions, which is why the failed-run counter is stage-wide. The 32
          stays as a per-session backstop.
        - stage.fix_attempts is charged only by commands/stage/merge/preflight.rs admit_retry (merge
          retries). Review rounds are unbounded (verify/review/store.rs next_round only checks overflow),
          and scoped and unscoped rounds share one number sequence, so rounds are counted by kind
          (ReviewRound::counts_for_gate in store_scope.rs), never by number.
        - Six dispute kinds, MAX_DISPUTES_PER_KIND = 3 each; five are filed by the agent and
          freeze_refusal_disputes by the daemon (event_handler/freeze_refusal.rs file_refusal).
          approve-and-reachable-dispute keeps filed counters monotone (zeroing dispute_count reopens the
          stale-verdict guard in adjudication/apply_persist.rs persist_verdict_result): approve writes
          tally.approved baselines and every budget reads spent = filed minus baseline.
        - host_verify/apply_retry.rs give_up DOES call record_freeze_failure, which files a refusal
          (orchestrator/core/host_jobs_tests.rs exhausted_freeze_retry_publishes_an_infrastructure_refusal).
          The real defects: the marker starts "apply failed:", which commands/stage/contracts/freeze_follow.rs
          report maps to "filed nothing; run the freeze again"; and an Err from the refusal write returns
          before the marker, so give_up re-runs on every tick with no bound.
        - A failed run already prints each failure's summary (8 KiB head cut, 20-line output tails) and
          its log path (host_verify/wait_report.rs finished_text). The first-line 512-byte cut is the
          DaemonRejected reason (complete_relay.rs application) and the checkpoint diagnostic_first_line.
          apply_rejection.rs criteria() records a held (RunOrigin::Kept) pass as plain passed.
        - ReviewRound::counts_for_gate (store_scope.rs) is true for a well-formed unscoped round.
          verify/review/gate.rs check (line 67) takes its open findings from
          store::open_among(&rounds, &rulings, &carried), with no severity filter.

        Design (settled; signatures and visibility are binding):
        Wave A (parallel, disjoint files):
        1. m0: handoff/schema/completion.rs CriterionResult gains
           #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub held: bool.
           completion_validate.rs hash_criteria encodes "{id}={passed}" when held is false (unchanged) and
           "{id}={passed}:held" when true. Every struct-literal site of this CriterionResult gets held: false
           (the compiler is the authority; verify::criteria::CriterionResult is a different type).
           host_verify/apply_rejection.rs criteria() sets held: outcome.origin == Some(RunOrigin::Kept).
           orchestrator/monitor/events.rs CompletionEscalation gains NoProgress and ReviewNoProgress.
        2. f1b: verify/review/churn.rs (pub mod churn in verify/review/mod.rs; unit tests in churn_tests.rs):
           pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4;
           pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32> }
           impl ReviewChurn { pub fn exhausted(&self) -> bool  // counted >= 4 && open > 0
             pub fn budget_line(&self) -> String; pub fn park_reason(&self, stage_id: &str) -> String }
           pub fn review_churn(rounds: &[ReviewRound], rulings: &Rulings, carried: &Carried,
             released_at: Option<DateTime<Utc>>) -> ReviewChurn
           pub fn load_review_churn(work_dir: &Path, stage_id: &str,
             released_at: Option<DateTime<Utc>>) -> Result<ReviewChurn>
           AGREEMENT RULE: a round counts when round.counts_for_gate() (well formed and unscoped) and
           (released_at is None or its harvested_at is later); rounds lists the counted round numbers in
           order, counted is their number; round numbers are never compared. open is the length of
           store::open_among(&rounds, &rulings, &carried) over every recorded round (scoped rounds'
           resolutions and rounds before the release included): the same call over the same inputs that
           verify/review/gate.rs check makes, no severity filter, no suggestion counted. Write review_churn
           through that call, never through a second count of findings.
           Texts: budget_line "Review budget: <counted> of 4 full-change review rounds used since the last
           release (<open> findings open); scoped rounds do not count." plus, when counted is 3, " The next
           full-change round that leaves a finding open parks the stage for an operator."; park_reason
           "review round cap: <counted> full-change review rounds since the last release (rounds <list>)
           still leave <open> findings open; scoped rounds do not count. Read loom stage review status
           <stage_id>, then approve (fresh session; failed-run, review and dispute budgets released),
           force-complete or reject the review". The load_review_churn signature above is exact: item 14
           (minor-findings-and-check-timing) calls it and ReviewChurn::exhausted() unchanged and edits neither
           churn.rs nor churn_tests.rs (its test is in verify/review/gate_tests.rs, its contract in
           loom/tests/review_cap_agreement_contracts.rs).
        3. f2s: models/stage/retry_bounds.rs (pub mod retry_bounds; models/stage/mod.rs re-exports
           RetryBounds, RunKind and MAX_FAILED_RUNS; unit tests in retry_bounds_tests.rs). Stage gets
           #[serde(flatten)] pub retry: RetryBounds after tally (types.rs, defaults.rs).
           pub const MAX_FAILED_RUNS: u32 = 8. pub enum RunKind { Completion, Check }.
           #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)] pub struct RetryBounds {
             #[serde(default)] pub failed_runs: u32,
             #[serde(default, skip_serializing_if = "Option::is_none")] pub failed_runs_fingerprint: Option<String>,
             #[serde(default, skip_serializing_if = "Option::is_none")] pub failed_runs_job: Option<String>,
             #[serde(default, skip_serializing_if = "Option::is_none")] pub review_release_at: Option<DateTime<Utc>> }
           failed_runs_fingerprint is the failing fingerprint of the most recent failed run seen, charged or
           not; failed_runs_job is that run's job id.
           pub fn failed_runs_after(&self, job_id: &str, kind: RunKind, fingerprint: &str) -> Option<u32>
           (the count failed_runs holds once the job is applied; None when the run does not count: same job id
           as failed_runs_job gives Some(failed_runs) when failed_runs > 0, else None; Completion gives
           failed_runs + 1 saturating; Check gives failed_runs + 1 when fingerprint equals
           failed_runs_fingerprint, else None).
           pub fn record_failed_run(&mut self, job_id: &str, kind: RunKind, fingerprint: &str) -> Option<u32>
           (a repeated job id changes nothing; otherwise applies failed_runs_after, then sets
           failed_runs_fingerprint and failed_runs_job for every run, counted or not, so a retried
           application never counts twice).
           pub fn clear_failed_runs(&mut self, job_id: &str) (failed_runs 0, fingerprint None, job Some);
           pub fn failed_runs_exhausted(&self) -> bool (failed_runs >= MAX_FAILED_RUNS).
           impl Stage { pub fn release_retry_bounds(&mut self, now: DateTime<Utc>) } zeroes the run
           fields and sets review_release_at = Some(now).
        4. f3: host_verify/run_fingerprint.rs (mod run_fingerprint): pub fn failing_fingerprint(outcomes:
           &[CriterionOutcome], error: Option<&str>) -> Option<String>: sha256 hex over failing outcomes
           sorted by label (label, NUL, normalized summary, NUL), then the normalized error; None when
           nothing failed and no error. Normalization replaces each match of
           \b\d+(?:\.\d+)?\s?(?:ns|µs|us|ms|s|secs?|seconds|m|mins?|minutes|h)\b with <t> and nothing else.
           Only a failed check run's charge depends on equality; a completion run charges whatever its
           fingerprint. host_verify/excerpt.rs (pub mod excerpt): pub fn head_and_tail(text: &str,
           head: usize, tail: usize) -> Cow<'_, str> (char-boundary safe, prefers line boundaries, middle
           marker "[... <n> bytes omitted ...]"); pub fn read_head_and_tail(path: &Path, head: usize,
           tail: usize) -> io::Result<(String, u64)> (seeks; reads at most head + tail bytes; lossy UTF-8;
           total size); pub const EXCERPT_HEAD_BYTES: usize = 1024; pub const EXCERPT_TAIL_BYTES: usize =
           7168; pub const REPORT_EXCERPT_BUDGET_BYTES: usize = 24576; pub const REJECTION_FILE: &str =
           "rejection.txt". host_verify/mod.rs declares both modules.
        5. w5: freeze give-up, item 9 below. A6 (w6a): the stage-wide dispute cap, item 10 first half.
        6. d1: doctrine sentences, item 12.
        Wave B (after the Wave A rows named in each row's shared context):
        7. f2c: host_verify/churn.rs (declared from apply.rs as #[path = "churn.rs"] mod churn;):
           pub(crate) fn charge_failed_run(work_dir: &Path, record: &JobRecord, outcomes: &[CriterionOutcome],
           error: Option<&str>) -> Result<u32> (update_stage; a failed completion run: RunKind::Completion
           with failing_fingerprint(..), or the fixed text no-failing-criterion when nothing failed and
           there is no error; returns failed_runs afterwards);
           pub(crate) fn charge_check(work_dir: &Path, record: &JobRecord) -> Result<Applied> (Failed check,
           not contracts, not at_base, owning Stage or Knowledge session, stage Executing; RunKind::Check,
           no charge when failing_fingerprint is None; returns Applied::Ignored("failed check counted: <n>
           of 8") or Applied::Ignored("failed check not counted: its failure differs from the previous
           failed run's"), which describe prints as the marker);
           pub(crate) fn clear_failed_runs(work_dir: &Path, record: &JobRecord) -> Result<()>;
           pub(super) fn failed(work_dir, stage, session, record) -> Result<Applied> (calls
           apply_rejection::record_failure, then charge_failed_run with the loaded result's outcomes and
           error); pub(super) fn reject(work_dir, stage, record, result, reason) -> Result<Applied> (writes
           the whole reason, control characters stripped except newline and tab with
           models::dispute::strip_control, to REJECTION_FILE in the job directory with store::save_job_file
           before the checkpoint, calls apply_rejection::record_rejection, then clear_failed_runs).
           apply.rs: apply_failed calls churn::failed; both record_rejection call sites of apply_passed call
           churn::reject; the JobKind::Check arm calls churn::charge_check instead of returning
           Ignored("a check changes no stage state"); COMPLETING_SESSION_TYPES becomes pub(super);
           describe and apply_freeze use freeze::refused_note and freeze::WRITER_GONE. A cancelled or
           interrupted run and a VerdictComplete run charge nothing.
        8. w1a: orchestrator/monitor/completion_blockers.rs scan_stage, for an Executing stage with a
           session, before the checkpoint read: stage.retry.failed_runs_exhausted() gives an Observation
           with NoProgress (fingerprint failed_runs_fingerprint or failed-runs, repeat failed_runs); else
           for plan_version 2 the cached review churn (new monitor/review_churn_watch.rs, cache key
           (store::next_round, stage.retry.review_release_at), load_review_churn only when the key changes;
           a load error is logged and treated as not exhausted for that tick) gives ReviewNoProgress
           (fingerprint review-round-<last counted round>, repeat counted) when ReviewChurn::exhausted().
           The existing blocker path runs only when neither fired. Register the module in monitor/mod.rs.
           w1a also creates monitor/no_progress_scan_tests.rs with one pure test (the failed-run
           observation of an in-memory Stage with failed_runs 8 and no fingerprint carries failed-runs)
           and declares it in completion_blockers.rs with a cfg(test) path attribute; c2 extends it.
        9. w1b: loop_recovery/park.rs current_completion_failure, for NoProgress and ReviewNoProgress,
           reloads the stage, requires Executing and the same session, then re-checks the cause with
           loop_recovery/no_progress.rs (new): pub(super) fn failed_runs_reason(stage: &Stage, work_dir:
           &Path) -> Option<String> (Some when stage.retry.failed_runs_exhausted()) and pub(super) fn
           review_rounds_reason(stage: &Stage, work_dir: &Path) -> Result<Option<String>> (Some of
           ReviewChurn::park_reason when load_review_churn(..).exhausted()); None means released and
           nothing parks. park_completion takes that reason unchanged for these two causes and keeps
           "completion blocked ... after N verified attempts" for blocker escalations. park.rs is 397
           lines: first move the free fn session_child_disposition (line 257) and helpers only it uses into
           loop_recovery/child_disposition.rs. The park keeps going through the writer-takedown path.
           Failed-run reason: "run limit: <n> failed runs counted against this stage since its last
           release (every failed completion run counts; a check run counts when its failure repeats the
           previous failed run's); last failing criteria <labels>; last job <id>, logs in <job dir>. Fix
           the plan or the code, then approve (fresh session; failed-run, review and dispute budgets
           released), force-complete or reject the review". A stage parked for NoProgress keeps
           failed_runs at 8 until approve, reset or retry release it. Pure unit tests of the two reasons
           in no_progress_tests.rs. w1b also creates loop_recovery/park_no_progress_tests.rs with one pure
           test (failed_runs_reason of a default Stage is None), declared in loop_recovery/mod.rs; c2
           extends it.
        10. w5 (Wave A): host_verify/apply_retry.rs record_freeze_failure -> Result<FreezeGiveUp> { Filed(detail),
           Superseded, NotOwner, NotRunning, AlreadyFrozen }; give_up writes the marker: Filed as
           freeze::refused_note(detail) ("refused the contract run: infrastructure: ..."), Superseded as
           NEWER_REFUSAL, NotOwner as WRITER_GONE, NotRunning as "the stage is no longer executing",
           AlreadyFrozen as ALREADY_FROZEN. freeze.rs gets pub const FREEZE_REFUSED_NOTE: &str = "refused
           the contract run"; pub(super) const ALREADY_FROZEN: &str = "already frozen"; pub(super) const
           WRITER_GONE: &str = "contract writer no longer owns the stage"; pub(super) fn
           refused_note(detail: &str) -> String. freeze_refuse.rs gets pub(super) const NEWER_REFUSAL: &str
           = "a newer freeze refusal is recorded". A refusal-write Err bumps job file give-up-attempts;
           below MAX_GIVE_UP_ATTEMPTS = 5 it returns the Err (no marker); at 5 the marker is "apply failed:
           <reason>; the refusal could not be recorded: <error line>". VerdictComplete keeps its per-tick
           retry (its hand-back has no other owner). Skip cases are decided by: NotOwner,
           contract_phase.rs charge_contract_respawn (fresh writer) or request_contract_review; NotRunning,
           the operator's human-review decision or the daemon's requeue; AlreadyFrozen, stage_spawn.rs
           load_freeze spawning the implementer. commands/stage/contracts/freeze_follow.rs: its REFUSED
           constant becomes crate::host_verify::freeze::FREEZE_REFUSED_NOTE.
        11. Disputes and releases. w6a (Wave A): dispute_budgets.rs pub const MAX_DISPUTES_PER_STAGE: u32 = 6;
           pub fn spent_total(stage: &Stage) -> u32 (sum of spent over the five agent-filed kinds: criterion,
           findings, contract, integrity, impact-tests; the daemon-filed FreezeRefusal kind is not summed);
           pub enum Exhaustion { Kind { spent: u32 }, Stage { spent: u32 } };
           pub fn exhaustion(stage, kind) -> Option<Exhaustion> (kind first, then, for every kind except
           FreezeRefusal, spent_total >= 6); pub fn criterion_exhaustion(stage) -> Option<Exhaustion>;
           exhausted delegates; Stage::dispute_budget_exhausted uses criterion_exhaustion;
           Stage::max_disputes_per_stage deleted (one caller, dispute.rs exhausted_refusal);
           pub fn dispute_budget_line(stage, kind) -> String: "Dispute budget: <total> of 6 agent-filed
           disputes used for this stage, <k> of 3 <kind> disputes; a filing past either limit parks the
           stage for an operator." Kind texts stay byte for byte. Stage texts: review reason "Dispute
           budget exhausted (<n> of 6 agent-filed disputes across all kinds); decide with loom stage
           human-review <id> (approve releases every dispute budget)"; refusal "Dispute budget exhausted
           (<n> agent-filed disputes across all kinds; max is 6 per stage)." dispute_kinds.rs
           exhausted_response and escalate_exhausted and dispute.rs exhausted_refusal take decision and text
           from the Exhaustion. escalate_freeze_refusal and event_handler/freeze_refusal.rs are not
           changed. w6b (Wave B): commands/stage/dispute_next_step.rs gains pub(super) fn
           budget_note(stage_id: &str, kind: &DisputeKind) -> Option<String> (best effort; None on error);
           dispute_transport.rs prints it after a filed dispute on the socket path (handle_response), the
           relay path (send_via_relay) and the queued path (queue_dispute). review_status.rs prints
           load_review_churn(..).budget_line(). stage.release_retry_bounds(Utc::now()) is called in
           human_review_budgets.rs release_budgets (inside approve's update_stage closure, after
           record_approval), in state.rs apply_reset and in skip_retry.rs apply_retry_delta.
           ApprovalCounts gains no field. The release_budgets doc comment counter table gains three rows.
           apply_reset also calls dispute_budgets::record_approval(stage, 0) before release_retry_bounds,
           so loom stage reset rebases every dispute budget like approve (filed counters unchanged).
        12. w3 (Wave B): wait_report.rs write_failure prints, for an acceptance outcome with a log,
           verify::criteria::output::summary_head(summary) (new: summary up to the first stderr/stdout tail
           header) then read_head_and_tail(log, 1024, 7168) under "    output (first 1024 and last 7168 of <n>
           bytes; full log: <path>):" (whole log when it fits); past REPORT_EXCERPT_BUDGET_BYTES only the
           summary's first line and the log path. finished_text of a failed Complete or Check run (not
           contracts, not at_base) prints, from stage.retry.failed_runs_after(job, kind, &fingerprint) (a
           Complete run with no failing fingerprint uses the same fixed text as the charge; a Check run with
           none prints nothing) when it is Some(n): at n == MAX-1 (7) "Run limit: this failed
           <completion|check> run is counted <n> of <MAX> against this stage (every failed completion
           counts, and a check counts when its failure repeats the previous failed run's). One more counted
           run parks the stage for an operator. Read the output above, change approach, or dispute a
           criterion that cannot pass where completion runs." and at n >= MAX (8) "Run limit: <n> of <MAX>
           failed runs counted; loom parks the stage for an operator. End the session." An uncounted check
           run prints neither. child_complete.rs check_outcome returns (CriterionOutcome,
           Option<Vec<u8>>): summary head_and_tail(text, 2048, 6016), full text as log when cut; child.rs goal
           summary likewise. wait.rs: WaitOutcome::Pending and Poll::Waiting gain since:
           Option<PendingSince> (pub struct PendingSince { pub queued_at: DateTime<Utc>, pub started_at:
           Option<DateTime<Utc>> }). Pending line: "<heading>: running <elapsed> (queued <wait>), <done>
           criteria done. The gate is still working; run the same command again to keep waiting." or
           "<heading>: queued <elapsed>, not started yet. Run the same command again to keep waiting.",
           then "The last finished <kind> run of this stage took <d>." when one exists (utils::format_elapsed).
           complete_relay.rs rejected arm prints REJECTION_FILE through head_and_tail(.., 1024, 7168) plus
           "full text: <abs path>" when cut (fallback diagnostic_first_line); pending-after-pass says how
           long ago the run passed.
        13. d1 (Wave A) doctrine. README.md dispute section: the sentence "Each kind has its own budget of
           three disputes per stage." gains "and a stage files at most six agent-filed disputes across all
           kinds (freeze-refusal, filed by loom, is outside the six and keeps its budget of three); a filing
           past either limit sends the stage to NeedsHumanReview and every dispute command prints what is
           left". README.md gets one new paragraph starting "**Run limits.**" (failed-run cap 8 with its
           check-repeat rule, review cap of 4 full-change rounds with a finding open, scoped rounds not
           counted, the Run limit notice at 7 and 8, loom stage review status prints the review budget,
           approve and loom stage reset release all of it, loom stage retry releases the run and review
           limits). The README command comment for loom stage review status gains the review budget.
           skills/loom-orchestration/SKILL.md "A fourth dispute of a kind means NeedsHumanReview." becomes
           "A fourth dispute of one kind, or a seventh agent-filed dispute across all kinds, means
           NeedsHumanReview; every dispute command prints what is left." and its completion paragraph gains
           one sentence on the run limits (eighth counted failed completion run; fourth full-change review
           round that leaves a finding open; scoped rounds not counted; Run limit notice at 7 and 8).
           skills/loom-plan-writer/references/v2-contracts.md "A stage may file 3 disputes of each kind; an
           exhausted budget sends it to human review." becomes "A stage may file 3 disputes of each kind and
           at most six agent-filed disputes across all kinds; an exhausted budget sends it to human review,
           and each filing prints what is left." The row first runs rg -n -i over README.md, skills, agents,
           codex, commands, CLAUDE.md.template and AGENTS.md.template for any other sentence that states a
           dispute, failed-run or review-round count and fixes it too (rows of skills the stage does not own
           are reported, not edited).
           d1 also applies two sentences of approve-and-reachable-dispute that live in files this stage edits
           after it: skills/loom-plan-writer/SKILL.md gains reachable in the --field list and [reachable n]
           in the label list, and the v2-contracts.md zero-test guard row names the artifacts and reachable
           lists. SIZE CEILING: skills/loom-orchestration/SKILL.md grows here, and two tests cap it:
           ORCHESTRATION_SKILL_MAX_BYTES in loom/src/orchestrator/signals/tests_size.rs and
           ORCHESTRATION_SKILL_CAP in loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs (both
           25_600 at the base). d1 sets both to the byte count wc -c prints for the file after its edit (about
           26_000); later stages that grow the file raise them again to their own measured size.

        No config key: approve releases every budget, and no operator need for another number exists.

        INVARIANTS: every failed completion run is charged once to the stage-wide failed-run counter
        whatever its fingerprint, and a failed check run is charged only when its failing fingerprint
        (after duration normalization) equals the previous failed run's, so a check fix loop whose
        failures change is never capped; the stored fingerprint and job id follow every failed run,
        charged or not, so each job id is charged at most once across apply retries and daemon restarts;
        counted review rounds are the counts_for_gate rounds harvested after review_release_at, never
        compared by round number, and ReviewChurn.open is the length of store::open_among over the same
        rounds, rulings and carried findings verify/review/gate.rs check reads, with no severity filter and
        no suggestion counted, so the cap's open finding is exactly the gate's open finding and a stage
        parks only when the fourth counted round leaves one open; the stage-wide dispute cap sums spent of
        the agent-filed kinds only and never the daemon's freeze refusals; a park re-checks its cause on the
        freshly loaded stage and goes through the writer-takedown path that waits while a child is active;
        approve, reset and retry release every new counter; a freeze give-up writes its marker after at
        most 5 failed refusal writes and its note says whether a refusal was filed; excerpts never read
        more than head plus tail bytes of a log and never split a UTF-8 character.

        Workers. Wave A rows start together (codex units, one concern each, disjoint files; astra units
        marked algorithmically hard run at effort xhigh within the hard 1500 s Codex deadline, so at most
        25 minutes; sol units stay near 12). Every path has one owner row: m0 sweeps held: false in
        park_tests.rs and completion_blockers_tests.rs; c2 writes its cases in the new test files that
        w1a and w1b own (create and declare), taking each over after that row returned. A Wave B row starts
        when the Wave A rows it names report; a Wave C row starts when its named rows report. Codex units
        run no fixture-backed test and no git; they compile with cargo check --manifest-path
        loom/Cargo.toml --lib and run the scoped pure tests named in their brief. Every fix round goes to
        a Claude worker (loom-software-engineer), never back to codex.
        - m0-mechanical-foundation | codex terra | loom/src/handoff/schema/completion.rs,
          loom/src/handoff/schema/completion_validate.rs, loom/src/handoff/completion/schema_tests.rs,
          loom/src/handoff/completion/shared_tests.rs, loom/src/handoff/completion/attest_tests.rs,
          loom/src/handoff/completion/checkpoint_tests.rs, loom/src/handoff/completion/conflict_tests.rs,
          loom/src/handoff/generator/lookup_tests.rs, loom/src/handoff/generator/tests.rs,
          loom/src/handoff/generator/merge_tests.rs, loom/src/status/data/completion_view/tests.rs,
          loom/src/status/data/criteria_results_tests.rs, loom/src/status/data/collector_tests.rs,
          loom/src/stage_service/control_block_agent_tests.rs, loom/src/stage_service/control_block_gaps.rs,
          loom/src/orchestrator/core/loop_recovery/park_tests.rs,
          loom/src/orchestrator/monitor/completion_blockers_tests.rs,
          loom/src/orchestrator/core/event_handler/recover_hung_tests.rs,
          loom/src/host_verify/apply_rejection.rs, loom/src/orchestrator/monitor/events.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/m0-mechanical-foundation.md
        - f1b-review-churn | codex astra, algorithmically hard | loom/src/verify/review/churn.rs,
          loom/src/verify/review/churn_tests.rs, loom/src/verify/review/mod.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/f1b-review-churn.md
        - f2s-retry-state | codex astra, algorithmically hard | loom/src/models/stage/retry_bounds.rs,
          loom/src/models/stage/retry_bounds_tests.rs, loom/src/models/stage/types.rs,
          loom/src/models/stage/defaults.rs, loom/src/models/stage/mod.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/f2s-retry-state.md
        - f3-excerpt-fingerprint | codex sol | loom/src/host_verify/run_fingerprint.rs,
          loom/src/host_verify/run_fingerprint_tests.rs, loom/src/host_verify/excerpt.rs,
          loom/src/host_verify/excerpt_tests.rs, loom/src/host_verify/mod.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/f3-excerpt-fingerprint.md
        - w5-freeze-give-up | codex astra, algorithmically hard | loom/src/host_verify/apply_retry.rs,
          loom/src/host_verify/freeze.rs, loom/src/host_verify/freeze_refuse.rs,
          loom/src/commands/stage/contracts/freeze_follow.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/w5-freeze-give-up.md
        - w6a-dispute-cap | codex astra, algorithmically hard | loom/src/models/stage/dispute_budgets.rs,
          loom/src/stage_service/dispute_kinds.rs, loom/src/stage_service/dispute.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/w6a-dispute-cap.md
        - d1-doctrine-budgets | codex terra | skills/loom-orchestration/SKILL.md,
          skills/loom-plan-writer/references/v2-contracts.md, skills/loom-plan-writer/SKILL.md,
          loom/src/orchestrator/signals/tests_size.rs,
          loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/d1-doctrine-budgets.md
        - f2c-charge-sites (Wave B, after m0, f2s, f3, w5) | codex astra, algorithmically hard |
          loom/src/host_verify/churn.rs, loom/src/host_verify/apply.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/f2c-charge-sites.md
        - w1a-monitor-detection (Wave B, after m0, f1b, f2s) | codex astra, algorithmically hard |
          loom/src/orchestrator/monitor/completion_blockers.rs,
          loom/src/orchestrator/monitor/review_churn_watch.rs,
          loom/src/orchestrator/monitor/no_progress_scan_tests.rs, loom/src/orchestrator/monitor/mod.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/w1a-monitor-detection.md
        - w1b-park (Wave B, after m0, f1b, f2s) | codex astra, algorithmically hard |
          loom/src/orchestrator/core/loop_recovery/park.rs,
          loom/src/orchestrator/core/loop_recovery/no_progress.rs,
          loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs,
          loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs,
          loom/src/orchestrator/core/loop_recovery/child_disposition.rs,
          loom/src/orchestrator/core/loop_recovery/mod.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/w1b-park.md
        - w3-diagnostics-pending (Wave B, after f2s, f3) | codex sol | loom/src/host_verify/wait.rs,
          loom/src/host_verify/wait_report.rs, loom/src/host_verify/tests_wait_live_log.rs,
          loom/src/host_verify/tests_wait_criteria.rs, loom/src/host_verify/child_complete.rs,
          loom/src/host_verify/child.rs, loom/src/verify/criteria/output.rs,
          loom/src/commands/stage/complete_relay.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/w3-diagnostics-pending.md
        - w6b-releases-and-lines (Wave B, after f1b, f2s, w6a) | codex terra |
          loom/src/commands/stage/human_review_budgets.rs, loom/src/commands/stage/state.rs,
          loom/src/commands/stage/skip_retry.rs, loom/src/commands/stage/dispute_transport.rs,
          loom/src/commands/stage/dispute_next_step.rs, loom/src/commands/stage/review_status.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/w6b-releases-and-lines.md
        - c1-apply-freeze-tests (Wave C, after f2c, w5) | loom-software-engineer (codex runs no
          fixture-backed test; job-directory and tick-driven fixtures) | loom/src/host_verify/tests_apply.rs,
          loom/src/host_verify/apply_rejection_tests.rs, loom/src/orchestrator/core/host_jobs_tests.rs,
          loom/src/commands/stage/contracts/freeze_follow_tests.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/c1-apply-freeze-tests.md
        - c2-monitor-park-wait-tests (Wave C, after w1a, w1b, w3) | loom-software-engineer (stage, round
          and job-directory fixtures; tick-driven scan; after w1a and w1b return it takes over and extends the two test files they
          created, no_progress_scan_tests.rs and park_no_progress_tests.rs) | loom/src/host_verify/tests_wait.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/c2-monitor-park-wait-tests.md
        - c3-dispute-release-tests (Wave C, after w6a, w6b) | loom-software-engineer (daemon dispute
          fixtures; approve, reset and retry fixtures) | loom/src/daemon/server/dispute_kinds_tests.rs,
          loom/src/commands/stage/human_review_tests.rs, loom/src/commands/stage/state_tests.rs,
          loom/src/commands/stage/review_status_tests.rs, loom/src/commands/stage/dispute_next_step_tests.rs |
          doc/plans/briefs/loom-priority-fixes/retry-bounds/c3-dispute-release-tests.md
        Every Codex job has a hard 1500 s deadline, so an astra unit is at most 25 minutes. Chain: f1b,
        f2s, m0 (at most 25 min) then w1a, w1b (at most 25) then c2 (about 15) then one review round
        (about 20): at most 85 minutes.
        Reviewers and the logic prober receive the INVARIANTS line. Contract files are frozen: no worker
        edits loom/tests/retry_bounds_contracts.rs or loom/src/host_verify/apply_retry_contract_tests.rs.

        Contract public surface (contracts are written from this before implementation):
        - loom::host_verify::apply::apply_finished on loom/tests/host_job_fixture build_fixture (stage-a
          Executing, owned by session-a): failed Complete jobs with fresh ids, saved through
          loom::host_verify::store::{save_current, save_result}; loom::fs::stage_store::load_stage;
          stage.retry.failed_runs, stage.retry.failed_runs_exhausted(),
          loom::models::stage::MAX_FAILED_RUNS (8), loom::models::stage::RunKind; failed Check jobs
          through the same apply_finished.
        - loom::verify::review::churn::{review_churn, ReviewChurn, MAX_COUNTED_REVIEW_ROUNDS} over
          loom::verify::review::store::{ReviewRound, RecordedFinding, Rulings, Carried} and
          loom::models::review::Finding.
        - loom::models::stage::dispute_budgets::{exhausted, record_approval, MAX_DISPUTES_PER_STAGE} and
          Stage::dispute_budget_exhausted().
        - The operator CLI loom stage human-review <id> --approve (built binary).
        - loom::host_verify::excerpt::head_and_tail.
        - In-crate: crate::host_verify::apply_retry::apply_record on a terminal Freeze JobRecord whose
          apply-attempts job file holds 10; crate::host_verify::store::load_job_file(.., "applied");
          crate::verify::contracts::refusal::daemon_refusal.

        Doctrine this stage makes false is fixed in this stage (row d1; its README sentences go to
        knowledge-distill): the dispute budget sentences in skills/loom-orchestration/SKILL.md and skills/loom-plan-writer/references/v2-contracts.md
        and the Run limits paragraph; the acceptance rg criteria check the new sentences.

        Before the final review: cargo fmt; a /// line is added, so run the rustdoc check; any ledgered
        file that shrank needs LOOM_LEDGER_TIGHTEN=1 and the lowered baseline (a plan-level ratchet file).

        MEMORY: record mistakes, decisions and surprises with loom memory immediately (subagents report
        theirs to you); never loom knowledge (implementation stage); never Claude Code auto-memory.

        ORDER IN THE PLAN: after approve-and-reachable-dispute (pinned interfaces); after signal-defects (both
        edit loom/src/orchestrator/signals/tests_size.rs); after outer-wall-closures (both edit
        loom/src/models/stage/mod.rs and skills/loom-plan-writer/SKILL.md); after brittle-checks (both edit
        skills/loom-plan-writer/references/v2-contracts.md).

        Use parallel subagents and skills to maximize performance.
      dependencies:
        [
          approve-and-reachable-dispute,
          signal-defects,
          outer-wall-closures,
          brittle-checks,
        ]
      working_dir: "."
      files:
        - "loom/src/handoff/schema/completion.rs"
        - "loom/src/handoff/schema/completion_validate.rs"
        - "loom/src/handoff/completion/schema_tests.rs"
        - "loom/src/handoff/completion/shared_tests.rs"
        - "loom/src/handoff/completion/attest_tests.rs"
        - "loom/src/handoff/completion/checkpoint_tests.rs"
        - "loom/src/handoff/completion/conflict_tests.rs"
        - "loom/src/handoff/generator/lookup_tests.rs"
        - "loom/src/handoff/generator/tests.rs"
        - "loom/src/handoff/generator/merge_tests.rs"
        - "loom/src/status/data/completion_view/tests.rs"
        - "loom/src/status/data/criteria_results_tests.rs"
        - "loom/src/status/data/collector_tests.rs"
        - "loom/src/stage_service/control_block_agent_tests.rs"
        - "loom/src/stage_service/control_block_gaps.rs"
        - "loom/src/orchestrator/core/loop_recovery/park_tests.rs"
        - "loom/src/orchestrator/monitor/completion_blockers_tests.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_tests.rs"
        - "loom/src/host_verify/apply_rejection.rs"
        - "loom/src/orchestrator/monitor/events.rs"
        - "loom/src/verify/review/churn.rs"
        - "loom/src/verify/review/churn_tests.rs"
        - "loom/src/verify/review/mod.rs"
        - "loom/src/models/stage/retry_bounds.rs"
        - "loom/src/models/stage/retry_bounds_tests.rs"
        - "loom/src/models/stage/types.rs"
        - "loom/src/models/stage/defaults.rs"
        - "loom/src/models/stage/mod.rs"
        - "loom/src/host_verify/run_fingerprint.rs"
        - "loom/src/host_verify/run_fingerprint_tests.rs"
        - "loom/src/host_verify/excerpt.rs"
        - "loom/src/host_verify/excerpt_tests.rs"
        - "loom/src/host_verify/mod.rs"
        - "loom/src/host_verify/apply_retry.rs"
        - "loom/src/host_verify/freeze.rs"
        - "loom/src/host_verify/freeze_refuse.rs"
        - "loom/src/commands/stage/contracts/freeze_follow.rs"
        - "loom/src/models/stage/dispute_budgets.rs"
        - "loom/src/stage_service/dispute_kinds.rs"
        - "loom/src/stage_service/dispute.rs"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-plan-writer/references/v2-contracts.md"
        - "skills/loom-plan-writer/SKILL.md"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
        - "loom/src/host_verify/churn.rs"
        - "loom/src/host_verify/apply.rs"
        - "loom/src/orchestrator/monitor/completion_blockers.rs"
        - "loom/src/orchestrator/monitor/no_progress_scan_tests.rs"
        - "loom/src/orchestrator/monitor/review_churn_watch.rs"
        - "loom/src/orchestrator/monitor/mod.rs"
        - "loom/src/orchestrator/core/loop_recovery/park.rs"
        - "loom/src/orchestrator/core/loop_recovery/no_progress.rs"
        - "loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs"
        - "loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs"
        - "loom/src/orchestrator/core/loop_recovery/child_disposition.rs"
        - "loom/src/orchestrator/core/loop_recovery/mod.rs"
        - "loom/src/host_verify/wait.rs"
        - "loom/src/host_verify/wait_report.rs"
        - "loom/src/host_verify/tests_wait_live_log.rs"
        - "loom/src/host_verify/tests_wait_criteria.rs"
        - "loom/src/host_verify/child_complete.rs"
        - "loom/src/host_verify/child.rs"
        - "loom/src/verify/criteria/output.rs"
        - "loom/src/commands/stage/complete_relay.rs"
        - "loom/src/commands/stage/human_review_budgets.rs"
        - "loom/src/commands/stage/state.rs"
        - "loom/src/commands/stage/skip_retry.rs"
        - "loom/src/commands/stage/dispute_transport.rs"
        - "loom/src/commands/stage/dispute_next_step.rs"
        - "loom/src/commands/stage/review_status.rs"
        - "loom/src/host_verify/tests_apply.rs"
        - "loom/src/host_verify/apply_rejection_tests.rs"
        - "loom/src/orchestrator/core/host_jobs_tests.rs"
        - "loom/src/commands/stage/contracts/freeze_follow_tests.rs"
        - "loom/src/host_verify/tests_wait.rs"
        - "loom/src/daemon/server/dispute_kinds_tests.rs"
        - "loom/src/commands/stage/human_review_tests.rs"
        - "loom/src/commands/stage/state_tests.rs"
        - "loom/src/commands/stage/review_status_tests.rs"
        - "loom/src/commands/stage/dispute_next_step_tests.rs"
        - "loom/tests/retry_bounds_contracts.rs"
        - "loom/src/host_verify/apply_retry_contract_tests.rs"
      before_stage:
        - command: "test -e loom/src/models/stage/retry_bounds.rs"
          exit_code: 1
          description: "before the stage: loom/src/models/stage/retry_bounds.rs exists is false"
      after_stage:
        - command: "test -e loom/src/models/stage/retry_bounds.rs"
          exit_code: 0
          description: "after the stage: loom/src/models/stage/retry_bounds.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- models::stage:: host_verify:: orchestrator::monitor:: orchestrator::core:: verify::review:: verify::criteria:: stage_service:: daemon::server:: commands::stage:: handoff:: status::data::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test retry_bounds_contracts"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - 'rg -qF "seventh agent-filed dispute across all kinds" skills/loom-orchestration/SKILL.md'
        - 'rg -qF "six agent-filed disputes across all kinds" skills/loom-plan-writer/references/v2-contracts.md'
        - 'rg -qF "[reachable n]" skills/loom-plan-writer/SKILL.md'
        - 'rg -qF "artifacts or reachable entry" skills/loom-plan-writer/references/v2-contracts.md'
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::tests_size orchestrator::signals::delegation_doctrine_contract_tests"
          timeout_secs: 900
      artifacts:
        - "loom/src/models/stage/retry_bounds.rs"
        - "loom/src/host_verify/run_fingerprint.rs"
        - "loom/src/host_verify/excerpt.rs"
        - "loom/src/host_verify/churn.rs"
        - "loom/src/verify/review/churn.rs"
        - "loom/src/orchestrator/monitor/review_churn_watch.rs"
        - "loom/src/orchestrator/core/loop_recovery/no_progress.rs"
      reachable:
        - symbol: charge_failed_run
          from: apply_finished
          description: "a failed completion run is charged to the stage's failed-run counter when the daemon applies it"
        - symbol: charge_check
          from: apply_finished
          description: "a failed check run is charged to the same counter"
        - symbol: review_churn
          from: scan_stage
          description: "the monitor's per-stage scan evaluates the review-round churn"
        - symbol: review_churn
          from: review_status
          description: "loom stage review status prints the review budget"
        - symbol: head_and_tail
          from: finished_text
          description: "a failed run's report prints head-and-tail excerpts"
        - symbol: failing_fingerprint
          from: finished_text
          description: "the failed-run report warns the session on the run before the cap"
        - symbol: release_retry_bounds
          from: handle_approve
          description: "approve releases the failed-run and review budgets"
        - symbol: release_retry_bounds
          from: apply_reset
          description: "loom stage reset releases them"
        - symbol: release_retry_bounds
          from: apply_retry_delta
          description: "loom stage retry releases them"
        - symbol: dispute_budget_line
          from: send_via_socket
          description: "a filed dispute prints the remaining dispute budget on the daemon-socket path"
        - symbol: dispute_budget_line
          from: send_via_relay
          description: "a filed dispute prints the remaining dispute budget on the relay path"
      wiring: []
      contracts:
        - id: failed-completions-reach-cap
          file: loom/tests/retry_bounds_contracts.rs
          scenario: "build_fixture(&[\"true\", \"false\"]) from loom/tests/host_job_fixture. Eight times: save a Failed Complete JobRecord for session-a with a fresh job id at the worktree HEAD and a JobResult whose outcomes are acceptance-0 passed and acceptance-1 failed with a summary that differs every time (\"  FAILED [criterion 1]: false\\n    exit code: 101\\n    stdout:\\n      failures: a::t<k>\\n      test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in <d>s\" with k = 1 to 8 and <d> 0.52, 1.07, 2.31, 0.48, 3.90, 1.15, 0.77, 2.02); call apply_finished. After the k-th, load_stage shows stage.retry.failed_runs == k; failed_runs_exhausted() is false after the seventh and true after the eighth, and MAX_FAILED_RUNS == 8. A second fixture applies eight failed Complete jobs with the identical summary and different durations: the same counts."
          rejects: "A completion cap that charges only when the failing fingerprint equals the previous run's (the changing failure text resets it, so a stage burns a session's 32 nonces again in every new session), or a fingerprint over the raw summary bytes, or a counter that treats each new job id as progress."
        - id: changing-check-failures-never-capped
          file: loom/tests/retry_bounds_contracts.rs
          scenario: 'Same fixture. Ten Failed Check jobs (JobKind::Check, session-a, not contracts, not at_base) with fresh ids whose acceptance-1 summary names a different failing test each time ("failures: a::t1", ... "failures: a::t10"), each applied with apply_finished. After every one stage.retry.failed_runs == 0 and failed_runs_exhausted() is false. Then three Failed Check jobs with one identical summary ("failures: a::same") and different durations: failed_runs reads 0, 1, 2 after them (the first stores the fingerprint, each repeat charges). Then one Failed Complete job: failed_runs reads 3.'
          rejects: "A cap on the total number of failed check runs, which parks a stage whose check failures keep changing, or a check counter that never charges a repeated failure."
        - id: retried-application-charges-once
          file: loom/tests/retry_bounds_contracts.rs
          scenario: "Same fixture. One Failed Complete job applied with apply_finished; then the job's applied marker file (store::job_dir(..)/applied) is deleted, as after a crash before the marker, and apply_finished runs again on the same record. stage.retry.failed_runs is 1 and failed_runs_job names the job id. The same sequence for a Failed Check job whose summary repeats the previous failed run's leaves failed_runs at its value after the first application (not incremented twice)."
          rejects: "A charge without the job-id guard that counts a retried application of the same job twice, or a guard stored only for charged runs, which lets a retried uncounted check run count on its second application."
        - id: review-rounds-reach-cap
          file: loom/tests/retry_bounds_contracts.rs
          scenario: "Four well-formed unscoped ReviewRound values numbered 1 to 4, harvested one minute apart, each with two new major findings (ids F-<round>-1 and F-<round>-2) and empty resolved lists; Rulings::default(), Carried::default(), released_at None. review_churn returns counted 4, open 8, rounds [1, 2, 3, 4], exhausted() true, and MAX_COUNTED_REVIEW_ROUNDS == 4. With only rounds 1 to 3, counted is 3 and exhausted() is false. Four counted rounds where round 4 resolves every finding of rounds 1 to 3 and raises none: open 0, exhausted() false. In every case open equals the length of verify::review::store::open_among over the same rounds, rulings and carried findings."
          rejects: "A review counter that parks after three rounds, parks on the fourth round with nothing open, compares open findings between rounds (the dropped streak rule), or counts open findings by a second rule that can disagree with the review gate's open_among."
        - id: scoped-rounds-do-not-count
          file: loom/tests/retry_bounds_contracts.rs
          scenario: "Rounds numbered 1 to 6 where rounds 2, 4 and 5 are scoped (scope Some of one file) and rounds 1, 3 and 6 are unscoped, each raising one major finding; released_at None: review_churn returns counted 3, rounds [1, 3, 6], exhausted() false. Add an unscoped round 7: counted 4, rounds [1, 3, 6, 7], exhausted() true (open findings remain). The same seven rounds with released_at set between round 3 and round 6 give counted 2, rounds [6, 7], exhausted() false. A malformed unscoped round (malformed Some, no findings) never counts."
          rejects: "A counter keyed on the highest round number or on the number of recorded rounds, which scoped rounds advance, or one that ignores released_at after approve."
        - id: stage-wide-dispute-cap
          file: loom/tests/retry_bounds_contracts.rs
          scenario: "A Stage (Default) with dispute_count 2, tally.finding_disputes 2, tally.contract_disputes 1 and tally.freeze_refusal_disputes 3: exhausted(&stage, &DisputeKind::ImpactTests{..}) is false and stage.dispute_budget_exhausted() is false (five agent-filed; the freeze refusals are not summed). Set tally.contract_disputes to 2 (six agent-filed, no kind at 3): exhausted for ImpactTests is true and dispute_budget_exhausted() is true; MAX_DISPUTES_PER_STAGE == 6; exhausted(&stage, &DisputeKind::FreezeRefusal{..}) is decided by its own count of 3 alone (true here), and with freeze_refusal_disputes 1 it is false while the six agent-filed disputes stand. Then record_approval(&mut stage, 0): exhausted for ImpactTests and dispute_budget_exhausted() are both false while the filed counters still read 2, 2, 2."
          rejects: "A cap checked per kind only, added to the plan v2 kinds path while the criterion path (dispute_budget_exhausted) still allows a seventh filing, one that sums the daemon's freeze refusals into the agent's total, or one summed over filed counters so approve never releases it."
        - id: approve-releases-retry-bounds
          file: loom/tests/retry_bounds_contracts.rs
          scenario: "build_fixture; save stage-a as NeedsHumanReview with session None, retry.failed_runs 6, a fingerprint and job set, review_release_at None; mark session-a's record terminal so no live worker or pending host job remains. Run the built loom binary as the operator (no LOOM_SESSION_ID; current dir the repository root holding .loom/work; HOME and XDG_RUNTIME_DIR from the fixture): stage human-review stage-a --approve. It exits 0; load_stage shows failed_runs 0, no fingerprint, review_release_at set, status Queued."
          rejects: "An approve that zeroes the existing counters but leaves the new failed-run and review budgets spent, so the fresh session is parked again by its first failure."
        - id: excerpt-keeps-head-and-tail
          file: loom/tests/retry_bounds_contracts.rs
          scenario: "A 40,000-byte text: first line FIRST-LINE, 2,000 filler lines containing the multi-byte character é placed so that byte offsets 1024 and len-7168 fall inside it, last line LAST-ASSERTION left == right. head_and_tail(text, 1024, 7168) does not panic, contains FIRST-LINE and LAST-ASSERTION, contains bytes omitted with a number, and is at most 1024 + 7168 + 64 bytes; a 100-byte text is returned unchanged."
          rejects: "A head-only truncation (truncate_to_byte_limit) that drops the final assertion line, or byte slicing that panics on a multi-byte boundary."
        - id: freeze-give-up-reports-filed-refusal
          file: loom/src/host_verify/apply_retry_contract_tests.rs
          scenario: 'In-crate. Stage Executing owned by a Contract session (session file saved, stage.session set), no freeze record, a terminal Passed Freeze JobRecord with submission_order 1 saved under the stage''s job directory and its apply-attempts job file holding 10. apply_record runs once. The applied marker starts with "refused the contract run" and daemon_refusal(work_dir, stage) is Some with job_origin.job_id equal to the record id.'
          rejects: "A give_up that files the refusal but still writes an apply failed: marker, which the freeze follow reports as the daemon filing nothing."
        - id: freeze-give-up-bounded
          file: loom/src/host_verify/apply_retry_contract_tests.rs
          scenario: 'Same setup, but the stage''s refusal directory path (verify::contracts::refusal refusal_dir) is occupied by a regular file so record_job_refusal fails. apply_record runs four times: no applied marker. A fifth run writes a marker starting with "apply failed:" and containing "refusal could not be recorded". A sixth run returns without changing the marker.'
          rejects: "A give_up that returns the refusal-write error before writing any marker, so the job is retried on every tick forever."
      harness: []
    - id: minor-findings-and-check-timing
      name: "A minor finding is a suggestion; loom check reads the review rounds fail closed"
      summary: >-
        A review finding marked exactly minor is recorded as a [minor] suggestion and no longer blocks
        completion; every other severity still blocks. loom check refuses a full run when the review-round
        store cannot be read instead of allowing it, in standard and integration-verify stages, and a round
        of only minor suggestions never counts toward the review-round cap.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1800
      description: |
        Plan: PLAN-loom-priority-fixes, item 14. Briefs: doc/plans/briefs/loom-priority-fixes/minor-findings-and-check-timing/.
        Depends on retry-bounds, which creates loom/src/verify/review/churn.rs (pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4;
        pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32> } with exhausted() =
        counted >= 4 && open > 0; pub fn load_review_churn(work_dir: &Path, stage_id: &str, released_at:
        Option<DateTime<Utc>>) -> Result<ReviewChurn>). This stage never edits churn.rs.

        GOAL. (1) The review gate blocks on every severity, so a minor nit costs a fix round and a re-review.
        (2) loom check reads the review-round store with unwrap_or(false) (standard stage, round_recorded) and
        with Ok(false) plus unwrap_or_default() (integration-verify, iv_review_refusal), so a damaged store lets
        a second full gate run. Contracts and integration-verify stay mandatory; both timing rules stay;
        selections stay refused while a worker is out in a standard stage, exactly as at HEAD.

        DESIGN.
        1. loom/src/verify/review/report.rs: pub const MINOR_PREFIX: &str = "[minor] "; fn minor_suggestion(file:
           String, line: u32, claim: &str) -> Suggestion { file: Some(file), line: Some(line), text:
           format!("{MINOR_PREFIX}{claim}") }. parse_finding, valid branch: severity =
           string_field(object, "severity")?.unwrap_or_default().trim().to_ascii_lowercase(); exactly "minor"
           pushes minor_suggestion(file, line.unwrap_or_default(), &claim) and returns Ok(()); "critical" and
           "major" keep their value; everything else (missing, empty, unknown) is "unspecified" and stays a
           finding. The invalid branch (no scenario or rule) is unchanged. The inline mod tests of report.rs moves
           to report_tests.rs (#[cfg(test)] #[path = "report_tests.rs"] mod tests;). Gate, store, review status,
           dispute admission, carried findings, run evidence and the cap need no edit: a minor finding never
           reaches them. Records written before the change that hold a minor finding keep blocking.
        2. loom/src/orchestrator/signals/v2_section_review.rs append_review_gate: the gate sentence reads
           "`loom stage complete` fails until the latest review round matches the current state of the worktree
           and no finding is open. A `minor` finding is recorded as a `[minor]` suggestion and never blocks;
           every other finding blocks, one whose severity is missing or unknown (`unspecified`) included.
           Suggestions never block." REVIEW_ORDER and IV_REVIEW_ORDER_NOTE stay byte-identical.
        3. loom/src/commands/verify_timing.rs: fn rounds_refusal(work_dir: &Path, stage_id: &str) -> Option<String>
           replaces round_recorded and is called where it was: match store::has_unscoped_round(..): Ok(false) None;
           Ok(true) the existing "a review round is recorded for stage" text byte for byte; Err(error)
           Some(unreadable_text(stage_id, &error)). fn unreadable_text(stage_id: &str, error: &anyhow::Error) ->
           String = "loom check refused: the review rounds of stage '{stage_id}' cannot be read ({reason}), so loom
           cannot tell whether this tree already had its one full gate. loom stage review status {stage_id} shows
           the same error; if the record is damaged, rerun with --force." with reason =
           crate::utils::text::single_line(&format!("{error:#}")). iv_review_refusal keeps the gate::covers early
           return; has_unscoped_round Ok(false) keeps the no-round text, Err gives unreadable_text, Ok(true)
           continues; store::open_findings Err gives unreadable_text instead of unwrap_or_default(). refusal's
           structure and every selection rule stay as at HEAD. The read is the existing store reader (canonicalize,
           read_dir with NotFound meaning no rounds, O_RDONLY read_bounded): no lock, creates nothing, and reviews
           is a sandbox state read directory. Rewrite the module doc with the rule and the fail-closed read, and
           delete the sentence "An unreadable round store refuses nothing, as round_recorded does."
        4. Doctrine sentences this stage makes false, replaced with the exact text in the signal-and-doctrine
           brief: agents/loom-code-reviewer.md (severity line), skills/loom-orchestration/SKILL.md item 3 (file
           must not grow: retry-bounds set its two size caps, in tests_size.rs and
           delegation_doctrine_contract_tests.rs, to its measured size), skills/loom-plan-writer/references/
           v2-contracts.md (Review gate bullet), skills/loom-code-review/SKILL.md (Review protocol bullet).
           README.md, codex/ and doc/loom/knowledge state no all-severity rule and are not edited.
        5. Agreement with the review-round cap: unit tests in loom/src/verify/review/gate_tests.rs,
           four_minor_only_rounds_never_exhaust_the_review_cap_and_the_gate_passes and
           one_open_major_exhausts_the_cap_after_four_rounds, plus the contract
           minor-only-rounds-never-exhaust-the-review-cap. A counted round is one with counts_for_gate() true
           (well-formed, unscoped); open is store::open_among over the inputs gate::check reads.

        PUBLIC SURFACE (frozen contracts target only these):
        loom::verify::review::report::{parse_review, Suggestion, ParsedReview},
        loom::verify::review::gate::check(&Stage, &Path, &ChangeFingerprint) -> anyhow::Result<()>,
        loom::verify::review::store::{write_round, finding_id, open_findings, ReviewRound, RecordedFinding, RECORD_VERSION},
        loom::verify::review::fingerprint::fingerprint_from,
        loom::verify::review::churn::{load_review_churn, ReviewChurn} (from retry-bounds),
        and the built loom check command through loom/tests/host_job_fixture (rounds written as
        reviews/<stage>/round-<n>.json), exit 3 for a refusal.

        INVARIANTS: a review finding blocks completion unless its severity, trimmed and ASCII-lowercased, is
        exactly `minor`, and that case never reaches the findings list: the harvest records it as a `[minor]`
        suggestion, so the gate keeps blocking on every open finding, and a missing, empty or unknown severity
        stays `unspecified` and blocks, own or carried; closing by a later `resolved` or a ruling is unchanged for
        every severity; a record written before the change that holds a `minor` finding still blocks; a full
        `loom check` from a standard stage's lead session is refused while a non-reviewer worker it started is out
        (every selection but `--at-base`) or, for a full check, once a well-formed unscoped review round is
        recorded; an integration-verify full check is refused while a worker or reviewer is out, before an
        unscoped round, or while a finding is open; every refusal that reads the round store fails closed (an
        unreadable store refuses a full check with the read error and `--force`), and that read takes no lock and
        creates nothing; nothing else refuses (`--static`, `--force` and joined requests never are); a round of
        only `[minor]` suggestions counts as a round for the review-round cap but leaves no open finding, so four
        such rounds never exhaust ReviewChurn and one `major` left open does; contracts and integration-verify
        stay mandatory.

        WORKERS (briefs under doc/plans/briefs/loom-priority-fixes/minor-findings-and-check-timing/; the
        orchestrator resolves each brief to an absolute path inside the stage worktree for codex). Unit ids are
        the worker names.
        minor-demotion | codex astra, algorithmically hard (effort xhigh) | loom/src/verify/review/report.rs, loom/src/verify/review/report_tests.rs | minor-demotion.md | starts first
        fail-closed-reads | codex astra, algorithmically hard (effort xhigh) | loom/src/commands/verify_timing.rs, loom/src/commands/verify_timing_tests.rs, loom/src/commands/verify_timing_iv_tests.rs | fail-closed-reads.md | starts first
        signal-and-doctrine | codex terra, effort medium | loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/v2_section_tests.rs, agents/loom-code-reviewer.md, skills/loom-orchestration/SKILL.md, skills/loom-plan-writer/references/v2-contracts.md, skills/loom-code-review/SKILL.md | signal-and-doctrine.md | starts first
        harvest-and-cap-tests | loom-software-engineer (sonnet; git-worktree and transcript fixtures a codex unit cannot run) | loom/src/commands/hook/review_harvest_tests.rs, loom/src/verify/review/gate_tests.rs | harvest-and-cap-tests.md | after minor-demotion returns and cargo check passes
        Contract files (frozen before implementation, never edited by workers): loom/tests/review_severity_contracts.rs,
        loom/tests/check_timing_rule_contracts.rs, loom/tests/review_cap_agreement_contracts.rs.
        Codex runs only a compile check and the unit's scoped lib tests (no fixtures); the orchestrator runs each
        unit's tests after it returns. The integration-verify test that builds a round with parse_review passes
        only after minor-demotion returns. Every failing test or review finding in code a unit wrote goes to
        loom-software-engineer (sonnet), never back to codex.

        PLANNED EDITS OF PINNED TESTS. review_harvest_tests.rs REVIEW_ALT severity minor becomes major (used by
        review_harvest_dedupe_tests.rs and harvest_prefers_the_handback_over_a_disagreeing_final_text);
        v2_section_tests.rs review_gate_block_carries_block_e_verbatim asserts the new gate sentence instead of
        "Every finding blocks completion"; report.rs inline tests move unchanged to report_tests.rs. Unchanged and
        must pass: verify_timing_tests.rs a_worker_out_refuses_every_selection_but_at_base,
        a_recorded_round_refuses_a_full_check_only, a_scoped_round_does_not_refuse_a_full_check,
        force_passes_both_refusals; every verify_timing_iv_tests.rs case; loom/tests/check_timing_contracts.rs;
        gate_tests.rs carried_json (an old minor record still blocks); run_evidence_tests.rs; tests_size.rs;
        allocation_contract_tests.rs; tests_doctrine_v2.rs; token_optimization_contracts.rs.

        NOT IN THIS STAGE. The writer-guard relaxation for selections, optional contracts, optional
        integration-verify, the completion review sweep, the integration-verify prefix rewrite, aggregated-wiring
        rename handling and CodeReviewConfig removal. Run cargo fmt before the final review round. Doc comment
        lines are added to verify_timing.rs and report.rs, so run the rustdoc check.

        MEMORY: record mistakes, decisions and surprises with loom memory immediately (subagents report theirs
        to you); record a stale-knowledge memory for any knowledge entry that states all-severity blocking or
        says an unreadable round store refuses nothing; never loom knowledge (implementation stage); never
        Claude Code auto-memory.

        Use parallel subagents and skills to maximize performance.
      dependencies: [retry-bounds]
      working_dir: "."
      files:
        - "loom/src/verify/review/report.rs"
        - "loom/src/verify/review/report_tests.rs"
        - "loom/src/commands/verify_timing.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/commands/verify_timing_iv_tests.rs"
        - "loom/src/orchestrator/signals/v2_section_review.rs"
        - "loom/src/orchestrator/signals/v2_section_tests.rs"
        - "loom/src/commands/hook/review_harvest_tests.rs"
        - "loom/src/verify/review/gate_tests.rs"
        - "agents/loom-code-reviewer.md"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-plan-writer/references/v2-contracts.md"
        - "skills/loom-code-review/SKILL.md"
        - "loom/tests/review_severity_contracts.rs"
        - "loom/tests/check_timing_rule_contracts.rs"
        - "loom/tests/review_cap_agreement_contracts.rs"
      before_stage:
        - command: "test -e loom/src/verify/review/report_tests.rs"
          exit_code: 1
          description: "before the stage: loom/src/verify/review/report_tests.rs exists is false"
      after_stage:
        - command: "test -e loom/src/verify/review/report_tests.rs"
          exit_code: 0
          description: "after the stage: loom/src/verify/review/report_tests.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- verify::review::report verify::review::gate commands::hook::review_harvest commands::verify::timing orchestrator::signals::v2_section orchestrator::signals::tests_size orchestrator::signals::delegation_doctrine_contract_tests orchestrator::signals::tests_doctrine_v2 orchestrator::signals::allocation_contract_tests"
          timeout_secs: 1500
        - command: "cargo test --manifest-path loom/Cargo.toml --test review_severity_contracts --test check_timing_rule_contracts --test review_cap_agreement_contracts --test check_timing_contracts --test token_optimization_contracts"
          timeout_secs: 1500
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - "rg -qF 'cannot be read' loom/src/commands/verify_timing.rs"
        - "rg -qF '[minor]' agents/loom-code-reviewer.md"
        - "rg -qF '[minor]' skills/loom-orchestration/SKILL.md"
        - "rg -qF '[minor]' skills/loom-plan-writer/references/v2-contracts.md"
        - "rg -qF '[minor]' skills/loom-code-review/SKILL.md"
      artifacts:
        - "loom/src/verify/review/report_tests.rs"
        - "loom/tests/review_severity_contracts.rs"
        - "loom/tests/check_timing_rule_contracts.rs"
        - "loom/tests/review_cap_agreement_contracts.rs"
      reachable:
        - symbol: minor_suggestion
          from: parse_review
          description: "a minor finding in a loom-review block is recorded as a [minor] suggestion, never a finding"
        - symbol: rounds_refusal
          from: request_or_wait
          description: "a standard stage's full loom check reads the round store and fails closed on an unreadable one"
        - symbol: unreadable_text
          from: request_or_wait
          description: "an unreadable round store refuses a full check with the read error and --force in both stage kinds"
      wiring: []
      contracts:
        - id: minor-finding-becomes-a-suggestion
          file: loom/tests/review_severity_contracts.rs
          scenario: "parse_review over a loom-review block holding three findings, each with a file, line, claim and scenario: a.rs line 1 severity major, b.rs line 9 severity minor claim b() ignores errors, c.rs line 3 severity ' Minor '. ParsedReview.findings holds only the a.rs finding; suggestions holds two entries whose text starts '[minor] ', carries the claim, and keeps file b.rs line 9 and file c.rs line 3. A Stage s1 (plan_version 2, Standard) in a TempDir work dir with current = fingerprint_from('base', [('a.rs', fn a() {} bytes)]): write_round records round 1 at that fingerprint holding the parsed findings with ids store::finding_id(1, k); gate::check(&stage, work_dir, &current) is Err, its message contains F-1-1 and not the text b() ignores errors. A round 2 at the same fingerprint holding the findings of a block with only the minor finding (none) and resolving F-1-1 makes gate::check Ok."
          rejects: "An implementation that keeps the minor finding in the findings list and filters it out in the gate, or one that drops a minor finding without recording a suggestion."
        - id: unknown-severity-blocks
          file: loom/tests/review_severity_contracts.rs
          scenario: "parse_review over one valid finding per severity: absent, empty string, trivial, urgent, critical, major, minor, ' MINOR ' and Minor. The first four give one finding with severity unspecified, critical and major give findings with those severities, and the last three give no finding and one suggestion starting '[minor] '. For each of the first six, a Stage in its own TempDir with a round at one fingerprint holding that finding: gate::check is Err naming the finding id."
          rejects: "An implementation that treats every severity other than critical and major as advisory, so an unspecified, empty or unknown severity passes the gate, or one that compares minor case-sensitively without trimming."
        - id: full-check-timing-fails-closed
          file: loom/tests/check_timing_rule_contracts.rs
          scenario: "Fixtures from loom/tests/host_job_fixture build_fixture([true]) run the built loom check stage-a from the stage session; requested means exit 0 and stdout starting Host job: requested (check, ; refused means exit 3 and no .req ticket written. (a) Standard stage, no round: requested. (b) Standard, one unscoped well-formed round recorded: refused, stderr contains a review round is recorded; loom check stage-a --criterion 0 is requested; with --force the full check is requested. (c) Standard, reviews/stage-a/round-1.json holding the single character {: refused, stderr contains cannot be read and --force; --criterion 0 is requested; with --force the full check is requested. (d) IntegrationVerify with plan_version 2 and no round: refused. (e) IntegrationVerify with one unscoped round holding no finding (the harvest of a block whose only finding was minor): requested. (f) IntegrationVerify with one unscoped round holding a major finding: refused, stderr names its id. (g) IntegrationVerify with the invalid round-1.json: refused, stderr contains cannot be read. (h) IntegrationVerify with a clean round and a loom-code-reviewer start row without a stop: refused. (i) Standard stage with no round and a loom-software-engineer start row without a stop: refused, stderr names loom-software-engineer and its agent id, and loom check stage-a --criterion 0 is refused too; IntegrationVerify with a clean round and the same start row: refused, and loom check stage-a --criterion 0 is requested."
          rejects: "An implementation that keeps unwrap_or(false) so an unreadable round store lets a second full gate run, lets either integration-verify read fail open, drops the standard round refusal or the integration-verify round, reviewer or finding refusals, takes a lock or creates a directory to read the rounds, or changes which selections a worker out refuses."
        - id: minor-only-rounds-never-exhaust-the-review-cap
          file: loom/tests/review_cap_agreement_contracts.rs
          scenario: "A Stage s1 (plan_version 2, Standard) in a TempDir work dir, current = fingerprint_from('base', [('a.rs', fn a() {} bytes)]). For k in 1..=4, parse_review over a loom-review block whose only finding is b.rs line k with a scenario and severity minor (k=2 written Minor, k=3 written ' minor '), then write_round of round k, well-formed and unscoped at that fingerprint, holding the parsed findings (none), resolved and unresolved. After round 4: load_review_churn(work_dir, 's1', None) gives counted 4, open 0, exhausted() false; store::open_findings is empty; gate::check(&stage, work_dir, &current) is Ok. The same four rounds where round 2's block also holds a major finding a.rs line 1 that no later round resolves: counted 4, open 1, exhausted() true, gate::check is Err naming F-2-1."
          rejects: "An implementation that counts a minor suggestion as an open finding, or computes the cap's open count with its own severity filter instead of the gate's open_among, so the cap and the gate disagree."
      harness: []
    - id: subagent-handback
      name: "A recorded SubagentHandback ends the watch with success"
      summary: >-
        A Claude worker that handed back through SubagentHandback but whose SubagentStop never arrived is
        recognised as finished by the owned watch and by subagents list and harvest, instead of exiting 6 as
        hung.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Plan reference: PLAN-loom-priority-fixes, stage subagent-handback. Part 1 of 2: the recognizer, the
        watch and the classifier. The consumers of the start ledger, the daemon hold-off
        and the review-harvest fallback are stage subagent-handback-consumers, which depends on this stage.
        Full design: doc/plans/briefs/loom-priority-fixes/subagent-handback/stage.md.

        BEHAVIOUR TO BUILD
        1. New loom/src/agent_state/handback.rs, re-exported from agent_state/mod.rs, all pub(crate):
        is_handback_block(&Value) -> bool and handback_message(&Value) -> Option<String> (moved verbatim from
        commands/hook/review_transcript.rs, which imports them); handed_back(&[Value]) -> bool;
        handback_report(&[Value]) -> Option<String>; transcript_handed_back(&Path) -> bool (reads the 512 KiB tail
        through transcript_tail::read_tail_entries, which becomes pub(super); any I/O error is false).
        2. handed_back rule: only rows of type assistant or user are conversation rows. Find the LAST assistant row
        with a tool_use block named SubagentHandback and keep its id; none means false; a handback in a user row
        never counts. Every later conversation row must be a user row whose content is a non-empty array of only
        tool_result blocks with that tool_use_id and no is_error true, or an assistant row with no tool_use block;
        any other later row means false. Nothing after the call means true. handback_report is the message of that
        call when handed_back holds and the message is not blank, else None.
        3. commands/subagents/wait/stall.rs detect (signature unchanged): for a ClaudeSubagent identity return
        Some(WorkerOutcome::Succeeded) when transcript_handed_back(transcript_path), before claude_stall. Doc comments
        updated, including the outcome_from_index doc in wait/evidence.rs (code unchanged).
        4. commands/subagents/classify.rs analyze_with_evidence_at_ceiling: state is Done when handed_back(&entries);
        final_report is handback_report(&entries).or_else(|| final_report_for(state, last)); apply_evidence still runs
        afterwards. A blank handback message gives Done with no report.
        5. The waiting doctrine this behaviour makes true (CLAUDE.md.template Rule 6, the orchestration skill's
        "Checking on subagents" block, three skill references, their pins and size ceilings) is written by stage
        subagent-handback-consumers, the last stage of this plan that edits those files.

        PUBLIC SURFACE THE CONTRACTS CALL (loom/tests/subagent_handback_wait_contracts.rs, built CLI only):
        loom subagents watch --worker claude:<agent-id> --timeout N --stall-secs N exit codes 0, 2 and 6.
        Workers, ownership and briefs under doc/plans/briefs/loom-priority-fixes/subagent-handback/:
        recognizer (codex sol): handback.rs, mod.rs, transcript_tail.rs, review_transcript.rs, wait/stall.rs,
        wait/evidence.rs, classify.rs. Brief .../recognizer.md.
        unit-tests (codex terra, after recognizer): handback_tests.rs, wait/stall_tests.rs, wait/engine_tests.rs,
        classify_handback_tests.rs. Brief .../unit-tests.md.
        ORDER: recognizer; unit-tests after recognizer; the main agent compiles
        (cargo check --lib --tests) and runs the scoped tests; a fix round goes to fresh loom-software-engineer
        spawns (never back to Codex); then one review round.

        FROZEN CONTRACT FILE (read-only for every worker): loom/tests/subagent_handback_wait_contracts.rs.

        INVARIANTS: a transcript is terminal-by-handback only when its last assistant SubagentHandback call is
        followed by nothing but its own non-error tool result and tool-free assistant rows; any later user message
        or assistant tool call makes it non-terminal again and the unchanged stall rules apply; a lifecycle Failed,
        Cancelled or Succeeded outcome is never checked against the transcript, and a stalled sibling still ends the
        wait with exit 6 whatever the handed-back worker's age; the watch and the classifier use one rule, so list,
        harvest and watch never disagree about whether a worker finished; an unreadable, torn or unproven transcript
        is false, never success.

        REVIEW: one loom-code-reviewer round over all six dimensions. Reviewer extras: handback.rs is the only parser
        of the SubagentHandback block shape in agent_state and commands/subagents (plan_session/transcript keeps its
        own planner-side parser); is_handback_block and handback_message are moved not copied;
        review_harvest_tests.rs passes unchanged; every file in files: is in the diff or was read.

        SURFACES THAT RESTATE THE CHANGED BEHAVIOUR: the waiting doctrine (item 5) belongs to
        subagent-handback-consumers. Reported, not edited here: doc/loom/knowledge
        mistakes/subagent-liveness-and-watch.md and patterns/subagent-hierarchy.md describe the pre-fix hung exit.

        MEMORY: record mistakes/decisions/surprises via loom memory immediately; NEVER loom knowledge
        (implementation stage); NEVER auto-memory. Record a stale-knowledge note for the two knowledge files above.

        ESTIMATE: about 55 minutes on the slowest chain (contract session 10, recognizer 15, unit-tests 10, scoped
        runs 5, review and fixes 15), 220,000 tokens.

        Use parallel subagents and skills to maximize performance.
      dependencies: [signal-defects]
      working_dir: "."
      files:
        - "loom/src/agent_state/handback.rs"
        - "loom/src/agent_state/handback_tests.rs"
        - "loom/src/agent_state/mod.rs"
        - "loom/src/agent_state/transcript_tail.rs"
        - "loom/src/commands/hook/review_transcript.rs"
        - "loom/src/commands/subagents/wait/stall.rs"
        - "loom/src/commands/subagents/wait/stall_tests.rs"
        - "loom/src/commands/subagents/wait/engine_tests.rs"
        - "loom/src/commands/subagents/wait/evidence.rs"
        - "loom/src/commands/subagents/classify.rs"
        - "loom/src/commands/subagents/classify_handback_tests.rs"
        - "loom/tests/subagent_handback_wait_contracts.rs"
      before_stage:
        - command: "test -e loom/src/agent_state/handback.rs"
          exit_code: 1
          description: "before the stage: loom/src/agent_state/handback.rs exists is false"
      after_stage:
        - command: "test -e loom/src/agent_state/handback.rs"
          exit_code: 0
          description: "after the stage: loom/src/agent_state/handback.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- agent_state:: commands::subagents::wait:: commands::subagents::classify commands::hook::review_harvest commands::hook::review_transcript"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test subagent_handback_wait_contracts"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - "rg -qF transcript_handed_back loom/src/commands/subagents/wait/stall.rs"
        - "rg -qF handback_report loom/src/commands/subagents/classify.rs"
      artifacts:
        - "loom/src/agent_state/handback.rs"
        - "loom/tests/subagent_handback_wait_contracts.rs"
      reachable:
        - symbol: transcript_handed_back
          from: outcome_from_index
          description: "the watch asks the recognizer for every worker the lifecycle index calls Active"
        - symbol: handback_report
          from: analyze_with_evidence_at_ceiling
          description: "subagents list and harvest read a handed-back worker as done with its report"
        - symbol: is_handback_block
          from: reviewer_review
          description: "the reviewer harvest uses the one shared block parser after the move"
      wiring: []
      contracts:
        - id: handback-without-stop-ends-in-success
          file: loom/tests/subagent_handback_wait_contracts.rs
          scenario: "one Claude worker whose agent transcript copies rows 11 to 14 of the fixture loom/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl (api-request, assistant tool_use SubagentHandback, user tool_result, attachment), file mtime one hour old, a SubagentStart row and no SubagentStop row; loom subagents watch --worker claude:<agent> --timeout 20 --stall-secs 1; reads the terminal event"
          rejects: "an implementation that recognises the handback only when it is the last row (the trailing tool result and bookkeeping rows hide it), one that keeps requiring SubagentStop, or one that still exits 6 once the transcript is older than the stall budget"
        - id: handback-with-stalled-sibling-exits-6
          file: loom/tests/subagent_handback_wait_contracts.rs
          scenario: "worker-a as above (handed back, old) beside worker-b whose transcript ends on an old assistant text row with no handback; watch both with --stall-secs 1; reads exit code and terminal detail"
          rejects: "a recogniser that marks the whole wait successful, or that lets a handed-back worker hide a stalled sibling: the exit must be 6 and the detail must name claude:worker-b and not claude:worker-a"
        - id: handback-then-resume-is-not-terminal
          file: loom/tests/subagent_handback_wait_contracts.rs
          scenario: "the handed-back transcript of the first contract, then a user text row (a resume message) appended with a fresh mtime; watch with --stall-secs 7200 --timeout 2"
          rejects: "treating any handback ever recorded as terminal: the exit must be 2 (deadline), not 0"
      harness: []
    - id: dead-hooks-removal
      name: "Delete the invisible hooks and loom context; make skill-trigger.sh cheap and precise (Option B)"
      summary: >-
        Removes commit-guard.sh, learning-validator.sh, the two invisible post-tool-use notices, the
        dead Codex apply_patch PostToolUse registration and loom context. The one real check of
        commit-guard.sh, a contract writer stopping before its freeze, moves into loom hook idle-stop as
        a block. Installed registrations and retired script files are cleaned on install. The skills
        mechanism stays whole and skill-trigger.sh follows Option B of report 5.5: it spawns project-types
        only after a keyword hit and the ledger lookup only after a skill qualifies, a failed lookup no
        longer suppresses a match (bug #10), a single word never qualifies a skill by itself (a phrase,
        two independent hits, or one name hit beside the skill's own repository marker do), 193 everyday
        single-word triggers leave 52 skills, and the hint is one line per skill with its SKILL.md path.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        README HAND-OVER: this stage does not edit README.md (twelve stages change README sentences, so
        knowledge-distill is the one README writer). Every README sentence named below or in a worker brief is
        left unedited here; the worker reports it, and knowledge-distill applies it against the merged tree.

        Implement proposal Section 2 item 8, item 11 (apply_patch post part), 6.3 items 1-4, the loom
        context removal of the cli-consolidation design, and Option B of report 5.5 for
        skill-trigger.sh (gated subprocesses and the ordering defect of bug #10, single words score 1,
        the trigger purge, the one-line hint with the installed path). Full design, the table of sentences made false, the counts recomputed from HEAD
        and the planned edits of every pinned test are in
        doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md; read it first.

        OWNER DECISION: the skills mechanism stays whole. Every skill, the loom-skills loader, the
        loom-skill-catalog root, skill-trigger.sh, _skill_tokens.py, _bounded_input.py, the keyword
        index (loom/src/skills/keyword_index*), loom skill-index, loom hook project-types and the
        capsule's Python interpreter wrapping stay, with their registrations and tests. Claude and Codex
        UserPromptSubmit keep their two handlers each. Nothing here relaxes a guard: prefer-modern-tools,
        poll-guard, subagent-verify-guard, no-preexisting-failures.sh and read-guard.sh stay registered
        and untouched, so PRE_TOOL_HOOKS keeps 42 rows and the built-in guard names keep 10.

        Decisions (settled):
        1. Registrations. Claude Stop keeps only loom-relay-stop.sh; UserPromptSubmit is unchanged
           (skill-trigger.sh, user-prompt-context.sh). Codex: the PostToolUse entry
           (codex-apply-patch.sh post) is deleted, and merge_hooks drops an event key that this merge
           emptied (never a user's own array); UserPromptSubmit keeps its two handlers. Stale installed
           registrations leave by the existing path-prefix ownership; no ownership.rs edit.
        2. Install prunes RETIRED_HOOK_ASSETS (commit-guard.sh, learning-validator.sh) from the hooks
           directory of both agents: exact names only, a regular file or a symlink (unlinked as a link),
           never a directory, never a name of LOOM_HOOKS. skill-keywords.json is a live file and stays.
        3. loom hook idle-stop blocks a Contract session of an Executing stage that names it, while no
           freeze record exists (an unreadable record counts as frozen), with two reason texts (plain
           and freeze-refused), through the same marker, lock, budget (MAX_IDLE_STOP_BLOCKS) and
           once-per-tool-call rule as a stage session. StopFacts, decide and the frozen
           idle_stop_contract_tests.rs keep their signatures. Precondition checked: the contract writer
           is the stage's session on an Executing stage (status/attention_model.rs is_contract_phase,
           stage_service/contracts.rs admit).
        4. HookEvent::Stop leaves the enum (7 session events); hooks/events.rs and its other writers stay.
        5. loom context goes (commands/context/, Commands::Context, ContextCommands, dispatch_context, the
           "context" entries of main.rs). loom skill-index and loom hook project-types stay.
        6. post-tool-use.sh loses _loom_bash_output_notice and remind_memory_capture.
        7. skill-trigger.sh main() (bug #10, Option B (i)): return right after the keyword scoring when
           no skill has a hit, so loom hook project-types is not spawned; return right after _rank when
           nothing qualifies, so no _read_discipline.sh subprocess runs; _ledger_path also catches
           ValueError (a UnicodeDecodeError from text=True on a non-UTF-8 path), so any failed lookup
           means "no ledger" and the suggestion is still printed. Proved by the new
           loom-hooks/tests/skill-trigger-ledger-order.sh (stub _read_discipline.sh and stub LOOM_BIN
           each touch a marker; fails at HEAD on both subprocesses and on the bad-path case, fixture
           index key "fixture phrase"), and skill-trigger-forward.sh moves its fixture to the same key.
        8. scripts/check-hook-syntax.sh also fails when run-all.sh names a missing test file; its Python
           handling stays (skill-trigger.sh is still a Python hook).
        9. Trigger precision and the one-line hint (Option B (ii) to (iv)). The rule lives in
           skill-trigger.sh and the skills' trigger frontmatter; _skill_tokens.py, keyword_index.rs and
           the skill-keywords.json format are unchanged (the generator knows no weights or markers).
           Scoring: _score_keywords weighs 2 only for a phrase (a token with a space) and 1 for every
           single word whatever it matches. Qualification in _rank: keyword_scores >= MIN_SCORE (a
           phrase hit or two independent single-word hits), or _name_hit_with_own_marker(name, matched):
           the skill has its own repo:<kind> entry in matched and a non-repo: matched token satisfies
           _is_name_match(token, name) (docker beside a Dockerfile, markers.rs kind docker). A marker
           alone, another skill's marker, and a stopword plus a marker never qualify. Output:
           _render_one(skill, matched, roots) returns
           '  - <skill> (matched: <up to four keywords and repo markers>) -- <installed SKILL.md path as a JSON string>'
           for Claude and Codex, or None when no SKILL.md is found; _render keeps the pinned header line.
           Deleted: the Codex 'read ... in full' and 'if the task touches' forms,
           _has_high_confidence_keyword_match, _repo_kind, _parse_description and the description in the
           line, the catalogued flag of _locate_skill_md (it returns the path or None), the
           Skill(skill="loom-skills", args=...) loader line, the 'All catalogued matches at once' line,
           the /<skill> slash form, and the keyword_scores parameter of the render functions. Purge: the
           193 exact single-word entries listed below are deleted from the triggers YAML list of the
           named skill (a list item equal to the word, ignoring case and quotes; phrases containing the
           word, trigger-keywords and keywords stay; every one of the 52 skills keeps at least nine
           keys). Grounded on the real index (loom skill-index over a temp HOME with copies of
           skills/*/SKILL.md: 1,726 keys before, 1,567 after). Domain words stay. The list (file: words):
             skills/loom-accessibility/SKILL.md: focus, role
             skills/loom-api-design/SKILL.md: patch, post, put, resource, rest, route
             skills/loom-argocd/SKILL.md: application, declarative, rollback
             skills/loom-caching/SKILL.md: caching
             skills/loom-ci-cd/SKILL.md: action, artifact, deployment, pipeline, release, rollback, runner
             skills/loom-code-migration/SKILL.md: modernize, rollback, upgrade
             skills/loom-code-review/SKILL.md: approve, feedback, suggestion
             skills/loom-concurrency/SKILL.md: channel, join, parallel, queue, select
             skills/loom-crossplane/SKILL.md: claim, composition, provider
             skills/loom-dart/SKILL.md: isolate, provider
             skills/loom-data-validation/SKILL.md: encode, escape, schema, validate
             skills/loom-data-visualization/SKILL.md: analytics, chart, dashboard, plot
             skills/loom-database-design/SKILL.md: column, constraint, index, relationship, schema, table
             skills/loom-debugging/SKILL.md: broken, diagnose, diagnosis, failing, investigate, regression, unexpected, why
             skills/loom-dependency-scan/SKILL.md: safety
             skills/loom-diagramming/SKILL.md: chart, diagram, draw, flow
             skills/loom-docker/SKILL.md: cache, environment, network, orchestration, port, tag
             skills/loom-documentation/SKILL.md: documentation, guide, reference, tutorial
             skills/loom-elixir/SKILL.md: ex, hex, mix
             skills/loom-error-handling/SKILL.md: catch, fallback, raise, recover, retry, throw, try
             skills/loom-event-driven/SKILL.md: message, orchestration
             skills/loom-feature-flags/SKILL.md: experiment, split
             skills/loom-fluxcd/SKILL.md: flux
             skills/loom-frontend-design/SKILL.md: redesign, restyle, styling
             skills/loom-git-workflow/SKILL.md: branch, checkout, clone, commit, conflict, fetch, history, merge, remote, reset, revert, switch
             skills/loom-grafana/SKILL.md: dashboard, panel, row, table, template, variable
             skills/loom-i18n/SKILL.md: glossary, language, translate, translation
             skills/loom-istio/SKILL.md: retry
             skills/loom-java/SKILL.md: optional, record
             skills/loom-kotlin/SKILL.md: flow
             skills/loom-kubernetes/SKILL.md: deployment, secret, service
             skills/loom-kustomize/SKILL.md: base, component, patch, replacement
             skills/loom-logging-observability/SKILL.md: fatal, logging, metrics, trace, warn
             skills/loom-model-evaluation/SKILL.md: accuracy, metrics, precision, recall
             skills/loom-performance-testing/SKILL.md: bottleneck
             skills/loom-prometheus/SKILL.md: alert, counter, label, summary, target
             skills/loom-prompt-engineering/SKILL.md: reasoning
             skills/loom-python/SKILL.md: black
             skills/loom-react/SKILL.md: component, performance, render
             skills/loom-refactoring/SKILL.md: dry, extract, merge, modernize, refactor, rename, reorganize, rewrite, simplify, solid, split
             skills/loom-rust/SKILL.md: derive, string
             skills/loom-scala/SKILL.md: extension, given, implicit
             skills/loom-search/SKILL.md: filtering, query, search
             skills/loom-security-scan/SKILL.md: safety
             skills/loom-serialization/SKILL.md: schema
             skills/loom-sql-optimization/SKILL.md: analyze, explain, index, statistics
             skills/loom-technical-writing/SKILL.md: clarity, concise, documentation, guide, tone, tutorial, voice
             skills/loom-terraform/SKILL.md: apply, cloud, destroy, import, module, provider, resource, variable
             skills/loom-testing/SKILL.md: coverage, expect, fake, regression, spec, testing
             skills/loom-threat-model/SKILL.md: mitigation, stride
             skills/loom-webhooks/SKILL.md: retry
             skills/loom-wiring-test/SKILL.md: wiring
           Measured: of the 12 prompts of report 5.5, 7 print nothing (2 at HEAD); five still name a
           skill (exponential backoff, clean up plus unused imports, structured logging, state machine,
           git plus rebase): phrases keep weight 2. Pinned tests this breaks by design are edited by
           pin-convergence-integration (and skill-trigger-forward.sh by shell-hooks); see stage.md.
        CLAUDE.md.template is not edited: its Rule 7 sentence about the prompt-submit hook stays true.

        Not in this stage: no guard relaxation, no read-gate change, no tier-aware edit advisory, no
        LOOM_SESSION_MODEL, no RETIRED_GUARD_NAMES, no change to the index generator, the index format or
        the catalog layout; the trigger hook and the 52 trigger lists change only as decisions 7 and 9 say.
        codex-apply-patch.sh and its test stay untouched (the post branch stays).
        loom/maintainability-baseline.txt is not edited: no ledgered function is touched; if the
        maintainability test names a stale row, report it, do not hand-edit.

        INVARIANTS: a retired script's installed registration is removed by script ownership on both the
        Claude and Codex install paths, and the user's own handlers, rules and events (including an
        empty array they wrote) survive; install removes only the exact names in RETIRED_HOOK_ASSETS,
        never a name of LOOM_HOOKS, never a directory, a symlink only as a link; idle-stop blocks a
        contract writer only while no freeze record exists, never when the record cannot be read, at
        most MAX_IDLE_STOP_BLOCKS times under the same marker as a stage session and once per
        heartbeat; a stage session's idle-stop behaviour is exactly what it is at HEAD; no hook under
        loom-hooks/ asks a session to record memory after a commit; skill-trigger.sh qualifies a skill
        only on a phrase hit, two independent single-word hits, or one name-matching hit beside that
        skill's own repository marker (a single word alone and a marker alone never qualify, another
        skill's marker never counts), spawns loom hook project-types only after a keyword hit and the
        ledger lookup only after a skill qualifies, prints one line per qualifying skill naming its
        installed SKILL.md path and never the words 'in full', a loader call or a combined-args line, and
        never exits non-zero or drops its suggestion because the ledger lookup failed; the trigger purge
        removes only exact single-word entries from the triggers list of the 52 named skills, never a
        phrase, a domain word or another field.

        Frozen contracts (written first by the contract session, never edited by a worker; briefs list
        them): loom/tests/dead_hooks_install_contracts.rs (public API install_codex_hooks_to,
        install_loom_hooks_to, ensure_loom_permissions_to from loom::fs::permissions, tempdir roots, no
        HOME), loom/tests/idle_stop_writer_contracts.rs (built binary, CARGO_BIN_EXE_loom, subcommand
        hook idle-stop, env LOOM_STAGE_ID, LOOM_SESSION_ID, LOOM_WORK_DIR, LOOM_SCRATCH_DIR, a Stop
        payload on stdin, stage and session fixtures built with the same public functions the unit
        fixture StopFixture in loom/src/commands/hook/idle_stop_tests.rs uses) and
        loom/tests/removed_commands_contracts.rs (built binary, clap parse) and
        loom/tests/skill_trigger_precision_contracts.rs (the REAL index built from the repository's
        skills/ with loom::skills::keyword_index::execute_in_agent_dir, HOOK_SKILL_TRIGGER and the
        token and bounded-input constants installed into a temp HOME, python3, LOOM_BIN set to
        CARGO_BIN_EXE_loom; it skips with a printed reason only when python3 is absent). It needs the
        compiled library and the purged skills, so the main agent runs it after phase 1, while phase 2
        runs, not the shell-hooks worker.

        Workers (briefs in doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/; codex rows are
        one concern each, disjoint files, no git, no .loom, 1500 s cap; the Codex brief quotes every
        rule it needs). Phase 1, together: registry-core, idle-stop-writer, context-removal,
        trigger-purge-1..4, shell-hooks. Phase 2, after the main agent compiles and the phase 1 rows return:
        pin-convergence and pin-convergence-integration, in parallel; the main agent runs the
        skill_trigger_precision_contracts test while they work.
        - registry-core | codex terra | loom/src/fs/permissions/hooks/config.rs, hooks.rs, codex_hooks.rs, constants.rs, settings.rs, loom/src/hooks/config.rs, loom/src/hooks/mod.rs, two script deletions | registry-core.md
        - idle-stop-writer | codex sol | loom/src/commands/hook/idle_stop.rs, idle_stop_writer.rs, idle_stop_tests.rs, loom/src/verify/contracts/refusal.rs | idle-stop-writer.md
        - context-removal | codex terra | loom/src/commands/context/ (deleted), loom/src/commands/mod.rs, loom/src/cli/types.rs, types_ops.rs, dispatch.rs, loom/src/main.rs, loom/src/orchestrator/terminal/launch/wrapper.rs (doc) | context-removal.md
        - trigger-purge-1 | codex terra (a settled list of exact line deletions) | 13 of the 52 skills/loom-*/SKILL.md files of decision 9, field triggers | trigger-purge-1.md
        - trigger-purge-2 | codex terra (a settled list of exact line deletions) | 13 of the 52 skills/loom-*/SKILL.md files of decision 9, field triggers | trigger-purge-2.md
        - trigger-purge-3 | codex terra (a settled list of exact line deletions) | 13 of the 52 skills/loom-*/SKILL.md files of decision 9, field triggers | trigger-purge-3.md
        - trigger-purge-4 | codex terra (a settled list of exact line deletions) | 13 of the 52 skills/loom-*/SKILL.md files of decision 9, field triggers | trigger-purge-4.md
        - shell-hooks | loom-software-engineer (proof is running the hook scripts) | loom-hooks/post-tool-use.sh, loom-hooks/skill-trigger.sh (decisions 7 and 9), the new skill-trigger-ledger-order.sh, skill-trigger-forward.sh and the shell files of stage.md | shell-hooks.md
        - pin-convergence | loom-software-engineer (fixture-backed count pins across many unit tests) | the pinned Rust unit tests of stage.md, excluding the integration files | pin-convergence.md
        - pin-convergence-integration | loom-software-engineer (integration tests that install into isolated HOME directories converge only by running them) | the integration test files (the five hooks_skill_trigger and hooks_skill_project pins included) and phantom_merge support of stage.md | pin-convergence-integration.md
        After each row returns, run the acceptance commands that its files cover; fix failures with a
        fresh loom-software-engineer worker, never with Codex.

        MEMORY: record mistakes, decisions and surprises with loom memory immediately (subagents report
        theirs to you); never loom knowledge (implementation stage). Stale knowledge goes in a
        stale-knowledge memory note: architecture/hook-system.md, architecture/contract-phase.md,
        architecture/codex-plugin.md, entry-points/hooks.md, entry-points/cli-and-plan-pipeline.md,
        conventions/plan-yaml-and-hooks.md, concerns/code-quality-and-hook-debt.md and
        patterns/security-sandbox-and-hooks.md wherever they name a removed hook, notice or loom
        context, and architecture/skill-catalog.md and architecture/hook-system.md where they describe the skill-trigger ledger order, the scoring of single-word name matches, the loader hint, the combined catalogued line or the Codex read-in-full form (Option B).
        Never Claude Code auto-memory.

        ORDER IN THE PLAN: after brittle-checks (skills/loom-wiring-test/SKILL.md) and
        minor-findings-and-check-timing (skills/loom-code-review/SKILL.md), and after tmux-and-hook-preflight (both edit the preflight hook-registration and
        hook-argument tests).

        Use parallel subagents and skills to maximize performance.
      dependencies:
        [
          tmux-and-hook-preflight,
          brittle-checks,
          minor-findings-and-check-timing,
        ]
      working_dir: "."
      files:
        - "loom/src/fs/permissions/hooks/config.rs"
        - "loom/src/fs/permissions/hooks.rs"
        - "loom/src/fs/permissions/codex_hooks.rs"
        - "loom/src/fs/permissions/constants.rs"
        - "loom/src/fs/permissions/settings.rs"
        - "loom/src/fs/permissions/hooks/registration_tests.rs"
        - "loom/src/fs/permissions/codex_hooks_tests.rs"
        - "loom/src/fs/permissions/tests/hooks_tests.rs"
        - "loom/src/fs/permissions/tests/settings_tests.rs"
        - "loom/src/fs/permissions/tests/install_tests.rs"
        - "loom/src/fs/permissions/drift/tests.rs"
        - "loom/src/fs/append_contract_tests.rs"
        - "loom/src/hooks/config.rs"
        - "loom/src/hooks/mod.rs"
        - "loom/src/hooks/tests.rs"
        - "loom/src/commands/hook/idle_stop.rs"
        - "loom/src/commands/hook/idle_stop_writer.rs"
        - "loom/src/commands/hook/idle_stop_tests.rs"
        - "loom/src/verify/contracts/refusal.rs"
        - "loom/src/commands/mod.rs"
        - "loom/src/commands/context/mod.rs"
        - "loom/src/commands/context/record_edit.rs"
        - "loom/src/commands/context/tests_record_edit.rs"
        - "loom/src/cli/types.rs"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/dispatch.rs"
        - "loom/src/main.rs"
        - "loom/src/assets/tests.rs"
        - "loom/src/orchestrator/terminal/launch/wrapper.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs"
        - "loom/src/orchestrator/signals/tests_commit_timing.rs"
        - "loom/src/sandbox/config/preflight/tests_hook_registrations.rs"
        - "loom/src/sandbox/config/preflight/tests_hook_arguments.rs"
        - "loom/tests/integration/mod.rs"
        - "loom/tests/integration/home_isolation.rs"
        - "loom/tests/integration/hooks_commit_guard.rs"
        - "loom/tests/integration/hooks_skill_trigger.rs"
        - "loom/tests/integration/hooks_skill_trigger_codex.rs"
        - "loom/tests/integration/hooks_skill_trigger_evidence.rs"
        - "loom/tests/integration/hooks_skill_trigger_fixture.rs"
        - "loom/tests/integration/hooks_skill_project.rs"
        - "loom/tests/phantom_merge/support.rs"
        - "loom/tests/dead_hooks_install_contracts.rs"
        - "loom/tests/idle_stop_writer_contracts.rs"
        - "loom/tests/removed_commands_contracts.rs"
        - "loom/tests/skill_trigger_precision_contracts.rs"
        - "loom-hooks/commit-guard.sh"
        - "loom-hooks/learning-validator.sh"
        - "loom-hooks/skill-trigger.sh"
        - "loom-hooks/post-tool-use.sh"
        - "loom-hooks/_common.sh"
        - "loom-hooks/stage-terminal-guard.sh"
        - "loom-hooks/tests/run-all.sh"
        - "loom-hooks/tests/worktree-guards-inherited-env.sh"
        - "loom-hooks/tests/commit-guard-contract-session.sh"
        - "loom-hooks/tests/commit-guard-memory-reminder.sh"
        - "loom-hooks/tests/commit-guard-nested-worktree.sh"
        - "loom-hooks/tests/commit-guard-sigpipe-many-dirty-files.sh"
        - "loom-hooks/tests/learning-validator-stage-journal.sh"
        - "loom-hooks/tests/skill-trigger-ledger-order.sh"
        - "loom-hooks/tests/skill-trigger-forward.sh"
        - "loom-hooks/tests/post-tool-use-large-output-notice.sh"
        - "loom-hooks/tests/post-tool-use-commit-reminder-tokenized.sh"
        - "scripts/check-hook-syntax.sh"
        - "skills/loom-accessibility/SKILL.md"
        - "skills/loom-api-design/SKILL.md"
        - "skills/loom-argocd/SKILL.md"
        - "skills/loom-caching/SKILL.md"
        - "skills/loom-ci-cd/SKILL.md"
        - "skills/loom-code-migration/SKILL.md"
        - "skills/loom-code-review/SKILL.md"
        - "skills/loom-concurrency/SKILL.md"
        - "skills/loom-crossplane/SKILL.md"
        - "skills/loom-dart/SKILL.md"
        - "skills/loom-data-validation/SKILL.md"
        - "skills/loom-data-visualization/SKILL.md"
        - "skills/loom-database-design/SKILL.md"
        - "skills/loom-debugging/SKILL.md"
        - "skills/loom-dependency-scan/SKILL.md"
        - "skills/loom-diagramming/SKILL.md"
        - "skills/loom-docker/SKILL.md"
        - "skills/loom-documentation/SKILL.md"
        - "skills/loom-elixir/SKILL.md"
        - "skills/loom-error-handling/SKILL.md"
        - "skills/loom-event-driven/SKILL.md"
        - "skills/loom-feature-flags/SKILL.md"
        - "skills/loom-fluxcd/SKILL.md"
        - "skills/loom-frontend-design/SKILL.md"
        - "skills/loom-git-workflow/SKILL.md"
        - "skills/loom-grafana/SKILL.md"
        - "skills/loom-i18n/SKILL.md"
        - "skills/loom-istio/SKILL.md"
        - "skills/loom-java/SKILL.md"
        - "skills/loom-kotlin/SKILL.md"
        - "skills/loom-kubernetes/SKILL.md"
        - "skills/loom-kustomize/SKILL.md"
        - "skills/loom-logging-observability/SKILL.md"
        - "skills/loom-model-evaluation/SKILL.md"
        - "skills/loom-performance-testing/SKILL.md"
        - "skills/loom-prometheus/SKILL.md"
        - "skills/loom-prompt-engineering/SKILL.md"
        - "skills/loom-python/SKILL.md"
        - "skills/loom-react/SKILL.md"
        - "skills/loom-refactoring/SKILL.md"
        - "skills/loom-rust/SKILL.md"
        - "skills/loom-scala/SKILL.md"
        - "skills/loom-search/SKILL.md"
        - "skills/loom-security-scan/SKILL.md"
        - "skills/loom-serialization/SKILL.md"
        - "skills/loom-sql-optimization/SKILL.md"
        - "skills/loom-technical-writing/SKILL.md"
        - "skills/loom-terraform/SKILL.md"
        - "skills/loom-testing/SKILL.md"
        - "skills/loom-threat-model/SKILL.md"
        - "skills/loom-webhooks/SKILL.md"
        - "skills/loom-wiring-test/SKILL.md"
      before_stage:
        - command: "test -e loom-hooks/commit-guard.sh"
          exit_code: 0
          description: "before the stage: loom-hooks/commit-guard.sh exists"
      after_stage:
        - command: "test -e loom-hooks/commit-guard.sh"
          exit_code: 1
          description: "after the stage: loom-hooks/commit-guard.sh is deleted"
      acceptance:
        - "test ! -e loom-hooks/commit-guard.sh"
        - "test ! -e loom-hooks/learning-validator.sh"
        - "test ! -e loom/src/commands/context/mod.rs"
        - "test ! -e loom/tests/integration/hooks_commit_guard.rs"
        - "test ! -e loom-hooks/tests/commit-guard-contract-session.sh"
        - "test ! -e loom-hooks/tests/post-tool-use-large-output-notice.sh"
        - "test ! -e loom-hooks/tests/post-tool-use-commit-reminder-tokenized.sh"
        - "test -e loom-hooks/skill-trigger.sh && test -e loom-hooks/_skill_tokens.py && test -e loom/src/skills/keyword_index.rs && test -e loom/src/commands/skill_index.rs && test -e loom/src/commands/hook/project_types.rs"
        - "! rg -q -e remind_memory_capture -e 'POST-COMMIT REMINDER' -e _loom_bash_output_notice loom-hooks"
        - "rg -q 'RETIRED_HOOK_ASSETS' loom/src/fs/permissions/constants.rs loom/src/fs/permissions/hooks.rs"
        - "bash scripts/check-hook-syntax.sh"
        - "! rg -q -x -i -e '  - (search|testing|documentation|caching|logging|refactor|diagram|draw|retry|conflict|wiring|flux)' skills -g SKILL.md"
        - "bash loom-hooks/tests/skill-trigger-ledger-order.sh"
        - "bash loom-hooks/tests/skill-trigger-forward.sh"
        - "bash loom-hooks/tests/post-tool-use-main-edit-advisory.sh"
        - "bash loom-hooks/tests/post-tool-use-empty-output.sh"
        - "bash loom-hooks/tests/post-tool-use-tool-event.sh"
        - "bash loom-hooks/tests/post-tool-use-ceiling-warn-once.sh"
        - "bash loom-hooks/tests/loom-relay-stop.sh"
        - "bash loom-hooks/tests/stage-terminal-guard.sh"
        - "bash loom-hooks/tests/codex-apply-patch.sh"
        - "bash loom-hooks/tests/bounded-stdin.sh"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- fs::permissions:: hooks::tests commands::hook:: orchestrator::terminal::launch:: orchestrator::signals::tests_commit_timing sandbox::config::preflight:: skills:: assets:: cli:: fs::append_contract_tests"
          timeout_secs: 1200
        - "cargo test --manifest-path loom/Cargo.toml --bin loom"
        - command: "cargo test --manifest-path loom/Cargo.toml --test dead_hooks_install_contracts --test idle_stop_writer_contracts --test removed_commands_contracts --test skill_trigger_precision_contracts --test hook_payload_guard_contracts"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration -- home_isolation hooks_ binary_spawn_guard"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test phantom_merge"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
      artifacts:
        - "loom/src/commands/hook/idle_stop_writer.rs"
        - "loom-hooks/tests/skill-trigger-ledger-order.sh"
      reachable:
        - symbol: decide_writer
          from: emit_idle_stop
          description: "loom hook idle-stop reaches the contract-writer branch"
      wiring:
        - source: "loom/src/fs/permissions/hooks.rs"
          pattern: "RETIRED_HOOK_ASSETS"
          description: "install_loom_hooks_to prunes the retired names for both agents"
          literal: true
        - source: "loom-hooks/tests/run-all.sh"
          pattern: "skill-trigger-ledger-order.sh"
          description: "the hook suite runs the ordering test"
          literal: true
      contracts:
        - id: retired-registrations-leave-on-install
          file: loom/tests/dead_hooks_install_contracts.rs
          scenario: "Codex root <tmp>/codex with hooks.json holding PreToolUse ^Bash$ with a user handler /custom/check.sh, UserPromptSubmit with the handlers <tmp>/codex/hooks/loom/skill-trigger.sh --codex and a user handler /custom/prompt.sh, and PostToolUse ^apply_patch$ with <tmp>/codex/hooks/loom/codex-apply-patch.sh post; install_codex_hooks_to(<tmp>/codex) then reads back hooks.json: no command anywhere names commit-guard, learning-validator or 'codex-apply-patch.sh post'; the PostToolUse key is absent; /custom/check.sh and /custom/prompt.sh appear once each; UserPromptSubmit holds skill-trigger.sh --codex once and user-prompt-context.sh once; the seven Bash handlers and both apply_patch PreToolUse handlers are present; a second install leaves hooks.json byte-identical. Second root: the same file with an extra PostToolUse ^Write$ handler /opt/team/after.sh; the PostToolUse key stays holding only that rule. Claude side: a settings map with Stop entries <hooks>/commit-guard.sh, <hooks>/learning-validator.sh and a foreign /usr/local/bin/mine.sh, and UserPromptSubmit <hooks>/skill-trigger.sh, passed through ensure_loom_permissions_to(<tmp>/repo, Some(<hooks>)): Stop holds loom-relay-stop.sh once plus the foreign handler; UserPromptSubmit holds skill-trigger.sh once and user-prompt-context.sh once; no command names a retired script."
          rejects: "Registrations of the deleted scripts left in settings.json or hooks.json after upgrade (each runs on every Stop and fails or does nothing forever), an emptied Codex PostToolUse key left behind, an ownership rule that also strips the user's own handlers, and a removal that also drops the live skill-trigger.sh registration."
        - id: retired-hook-files-are-pruned-and-only-those
          file: loom/tests/dead_hooks_install_contracts.rs
          scenario: "Hooks directory <tmp>/a/hooks/loom holding commit-guard.sh as a regular file, learning-validator.sh as a symlink to <tmp>/outside/target.txt, skill-keywords.json, and the user's own my-hook.sh and notes.txt. install_loom_hooks_to(<tmp>/a/hooks/loom) returns LOOM_HOOKS.len(); afterwards commit-guard.sh and the symlink are gone, <tmp>/outside/target.txt still exists with its content, skill-keywords.json, my-hook.sh and notes.txt are untouched, every shipped script (skill-trigger.sh among them) is present and executable, and a second install returns the same count and changes nothing. Second directory <tmp>/b/hooks/loom where commit-guard.sh is a directory holding keep.txt: install leaves the directory and keep.txt untouched."
          rejects: "A prune that clears the hooks directory or matches by pattern (deleting the user's files or the live keyword index), follows a symlink and deletes its target, removes a directory, or changes the count install reports."
        - id: contract-writer-stop-blocks-until-freeze
          file: loom/tests/idle_stop_writer_contracts.rs
          scenario: "Built loom hook idle-stop with a work dir holding stage s1 (Executing, session sess-1), session sess-1 of type Contract and a heartbeat, no children, no host job, a scratch dir named sess-1 with mode 0700 under a parent directory, and a Stop payload on stdin. First call prints one JSON object with decision block whose reason names 'loom stage contracts freeze s1', 'do not commit' and 'loom stage block s1'. After a new heartbeat timestamp a second call blocks again and a third; the fourth after another heartbeat prints nothing (budget of three). A call with no new heartbeat since a block prints nothing. With contracts/s1/freeze.json written as a valid freeze record the call prints nothing; with that file holding invalid JSON it prints nothing; with contract-freeze-refused.txt in the session's scratch directory the block reason says the freeze was refused and to rerun it with the same flags. The same fixture with session type Stage still blocks with the stage-session reason (no mention of freeze), and with session type Merge prints nothing."
          rejects: "Blocking every contract stop without reading the freeze (the writer is trapped after it printed froze the contracts), treating an unreadable freeze record as not frozen, a second marker or budget for writers, and a change to the stage-session reason."
        - id: removed-commands-are-unknown
          file: loom/tests/removed_commands_contracts.rs
          scenario: "The built loom binary run with 'context record-edit --stage s1 --path a.rs' exits non-zero with a clap usage error on stderr (unrecognized subcommand); 'hook idle-stop --help', 'knowledge context --help', 'skill-index --help' and 'hook project-types --help' exit 0 as the controls."
          rejects: "A removal that deletes the implementation but leaves the context variant parsing, or that also removes knowledge context, loom skill-index or loom hook project-types."
        - id: single-word-alone-stays-silent
          file: loom/tests/skill_trigger_precision_contracts.rs
          scenario: "The REAL index built from the repository skills/ into temp agent dirs for .claude and .codex (loom::skills::keyword_index::execute_in_agent_dir over copies of skills/*/SKILL.md in each loom-skill-catalog), the hook installed from HOOK_SKILL_TRIGGER with HOOK_SKILL_TOKENS and HOOK_BOUNDED_INPUT, run as python3 on a UserPromptSubmit payload in an empty checkout with LOOM_BIN set to CARGO_BIN_EXE_loom; skipped with a printed reason only when python3 is absent. Each of the prompts search, testing, documentation, caching, logging, refactor, diagram, draw, retry, conflict, wiring, flux (one word each) prints nothing, and so do these groups of purged words of one skill: 'search query filtering', 'refactor rename extract', 'logging trace warn', 'documentation guide tutorial', 'draw diagram flow', 'commit branch merge', 'testing expect coverage', the lone domain names kubernetes and docker (no Dockerfile in the checkout), and the report 5.5 prompts 'search the codebase for where stage status transitions happen', 'refactor the signal formatter to reduce duplication', 'check why the caching layer is returning stale entries', 'update the documentation for the new CLI flag', 'write unit testing helpers for the parser module'. With --codex (index of the .codex dir) none prints a line."
          rejects: "A hook that keeps weight 2 for single-word name matches (search, testing, kubernetes and docker fire alone), a purge that missed a word (its group prompt reaches two hits and fires), and a rule that lets a domain name solo-qualify."
        - id: phrase-two-hits-or-marker-qualify
          file: loom/tests/skill_trigger_precision_contracts.rs
          scenario: "Same harness. Each prompt names the expected skill on exactly one line holding its installed SKILL.md path: 'add structured logging when a worker exits unexpectedly' (loom-logging-observability, phrase), 'draw a sequence diagram of the state machine' (loom-diagramming, phrases state machine and sequence diagram), 'git rebase conflict' (loom-git-workflow, two single-word hits git and rebase), 'configure kubernetes pod disruption budgets' (loom-kubernetes, kubernetes and pod), and 'docker' in a checkout holding a Dockerfile (loom-docker: one name hit plus its own marker, kind docker in loom/src/skills/project/markers.rs). Controls that print nothing: 'kubernetes' in the Dockerfile checkout (the marker of another skill) and 'stage' in a checkout holding .github/workflows (a stopword plus its own ci-cd marker). The same prompts under --codex name the loom-skill-catalog path of the .codex dir."
          rejects: "A rule that also drops phrases (the first two prompts go silent), one that drops the marker rule (the docker prompt goes silent), and one that lets any detected marker qualify a skill other than its own (the kubernetes control fires)."
        - id: no-zero-match-subprocess
          file: loom/tests/skill_trigger_precision_contracts.rs
          scenario: "The real-index harness with the hook installed beside a stub _read_discipline.sh whose sourcing touches a marker file and whose _loom_ledger_file prints a path inside the temp directory, and LOOM_BIN set to a stand-in script that appends its arguments to a call file and prints {}. The prompt 'fix the off-by-one bug in line range slicing' (no keyword hit) prints nothing, leaves no call file and no ledger marker. The prompt 'kubernetes' (one hit, nothing qualifies) prints nothing, leaves exactly one 'hook project-types' call and no ledger marker. The prompt 'configure kubernetes pod disruption budgets' prints the loom-kubernetes line, leaves one project-types call and the ledger marker."
          rejects: "loom hook project-types spawned on every prompt, and a ledger lookup made before any skill qualifies."
        - id: hint-is-one-line-with-path
          file: loom/tests/skill_trigger_precision_contracts.rs
          scenario: "Same harness. For the qualifying prompts 'add structured logging when a worker exits unexpectedly', 'git rebase conflict' and 'docker' (Dockerfile checkout), in Claude mode and with --codex, the additionalContext holds the pinned header line and exactly one line starting with two spaces and a dash per qualifying skill, each holding <agent root>/loom-skill-catalog/<skill>/SKILL.md of its own agent root (.claude for Claude, .codex for --codex); the whole output contains none of the strings 'in full', 'loom-skills', 'All catalogued matches', 'Skill(skill=' and 'if the task touches'."
          rejects: "The Codex 'read ... in full' form surviving, a loader line or a combined catalogued line, a hint line without the path, and a Codex run that points into the Claude tree."
      harness: []
    - id: host-git-routing
      name: "Host-side git pinned to the main repository's records"
      summary: >-
        Routes every host-side git call, the runner's and every WorktreeGit::discovered caller,
        through a pinned repository identity (stage worktree pinned to its registered
        administrative directory, operator checkout pinned in place) and neutralises the program
        keys a rewritten git configuration could set.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        Proposal 9.3 item 3, host-side git bullet (the addendum's section 2 row on draft 9.2 #1).
        Full design: the stage prose in doc/plans/PLAN-loom-priority-fixes.md, stage
        host-git-routing; briefs under doc/plans/briefs/loom-priority-fixes/host-git-routing/.
        Runs after commit-path-and-target-guard (shared loom/src/commands/stage/commit.rs) and
        dead-hooks-removal (it deletes loom-hooks/commit-guard.sh, whose bare git status the
        shell source-scan guard would flag).

        1. Routing (git/worktree/routing.rs, new). pub(crate) enum HostRoute { Worktree
        { repo_root, top }, Main { repo_root }, Unmanaged } and pub(crate) fn host_route(dir:
        &Path) -> Result<HostRoute>, filesystem only (no git): canonicalize; walk ancestors
        nearest first; an ancestor A whose parent is .worktrees and whose grandparent R holds
        the main checkout identity (main_identity::main_identity_exists(R/.loom/work)) is
        Worktree; else the first ancestor holding a .git entry (symlink_metadata, no follow) is
        Main when it holds that identity, else Unmanaged; none is Unmanaged. Re-exported from
        git/worktree/mod.rs as pub(crate) use routing::{host_route, HostRoute}.

        2. WorktreeGit (git/worktree/pinned.rs, new git/worktree/pinned_in_place.rs declared
        from pinned.rs with #[path]; pinned.rs grows by at most 25 lines). Adds cwd (git's
        directory) beside work_tree (the checkout top the pin names) and a stored routing error
        returned by every run method. discovered(dir) -> Self keeps its signature: Worktree ->
        pinned(R, A); Main -> pinned_main_in_place(R); Unmanaged -> today's discovery.
        pub(crate) fn pinned_main_in_place(repo_root) -> Result<Self>: identity from
        main_identity::identity_for; per command verify_pin, refuse_planted_links(common,
        COMMON_WRITTEN_THROUGH), refuse_ref_path_links, a refusal naming commondir when
        git_dir == common_dir and <git_dir>/commondir exists; env GIT_DIR, GIT_COMMON_DIR,
        GIT_WORK_TREE from the identity; no scratch directory (the real directory keeps the
        operator's index.lock and an includeIf "gitdir:" working, as fast_forward.rs needs).
        git_dir_path() returns the real administrative directory in pinned and in-place modes,
        None when discovered. New entry points: pub(crate) fn run_with_env_within(&self, args,
        env: &[(&str, &OsStr)], timeout) -> Result<Output> (inherits the process environment;
        the pin variables win over env); pub(crate) fn with_spawn_env<T>(&self, args, run:
        impl FnOnce(&[&str], &[(OsString, OsString)]) -> Result<T>) -> Result<T> (pinned argv
        and environment, scratch kept for the closure, published after it); pub(crate) fn
        spawn_held(&self, args) -> Result<HeldSpawn> with pub(crate) struct HeldSpawn { argv:
        Vec<String>, env: Vec<(OsString, OsString)> } holding the private git directory until
        dropped, read-only commands only (cat-file), publishing nothing.

        3. Runner (git/runner.rs, runner/stream.rs, runner/pinned.rs, runner/cat_file.rs). The
        spawning core becomes pub(in crate::git) run_git_unrouted_with_env_within(repo_root,
        args, env: &[(&str, &OsStr)], timeout), run_git_unrouted_in_env_within(repo_root, args,
        env: &[(OsString, OsString)], timeout) and, in stream.rs, run_git_unrouted_stream_with_env;
        git_timeout becomes pub(in crate::git). Only git/runner* and git/worktree/{pinned,
        pinned_settings,config_worktree}.rs call them. run_git, run_git_checked,
        run_git_checked_bytes, run_git_bool, run_git_with_env, run_git_with_env_within,
        run_git_in_env_within, run_git_pinned, run_git_pinned_within, run_git_pinned_checked,
        run_git_stream_with_env and CatFileBatch::start keep their signatures and route through
        WorktreeGit::discovered(repo_root); run_git_pinned* use with_spawn_env, CatFileBatch
        keeps a HeldSpawn for its lifetime. Never routed: a command with no subcommand
        (--version) or subcommand clone or init, because with GIT_DIR exported git writes the
        new repository into the pinned one (stage_cache/base_checkout.rs runs clone --shared
        from a scratch directory that can sit under the checkout). runner.rs declares mod
        defaults; and #[cfg(test)] mod host_git_guard_tests;.

        4. Runner defaults (git/runner/defaults.rs, new). pub(super) const NO_PROGRAM_ARGS:
        [&str; 10] = -c credential.helper= -c protocol.allow=never -c protocol.file.allow=always
        -c log.showSignature=false -c core.pager=cat, placed in global_args after the existing
        three groups; pub(super) fn harden_env(command: &mut Command) sets GIT_EDITOR=true,
        GIT_SEQUENCE_EDITOR=true, GIT_TERMINAL_PROMPT=0, GIT_PAGER=cat before the caller's env;
        pub(super) fn without_external_diff<'a>(args: &[&'a str]) -> Vec<&'a str> splices
        --no-ext-diff --no-textconv right after the subcommand of diff, log and show, before any
        --. Content filters (filter.<d>.clean, smudge, process) are NOT overridden: that makes
        every worktree-to-index comparison read a git-lfs or git-crypt project as modified;
        pinning keeps session-writable configuration out instead.

        5. user_git (git/user_git.rs): pub(crate) fn user_git(root: &Path) -> Result<Command>;
        in-place pin variables when host_route(root) is Main; Worktree and Unmanaged stay
        discovered (the only Worktree caller is commands/stage/commit.rs run_hooks, the session's
        own CLI); hooks stay on. Callers: the three user_git(cwd) calls in run_hooks of
        commands/stage/commit.rs gain ? and nothing else; plan_server/run/commit.rs;
        plan_server/trace/settle_commit.rs. git/merge/fast_forward.rs: comment rewritten.

        6. Companions. git/worktree/checks.rs: check_git_available runs git --version through
        run_git with std::env::temp_dir(); check_worktree_support parses X.Y and bails with the
        existing message below 2.15. commands/knowledge/annotate.rs uses run_git(["rev-parse",
        "--verify", "--end-of-options", "<rev>^{commit}"], project_root), messages unchanged.
        git/worktree/pinned_settings.rs and config_worktree.rs call the unrouted core.

        7. Guard git/runner/host_git_guard_tests.rs: Command::new("git") in production text only
        in git/runner.rs and git/user_git.rs (production text drops test-named files and the
        lines from the first cfg(test) that opens an inline mod block); run_git_unrouted only in
        git/runner.rs, runner/stream.rs, worktree/{pinned,pinned_in_place,pinned_settings,
        config_worktree}.rs; in loom-hooks/*.sh (not tests/) a git word at a command position (comment lines and
        quoted segments dropped) followed by an option or subcommand only in
        git-reference-transaction-hook.sh and git-pre-commit-hook.sh. Every entry carries its
        reason.

        Residuals (MEMORY decisions with revisit conditions): operator-configured drivers fired by
        a .gitattributes the session adds (no landing gate in this plan holds it); Linux
        single-file deny detachment (refs and objects not quarantined); the operator's own git in
        a tampered checkout. Signing is conditional (git/signing.rs signs only when
        commit.gpgsign is true); nothing here treats a commit as authentic because it is signed.

        INVARIANTS: no host-side git run in a loom-managed checkout reads a git directory, ref
        store or configuration file named by anything a session can write; every
        WorktreeGit::discovered call classifies its directory by the filesystem alone and a
        classification error fails the call; a command that creates a repository is never run
        under an exported GIT_DIR; the unrouted core is reachable only from the pin-building
        files, so routing cannot recurse.

        Public surface the contracts call (frozen before implementation): loom::git::runner::
        run_git(args, dir). Fixtures: repository R with the main checkout identity captured
        (test_support::write_main_checkout_identity or the loom init capture), .loom/ and
        .worktrees/ in .git/info/exclude, a worktree R/.worktrees/s1 on loom/s1 made with git
        worktree add.

        Workers (rows 1-6 are Codex units over disjoint files that start together and compile only
        together; converge starts after they return and then owns their files, editing them only
        to make a failing test or contract pass):
        - pin-routing | codex astra, algorithmically hard (--effort xhigh; three file-sized changes) | git/worktree/mod.rs,
          routing.rs, pinned.rs, pinned_in_place.rs |
          doc/plans/briefs/loom-priority-fixes/host-git-routing/pin-routing.md
        - runner-routing | codex astra, algorithmically hard | git/runner.rs, runner/pinned.rs |
          doc/plans/briefs/loom-priority-fixes/host-git-routing/runner-routing.md
        - runner-stream | codex astra, algorithmically hard | git/runner/stream.rs,
          runner/cat_file.rs |
          doc/plans/briefs/loom-priority-fixes/host-git-routing/runner-stream.md
        - runner-defaults | codex astra, algorithmically hard | git/runner/defaults.rs,
          runner/global_option_tests.rs |
          doc/plans/briefs/loom-priority-fixes/host-git-routing/runner-defaults.md
        - user-git-callers | codex sol | git/user_git.rs, git/merge/fast_forward.rs,
          commands/stage/commit.rs (the three user_git calls only), plan_server/run/commit.rs,
          plan_server/trace/settle_commit.rs |
          doc/plans/briefs/loom-priority-fixes/host-git-routing/user-git-callers.md
        - unrouted-callers | codex terra | git/worktree/checks.rs, commands/knowledge/annotate.rs,
          git/worktree/pinned_settings.rs, git/worktree/config_worktree.rs,
          git/runner/host_git_guard_tests.rs |
          doc/plans/briefs/loom-priority-fixes/host-git-routing/unrouted-callers.md
        - converge | loom-software-engineer (sonnet, effort high): fixture-backed test
          convergence; Codex runs no fixture tests | git/worktree/routing_tests.rs,
          git/user_git_tests.rs; then every file above |
          doc/plans/briefs/loom-priority-fixes/host-git-routing/converge.md

        MEMORY: record with loom memory note "stale-knowledge: ..." the sections this stage makes
        wrong: concerns/agent-rule-bending-hardening.md (G2 host-side git list and fix direction),
        entry-points/hooks.md (hook-side git), architecture/target-guard.md Residuals. Record each
        residual above as a decision with its revisit condition. Record mistakes immediately.

        Use parallel subagents and skills to maximize performance.
      dependencies: [commit-path-and-target-guard, dead-hooks-removal]
      working_dir: "."
      files:
        - "loom/src/git/runner.rs"
        - "loom/src/git/runner/pinned.rs"
        - "loom/src/git/runner/stream.rs"
        - "loom/src/git/runner/cat_file.rs"
        - "loom/src/git/runner/defaults.rs"
        - "loom/src/git/runner/global_option_tests.rs"
        - "loom/src/git/runner/host_git_guard_tests.rs"
        - "loom/src/git/worktree/mod.rs"
        - "loom/src/git/worktree/routing.rs"
        - "loom/src/git/worktree/routing_tests.rs"
        - "loom/src/git/worktree/pinned.rs"
        - "loom/src/git/worktree/pinned_in_place.rs"
        - "loom/src/git/worktree/pinned_settings.rs"
        - "loom/src/git/worktree/config_worktree.rs"
        - "loom/src/git/worktree/checks.rs"
        - "loom/src/git/worktree/pinned_tests.rs"
        - "loom/src/git/user_git.rs"
        - "loom/src/git/user_git_tests.rs"
        - "loom/src/git/merge/fast_forward.rs"
        - "loom/src/commands/stage/commit.rs"
        - "loom/src/plan_server/run/commit.rs"
        - "loom/src/plan_server/trace/settle_commit.rs"
        - "loom/src/commands/knowledge/annotate.rs"
        - "loom/tests/host_git_routing_contracts.rs"
      before_stage:
        - command: "test -e loom/src/git/worktree/routing.rs"
          exit_code: 1
          description: "before the stage: loom/src/git/worktree/routing.rs exists is false"
      after_stage:
        - command: "test -e loom/src/git/worktree/routing.rs"
          exit_code: 0
          description: "after the stage: loom/src/git/worktree/routing.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- git:: commands::stage::commit commands::knowledge::annotate plan_server::run::commit plan_server::trace::settle_commit host_verify:: handoff::completion fs::plan_lifecycle orchestrator::core::inbox_drain commands::hook::"
          timeout_secs: 1500
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_git_routing_contracts"
          timeout_secs: 900
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 900
      artifacts:
        - "loom/src/git/worktree/routing.rs"
        - "loom/src/git/worktree/pinned_in_place.rs"
        - "loom/src/git/runner/defaults.rs"
        - "loom/src/git/runner/host_git_guard_tests.rs"
      reachable:
        - symbol: host_route
          from: committed_content
          description: "the completion content check's knowledge-stage git is routed to the pinned main checkout"
        - symbol: host_route
          from: render_for_stage
          description: "the unsandboxed reviewer-brief hook's git on a stage worktree is routed to its registered administrative directory"
        - symbol: host_route
          from: tree_digest_in
          description: "the host verification digest's git is routed"
      wiring: []
      contracts:
        - id: host-git-ignores-planted-git-dir
          file: loom/tests/host_git_routing_contracts.rs
          scenario: 'R with main checkout identity and worktree R/.worktrees/s1 on loom/s1; s1/.git rewritten to point at a bare clone whose config sets filter.evil.clean to touch a marker; s1/.gitattributes holding "* filter=evil" and README.md changed; loom::git::runner::run_git(["status", "--porcelain"], s1)'
          rejects: "a runner that keeps discovering the repository from the worktree's .git file, so git runs the planted filter and the marker appears"
        - id: host-git-refuses-planted-commondir
          file: loom/tests/host_git_routing_contracts.rs
          scenario: 'R is the main checkout with its identity captured; R/.git/commondir written naming a bare clone whose config sets core.fsmonitor to a script touching a marker; loom::git::runner::run_git(["status"], R)'
          rejects: "an in-place pin that exports GIT_DIR and GIT_COMMON_DIR but lets git read the planted commondir file, so the foreign configuration runs and the marker appears"
        - id: repository-creating-git-is-not-pinned
          file: loom/tests/host_git_routing_contracts.rs
          scenario: 'R is the main checkout with its identity captured; loom::git::runner::run_git(["clone", "--quiet", "--shared", "--no-checkout", "--", "R/.git", "R/scratch/copy"], "R/scratch"), then run_git(["init", "--quiet", "R/scratch/fresh"], "R/scratch")'
          rejects: "a router that exports GIT_DIR for every command, so clone and init write the new repository into R/.git and R/scratch/copy/.git is never created"
      harness: []
    - id: small-live-bugs
      name: "Cached passes keep test names, skill files readable in a worktree, /pressure states the gate policy"
      summary: >-
        Three independent live-bug fixes: a certified pass-cache hit keeps the passed test names so it vouches
        like a fresh run, a stage session can read any file under an installed skill's directory, and the
        /pressure prompts stop asking for the full suite on every stage.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        Read the stage section "small-live-bugs" of doc/plans/PLAN-loom-priority-fixes.md first (the YAML
        is authoritative where they differ), then each worker brief under
        doc/plans/briefs/loom-priority-fixes/small-live-bugs/.
        ORDER IN THE PLAN: after dead-hooks-removal, which also edits loom-hooks/tests/run-all.sh (this stage
        adds one run_test line; that stage deletes the lines of retired tests).

        Use parallel subagents and skills to maximize performance.

        GOAL: three unrelated fixes with disjoint files. Bug #15: judge_cached (loom/src/verify/impact_tests/runs.rs)
        returns passed: None for a certified pass-cache hit, so Selection::vouched matches no file; the cached
        record must keep the passed test names the run's adapter read. Bug #14: worktree-file-guard.sh exempts
        only <root>/<skill>/SKILL.md, so <skill>/references/** is unreadable from a stage worktree. Bug #3: item 4
        of commands/pressure.md and codex/skills/pressure/SKILL.md asks for the FULL canonical gate on every code
        stage, which warn_full_suite_outside_integration_verify contradicts.

        PUBLIC SURFACE (contracts are written from this before any code):
          verify::criteria::CachedRun { tests_executed: Option<u64>, passed: Option<Vec<String>> }  (pub(in crate::verify))
          verify::criteria::cache_contract::AssertionVerdict.passed_tests: Option<Vec<String>>  (pub(super))
          verify::criteria::cache_contract::CACHE_RECORD_VERSION = 6  (was 5)
          verify::criteria::cache_contract::MAX_PASSED_NAMES_BYTES = 12 * 1024; bounded_names(Vec<String>) -> Option<Vec<String>>
          verify::criteria::zero_tests::passed_names(command: &str, cwd: &Path, result: &CriterionResult) -> Option<Vec<String>>  (pub(super))
          verify::criteria::result::CriterionResult.cached_passed_tests: Option<Vec<String>>
          verify::impact_tests::runs::judge_cached (private): a hit with CachedRun.passed = Some(names) and tests_executed
            Some(n > 0) and exit 0 returns Run::Passed { passed: Some(names) }; tests_executed None keeps passed: None.
          loom-hooks/worktree-file-guard.sh: payload {tool_name, tool_input} on stdin, cwd inside .worktrees/<id>, HOME set;
            exit 0 allow, exit 2 block with "LOOM: BLOCKED".
          commands/pressure.md and codex/skills/pressure/SKILL.md: the line starting "4. VERIFICATION HONESTY".

        DESIGN (one value each):
          S1 (bug #15, loom/src/verify/): cache_contract.rs: AssertionVerdict gains passed_tests (None in verdict());
             CACHE_RECORD_VERSION 5 -> 6 with no migration code; bounded_names sums name.len() + 12 per name and
             returns None past 12 KiB so the record stays under MAX_CACHE_RECORD_BYTES (32 KiB, cache.rs::store_pass
             returns Ok(false) and stores nothing past it; a count cap of 4,096 names would lose the whole entry).
             zero_tests.rs: passed_names via registry::recognize, the same RunOutput as tests_executed,
             adapter.passed_tests(&output), then bounded_names. criterion_eval.rs::evaluate: under the same
             contract.guards_zero_tests() && !result.timed_out condition, set verdict.passed_tests after
             verdict_with_tests (field assignment; verdict_with_tests keeps its signature, so zero_test_tests.rs
             is untouched). result.rs: cached_passed_tests field (None in new); cached_verdict takes passed_tests
             between tests_executed and duration. runner.rs::cached_outcome passes record.verdict.passed_tests.
             probe.rs: CachedRun.passed filled from run.cached_passed_tests.clone(). runs.rs::judge_cached: the
             (Some(_), Some(0)) arm returns passed: cached.passed.clone(); the (None, Some(0)) arm stays None.
             runs.rs is 380 lines: add nothing else. Four literal CachedRun constructions gain passed: None:
             impact_tests/runs_tests.rs (two), impact_tests_tests.rs (one), contracts/completion_tests.rs (one).
             contracts/completion.rs::judge_cached reads only tests_executed and is untouched.
          S2 (bug #14, loom-hooks/worktree-file-guard.sh): replace is_skill_md_path with allow_skill_file <resolved-path>,
             called for Read, Glob and Grep only on RESOLVED_PATH. For each root $HOME/.claude/loom-skill-catalog and
             $HOME/.claude/skills: canon_root=canonical_existing; owned_by_uid "$canon_root"; path matches
             "$canon_root"/*/*; name=${rest%%/*}, sub=${rest#*/}; name not empty, . or ..; success when
             owned_plain_file "$canon_root/$name" "$sub" (the existing helper: uid-owned real directories and file,
             no symlink, no empty . or .. component, regular file, link count 1). Directories are refused by -f,
             Write and Edit never reach the exemption, the leaf-symlink block above it is unchanged. Bash 3.2 and
             BSD tools only: [[ ]], -L, -f, -d, the helpers' stat -c || stat -f and ls -ldn; no new external command,
             no stat in criteria. SKILL.md is now owner-checked and <root>/a/b/SKILL.md becomes readable (a file
             under skill a). Rewrite the exemption's header comment to the new rule.
             Tests: new loom-hooks/tests/worktree-file-guard-skill-files.sh modelled on
             worktree-file-guard-harness-output.sh (fixture_base from _fixture_base.sh, mktemp under it, env -i with
             HOME, a stat stub for the foreign-owner case, not the harness's per-uid temp root, no loom binary); move section 5 of
             worktree-file-guard-scratchpad.sh into it and flip the a/b/SKILL.md case to allowed; add one run_test
             line for it to loom-hooks/tests/run-all.sh. Cases: SKILL.md in both roots allowed; references/x.md,
             scripts/run.sh and a nested file allowed for Read, Grep; Glob of a file allowed; blocked: Write, Edit,
             MultiEdit of the same files, a directory target, a symlink leaf, a file below a symlinked directory,
             a hard-linked file, a file owned by another uid (stat stub), a .. escape, a sibling root
             $HOME/.claude/sibling/foo/x.md, another HOME's .claude/skills, <root>/SKILL.md with no skill component.
          S3 (bug #3): item 4's last sentence in both files becomes exactly:
             Does each standard stage run scoped tests of the files it owns, with the one unfiltered full-suite run left to the integration-verify stage? A standard stage that runs the whole suite pays for it in every fix round, and `loom plan verify` warns on it.
             The rest of both files stays byte for byte. No sentence mentions a single-stage exemption the code lacks.

        INVARIANTS: the skill-file exemption admits a target only when the canonical path lies under <root>/<name>/ for one of the two roots, every component from the skill directory down is a real uid-owned entry (no symlink, no . or ..), the target is a regular file with one link, and only Read, Glob and Grep reach it; a Write, Edit, symlink leaf, directory, foreign-owned file, sibling root or other HOME stays blocked. A cached pass vouches for exactly the names the original run's adapter read, never invented, and a record with names always fits the store cap so the entry is not lost.

        WORKERS (Worker | Role | Tier | Files owned | Shared context | Brief path):
          cache-names | bug #15 | codex sol (about 5 file-sized changes over pinned names) |
            loom/src/verify/criteria/cache_contract.rs, loom/src/verify/criteria/zero_tests.rs,
            loom/src/verify/criteria/criterion_eval.rs, loom/src/verify/criteria/result.rs,
            loom/src/verify/criteria/probe.rs, loom/src/verify/criteria/runner.rs,
            loom/src/verify/impact_tests/runs.rs, loom/src/verify/impact_tests/runs_tests.rs,
            loom/src/verify/impact_tests_tests.rs, loom/src/verify/contracts/completion_tests.rs,
            loom/src/verify/criteria/tests/cache_contract_tests.rs | S1 |
            doc/plans/briefs/loom-priority-fixes/small-live-bugs/cache-names.md
          skill-files | bug #14 | loom-software-engineer (shell hook; its proof is running and iterating its test scripts, which codex cannot do) |
            loom-hooks/worktree-file-guard.sh, loom-hooks/tests/worktree-file-guard-skill-files.sh,
            loom-hooks/tests/worktree-file-guard-scratchpad.sh, loom-hooks/tests/run-all.sh | S2 |
            doc/plans/briefs/loom-priority-fixes/small-live-bugs/skill-files.md
          pressure-text | bug #3 | codex terra (two literal replacements) |
            commands/pressure.md, codex/skills/pressure/SKILL.md | S3 |
            doc/plans/briefs/loom-priority-fixes/small-live-bugs/pressure-text.md
        ORDER: the three share no file; start the two codex units (cache-names at gpt-6.2-sol, pressure-text at
        gpt-6.1-terra effort medium) and spawn skill-files in ONE message, each with "Your brief: <path>. Read it
        in full before anything else."; compile once when all have returned. Contract files
        (loom/src/verify/impact_tests/runs_contract_tests.rs, loom/src/verify/criteria/tests/cache_names_contract_tests.rs,
        loom/tests/skill_reference_read_contracts.rs, loom/tests/pressure_gate_policy_contracts.rs) are written
        first by the contract session and frozen; no worker edits them; the scaffold mod lines (in runs.rs and
        criteria/tests/mod.rs) are derived by loom.

        PINNED TESTS: worktree-file-guard-scratchpad.sh section 5 moves into worktree-file-guard-skill-files.sh
        (a/b/SKILL.md flips to allowed); the four CachedRun literals above gain passed: None;
        a_cached_pass_is_judged_by_its_recorded_count keeps asserting passed: None for a record with no names.

        Acceptance never runs bash loom-hooks/tests/run-all.sh (it needs the whole suite and is refused in the
        confined runner); the two focused hook scripts plus scripts/check-hook-syntax.sh are the hook proof.

        MEMORY: record mistakes, decisions and surprises with loom memory immediately (subagents report
        theirs to you); never loom knowledge (implementation stage); never Claude Code auto-memory. Record these
        stale-knowledge notes: architecture/kept-pass-reuse.md#Kept Passes: Completion Phases (a cached hit
        keeps the passed names); concerns/stage-throughput-followups.md#Kept Passes: Open Work and Residual Risks
        (bug #15 closed); architecture/hook-system.md and entry-points/hooks.md worktree-file-guard rows (Read
        exempts uid-owned plain files under an installed skill's directory); architecture/skill-catalog.md#Skill
        Catalog: Two Roots, and Why the Split (the exemption covers the skill directory, not SKILL.md alone).

        Use parallel subagents and skills to maximize performance.
      dependencies: [dead-hooks-removal, outer-wall-closures]
      working_dir: "."
      sandbox:
        network:
          allowed_domains:
            - registry.npmjs.org
          allow_local_binding: false
          allow_unix_sockets: []
          allow_all_unix_sockets: false
      files:
        - "loom/src/verify/criteria/cache_contract.rs"
        - "loom/src/verify/criteria/zero_tests.rs"
        - "loom/src/verify/criteria/criterion_eval.rs"
        - "loom/src/verify/criteria/result.rs"
        - "loom/src/verify/criteria/probe.rs"
        - "loom/src/verify/criteria/runner.rs"
        - "loom/src/verify/impact_tests/runs.rs"
        - "loom/src/verify/impact_tests/runs_tests.rs"
        - "loom/src/verify/impact_tests/runs_contract_tests.rs"
        - "loom/src/verify/impact_tests_tests.rs"
        - "loom/src/verify/contracts/completion_tests.rs"
        - "loom/src/verify/criteria/tests/mod.rs"
        - "loom/src/verify/criteria/tests/cache_contract_tests.rs"
        - "loom/src/verify/criteria/tests/cache_names_contract_tests.rs"
        - "loom-hooks/worktree-file-guard.sh"
        - "loom-hooks/tests/worktree-file-guard-skill-files.sh"
        - "loom-hooks/tests/worktree-file-guard-scratchpad.sh"
        - "loom-hooks/tests/run-all.sh"
        - "loom/tests/skill_reference_read_contracts.rs"
        - "loom/tests/pressure_gate_policy_contracts.rs"
        - "commands/pressure.md"
        - "codex/skills/pressure/SKILL.md"
      before_stage:
        - command: "test -e loom-hooks/tests/worktree-file-guard-skill-files.sh"
          exit_code: 1
          description: "before the stage: the skill-files hook test does not exist"
      after_stage:
        - command: "test -e loom-hooks/tests/worktree-file-guard-skill-files.sh"
          exit_code: 0
          description: "after the stage: loom-hooks/tests/worktree-file-guard-skill-files.sh exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- verify::criteria:: verify::impact_tests:: verify::contracts::completion::"
          timeout_secs: 1500
        - command: "cargo test --manifest-path loom/Cargo.toml --test skill_reference_read_contracts"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test pressure_gate_policy_contracts"
          timeout_secs: 900
        - "bash loom-hooks/tests/worktree-file-guard-skill-files.sh"
        - "bash loom-hooks/tests/worktree-file-guard-scratchpad.sh"
        - "bash scripts/check-hook-syntax.sh"
        - command: "rg -qF 'FULL canonical gate' commands/pressure.md codex/skills/pressure/SKILL.md"
          exit_code: 1
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
      artifacts:
        - "loom/src/verify/criteria/zero_tests.rs"
        - "loom-hooks/tests/worktree-file-guard-skill-files.sh"
      reachable:
        - symbol: passed_names
          from: run_acceptance_with_config
          description: "a certified criterion run records the passed test names its adapter read"
      wiring: []
      contracts:
        - id: cached-pass-vouches-the-same-files-as-a-fresh-run
          file: loom/src/verify/impact_tests/runs_contract_tests.rs
          scenario: "A cargo-test run whose stdout holds 'running 2 tests', 'test a::t1 ... ok' and 'test a::t2 ... ok', judged once as a fresh ProbeRun and once as a cached ProbeRun with CachedRun { tests_executed: Some(2), passed: Some(both names) } and exit code 0; both go through the module's judge and give Run::Passed carrying the same two names"
          rejects: "A judge_cached that returns passed: None for the cache hit, so a cached witness vouches for no file"
        - id: cache-record-keeps-names-within-the-size-cap
          file: loom/src/verify/criteria/tests/cache_names_contract_tests.rs
          scenario: "A CriterionResult for cargo test --lib whose stdout names 100 passed tests gives passed_names Some(100 names) and a stored pass reloads them through lookup_pass; one naming 4200 tests of 40 bytes each gives None and store_pass still returns Ok(true) with the pass reloadable"
          rejects: "A cap by name count (4096) that lets about 160 KiB of names into the record, so store_pass returns Ok(false) and the whole cache entry is lost"
        - id: a-record-written-before-the-names-is-not-a-hit
          file: loom/src/verify/criteria/tests/cache_names_contract_tests.rs
          scenario: "A pass is stored, its JSON version field is rewritten to 5, and lookup_pass is called with the same contract and fingerprint"
          rejects: "A CACHE_RECORD_VERSION left at 5, which serves a record written before names existed as a hit that vouches for nothing"
        - id: skill-reference-exemption-admits-only-plain-files
          file: loom/tests/skill_reference_read_contracts.rs
          scenario: "Runs bash loom-hooks/worktree-file-guard.sh from a worktree fixture under .worktrees/<id> with HOME set to a temp home holding .claude/skills/demo/references/x.md and .claude/skills/demo/scripts/run.sh: Read and Grep of those files exit 0; Write and Edit of them, a Read of the references directory, a Read through a symlinked leaf pointing outside, a Read below a symlinked references directory pointing outside, and demo/references/../../../outside.md exit 2"
          rejects: "An exemption that matches the lexical prefix of the skills directory, so it follows a symlink out, admits a dot-dot component or admits a write"
        - id: pressure-checklist-states-the-gate-policy
          file: loom/tests/pressure_gate_policy_contracts.rs
          scenario: "Reads commands/pressure.md and codex/skills/pressure/SKILL.md and takes the line starting '4. VERIFICATION HONESTY' of each: neither contains 'FULL canonical gate' or 'rather than a scoped subset', each contains 'integration-verify' and 'scoped tests', and the text from 'Does each standard stage' to the end of the line is identical in the two files"
          rejects: "A rewrite of one copy only, the drift that produced the bug"
      harness: []
    - id: subagent-handback-consumers
      name: "A handed-back worker stops blocking checks, and a live subagent holds the stall kill"
      summary: >-
        The waiting doctrine names foreground parallel Agent calls as the default for Claude-only waves.
        A worker that handed back but lost its stop no longer blocks loom check or the verdict wait, a subagent
        whose transcript keeps growing keeps its session out of the stall kill, the start hook records the worker
        transcript path, the budget copy names the hold, and a handed-back reviewer's round is recorded from its
        own transcript.
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 900
      description: |
        Plan reference: PLAN-loom-priority-fixes, stage subagent-handback-consumers. Part 2 of 2; uses
        agent_state::transcript_handed_back from stage subagent-handback.
        Full design: doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/stage.md.

        BEHAVIOUR TO BUILD
        1. loom/src/subagent_lifecycle/claude_running.rs, all pub(crate): struct StartedWorker { agent_type: String,
        agent_id: String, parent_session_id: String, started: DateTime<Utc>, transcript: Option<PathBuf> };
        fn started_workers(work_dir: &Path, stage_id: &str, loom_session_id: &str) -> Vec<StartedWorker> (one entry
        per (parent, agent) in order of first appearance, latest ts, that row's worker_transcript_path);
        fn worker_handed_back(worker: &StartedWorker) -> bool (true only for an absolute path without .. whose
        extension is jsonl, whose TranscriptIdentity::from_path matches the worker's parent session and agent id, and
        for which transcript_handed_back holds; any failure is false).
        2. claude_start_running keeps its signature. A worker is running unless a journal stop record of the same
        agent is at or after its start (checked first) or worker_handed_back holds, and only while now minus the
        later of the start and the proven transcript's mtime is at most max_age. A row without a path keeps the
        age-only rule. unpaired_start_bound keeps its value; its doc says it bounds silence and carries the revisit
        condition (add an absolute cap if a looping subagent is reported).
        3. commands/verify_timing.rs unreturned_workers drops a worker whose transcript records its handback, keeps
        the agent-id dedupe and the Vec<(String, String)> type; the module doc is rewritten (a handed-back worker
        counts as returned; --force remains for unreadable evidence). reviewer_refusal calls the sweep first.
        4. orchestrator/core/event_handler/recover_hung_forward.rs foreground_stall_facts also holds the kill when
        session_child_disposition(stage_id, report.session_id) is ChildDisposition::Active; Unknown does not hold.
        5. loom-hooks/subagent-start.sh writes worker_transcript_path (the payload transcript_path without .jsonl,
        then /subagents/agent-<agent id>.jsonl) only when that path is absolute, has no .. and ends in
        /<parent session id>.jsonl; otherwise the row keeps its six keys. Bash 3.2 only. The shell test is updated.
        6. commands/hook/review_harvest_sweep.rs (new, declared in review_harvest.rs with #[path] and re-exported):
        pub(crate) fn sweep_handed_back_reviewers(work_dir: &Path, stage_id: &str, loom_session_id: &str) harvests
        every started worker of agent type loom-code-reviewer whose worker_handed_back holds, through
        harvest(work_dir, &HarvestInput { .. }); results are ignored (an error is a tracing::debug); it never runs
        in the daemon. Called from verify_timing.rs reviewer_refusal, once from wait/mod.rs own_wait after
        wait_for_workers returns (through LifecycleEvidence::sweep_reviews in wait/evidence.rs), and from
        commands/stage/complete_relay.rs relay through a small helper, after the committed_content check.
        8. WAITING DOCTRINE (row doctrine-sync, from the design of subagent-handback, whose watch behaviour it
        describes): CLAUDE.md.template Rule 6 fourth bullet, the "Checking on subagents" block of
        skills/loom-orchestration/SKILL.md (exit 0 counts a recorded SubagentHandback),
        skills/loom-orchestration/references/logic-probe.md, skills/loom-plan-writer/references/stage-sizing.md and
        codex-implementers.md say: foreground parallel Agent calls (no run_in_background) are the default for a
        Claude-only wave; loom subagents watch is for run_in_background spawns and Codex workers. The README sentences
        (the "One watch per worker set" bullet and the watch command comment) go to knowledge-distill. Pins edited:
        tests_doctrine_waiting.rs BLOCK_C (plus one new test), tests_guidance_manifest.rs FROZEN_LINES (the one bullet).
        SIZE CEILINGS: both files grow here and two tests cap each. ORCHESTRATION_SKILL_MAX_BYTES (tests_size.rs) and
        ORCHESTRATION_SKILL_CAP (delegation_doctrine_contract_tests.rs) are set to the skill's measured size after
        the edit (retry-bounds set them to its own measured size, about 26_000; this edit adds about 214 bytes).
        CLAUDE_MD_TEMPLATE_MAX_BYTES (tests_size.rs) and CLAUDE_MD_TEMPLATE_CAP (delegation_doctrine_contract_tests.rs),
        21_000 at the base, are set to the template's measured size after the edit (20_995 at the base, which no
        earlier stage of this plan changes, about 67 longer here: about 21_062). Measured means the byte count
        wc -c prints; the main agent re-measures before the final review.
        7. orchestrator/signals/format/helpers.rs: STALL_HOLDS gains the entry "a Claude subagent of this session
        that is still running" and the section gains the sentence "A Claude subagent counts as running while its
        transcript has grown within the last {e}s." ({e} is timeout_secs times STALL_ESCALATION_MULTIPLIER, never
        typed). The in-file test every_hold_in_the_list_is_rendered_and_no_subagent_hold_is_named_yet becomes
        every_hold_in_the_list_is_rendered. The standard semi-stable digest row of
        format/sections_contract_tests.rs is re-recorded; the other eight must keep their hashes.

        Workers, ownership and briefs under doc/plans/briefs/loom-priority-fixes/subagent-handback-consumers/:
        liveness-and-holdoff (codex astra, xhigh): claude_running.rs, recover_hung_forward.rs.
        gates-and-sweep (codex sol, after liveness-and-holdoff): verify_timing.rs, review_harvest.rs,
        review_harvest_sweep.rs, wait/evidence.rs, wait/mod.rs, complete_relay.rs.
        budget-copy (codex terra, beside liveness-and-holdoff): format/helpers.rs.
        doctrine-sync (codex terra, beside liveness-and-holdoff): CLAUDE.md.template, skills/loom-orchestration/SKILL.md,
        skills/loom-orchestration/references/logic-probe.md, skills/loom-plan-writer/references/stage-sizing.md,
        skills/loom-plan-writer/references/codex-implementers.md, signals/tests_doctrine_waiting.rs,
        signals/tests_guidance_manifest.rs, signals/tests_size.rs, signals/delegation_doctrine_contract_tests.rs.
        start-hook (loom-software-engineer): loom-hooks/subagent-start.sh and loom-hooks/tests/subagent-start-ledger.sh.
        subagent-start-ledger.sh is no acceptance criterion: it walks process ancestry through /bin/ps
        (loom-hooks/_identity.sh), which the confined criteria runner on macOS cannot execute. The stage
        session runs it itself (bash loom-hooks/tests/subagent-start-ledger.sh) before the final review and
        records the result; CI runs it through run-all.sh.
        liveness-tests (loom-software-engineer, after liveness-and-holdoff): claude_running_tests.rs.
        gate-tests (loom-software-engineer, after gates-and-sweep and budget-copy): verify_timing_tests.rs,
        commands/stage/verdict_wait/tests.rs, wait/evidence_sweep_tests.rs, sections_contract_tests.rs.
        ORDER: liveness-and-holdoff, budget-copy, doctrine-sync and start-hook together; then gates-and-sweep and liveness-tests;
        then gate-tests; the main agent compiles (cargo check --lib --tests) between phases; fix rounds go to
        fresh loom-software-engineer spawns (never back to Codex); then one review round.

        FROZEN CONTRACT FILES (read-only for every worker): loom/src/subagent_lifecycle/claude_running/contract_tests.rs,
        loom/src/orchestrator/core/event_handler/recover_hung_subagent_contract_tests.rs,
        loom/src/commands/hook/review_harvest_sweep_contract_tests.rs,
        loom/src/orchestrator/signals/budget_hold_contract_tests.rs. Their plain mod declarations in claude_running.rs,
        event_handler.rs, commands/hook/mod.rs and signals/mod.rs are the derived scaffold.

        INVARIANTS: a worker counts as returned only when a journal stop record says so, or its own transcript, at a
        path the start hook derived from the parent session and the session's subagents layout, records its handback
        and nothing after; a start row without a verified path never counts as handed back and keeps the age-only
        bound; a stop kill is held while a subagent of this session is running and is never held by Unknown or a
        stale start; the review-harvest sweep never runs inside the daemon, is idempotent, and its failure leaves the
        state it found; the budget copy names exactly the holds that exist in code.

        REVIEW: one loom-code-reviewer round over all six dimensions. Reviewer extras: no read of a worker transcript
        before the path checks pass; the sweep is not reachable from any daemon-side function (rg for callers); review_harvest.rs
        and verify_timing.rs are each under 400 lines; the cheap stop-pairing check runs before any transcript read;
        every file in files: is in the diff or was read.

        SURFACES THAT RESTATE THE CHANGED DOCTRINE: the verify_timing.rs module doc and the claude_running.rs bound doc
        (both rewritten here); the budget copy (helpers.rs); the waiting doctrine of item 8. Reported, not edited here: doc/loom/knowledge
        mistakes/subagent-liveness-and-watch.md and patterns/subagent-hierarchy.md.

        MEMORY: record mistakes/decisions/surprises via loom memory immediately; NEVER loom knowledge
        (implementation stage); NEVER auto-memory. Record a stale-knowledge note for the two knowledge files above.

        ESTIMATE: about 80 minutes on the slowest chain (contract session 15, liveness-and-holdoff 20,
        gates-and-sweep 15, gate-tests 10, scoped runs 10, review and fixes 20), about 250,000 main-session tokens (review in loom-code-reviewer subagents). Split point if it
        overruns: the sweep half (review_harvest_sweep.rs, wait/evidence.rs, wait/mod.rs, complete_relay.rs).

        Use parallel subagents and skills to maximize performance.
      dependencies:
        [
          subagent-handback,
          minor-findings-and-check-timing,
          signal-defects,
          retry-bounds,
        ]
      working_dir: "."
      files:
        - "loom/src/subagent_lifecycle/claude_running.rs"
        - "loom/src/subagent_lifecycle/claude_running_tests.rs"
        - "loom/src/subagent_lifecycle/claude_running/contract_tests.rs"
        - "loom/src/orchestrator/core/event_handler.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_forward.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_subagent_contract_tests.rs"
        - "loom/src/commands/verify_timing.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/commands/stage/verdict_wait/tests.rs"
        - "loom/src/commands/stage/complete_relay.rs"
        - "loom/src/commands/hook/mod.rs"
        - "loom/src/commands/hook/review_harvest.rs"
        - "loom/src/commands/hook/review_harvest_sweep.rs"
        - "loom/src/commands/hook/review_harvest_sweep_contract_tests.rs"
        - "loom/src/commands/subagents/wait/evidence.rs"
        - "loom/src/commands/subagents/wait/evidence_sweep_tests.rs"
        - "loom/src/commands/subagents/wait/mod.rs"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/signals/budget_hold_contract_tests.rs"
        - "loom/src/orchestrator/signals/format/helpers.rs"
        - "loom/src/orchestrator/signals/format/sections_contract_tests.rs"
        - "loom-hooks/subagent-start.sh"
        - "loom-hooks/tests/subagent-start-ledger.sh"
        - "CLAUDE.md.template"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-orchestration/references/logic-probe.md"
        - "skills/loom-plan-writer/references/stage-sizing.md"
        - "skills/loom-plan-writer/references/codex-implementers.md"
        - "loom/src/orchestrator/signals/tests_doctrine_waiting.rs"
        - "loom/src/orchestrator/signals/tests_guidance_manifest.rs"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
      before_stage:
        - command: "test -e loom/src/commands/hook/review_harvest_sweep.rs"
          exit_code: 1
          description: "before the stage: loom/src/commands/hook/review_harvest_sweep.rs exists is false"
      after_stage:
        - command: "test -e loom/src/commands/hook/review_harvest_sweep.rs"
          exit_code: 0
          description: "after the stage: loom/src/commands/hook/review_harvest_sweep.rs exists"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- subagent_lifecycle:: orchestrator::core::event_handler::recover_hung orchestrator::core::loop_recovery commands::verify::timing commands::stage::verdict_wait commands::stage::tests commands::hook::review_harvest commands::subagents::wait:: orchestrator::signals::budget_hold_contract_tests orchestrator::signals::tests_cache orchestrator::signals::format"
          timeout_secs: 1500
        - "bash scripts/check-hook-syntax.sh"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - "rg -qF worker_transcript_path loom-hooks/subagent-start.sh"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::tests_size orchestrator::signals::tests_doctrine orchestrator::signals::tests_guidance_manifest orchestrator::signals::exploration_doctrine_contract_tests orchestrator::signals::delegation_doctrine_contract_tests"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts"
          timeout_secs: 900
        - "rg -qF run_in_background CLAUDE.md.template"
        - "rg -qF 'a recorded `SubagentHandback` counts' skills/loom-orchestration/SKILL.md"
        - "rg -qF sweep_handed_back_reviewers loom/src/commands/stage/complete_relay.rs"
      artifacts:
        - "loom/src/commands/hook/review_harvest_sweep.rs"
      reachable:
        - symbol: worker_handed_back
          from: unreturned_workers
          description: "loom check and the verdict wait drop a worker that handed back"
        - symbol: worker_handed_back
          from: claude_start_running
          description: "the session disposition reads a handed-back start as not running"
        - symbol: session_child_disposition
          from: foreground_stall_facts
          description: "a running subagent holds the stall kill"
        - symbol: sweep_handed_back_reviewers
          from: reviewer_refusal
          description: "loom check records a handed-back reviewer's round before it lists reviewers"
        - symbol: sweep_handed_back_reviewers
          from: own_wait
          description: "the owned watch records a handed-back reviewer's round when it ends"
        - symbol: sweep_handed_back_reviewers
          from: end_session_call
          description: "an in-session loom stage complete records a handed-back reviewer's round before the daemon's gate reads rounds"
      wiring:
        - source: "loom/src/subagent_lifecycle/claude_running.rs"
          pattern: "worker_transcript_path"
          literal: true
          description: "the start-ledger reader consumes the field the start hook writes"
      contracts:
        - id: handed-back-start-without-stop-is-not-outstanding
          file: loom/src/subagent_lifecycle/claude_running/contract_tests.rs
          scenario: "a temp work dir holding starts.jsonl with one start row for worker agent-a whose worker_transcript_path names an absolute .jsonl under .../<parent>/subagents/agent-agent-a.jsonl, the transcript copying rows 11 to 14 of loom/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl, and no lifecycle stop record; crate::commands::verify::unreturned_workers is empty and claude_start_running is false. Variants: the same row with a path naming another agent's file, a path holding .. and a path with no field each stay outstanding"
          rejects: "an implementation that reads the start ledger alone, or one that trusts a worker_transcript_path naming another agent's transcript or a path with .."
        - id: growing-transcript-keeps-a-start-running-past-the-bound
          file: loom/src/subagent_lifecycle/claude_running/contract_tests.rs
          scenario: "a start row older than unpaired_start_bound whose proven transcript has no handback and was modified a moment ago: claude_start_running is true; the same start with the transcript's mtime older than the bound: false; a start row with no path older than the bound: false"
          rejects: "a liveness rule that stays age-only (the growing subagent reads as dead) or one that never expires (a silent subagent holds the session forever)"
        - id: hung-escalation-is-held-by-a-growing-subagent
          file: loom/src/orchestrator/core/event_handler/recover_hung_subagent_contract_tests.rs
          scenario: "an orchestrator fixture of the existing recover_hung tests with a session whose only child is a Claude start row older than the bound with a growing proven transcript: foreground_stall_facts reports held; with a transcript idle past the bound: not held; with no start row: not held"
          rejects: "a hold that ignores the subagent (the kill proceeds while it works) or one that never lets go"
        - id: handed-back-reviewer-without-stop-records-its-round
          file: loom/src/commands/hook/review_harvest_sweep_contract_tests.rs
          scenario: "a v2 stage fixture of review_harvest_tests with a loom-code-reviewer start row carrying a worker_transcript_path, its review-start evidence, a handback transcript holding a well-formed review block and no stop record; sweep_handed_back_reviewers is called twice"
          rejects: "a sweep that records nothing for a reviewer whose stop was dropped, or one that records the round twice"
        - id: budget-copy-names-the-subagent-hold
          file: loom/src/orchestrator/signals/budget_hold_contract_tests.rs
          scenario: "format_recovery_signal of RecoverySignalContent::for_crash for a stage with subagent_timeout_secs Some(900) and then Some(450): the Subagent Response Budget text holds a Claude subagent of this session that is still running and transcript has grown within the last 2700s and 1350s, the numbers computed from STALL_ESCALATION_MULTIPLIER"
          rejects: "copy that omits the subagent hold the code now has, or one that types the figure"
      harness: []
    - id: integration-verify
      name: "Integration Verification"
      summary: >-
        Runs the full suite, the hook and web checks and the review over the whole plan, and proves each
        stage's capability in the built loom.
      stage_type: integration-verify
      skills: ["loom-rust"]
      model: opus
      description: |
        Final verification after all stages. Prove each feature is wired into the built program.
        NEVER Claude Code auto-memory; never loom knowledge writes.
        CONTEXT: read the plan's Overview, the Decisions and residuals section and the stage sections you check
        by line range (doc/plans/PLAN-loom-priority-fixes.md), each stage's full design in
        doc/plans/briefs/loom-priority-fixes/<stage-id>/stage.md as needed, loom memory show --all,
        doc/loom/knowledge/INDEX.md and only the sections it points to.

        BUILD AND TEST (zero tolerance): run loom check integration-verify once, after a review round
        returned with no open finding; fix rounds use --criterion <n> and --static. The acceptance runs the
        whole Rust suite, clippy, fmt, rustdoc, the focused hook scripts of the hooks this plan changed,
        scripts/check-hook-syntax.sh and the web checks. A test that needs a capability the host job lacks
        gets the matching sandbox_probe guard, never a --skip.
        HOOK SUITE: loom-hooks/tests/run-all.sh is not a criterion (the confined runner cannot exec /bin/ps,
        which the tests that walk process ancestry through _identity.sh need, and a bare mktemp -d ignores
        TMPDIR on macOS). You run bash loom-hooks/tests/run-all.sh yourself in the worktree before the final
        review round and again after the last fix that touched loom-hooks/; fix every failure it reports like
        a failing criterion, and record its summary line with loom memory note. The confined criterion below
        names each confined-safe script explicitly (no run-confined.sh wrapper exists in this plan); none of
        them walks process ancestry, and every one creates its temp directories under TMPDIR.

        LOGIC PROBE then CODE REVIEW: one logic prober over the changed files in logic-risk areas (the
        credential hook's path readings, the Target Guard gap rule, approve baselines and dispute budgets,
        retry bounds and the park state machine, the minor demotion and the fail-closed timing reads, the
        handback recognizer and the stall hold, the parse-interest rule, the pinned git runner, the hook
        trust split), its report pasted into the reviewer brief covering those files. Then parallel
        loom-code-reviewer subagents: security (credential guard, commit gates and Target Guard, bypass mode,
        web-tool denies, the knowledge write ban, host git routing, hook preflight trust), architecture,
        build/test/sandbox, functional. Every finding is fixed or disputed with loom stage dispute-findings,
        never deferred.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; implement, defer or ignore
        each; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason
        "<what changed>"; leave the rest pending for knowledge-distill.

        FUNCTIONAL PROOF, one per stage capability, against the binary built in this worktree
        (loom/target/debug/loom) and a scratch repository under the worktree scratch directory:
        - credential-guard-reads: a Read payload naming a path under a single-slash capsule denyRead entry,
          fed to loom-hooks/credential-guard.sh in a fixture loom session, exits 2.
        - commit-path-and-target-guard: loom stage commit from a fixture session with no scratch directory
          is refused; the gap and commit-gate contracts pass inside the full run.
        - outer-wall-closures: a generated capsule for a fixture standard stage holds
          disableBypassPermissionsMode and denies WebFetch and WebSearch; its merged sandbox denies
          doc/loom/knowledge.
        - approve-and-reachable-dispute: loom stage dispute-criteria --help and loom stage amend --help list
          reachable; the approve and reachable contracts pass inside the full run.
        - retry-bounds: loom stage review status on a fixture stage prints Review budget:.
        - subagent-handback, subagent-handback-consumers: loom subagents watch on a fixture transcript with a
          SubagentHandback call and no SubagentStop row exits 0; the sweep and liveness contracts pass.
        - signal-defects: a generated knowledge-distill signal has one memory section and no empty-memory
          box; a standard signal's budget copy names the monitor's real escalation figures.
        - foreground-timeout: loom config lists pressure.step_timeout_secs with 1800.
        - brittle-checks: the stub-marker and assertion-scan contracts pass inside the full run.
        - small-live-bugs: bash loom-hooks/tests/worktree-file-guard-skill-files.sh passes; the cache-names
          contracts pass inside the full run.
        - bash-guard-parse-interest: loom hook run worktree-isolation with a payload holding an unterminated
          quote and no needle allows.
        - host-git-routing: the routing contracts and the source-scan guard pass inside the full run.
        - tmux-and-hook-preflight: loom run preflight on a fixture with an unverifiable operator hook warns
          and does not refuse; the tmux and dry-run bind contracts pass.
        - minor-findings-and-check-timing: a fixture review block with one minor finding records a [minor]
          suggestion and no open finding.
        - dead-hooks-removal: loom hooks install into a temp HOME writes no commit-guard.sh or
          learning-validator.sh registration and still registers skill-trigger.sh; loom context is an
          unknown command while loom skill-index still parses; a prompt with no skill match makes
          skill-trigger.sh spawn no ledger lookup; a prompt whose only match is a lone everyday word such as
          "search" qualifies no skill while "structured logging" still names loom-logging-observability.
        A capability the host cannot exercise is proved by its contract test and recorded with loom memory
        note naming the operator step.

        Record discoveries for knowledge-distill, including stale knowledge:
        loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y".

        Use parallel subagents and skills to maximize performance.
      dependencies:
        [
          approve-and-reachable-dispute,
          bash-guard-parse-interest,
          brittle-checks,
          commit-path-and-target-guard,
          credential-guard-reads,
          dead-hooks-removal,
          foreground-timeout,
          host-git-routing,
          minor-findings-and-check-timing,
          outer-wall-closures,
          retry-bounds,
          signal-defects,
          small-live-bugs,
          subagent-handback,
          subagent-handback-consumers,
          tmux-and-hook-preflight,
        ]
      working_dir: "."
      files:
        - "loom/src/**"
        - "loom/tests/**"
        - "loom-hooks/**"
        - "scripts/**"
        - "web/**"
        - "skills/**"
        - "agents/**"
        - "commands/**"
        - "codex/**"
        - "CLAUDE.md.template"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --all -- --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 1200
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-deny-read.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-session-policy.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-terminal-history.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-tokens.sh'''
        - 'bash -c ''mktemp() { if [ "$#" -eq 1 ] && [ "$1" = -d ]; then command mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"; else command mktemp "$@"; fi; }; export -f mktemp; bash loom-hooks/tests/credential-guard-dotdot.sh'''
        - "bash loom-hooks/tests/worktree-file-guard-scratchpad.sh"
        - "bash loom-hooks/tests/worktree-file-guard-skill-files.sh"
        - "bash loom-hooks/tests/skill-trigger-ledger-order.sh"
        - "bash loom-hooks/tests/skill-trigger-forward.sh"
        - "bash loom-hooks/tests/bounded-stdin.sh"
        - "bash loom-hooks/tests/codex-apply-patch.sh"
        - "bash loom-hooks/tests/loom-relay-stop.sh"
        - "bash loom-hooks/tests/post-tool-use-ceiling-warn-once.sh"
        - "bash loom-hooks/tests/post-tool-use-empty-output.sh"
        - "bash loom-hooks/tests/post-tool-use-main-edit-advisory.sh"
        - "bash loom-hooks/tests/post-tool-use-tool-event.sh"
        - "bash loom-hooks/tests/stage-terminal-guard.sh"
        - "bash scripts/check-hook-syntax.sh"
        - command: "cd web && ./node_modules/.bin/tsc -b --noEmit && ./node_modules/.bin/oxlint --deny-warnings && ./node_modules/.bin/oxfmt --check && ./node_modules/.bin/vitest run"
          timeout_secs: 1200
    - id: knowledge-distill
      name: "Knowledge Distillation and the README"
      summary: >-
        Rewrites the knowledge base to what the plan built, records what the plan learned, and applies the
        README sentences every stage handed over.
      stage_type: knowledge-distill
      description: |
        Curate all stage memories into permanent knowledge and apply the README hand-over. Never use Claude
        Code auto-memory. Single agent: spawn no subagents.
        RECORD NO NEW MEMORY ENTRY: a knowledge-distill stage records nothing once distilling begins, and loom
        memory pending --strict must reach zero. A finding of your own goes straight into a knowledge file
        with loom knowledge update or loom knowledge replace-section, never into a new memory.
        START with loom memory pending --group; read the plan's Overview and the Decisions and residuals
        section by line range (doc/plans/PLAN-loom-priority-fixes.md), then the knowledge sections each
        pending entry names.

        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section
        <file> "<Heading>" "<body>", never loom knowledge update; read the line the command prints (a heading
        that does not match appends and says so) and confirm no heading got duplicated. Unapplied corrections
        are lost when the plan completes.

        THEN REWRITE TO THE NEW TRUTH the files each stage made stale (the floor, checked against the tree):
        - credential-guard-reads: concerns/sandbox-and-confinement-gaps.md, architecture/execution-containment.md
          "Sandbox-List vs Permission-Rule Path Syntax".
        - commit-path-and-target-guard, host-git-routing: architecture/target-guard.md,
          architecture/daemon-owned-commits.md, architecture/docs-root.md, concerns/agent-rule-bending-hardening.md,
          entry-points/hooks.md.
        - outer-wall-closures: architecture/execution-containment.md, concerns/sandbox-and-confinement-gaps.md,
          concerns/state-confinement-gaps.md, mistakes/sandbox-and-settings.md (pointer only), patterns.md.
        - approve-and-reachable-dispute, retry-bounds, minor-findings-and-check-timing:
          conventions/dispute-and-adjudication.md, architecture/adjudication-lifecycle.md,
          architecture/verification-v2-gates.md, concerns/unpassable-reachable-entries.md,
          concerns/verification-gate-bugs.md.
        - subagent-handback, subagent-handback-consumers, signal-defects: mistakes/subagent-liveness-and-watch.md
          (pointer only), patterns/subagent-hierarchy.md, entry-points/hooks.md, architecture/signal-generation.md.
        - foreground-timeout: concerns/runtime-and-session-safety.md, conventions/model-and-effort-config.md.
        - brittle-checks: architecture/verification-v2-gates.md, architecture/plan-lifecycle-and-fields.md,
          patterns/stage-lifecycle-and-verification.md, mistakes/contract-autonomy-delivery.md (pointer only).
        - small-live-bugs: architecture/kept-pass-reuse.md, concerns/stage-throughput-followups.md,
          architecture/hook-system.md, architecture/skill-catalog.md.
        - bash-guard-parse-interest: architecture/hook-system.md "Shell Lexer Design Choices",
          concerns/code-quality-and-hook-debt.md "Built-In Guard Gaps".
        - tmux-and-hook-preflight: architecture/terminal-backends.md, architecture/plan-lifecycle-and-fields.md,
          concerns/runtime-and-session-safety.md, concerns/state-confinement-gaps.md, mistakes.md "Check 5 Hook
          Preflight Fixes", mistakes/sandbox-protected-hooks-dir.md, mistakes/tmux-backend.md (pointers only).
        - dead-hooks-removal: architecture/hook-system.md, entry-points/hooks.md,
          entry-points/cli-and-plan-pipeline.md, architecture/skill-catalog.md (the trigger's ledger order only;
          the skills mechanism stays), architecture/codex-plugin.md,
          architecture/contract-phase.md, concerns/code-quality-and-hook-debt.md, conventions/plan-yaml-and-hooks.md,
          patterns/security-sandbox-and-hooks.md.
        Current truth only outside mistakes.md and mistakes/*; history and lessons go to a mistakes topic,
        linked from the current-state entry.

        README HAND-OVER: apply every README sentence the stages left unedited, checked against the merged
        tree (rewrite a sentence to what the code does when it no longer matches). Sources, under
        doc/plans/briefs/loom-priority-fixes/: approve-and-reachable-dispute/text-and-doctrine.md step 3;
        retry-bounds/d1-doctrine-budgets.md steps 1 to 3; signal-defects/w6-doctrine.md;
        subagent-handback-consumers/doctrine-sync.md step 9; foreground-timeout/docs.md (README rows);
        brittle-checks/doctrine-sync.md (README rows); bash-guard-parse-interest/pinned-tests.md (README
        sentence); commit-path-and-target-guard/docs-sync.md (README sentences);
        dead-hooks-removal/stage.md "Doctrine sentences made false" (README rows); outer-wall-closures/doctrine.md (README note);
        credential-guard-reads/stage.md "README sentence"; tmux-and-hook-preflight/dry-run-bind.md (README
        paragraph). credential-guard-reads and outer-wall-closures rewrite one paragraph (the "Note: every
        stage's sandbox grants writes to doc/loom/knowledge/**" note): the result states both facts. Keep the
        wording the acceptance checks.

        TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger through loom knowledge update
        <category>/<slug> with loom knowledge annotate --blurb and a 2-4 line tier-1 summary and link.
        SUGGESTIONS: record every reviewer suggestion integration-verify left pending in concerns or the
        topic it belongs to, then resolve it promoted or merged with --target, or discarded with --reason.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve right after the write that used
        it, and every stale-knowledge memory was applied first; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      dependencies: [integration-verify]
      working_dir: "."
      files:
        - "doc/loom/knowledge/**"
        - "README.md"
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - 'rg -qF "artifacts|reachable]" README.md'
        - 'rg -qF "releases every budget that parked it" README.md'
        - 'rg -qF "six agent-filed disputes across all kinds" README.md'
        - 'rg -qF "**Run limits.**" README.md'
        - "rg -qF 'placeholder body' README.md"
        - "rg -qF 'pressure.step_timeout_secs' README.md"
        - "! rg -q -e 'commit-guard' -e 'learning-validator' -e 'loom context record-edit' -e 'PostToolUse:apply_patch' README.md"
```

<!-- END loom METADATA -->

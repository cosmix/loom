# Priority Fixes Review Suggestions

> Unimplemented reviewer suggestions from the priority-fixes plan, by area

## Disputes, Approval and Run Limits

- An integration-verify stage whose aggregated reachable re-verification failed records one `reachable` outcome bounded by its own list, so the block guard may not refuse a block there (`stage_service/control_block_gaps.rs`; unconfirmed, wiring behaves the same).
- `ApprovalBaseline` always serializes, adding seven zeros to every stage file (`models/stage/dispute_budgets.rs`; `skip_serializing_if`).
- `unevaluated_gaps` embeds `{error:#}`, so an error chain holding `;` splits into extra fragments in `goal_gap_ids` (`verify/goal_backward/gap_labels.rs`).
- `host_verify/churn.rs`: `clear_failed_runs` runs even when `record_rejection` ignored the run; a completion whose checkpoint write fails every time reaches `give_up` uncharged.
- `loop_recovery/park.rs` rechecks only status and session under the write guard, so a cause released during the takedown still parks.
- `wait_report.rs` reports an applied but uncharged check as "counted n of 8", and `last_run_duration` does not separate contract trials from checks.
- `review_churn_watch.rs` keeps a non-exhausted cache entry past carried findings until `next_round` moves.
- `dispute_transport.rs` computes the Unfiled budget line after `append_to_spool`, so a daemon drain in between counts the filing twice.
- `host_verify/apply_retry.rs::MAX_APPLY_ATTEMPTS` (10) shares its name with the adjudication constant (3).
- No test pins that a recorded `minor` finding still refuses an integration-verify full check (`verify_timing.rs`); NBSP-padded `minor` also demotes (`verify/review/report.rs`).

- An escalation latched in `completion_blockers.rs` is not redelivered after `on_completion_blocker` defers on an Active child, while `owned_stage_ids` keeps suppressing `SessionHung` for that stage.

## Signals and Doctrine

- Fresh Knowledge-stage signals carry no `## Stage Memory` (`signals/knowledge.rs`); only recovered ones do, and no test renders that arm (`sections_contract_tests.rs` builds distill and knowledge fixtures from a Standard stage).
- `recovered` is set only by `generate_recovery_signal`, so a daemon respawn without a parsable handoff gets no empty-memory paragraph.
- The template and orchestration-skill size caps are duplicated in `tests_size.rs` and `delegation_doctrine_contract_tests.rs`.
- The subagent budget sentence omits start-age liveness and that transcript growth counts only for a start row with a verified path (`format/helpers.rs`).
- Wording and test-message polish: `skills/loom-code-review/SKILL.md` has an overlong line, `skills/loom-orchestration/SKILL.md` could restate that suggestions never block, and two asserts in `v2_section_tests.rs` lack their `stage_type` message.

## Stub and Assertion Lexer

- No table test proves every language id and test-runner profile resolves through `Syntax::for_id`; a missing row silently drops the stub check and literal awareness (`verify/lexical/syntaxes.rs`).
- `vue` and `svelte` map to markup, so a `// TODO:` in a `<script>` block is not a stub; Dart raw strings are lexed with escapes; two rare Ruby forms (`{sha:` + backtick, `alias old_backtick`) are misread; accepted limits such as `puts ?'` are not listed in the module comment.
- The Elixir placeholder misses `raise RuntimeError, "not implemented"` and the parenthesised form.
- `display_text` and `edits::normalize` re-lex the comment-free fragment instead of reusing the file's spans.

## Subagent Handback and Liveness

- `watch` parses a 512 KiB transcript tail and then the whole file per active worker every 2 s (`wait/stall.rs`, `classify/entry.rs`); the folded `AgentProgress` could decide the handback.
- A background-task `isMeta` notification, or an `Edit` result row, after a handback overturns it (1 of 574 transcripts each), ending the watch with exit 6 past the budget.
- Three transcript tail readers exist (`commands/hook/review_transcript.rs`, `agent_state/transcript_tail.rs`, `fs/safe_read/tail.rs`); `agent_state/handback.rs::handback_report` is test-only and duplicates `HandbackFold::report`.
- The planner bridge shows a handback call row as Running and can mark a handed-back agent Stalled (`plan_session/bridge/background.rs`; no test); the list table labels a handed-back Done `legacy-done`.
- `"no matching lifecycle evidence"` is a string sentinel shared across `subagent_lifecycle/store.rs`, `wait/evidence.rs` and `classify/lifecycle.rs`.
- A stalled-kill hold inherits the re-woken-agent Unknown case: a journal identity whose stop fails revalidation hides a running start (`loop_recovery/child_disposition.rs`).
- A future transcript mtime keeps a worker recent forever; clamp to now (`claude_running.rs`).
- `stage_disposition` is read twice (`recover_hung_forward.rs`); two tests re-implement production helpers or create temp dirs in the crate root (`evidence_sweep_tests.rs`, `claude_running_tests.rs`).

## Review Harvest Sweep

- The sweep fingerprints every handed-back reviewer before the duplicate check, and re-fingerprints one that fails `WorktreeChanged` at every trigger (`review_harvest.rs`, `review_harvest_sweep.rs`).
- A failed `write_round` after `journal_suggestions` journals another copy of the suggestions on each sweep.
- A failed sweep is logged at debug only, naming no agent in the relay reply.
- `complete_relay.rs` sweeps in a confined session that cannot write the store; `relay.rs` sweeps inside the hook's 10 s timeout, where a kill reports "relay failed" for a queued entry.
- A woken reviewer whose old report was never recorded can be recorded with the old report after a second dropped stop; the doc on `wait/evidence.rs` says every bound reviewer although every handed-back reviewer of the session is harvested.

## Guards, Commit Gate and Credential Reads

- `target_guard/evaluate.rs`: the zero-count arm of `chain_gap` cannot happen, and `gap_paths` reads a whole `log -m` range before keeping 20 paths.
- `commit/operator_proof.rs` reports a failed root check as "user.token is not readable", naming the wrong path. A forged git dir with `refs` symlinked into the repository, or a `git` wrapper on `PATH`, still passes the proof.
- `commands/docs/tests.rs` lost two assertions with the deleted `target-guard.refs` rewrite.
- `fs/permissions/constants.rs` has no test that `RETIRED_HOOK_ASSETS` and `LOOM_HOOKS` are disjoint; `hooks/events.rs` keeps an unconstructed Stop payload variant.
- `_worktree_policy.sh` git-token helpers have no caller.

## Skill Trigger and Foreground Bounds

- `skill-trigger.sh`: its header says repo markers are no reason to load although a marker plus a name hit qualifies; greedy key assignment can give one hit where two keys exist; `_keys_of` duplicates `tokenize`'s rules; `loom hook project-types` runs even when no skill can qualify.
- `claude/session.rs`: after terminating an idle session the marker is not re-checked; a doc names the old caller; one stall test is misnamed; the stall message differs from the pressure command's wording.
- `pressure/codex_run.rs` reads the host `~/.loom/config.toml`, so tests depend on it; the idle pause comment (`plan_server/pressure/driver/step/idle.rs`) should say only the Permission arm applies; a `doc/product` bullet cites a moved line.

## Host Git, Sandbox Settings and Misc

- `routing_tests.rs::a_planted_commondir_never_reaches_the_operators_git` returns early on `Err`, so it asserts nothing.
- A sandboxed `discovered(cwd)` call is now pinned and publishing the scratch admin dir back from inside a capsule is unverified; the nested-`.git` refusal also covers test-created repositories.
- `sandbox/config.rs::denies_ancestor_of` does not normalize `//` or `/./`; an authored literal ancestor deny of the knowledge directory stops knowledge stages from writing and drops `Edit(<dir>/**)`; `holds_knowledge_grant` re-derives `knowledge_access`; a test comment in `tests_read_denies.rs` is stale.
- `approved.json` web-tool allows are copied into every capsule unfiltered (`session_settings/contents.rs`).
- `verify/criteria/cache_contract.rs` does not explain its name-budget constants; `worktree-file-guard.sh` walks the canonical path for skill files, and its capability-token match is case-sensitive (unverified on case-insensitive volumes).
- `plan_patch.rs` refuses a cited shell test and some C, C++ and Cypress naming conventions outside a test directory.
- A bare `rg`-style `graph_answer` lookup thread leaks an index copy into `$TMPDIR` (see [Host-Side Git Routing](../architecture/host-git-routing.md)).
- `tmux/spawn_check.rs` calls `evaluate_new_session` through a `super::` re-export; `session_cwd.rs` computes `steps(tokens)` twice; preflight refusal text can name a symlink's outside target; `paths.rs::named_path` doc could say a bare checkout-file word counts as held.

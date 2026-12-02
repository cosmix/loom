# removals / C3c: the BaseConflict session type and the loom/_base branch cluster (codex unit)

Tier: codex gpt-6.2-sol, effort high. Wave 2. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

Run no git, never touch `.loom/`, run no test that needs a git fixture, tmux, network or a confined child. Leave 10% under the size limits. Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Errors in `loom/src/relay/**` come from a wave-mate (see Traps); every other error is yours.

## Goal

`SessionType::BaseConflict` and everything that exists only for it are deleted: the `loom/_base/<id>` branch cleanup, the attribution carve-out for `loom/_base/*`, the base-branch checks of stage cleanup, and the tests of those. Nothing in the tree creates a base-conflict session or a `loom/_base/<id>` branch: `SessionType::BaseConflict` is documented as a "legacy persisted session kind from the removed base-branch merge flow" (`loom/src/models/session/types.rs:15`), `launch/prepare.rs:216` says base-conflict sessions are not spawned by any flow, and `resolve_base_branch` (`loom/src/git/worktree/base.rs`) returns main or a dependency branch only.

## Files owned

Exactly the plan row (42 files):

- delete `loom/src/git/cleanup/base.rs` and `loom/src/orchestrator/merge_lifecycle/containment/base_tests.rs`
- `loom/src/models/session/types.rs`, `loom/src/models/session/tests/identity.rs`, `loom/src/models/stage/{phases,phases_tests,types}.rs`
- `loom/src/orchestrator/merge_attribution.rs`, `loom/src/orchestrator/merge_attribution/tests.rs`
- `loom/src/orchestrator/merge_lifecycle/{containment,orphans}.rs`
- `loom/src/orchestrator/core/inbox_drain/{commit,tests_matrix}.rs`, `loom/src/orchestrator/core/merge_handler/merge_gate.rs`, `loom/src/orchestrator/monitor/never_worked.rs`
- `loom/src/orchestrator/terminal/launch/{prepare,session_settings,wrapper,tests,tests_capsule_contents,tests_capsule_denies,tests_launch,tests_session_settings,tests_wrapper_env}.rs`, `loom/src/orchestrator/terminal/launch/wrapper/tests.rs`
- `loom/src/git/cleanup/{batch,config,mod,removal,tests_tracked_scaffold}.rs`, `loom/src/git/cleanup/removal/tests.rs`, `loom/src/git/mod.rs`
- `loom/src/commands/worktree_cmd.rs`, `loom/src/commands/clean/worktrees.rs`
- `loom/src/commands/hook/idle_stop_tests.rs`, `loom/src/commands/status/web/schema_parity.rs`, `loom/src/commands/verify_timing_tests.rs`, `loom/src/native_worker/ingress_contract_tests.rs`
- `loom/tests/host_verification_contracts.rs`, `loom/tests/integration/{dependency_cleanup,dependency_conflict,dependency_multi}.rs`

Outside the row, one file: `loom/src/orchestrator/session_registry.rs`. The wave-1 session unit finished its own edits there; you change only the `SESSION_KINDS` array (step 3).

## Read only

`loom/src/relay/**` (the wave-mate C3b owns it and removes the `BaseConflict` arms there), `loom/src/models/session/methods.rs` and `loom/src/orchestrator/orphan_candidates.rs` (wave 1 already removed `legacy_tracking_key`, its `BaseConflict` arm and the `base-conflict-` prefix), `loom/src/commands/common/mod.rs` (its `loom/_base` text describes the `_`-prefix rule for special branches, which stays).

## Start from

`SessionType` in `loom/src/models/session/types.rs:10-40`; `attribute_main_repo_merge` in `loom/src/orchestrator/merge_attribution.rs:138`; `cleanup_base_branch`, `cleanup_all_base_branches`, `base_branch_exists` in `loom/src/git/cleanup/base.rs`; `CleanupResult` in `loom/src/git/cleanup/config.rs:50-70`.

## Steps

Most of the 42 files lose one match arm, one list element or one test; the compiler finds them. Do the files with real logic by hand (steps 4 to 8), the rest from the errors after step 1.

1. Delete the variant: `models/session/types.rs` `BaseConflict` with its two doc lines (`:15-17`) and the `Display` arm `base_conflict` (`:36`). Run `cargo check`.
2. Follow the compiler through every `match` and pattern alternative in your files: `models/stage/phases.rs:63` (`Some(SessionType::Merge) | None`), `orchestrator/core/inbox_drain/commit.rs:111` (the `other @ (...)` pattern), `launch/prepare.rs:44` (the `Base conflict: {base}` arm), `:120` (`Merge` only), `:168` (the whole base-conflict signal-prompt arm), and the docs at `:103` and `:216`.
3. `orchestrator/session_registry.rs:55`: `SESSION_KINDS` goes from `[SessionType; 6]` to `[SessionType; 5]` without `SessionType::BaseConflict`.
4. `merge_attribution.rs`: delete the `BaseConflict carve-out` block (comment and code, `:160-181`: the `head_branch.starts_with("loom/_base/")` return and the `head_match_base_conflict` return), step 2 of the doc algorithm (`:142-144`) with the renumbering of the doc steps below it, and the sentence at `:46`. Keep `current_branch` and the `head_branch` binding only if a later statement still uses it; otherwise delete both and the unused import. In `merge_attribution/tests.rs` delete the test `base_conflict_branch_carves_out_attribution` (`:259`).
5. Branch cleanup. Delete `git/cleanup/base.rs`. `git/cleanup/mod.rs`: the `mod base;` line, the re-export at `:44` and the doc line at `:12` (renumber the list). `git/mod.rs:54`: drop `base_branch_exists`, `cleanup_all_base_branches` and `cleanup_base_branch` from the re-export list. `config.rs`: delete the `base_branch_deleted` field and drop it from `any_cleanup_done`. `batch.rs`: the `use super::base::cleanup_base_branch` (`:6`), the call (`:46`), the field in both `CleanupResult` literals (`:57`, `:248`), the `report_cleanup` branch (`:204-206`), the base-branch check of `needs_cleanup` (`:284-286`) and the sentences about `loom/_base/<id>` in its doc (`:262-267`). `removal.rs`: the fields `base_branch_name` and `base_branch_present` of `StageResources` and their two lines in `inspect_resources` (`:104-113`), `|| resources.base_branch_present` in `stage_resources_exist` (`:91`), the `require_ancestor` block for the base branch (`:201-207`), `use super::base::base_branch_exists` (`:3`) and the `loom/_base/<id>` mention at `:80-81`.
6. Callers of the cleanup. `commands/worktree_cmd.rs`: the `if result.base_branch_deleted` print (`:280-282`) and the `loom/_base/<id>` mention in the docs at `:180` and `:189`. `commands/clean/worktrees.rs`: `cleanup_all_base_branches` in the import (`:17`) and the whole `// Clean up base branches as well` match block (`:280-298`). `orchestrator/merge_lifecycle/orphans.rs:269`: the `base_branch_deleted` branch with its `actions.push("base branch")`. `orchestrator/merge_lifecycle/containment.rs`: item 3 of the doc list at `:29` (renumber the items after it) and the `#[cfg(test)] mod base_tests;` lines (`:69-70`).
7. Docs that name the session kind: `launch/session_settings.rs:3`, `launch/wrapper.rs:44` and `:191`, `core/merge_handler/merge_gate.rs:74` and `:84` ("merge/base-conflict resolver" becomes "merge resolver"), `monitor/never_worked.rs:18`, `models/stage/types.rs:244` and `:249` (remove the `"loom/_base/stage-id"` examples; `base_branch` holds `main` or `loom/<dep-id>`).
8. Tests, by name. Delete: `launch/tests.rs` `tracking_and_pid_key_for_base_conflict_session`; `launch/tests_launch.rs` `remote_control_session_name_base_conflict_is_prefixed`; `git/cleanup/tests_tracked_scaffold.rs` `needs_cleanup_sees_a_lone_base_branch` and `stage_resources_exist_is_true_for_a_lone_base_branch`; `git/cleanup/removal/tests.rs` `verified_cleanup_refuses_unmerged_stage_base_branch` and `stage_containment_refuses_a_base_branch_holding_unmerged_commits` (and the then unused `base_branch_exists` import); in `tests/integration/dependency_cleanup.rs` the tests `test_cleanup_all_temp_branches` and `test_cleanup_nonexistent_branch`, the `cleanup_base_branch` import, and the `loom/_base/stage-c` "no temp branch" assertion in `test_multi_dep_all_merged_uses_main` (drop the `branch_exists` import when unused); the same assertion block at `tests/integration/dependency_multi.rs:60-63` (drop the `branch_exists` import when unused). In `tests/integration/dependency_conflict.rs` lines 149 and 151 the branch name `loom/_base/stage-c` is just a manually resolved base: replace it with `integration/resolved-stage-c`.
9. Lists and matrices. Remove `SessionType::BaseConflict` from every array, loop list and tuple row of your files and shrink array length types to match: `orchestrator/core/inbox_drain/tests_matrix.rs:42` (the whole row), `models/stage/phases_tests.rs:134,144`, `models/session/tests/identity.rs:18-19` (the whole assertion), `commands/hook/idle_stop_tests.rs:230`, `commands/status/web/schema_parity.rs` (the match alternative at `:25` and the vec element at `:33`), `commands/verify_timing_tests.rs:245` (the `"base_conflict"` element), `native_worker/ingress_contract_tests.rs:136`, `launch/tests_capsule_contents.rs:19,290` (rename `merge_base_conflict_and_adjudication_get_only_the_heartbeat_and_the_guards` to `merge_and_adjudication_get_only_the_heartbeat_and_the_guards`), `launch/tests_capsule_denies.rs:88-98` (`kinds_with_cwd` returns `[...; 5]`; fix its doc), `launch/tests_session_settings.rs:25` (`ALL_KINDS: [SessionType; 4]`), `launch/tests_wrapper_env.rs:68`, `launch/wrapper/tests.rs:161`, `tests/host_verification_contracts.rs:391` (the loop becomes `[SessionType::Contract]`).

## Traps

- `commands/status/web/schema_parity.rs` includes `web/src/api/schema.ts` and `assert_all_in_schema` only checks that every serialized daemon value appears in the client enum. The client keeps `"baseconflict"` until the web stage drops it, and the test stays green. Edit only the two `BaseConflict` lines of the Rust file; never edit `web/`.
- The core files with real logic are `git/cleanup/base.rs` (delete), `batch.rs`, `removal.rs`, `config.rs`, `merge_lifecycle/containment.rs`, `merge_lifecycle/orphans.rs`, `merge_attribution.rs`, `commands/clean/worktrees.rs`, `commands/worktree_cmd.rs` and `launch/prepare.rs`. Everything else is a mechanical deletion.
- `loom/src/relay/matrix.rs`, `relay/tests_matrix.rs` and `relay/emit/session_type.rs` match `BaseConflict` too. C3b owns them and edits them in the same wave: while you and C3b are both unfinished, `cargo check` reports errors in `loom/src/relay/**`; ignore them and never edit those files.
- Data strings stay: `loom/_base/real-stage` in `fs/tests_stage_loading.rs:87`, `loom/_base/stage-1` in `orchestrator/signals/section_formatters.rs:174-176`, the `loom/_base` example in `commands/common/mod.rs`. `loom/tests/fixtures/signal_replay/knowledge/concerns.md` mentions `BaseConflict` in recorded input data: leave it.
- `cleanup_after_merge` and `cleanup_multiple_stages` stay; only the three base-branch functions go. A cleanup result that did only base-branch work no longer exists, so keep `any_cleanup_done` correct for the remaining two flags.
- Deleting a function can leave an import or helper unused; clippy runs with `-D warnings`.
- A test that must keep its assertions on the remaining kinds keeps them as written; delete a row or list element, never an assertion on a remaining kind.

## Done when

`rg -n --glob '*.rs' 'BaseConflict|base_conflict|base_branch_deleted|cleanup_base_branch|cleanup_all_base_branches|base_branch_exists|base_branch_present' loom/src loom/tests --glob '!loom/src/relay/**'` prints nothing. `rg -n 'loom/_base' loom/src loom/tests` prints only the data strings and docs named in Traps.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib models::stage::phases_tests
cargo test --manifest-path loom/Cargo.toml --lib models::session::
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::schema_parity
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::
```

Files that need a git fixture or tmux (`git/cleanup`, `merge_attribution`, `tests/integration`, `orchestrator/core/inbox_drain`): compile them with the first command and say in the report that you did not run them. In the report also list, as edits in files you do not own: `web/src/api/schema.ts:56`, `web/src/lib/format-activity.test.ts:145` and `web/src/components/stage-sections.tsx:53` name `baseconflict`; `loom-hooks/loom-control-complete.sh:324` and `loom-hooks/tests/loom-control-complete.sh:101` name `base-conflict`; and these knowledge and README passages now describe removed code: `README.md` lines 1181, 1275 and 1341, `doc/loom/knowledge/patterns/merge-and-recovery.md` (BaseConflict carve-out), `doc/loom/knowledge/concerns/merge-and-recovery-edge-cases.md` (the `loom/_base/*` carve-out), `doc/loom/knowledge/conventions/code-style-and-structure.md` (the base branch row), `doc/loom/knowledge/mistakes/merge-cleanup-boundary.md` (history, leave).

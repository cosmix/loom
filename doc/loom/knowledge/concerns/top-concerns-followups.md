# Top Concerns Followups

> Open items from the top-concerns plan

## Recurrences That Need a Check

- **Workers hand back unformatted code** (recurred): give writing units a scoped `rustfmt --check` among their checks, proposed as a plan lint warning for a unit whose checks run tests only.
- **A gate run while a worker builds the same target** (recurred): have the gate refuse or wait while a worker holds the build lock.
- **The build without default features breaks unnoticed** (recurred): a CI job or acceptance criterion running `cargo check --no-default-features`.

## Orchestration Seen in the Delivery

- A fix unit stayed `started` about 30 minutes, past its 1500 s deadline, after its worker recorded `SubagentStop` (the worker had resumed once after its own background task); resuming it to end again drained the queue.
- The verdict wait refused twice with "mismatched Claude evidence: no exact SubagentStart row" after every worker had returned by `SubagentHandback`; one had been resumed with `SendMessage`.

## API Key Sign-In

- The tmux server loom starts holds the sign-in variables while it runs the user's `~/.tmux.conf` and default shell, so processes they start inherit them; untested (`orchestrator/terminal/tmux/mod.rs`).
- A pane runs its wrapper through tmux `default-shell -c`, so `~/.zshenv` or `tmux.conf` can export sign-in variables that shell sees.
- `ANTHROPIC_BASE_URL` is never denied to agent commands although a gateway URL can carry a token (`process/sign_in.rs`); deliberate.
- `plan_session/launch/script.rs`: the planner launch script needs `/dev/fd` process substitution even with no sign-in variable set.
- `wrapper.rs`: `WrapperSpec::sign_in_shell` only re-exposes `script_text::sign_in_shell`.
- A Claude-lane `loom ask` inside a sandboxed session has no key and gives no clear error (`commands/ask/run.rs`); `run_tests.rs` never exercises the lane decision.
- `wrapper/tests.rs` does not remove `LOOM_CLAUDE_API_KEY` from the inherited environment.
- Probed and refuted: a sign-in name not given to the wrapper does not reach `claude` (`tests_exec_env.rs`).

## Confined Bootstrap

- An operator's `apiKeyHelper` that reads its environment gets none of it (`claude.rs`); document it in the README.
- With a moved `CLAUDE_CONFIG_DIR`, capsule control-surface denies name only `~/.claude` except for paths existing at launch, and a `/login` during the session creates an unprotected `.credentials.json` (`prepare/operator/denies.rs`).
- Secret files named by `GOOGLE_APPLICATION_CREDENTIALS`, `AWS_SHARED_CREDENTIALS_FILE`, `AWS_WEB_IDENTITY_TOKEN_FILE`, `AWS_CONFIG_FILE`, `CLAUDE_CODE_CLIENT_KEY` or a moved `CLOUDSDK_CONFIG` get no read deny.
- A credential deny on `HTTPS_PROXY` against the sandbox's own proxy variables is untested on a real sandbox.
- `session_settings/contents.rs` probes the default directory's login for a moved config directory only to discard the result.
- `confine.rs`: the dry-run command sets the directory only through `cd`; it prints the API key with `ANTHROPIC_API_KEY` as the fallback; `remove_if_exists(marker)` before `remove_dir_all` is redundant and can skip the removal.
- `session_denies.rs`: a regular file at `<common>/modules` passes the symlink check and is denied as a directory.
- `loom-hooks/credential-guard.sh` is about 800 lines.
- Tests: `foreground_timeout_contracts.rs` duplicates three helpers of `knowledge_bootstrap_support.rs`, and its `claude-*.done` leftover check can no longer fail.

## Held Merges and Quota

- A stage whose block is `TargetMoved` while the target guard holds the target is not retried, so its block never changes and the ten-minute notice may not see an operator block (`merge_handler/held_notice.rs`, `blocked_retry.rs`).
- A transient `TargetMoved` between two identical operator blocks announces the hold again.
- The notice body is cut at 300 characters and can lose the remedy.
- A hold kept only in daemon memory (merge lock held elsewhere) reads as automatic in status (`status/data/merge_note.rs`).
- No test runs `spawn_merge_resolution_sessions` and asserts `held_merges` gains an entry.
- `signals/generate/context.rs`: a configured plan file that does not exist is dropped with no log line.
- `quota/shared_tests.rs`: the waiter test relies on a 200 ms sleep.

## Returned Planner Input and Swift

- With no holder file, returned text waits for another tab to open although a solo tab has finished opening (`plan_server/chat/returned.rs`); a tab that drops with the frame still queued loses it. The `on_returned` doc still says "open" where the rule is "finished opening".
- `doc/product/feat-planner/section_07.md` speaks of the holder's tabs in the plural; check it against the single-tab recovery rule.
- `swift test -v` per-argument `failed after` lines may count one parameterised test several times; no captured output settles it (`testrun/adapters/swift_test.rs`).

## Owner Disputes

- `OwnerEntries` with `owner_stage` `None` and `more_owners` non-empty, which the wire can carry, drops the filing stage's own indices; admission should refuse it (`models/dispute_criterion.rs`).
- `DisputeKind::owners` repeats `CriterionTarget::owners`.
- `verdict_wait/amended.rs::decode_plan_patch` parses the multi-owner `stages` form a second time beside `verdict_owners::split`.
- `adjudication/prompt/criterion_owners.rs`: the multi-owner `reachable` briefing omits that only disputed entries may change.
- The combined `--criterion` hint can name a finished, unmerged owner, and that filing is refused whole (`verify/completion/aggregated.rs`).
- Docs: `more_owners` is undocumented at `daemon/protocol.rs`, `models/dispute.rs` and `stage_service/types.rs`; `apply.rs::disputed_entry` omits the several-owner wording. `verdict.rs` is at 394 of 400 lines.
- Tests: `types_stage_disputes_tests.rs` skips `more_owners` with `..`; no test retries after the second owner's amendment fails.

## Source Graph and Origin Check

- Glob expansion ignores visibility, so a private item or `use x::*` counts as exposed (`context/resolve/crate_exports.rs`); `globs`/`glob_member` ignore inline-module visibility.
- `reexports()` counts private `use` lines, so a dependency's private import can refuse a name another glob supplies; `declares()` treats a definition anywhere in the file as shadowing a dependency glob; `members()` accepts a method of any impl with the self type's base name.
- A glob in a nested block counts for the whole function; `inherited` follows only `super` globs; library-glob hits ignore `declares`; no test has a local and a library glob visible for one call.
- `through_library` misses a module a local glob brings into scope; a local re-export leading outside the graph falls through to name matching instead of refusing (`bindings.rs`).
- `Walk` keeps no memo and rescans imports on every `expose()`; unmeasured.
- `record.rs::touched_keys` emits no Rust pathset key for an added or removed `Cargo.toml` without bindings; the manifest-name check is repeated in four files.
- `worktree_graph.rs`: a scoped extraction below a manifest never lists it, so crate-name paths stay unresolved there.
- `reachable_origins.rs`: for `from: main` any new literal file of the same extension suppresses the warning, and `adds_namesake` ignores glob entries.
- `skills/loom-plan-writer/references/v2-contracts.md` does not say the origin warning needs `files` on the stage and all its dependencies.

## Hook False Positive on Scripted Edits

The PreToolUse control-command pin (`loom-control-complete/not-pinned`) refuses a heredoc or script command whose text merely mentions the pinned commands, so prose about them cannot be written through such a command.

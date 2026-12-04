# Hosted Foundation Followups

> Hosted mode gaps, unverified paths, perf and proposed gate checks

## Proposed Checks for Repeated Mistakes

- **No-op bun form.** `loom plan verify` should refuse `bun --cwd <path> run ...` (two arguments before
  `run`), which prints usage and exits 0.
- **Web contract run root.** `plan verify` should require `cwd` on a vitest contract whose package has
  no `vitest.config.*`, or the adapter should accept `vite.config.*` as a run-root marker.
- **`after_stage`.** `loom check` should run (or list) a stage's `after_stage` commands, which today
  only completion runs.
- **Frozen function length.** The freeze should apply the repository's size gate to the contract
  files, since a frozen file over the limit blocks every commit.
- **Scaffold wording.** The contract writer's signal says "No scaffold edits" while the first freeze can
  refuse for missing module roots and name their exact contents; the signal should say so.

## Unverified End to End

- No stage session ran the hosted journeys: `/tmp` is read-only there (the save lock directory,
  `fs/locking.rs`) and Chrome cannot create Unix sockets. The CI job "Hosted journeys" is the only
  run; stop, restart, the 25-28 s forced exit, the banner and reconnect rest on it.
- `loom/tests/plan_session_confinement.rs::a_hosted_session_cannot_write_a_document_from_bash` skips
  where `srt` cannot nest, so only CI (`LOOM_TEST_REQUIRE_SANDBOX_FREE=1`) runs it. If its drafts
  control write lands in srt's tmpfs there, drop the host `is_file` assertion and keep the exit code.

## Behaviour Gaps

- A hosted restart keeps returned queued input and delivers it to nobody
  (`chat/returned.rs`); the queue needs a person identity, which the rooms work must add.
- The operator log has no turn started or ended event naming the person and feature, which section 09
  promises (`hosted/oplog.rs`).
- The Fetch card still offers "Always allow" on a hosted planner, where it always fails
  (`web/src/plan/chat/permission-fetch.tsx`); the hosted Never refusal points at Settings
  (`plan_session/web_fetch.rs::TURNED_OFF`).
- With no provider, `Target::Standalone` yields `Owner` before the `GrantRoles` refusal
  (`access/enforce.rs`).
- A chat grant lists features existing when written (`chat/write_grant.rs`).
- A kickoff reservation can outlive a session that failed to launch after the guidance step, for up to
  an hour (`chat/dispatch.rs`); unverified.
- A feature deleted in the worktree but not committed, then recreated by a kickoff, counts as
  restored: no owner grant and the old grants stay (`membership/creation.rs`), following the `HEAD`
  test the plan chose.
- Grant by email, lower to viewer, grant again, claim: the `role_changed` row keeps the email subject
  (`membership/store.rs`).
- Without a pinned public URL every `Host` is accepted, so a DNS-rebinding page can drive an open
  planner on an internal network; the open warning does not mention `--public-url`.
- `read_plan_overview` (`orchestrator/signals/generate/context.rs`) parses `.loom/work/config.toml` with
  `parse::<toml::Value>()`, which reads one value, so it returns `None` and stage signals carry no
  plan overview. Parse a `toml::Table`.

## Shutdown

- The `FinishTurns` wait has no deadline and never checks `aborted` (`shutdown/steps.rs`); a hook
  whose abort does nothing keeps the join blocked until the second signal or the hosted deadline.

## Performance

- `records/people.rs::suggest` scans the whole table per call.
- `admit.rs::check_asset` runs the full identity gate, so each asset verifies the JWT and an unknown
  `kid` can block on a key fetch.
- `admit.rs::LastUpsert` holds one mutex across the SQLite upsert and is never pruned.
- `push::to_members` sends per connection, each call rebuilding scope and access: quadratic in
  connections. `hub().broadcast` reaches the same recipients.
- `features.rs` builds an `AccessCheck` per feature, so the grants cache is never reused; `role`
  reads the level before the cache.
- `access/frames.rs::for_person` rebuilds the feature set per recipient though visibility does not
  depend on the person.
- The assertion key source is fetched in `check` and again at launch.

## Smaller Hosted Items

- `lock.rs::Ownership::publish` writes locks one by one; a failure leaves the first published.
- `check` problem lines "plan save lock directory", "user configuration" and "project configuration"
  name neither a flag nor a key, and section 01 does not state that `plan.repository` is user-file only.
- A `HEAD` page request without identity gets the JSON 401.
- Seen text and the review checkpoint are keyed by project only, shared by people in one browser.
- Person menu: `aria-label="Account menu"` replaces the visible name (WCAG 2.5.3);
  `nicknameDialogOpenAtom` is defined in `header/` and consumed in `hosted/`.
- `levelChoices` offers the current level; `HostedPolicy` takes `saving` and `save` only to pass a
  read-only panel; the Settings screen-reader description omits the summary switch.
- The `plan.web_fetch_hosts` write has no test that a symlinked config target is replaced, not written
  through (`user_config/scoped.rs`).

## Hosted Test Weaknesses

- `web/scripts/hosted/harness.mjs` drops every `PATH` directory holding `claude`, which loses `git`
  and `tmux` when `claude` sits in `/usr/bin`.
- The untrusted JWK fixture has its own `kid`, so the journey proves unknown-kid rejection, not a bad
  signature under a trusted kid.
- `ws/dispatch.rs` has a `SetName` test duplicating `tests/hosted_gate.rs`.
- `operation/contract_tests.rs` allows 100 ms for "ran at once", wide enough for a defer-to-end
  implementation (`shutdown_tests.rs` rejects it).
- `viewer-reads-every-feature` (`tests/hosted_access_contracts.rs`) checks only 2xx for most routes.
- The records symlink test never reaches `SQLITE_OPEN_NOFOLLOW`, which sits behind an `lstat`.

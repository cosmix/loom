# Planner Solo Chats

> Solo multi-chat: pins on teardown, shared atoms, split ownership, web tests

## A Session Torn Down Mid-Turn Left Its Pins Open

**What happened:** `Bridge::conclude` dropped a session without ending the pins of its open turn, so the text store kept the turn open, skipped marking shared files, and Restore of an overlapping turn could overwrite its write.
**Why:** turn end was wired only through Stop and idle, not through teardown or process death.
**Prevention:** every path that removes or retires a session ends what the session opened (pins, turn slots); test two overlapping turns with one session torn down mid-turn.
**Fix:** `bridge/concluding.rs` takes the open turn id and ends its pins after the lock.

## "Not Yet Ended" Was Read as "Still Ending"

**What happened:** the early-Restore guard was first modelled in the text store as "refuse while an overlapping turn is unended".
**Why:** a session that dies mid-turn never ends its pins, so that guard blocks Restore for good. `SessionState::Ending` also hides a turn still running underneath.
**Prevention:** gate on evidence that an end is queued (`Bridge::turn_ending`) or that a turn is open (`chat_turn_open`), counted under the lock that publishes Idle; never on session state names or the absence of an end.
**Fix:** `bridge/turns.rs`, `review/turn_routes.rs`.

## A Shared Atom Was Narrowed for One Reader

**What happened:** `elsewhereSessionAtom` was narrowed to authoring sessions to match the server's one-session rule, which removed the "A session in X needs you" link a pressure run elsewhere must keep.
**Why:** one reader's rule was applied to an atom several readers share.
**Prevention:** list every reader of an atom or selector before narrowing it.
**Fix:** reverted.

## A Parallel Split Left a Caller of a Deleted Function Unowned

**What happened:** a wave deleted `SessionAccess::running` while `uploads/mod.rs`, which calls it, was in no worker's file table, so the lib build broke.
**Why:** the ownership table was written from the files the change was about, not from the callers of what it removes.
**Prevention:** before splitting a deletion, run `loom map --impact` on each removed name and give every caller an owner.
**Fix:** `SessionAccess::sole_addressable`.

## A Comment Finding Fixed Only Where It Was Cited

**What happened:** a fix round reworded the three cited comments; the same stale claim sat in six more places and cost another review round.
**Why:** the brief listed locations instead of the claim.
**Prevention:** brief a comment or wording finding with an `rg` sweep for the claim.
**Fix:** the second round swept all nine.

## A Rerun on a Changed Tree Cancelled the Running Check

**What happened:** re-running `loom check integration-verify` to wait on it, after a worker edited a spec file, filed a new request and the host cancelled the running check, losing about 25 minutes.
**Why:** a wait rerun on a changed tree is a new request.
**Prevention:** while any worker edits a tracked file, read `.loom/work/verification/<stage>/current.json` to wait; never rerun the command.
**Fix:** a proposal is in [follow-ups](../concerns/planner-rooms-and-reviews-followups.md#solo-multiple-chats-reviewer-suggestions).

## Web Testing in a Stage Sandbox

**What happened:** browser tests, journeys and probes failed for sandbox reasons that looked like code failures.
**Why:** the sandbox refuses Unix sockets and fixed `/tmp` locks, and its XDG cache holds no browser.
**Prevention:**

- `bun run test:browser` needs `CHROME_PATH` set to a `chrome-headless-shell` under `~/.cache/ms-playwright`; system Chrome fails on `socket()`.
- A playwright script wanting a newer headless shell runs with `PLAYWRIGHT_BROWSERS_PATH` holding a symlink under that name to an installed one.
- `plan-journeys.sh` saves and tmux journeys, and `hosted-journeys` rooms and restart, are refused (`/tmp/loom-plan-locks-<uid>` read-only); leave them to the operator.
- Web probes outside the worktree need a scratch `vitest.config.mts` (alias `@` to `web/src`, `setupFiles`, linked `node_modules`); vitest hides passing tests' console without `--silent=false`.
- Run `markdownlint-cli2` on `web/src/plan/ui/DESIGN.md` from the repository root; from `web/` it misses the root config.
- Parallel private `CARGO_TARGET_DIR`s under `$LOOM_SCRATCH_DIR` fill its tmpfs (one lib-test target reaches 9 GB); put them under `$TMPDIR`.

**Fix:** none in the tree.

## Web Fixtures That Break Tests Quietly

**What happened:** shared fixtures changed shape under tests that leaned on position or on hidden behaviour.
**Why:** fixtures carry more than the test names.
**Prevention:**

- Pick a fixture frame by its tag, never by index (`replay.test.tsx`).
- A delta frame played onto an empty store draws nothing; seed a `session_snapshot` first (`session-frames-kit.ts`). A `.ts` helper uses no `<T>()` arrow, which `editor/load.test.ts` parses as JSX.
- `chat-snapshot.json` turn `t1` holds a `closing` user item, so the transcript draws a closing card and its text never renders; filter it where the test needs the text.
- Every solo feature chat is named `loom plan: chat`; pick rows by group or last-reply excerpt.
- A feature chat's closing message consumes one turn of the scripted `fake-claude`; the journey rewrites its script between planner starts.
- `bridge` recovery tests call `hub().open_frames(&conn)`: open hooks do not run on `register()`.

**Fix:** each is applied in the tests named above.

## Write the vision left the kickoff on an endless "Opening the conversation"

**What happened:** after the solo chat panel moved onto the room model, pressing Write the vision on `/new?session=<id>` dropped the page to the draft view's "Opening the conversation" loader for good.

**Why:** confirming the name makes the feature or plan the session's owner (`kickoff_cmd.rs::record_owner`). `screenChatSnapshotAtom` keeps only sessions the current screen owns, and `/new` owns none, so `KickoffRoute` lost its session while the server still reported the draft live. The route tests mounted `KickoffRoute` without `ScreenSync`, so `screenAtom` stayed null and matched every session.

**Prevention:** a route test that depends on which chat the screen shows mounts `ScreenSync` (`mount({ screenSync: true })` in `kickoff-route-kit.tsx`). A server change to a session's owner needs a check of every screen that shows that session.

**Fix:** `ScreenSync` gives `/new?session=<id>` the kickoff session's own feature and plan as its screen (`web/src/plan/chat/screen-sync.tsx`).

# chat-rooms J1: room journeys, the fake claude, load and restart runs

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then the
plan's D4, D6 and "After the run (operator checks)", then plan 1's harness
(`scripts/hosted-journeys.sh`, `web/scripts/hosted/harness.mjs`, one existing
`web/scripts/hosted/journey-*.mjs`) and plan 2's `web/scripts/live-load/` (`client.mjs`, `stats.mjs` `verdict({ samples, threshold_ms })`,
`run.mjs`), and
the `planner-live-load` job in `.github/workflows/nightly.yml`. Every `interface-drift:` memory
wins over these names. Load `loom-e2e-testing`, `loom-performance-testing`, `loom-javascript` and
`loom-ci-cd`.

You own `web/scripts/hosted/journey-rooms.mjs`, `web/scripts/hosted/journey-rooms-prompts.mjs`,
`web/scripts/hosted/fake-claude/**`, `web/scripts/hosted/harness.mjs` (additions only),
`web/scripts/live-load/room-run.mjs`, `web/scripts/live-load/room-run.test.mjs`,
`web/scripts/rooms-restart.mjs` and `.github/workflows/nightly.yml`
(one step).

Scripts never write to a real `~/.loom` or `~/.claude`: every run uses the harness's temporary
home. No process outlives a run: kill the planner and its tmux server in `finally`.

## What to build

Grant roles with `h.grant(feature, personId, role)` and set `superowners` in `config` (for
example `{ superowners: "ada" }`); a person with no grant is a viewer and needs none.

1. **Scripted fake `claude`** (`fake-claude/claude.mjs` plus a tiny shell launcher the harness
   puts first on `PATH`). It reads the loom hook settings passed on its command line, writes
   `SessionStart`, `UserPromptSubmit`, `Stop` and `PermissionRequest` hook events the way the real
   CLI calls the hooks (read `loom/src/plan_session/bridge/fixture_replay.rs` and the recorded
   fixtures it replays for the exact shapes; plan 1's `claude: "fake"` only copies the
   plan-journeys sleeper, so this is new), appends a transcript line per turn, and follows a
   script given by `LOOM_FAKE_CLAUDE_SCRIPT` (per turn: reply text, delay, an optional permission
   request). Extend `harness.mjs` so `startHosted({ claude: "fake", script })` uses it.
2. **`journey-rooms.mjs`**: three people (owner, editor, commenter); two chats in one feature
   running at once; people talk without Claude answering; an addressed message gets one turn with
   its asker shown; a commenter's `@claude` gets the note; with `plan.claude_turns: 1` a second
   chat's message shows "Waiting for Claude" until the first turn ends; Stop by the commenter
   returns each queued text to its author; End chat shows "Ended by".
3. **`journey-rooms-prompts.mjs`**: a prompt shows Allow only to its asker; the asker closes the
   tab; after 30 s the editor sees "has left. You can answer." and allows; the inbox is not
   checked here.
4. **`live-load/room-run.mjs <loom-binary> <out-dir> [--people n] [--seconds s]`**: starts the
   hosted planner with the fake claude, opens `n` participants with plan 2's `client.mjs` as `n`
   people in one room (no browser), each posting at random 2-10 s intervals, and measures per
   message the time from post to its `Message` frame at every other member; writes
   `results.json` and judges with `verdict({ samples, threshold_ms: 400 })`, exiting 1 when it
   does not pass. `live-load/room-run.test.mjs` unit-tests argument parsing and the verdict
   hand-off with fixed numbers (vitest runs it).
5. **`rooms-restart.mjs <loom-binary> <out-dir>`**: a turn running (fake claude with a 60 s delay)
   and one queued message; SIGTERM the planner; restart it; check the turn shows "interrupted by a
   restart", the queued message is still queued, and a new addressed message is answered within
   60 s; exits 1 otherwise.
6. **Nightly.** Add one step to the `planner-live-load` job:
   `bun web/scripts/live-load/room-run.mjs loom/target/debug/loom "$RUNNER_TEMP/room-run" --people
   20 --seconds 120` (wiring check `scripts/live-load/room-run.mjs`), after plan 2's steps, reusing the
   job's build. Upload `results.json` with the job's existing artifact step if it has one.

## Running here

The stage sandbox refuses tmux sockets and loopback binds. Check every script with
`node --check`; then try each run once from the shell and report the exact error if refused, so
the main agent records a `quality-run:` memory.

## Done when

`cd web && node_modules/.bin/vitest run scripts/live-load/room-run.test.mjs` passes, every script passes
`node --check`, `oxlint` and `oxfmt --check` pass for your files, and `actionlint` (if installed)
accepts the workflow.

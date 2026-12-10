# W1: help text, the solo journey, the browser kits and the design record

Where this brief and the plan differ, the plan is right.

Role: `loom-software-engineer`. Read `common.md` in this directory first; its design brief binds
you (load `loom-frontend-design` before any UI code).

## Files you own

```text
web/src/plan/help/**
web/src/plan/ui/DESIGN.md
scripts/plan-journeys.sh
web/scripts/plan-journeys.mjs
web/scripts/plan-journeys-chat.mjs
web/scripts/plan-journeys-kit.mjs
web/scripts/plan-chat-screens.mjs
web/scripts/chat-layout-kit.mjs
web/scripts/chat-layout-test.mjs
```

L1 owns everything else under `web/src/plan/`. You press the labels `common.md` pins; do not
wait for L1's code to start. You read `web/scripts/hosted/**` (the hosted kit) and never edit
it.

## Steps

1. Help. The topic with id `chat` in `web/src/plan/help/topics.ts` and its tips
   (`chat-tips.ts`) and scene (`chat-scene.tsx`) describe one chat that New chat ends. Rewrite
   them for both modes in one text: a feature has several chats, each its own conversation with
   Claude; New chat starts another and leaves the others running; the Chats button lists them;
   an ended chat stays readable; chats come back after `loom plan` restarts. Keep what the topic
   says about attachments, prompts and the keys. The `together` topic keeps the hosted-only
   parts (people, `@name`, `@claude`). The help scenes set `snapshotAtom`, which stays writable.
   Update `chat-scene.test.tsx` and `hosted-help.contracts.test.tsx` only where their text
   changed, and say so in the report.
2. The solo journey `two chats on one feature` (steps 1 to 5 of "Testing in each mode" of the
   plan). `scripts/plan-journeys.sh [--strict] <loom binary> <out dir>` runs it and prints PASS,
   FAIL or PENDING for each journey; `--strict` turns PENDING into a failure. Journeys J1 to J8
   keep their planner and their fake `claude`, which sleeps and never answers (J8 counts those
   sleeps). The new journey gets its own planner, started by the script after J8 on a fresh copy
   of the project, with the hosted kit's scripted responder on `PATH` in place of the sleeping
   fake (`web/scripts/hosted/fake-claude/`, installed the way `web/scripts/hosted/harness.mjs`
   `startHosted` installs it, with a script of distinct replies). The journey runs in two
   phases, since only the shell can stop the planner:
   1. `before`: on the feature, a first message gets the first reply; Chats, New chat and a
      second message get the second reply in the second chat; the first chat is listed and
      takes a follow-up that gets the third reply; the second chat is ended and stays listed
      under Ended, read-only; a second, independent browser context (a new context has its own
      browser id) opens the same launch URL, lists and reads both chats and has a disabled box.
   2. The script stops the planner with SIGTERM, waits for its exit, starts it again on the
      same project and runtime directory and reads the new launch URL.
   3. `after`: both chats are listed; the first opens with its three messages and their replies
      and takes a new message, which gets the fourth reply.

   The driver `web/scripts/plan-journeys.mjs` takes `--journey=two-chats --phase=before|after`
   for these runs and, without them, runs J1 to J7 as today. The steps live in
   `web/scripts/plan-journeys-chat.mjs`, and the driver registers the journey in its step list
   beside J4 and J5 (an acceptance command searches both files for the name; it also checks that
   `scripts/plan-journeys.sh` passes `bash -n` and holds `--phase=after` and `fake-claude`). The
   journey is PENDING, with the reason, where tmux, a loopback port or a browser is missing; a
   PENDING journey is outstanding verification, never a pass. Should the scripted responder not
   drive a solo session, report it: the journey then keeps the observations a silent fake allows
   (two chats listed, neither ended by the other, the second browser read-only) and throws
   `Pending` for the rest, naming what is missing. Follow the kit's existing helpers and its
   PENDING convention. Assert on what the reader sees, never on wire frames.
3. The existing J4 pins the single chat in two places: it expects the page path in `attachments`
   where a room post carries it in `viewed`, and the kit's `chatEnded` reads a top-level
   `session` no frame has any more. Fix both.
4. Kits. `web/scripts/chat-layout-kit.mjs` and `web/scripts/plan-chat-screens.mjs` play a
   `session_snapshot` frame with a `session_id` in place of the `snapshot` frame
   (`rg -n 'frame: "snapshot"' web/scripts` prints nothing afterwards). Add the solo list, the
   solo new chat and a solo chat to the screens `plan-chat-screens.mjs` captures, at the widths
   it already uses, playing room list frames on a feature route.
   `web/scripts/chat-layout-test.mjs` follows the kit (`cd web && bun run test:browser` runs it
   in CI).
5. `web/src/plan/ui/DESIGN.md`: record, in the section that covers the chat panel, that the
   panel is one design for both modes and that `roomAudienceAtom` decides the people surfaces
   and the words; copy the table of words from `common.md`. Three lines describe the room
   composer and guide as hosted-only: rewrite each as how the panel works in both modes. State
   everything as how the panel works.

## Done

- `cd web && node_modules/.bin/vitest run src/plan/help` passes.
- `node --check` passes on each of the six `.mjs` scripts above, and `bash -n
  scripts/plan-journeys.sh` passes.
- `cd web && node_modules/.bin/oxlint --deny-warnings` and `node_modules/.bin/oxfmt --check`
  pass.
- `web/node_modules/.bin/markdownlint-cli2 web/src/plan/ui/DESIGN.md` passes.
- Your report lists the journeys you replaced, the labels the new journey presses, whether the
  scripted responder drove a solo session, and whether you could run it (it needs `tmux`, `claude` and a browser; a stage sandbox usually has none).

# W2: the product spec and the session brief

Where this brief and the plan differ, the plan is right.

Role: `loom-software-engineer`. Read `common.md` in this directory, then the Decisions and the
section "What happens to each solo behaviour" of `doc/plans/PLAN-solo-multi-chat.md`
(`IN_PROGRESS-PLAN-solo-multi-chat.md` once the run has started). Those two parts of the plan are
the content; you write no new decision.

## Files you own

```text
doc/product/feat-planner/index.md
doc/product/feat-planner/section_01.md
doc/product/feat-planner/section_02.md
doc/product/feat-planner/section_07.md
doc/product/feat-planner/section_08.md
doc/product/feat-planner/section_09.md
doc/product/feat-planner/section_10.md
doc/product/feat-planner/section_11.md
doc/product/feat-planner/section_12.md
doc/product/planner-collaboration/section_05.md
loom/src/planning/guidance/text/common_brief.md
```

## Rule for every edit

The spec states how the product works. Rewrite each passage to the new behaviour as if it had
always been so: no "was", "used to", "previously", no dated note, no change log. Keep each
section's voice and its "(My call: ...)" notes; add one where a Decision gives a reason.

The spec also states the settled details of D2, D5, D7, D11, D12, D13 and D14 where a section
covers them:

- D2: a chat belongs to a feature when it starts on the feature's screens; a chat started
  anywhere else (Home, a standalone plan, Files outside a feature, a kickoff, a move into a
  feature) and a pressure run's steps are sessions that are no room, not stored and gone after a
  restart; the panel shows the latest one that belongs to the screen; a `start` that names a
  feature or a feature's plan is refused (`Use the room's composer.`); such a session stays
  readable after its end only in the tabs that were open then. A solo planner runs one such
  session at a time: while one is live, a `start`, a kickoff continue and a kickoff start answer
  `A chat outside a feature is already open. End it first.`, and a feature's chats are not
  blocked by it; hosted has no such limit. New chat on such a session asks, ends the live
  session, then starts.
- D5: one local author; the holder writes in every chat and every other browser reads every chat
  live; the first message of a free planner takes authoring; authoring frees when no session that
  is not a background session is live or after the 10 minute grace period; a live idle session
  holds authoring and a dormant chat holds nothing; a read-only browser may not stop a turn; a
  post names a feature of the project.
- D8: the turn cap is an admission limit (a message is delivered to an idle session only while
  fewer turns than `plan.claude_turns` run, default 4), no bound on the turns observed; a session
  that is no room takes a slot like a chat; summary rebuilds wait for every open authoring turn.
- D9: nothing locks a document between two sessions; each turn's pins record the hash of every
  file that changed while it ran; two turns that overlapped both list a file only one wrote, so
  the file is marked `shared` and Restore refuses it with `Another chat's turn ran while this
  file changed. Restore is not available for it.`; a file no other turn overlapped restores.
- D7: the table of what ends a session and what it does to the chat; the opening of a dormant
  chat's next session carries the earlier messages and says the conversation continues after a
  planner restart or after a pause; queued messages wait for the chat's next post; a stop gives
  every live session its closing write at once inside one bound, and a second Ctrl-C exits at
  once; a recovered room's session is torn down while a session that is no room gets the closing
  write.
- D11: the views, the default view rule, the words, the Chat button's count of decisions
  waiting (the pending prompts of the chat shown plus one for every other chat of the feature
  that needs an answer), one draft per chat (text, mentions and attachments belong to the chat
  they were written in), the open-items pill on every feature, the pressure dialog's line, Send
  to author attaching into the open chat.
- D12: every message and control names its session or its room, a kickoff's confirm included; a session that is no room takes a
  `send` that names it, in both modes; a `send` that names a room's session is refused with
  `Use the room's composer.`.
- D13: a run pauses every open chat, denies their pending and new prompts, and refuses every
  message for Claude with `A pressure run is in progress.` until it ends.
- D14: a queued message is part of the chat and every browser sees it; only the holder withdraws
  it and a returned text goes to the holder's tabs; for a session that is no room the queue text
  stays with the holder's tabs.

## Passages to rewrite

`section_07.md`:

- "Session kinds": the Authoring row ("At most one per project", driven by "The browser holding
  authoring") becomes one session per open chat, any number per project, bounded by
  `plan.claude_turns` running turns (default 4). The paragraph on subscription limits and summary
  sessions stays true: say what the cap bounds.
- "Session kinds", the cap: say what it bounds (D8) and that kinds select the sessions each
  consumer acts on.
- "Interrupt and end": the End list and the grace period follow D7. End chat and Claude's own
  end close the chat. A holder away past the grace period and a pressure run give each live
  authoring session the closing write and leave its chat open; a server stop does the same for
  every live session.
- "Reattaching and resume": a feature's chats are stored and come back after a restart, ended
  ones included; a session that is no room keeps the rule the section states today.
- "Crashes and kills": a recovered room's session is torn down and its chat is dormant, says it
  was interrupted by a restart, and the next message continues it with the earlier messages; a
  recovered session that is no room gets the closing write.
- "What the chat receives", last paragraph: the holder's browser sends the commands in every
  chat; a message names its chat or its session.

`section_08.md`:

- "The model in one paragraph" and "Layout": the panel has four views (the feature's chat list,
  a chat, a new chat, a session that is no room), as planner-collaboration section 05 describes
  them, without people.
- "Composing and sending", "Queued messages", "Interrupt": every message goes to Claude; a
  queued message is part of the chat and every browser sees it; only the holder withdraws or
  stops.
- "Starting a chat", "Ending a chat": New chat never ends another chat; there is no "End the
  current chat first?" question for a feature's chats; an ended chat stays in the list under
  Ended and opens read-only.
- "Drafts": a draft and its attachments belong to one chat; a post takes its own chat's
  attachments and clears only those.
- "Pressure runs": a run pauses every open chat and messages for Claude wait until it ends.
- "Read-only browsers": they read every chat live and see the list.
- "Permission prompts": a prompt is answered in the chat that raised it; a chat that waits shows
  "Needs answer" in the list and counts on the Chat button.
- The paragraph that says the open-items pill row stands `On a hosted feature` above a new chat's
  box: the pill shows on every feature, so the sentence goes (an acceptance command searches
  section 08 for `On a hosted feature` and expects no match).

`section_01.md`, `section_09.md` and `section_10.md`: each cites the single authoring session.
Every hit of `one authoring session` under `doc/product/feat-planner/` is rewritten to one
session per open chat (`index.md` and sections 01, 07, 08, 09 and 11 hold them). After your edits
`rg -n -i 'one authoring session (per project|at a time)' doc/product/feat-planner` prints
nothing.

`section_02.md`: "Several people, one author" (one holder for the whole planner, writing in every
chat) and "Runtime state" (add `solo/records.sqlite`, the chat store of a solo planner; the text
`solo/records.sqlite` must occur in the file).

`section_11.md`, "The dialog": the run pauses the open chats; they are not ended. The dialog says
`Pauses your open chats while it runs; they stay listed.` when a chat of the feature is not
ended.

`section_12.md`, "Browser identity and the authoring holder" and "What a session may write":
several sessions write under the same table; nothing locks a document between them. Each turn's
pins record the hash of every file it changed, Restore is refused while any turn of an `Authoring` or `Pressure` session runs, Save keeps its
opened-hash check and merge view, and the session brief tells the agent to read a document again
before changing it. The hosted write grant stays hosted-only. Say what the `shared` mark does to
Restore (D9); section 08 says it too, where it describes "What a turn changed".

`index.md`: the decision that names one authoring session.

`doc/product/planner-collaboration/section_05.md`: run
`rg -n -i 'solo' doc/product/planner-collaboration` and correct any sentence that says a solo
planner has one chat. "Starting a chat" is stale against `collab/rooms/address.rs`: it says a
first message without `@claude` says nothing to Claude and that only `@claude` starts Claude's
session. Rewrite it to the rule the code has and the plan keeps for hosted: a message reaches
Claude when it says `@claude`, is a slash command, opens an offer, or continues the sender's
conversation with Claude and names nobody; a message that names a person goes to people; a
commenter's `@claude` goes to people with the note. Change nothing else there.

Leave as you find them the three sentences `PLAN-ignored-plan-inputs.md` changes: the sentence
of `common_brief.md` that starts `Later stages read the committed briefs;`, the one of
`section_11.md` that says what `loom run` refuses, and the one of `section_09.md` that says which
briefs a later stage reads.

`loom/src/planning/guidance/text/common_brief.md`: add one sentence where the brief tells the
agent how to edit documents: another chat may change the same documents while this one works, so
read a document again before changing it. Put it outside the paragraphs that
`loom/src/planning/guidance/ending_contract_tests.rs` pins, and keep every sentence the guidance
tests pin (`cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::` and
`--test planning_guidance_contracts`).

## Done

- `rg -n 'At most one per project' doc/product/feat-planner` prints nothing, and so do
  `rg -n -i 'one authoring session (per project|at a time)' doc/product/feat-planner`,
  `rg -n 'On a hosted feature' doc/product/feat-planner/section_08.md` and
  `rg -n 'says nothing to Claude' doc/product/planner-collaboration/section_05.md`.
- `rg -F 'plan.claude_turns' doc/product/feat-planner/section_07.md` and
  `rg -F 'solo/records.sqlite' doc/product/feat-planner/section_02.md` each print a match.
- `web/node_modules/.bin/markdownlint-cli2` passes on every file you changed.
- The two guidance test runs above pass.
- Your report lists each heading you rewrote and any passage of the spec that the Decisions do
  not settle.

# Planner hosted review: shared context

Every worker of every stage reads this file first. It holds the operator's review, the decisions
that settle it, and the exploration findings each decision rests on. Paths are relative to the
repository root. The plan file is `doc/plans/PLAN-planner-hosted-review.md`
(`IN_PROGRESS-PLAN-planner-hosted-review.md` once `loom run` has started).

## The operator's review (2026-12-06)

The planner is used in hosted mode (`loom plan --hosted`), often in the open mode where people pick
a nickname and everyone is an owner.

1. Home prompts to resume an unfinished draft called `planner-collaboration`, although that feature
   exists and is complete.
2. The "Unfinished" section on Home looks bad and sits above the "Start a conversation" pane.
3. The "Start a conversation" pane and the "Standalone plans" section need to look good.
4. In the findings board, the "To verify" lane is unclear: what the findings mean and what you can
   do about them. It reads as broken.
5. Web fetch settings say "Set by your operator"; the operator's `loom config` shows `ask`; there is
   no way to restrict fetches to listed hosts. Confusing for operator and users.
6. Shared pointers work poorly: they stop suddenly, movement is not smooth, the sharing and viewing
   UI is poor, and they seem to fail while someone follows someone else.
7. Person colours are so similar that people cannot be told apart.
8. A shared pointer does not clearly show whose it is.
9. When A follows B and B switches to another feature, A stays behind.
10. It is unclear how to attach a document from the computer in the chat sidebar.
11. It is unclear how to ask someone for a comment or a review in open hosted mode.
12. It is unclear how to chat with another person in open hosted mode.
13. The chat sidebar's input is poor.
14. The inbox empty state is poor and does not say what the inbox is for.
15. Help is outdated and says nothing about hosted mode.
16. The nickname and avatar components and their menus (Go to, Follow) are poor.

## Decisions

The plan's YAML is authoritative where this file and the YAML differ.

- **D1 (issue 1). A kickoff draft whose target is committed has landed.** `Files::landed`
  (`loom/src/plan_server/chat/drafts/store.rs:93`) gains a third rule: a draft that is not `live`
  and whose `target` exists in `HEAD` (the check `membership/creation.rs:280` already runs,
  `git cat-file -e HEAD:./<target>`) has landed, whatever `finished` says. An uncommitted target
  without a finished session stays a draft (half-written work, pinned by
  `loom/src/plan_server/chat/tests_dispatch/drafts.rs`). `drafts::list` already deletes landed
  draft files.
- **D2 (issue 1, data-loss guard).** `drafts/delete.rs::remove_written` refuses when the target
  document is committed at `HEAD`: "Delete for good" never unlinks committed work. The refusal
  text names the path and says it is committed.
- **D3 (issue 2).** Home order becomes: heading, the "Start a conversation" invitation, the
  Unfinished drafts, the feature cards, Standalone plans. The invitation leaves the card grid and
  becomes the page's lead band. Unfinished becomes a quiet, compact list below it. Standalone plans
  keep their disclosure (closed at first, the count in its summary: frozen in
  `web/src/plan/home/features.contracts.test.tsx`).
- **D4 (issue 4).** The findings board explains itself and gets direct actions:
  - The To-verify lane says in plain words that these are findings nobody has checked yet
    (imported run-review notes have no Evidence quote and no Severity), and what each action does.
  - "Verify with Claude" (the existing `review_feature` offer, a review session) is the lane's main
    action, labelled with what it does.
  - Cards can be selected; "Dismiss selected" takes one reason for all of them and sends ONE
    request to a new route `POST /api/findings/status-many`
    `{feature, ids, hash, status}`: 1 to 200 distinct ids, all applied to one ledger read in one
    save; an unknown or duplicate id answers 400 and writes nothing. Access as the single route
    (`Action::TriageFindings`). Sequential single requests cannot work: each write changes the
    ledger hash the next one sends.
  - Every unverified or stale card links to the passage its About nodes name.
  - Imported finding titles are cut at a word boundary with an ellipsis instead of at byte 80
    (`loom/src/planning/findings/import.rs`).
- **D5 (issue 5). A new web fetch mode `only`.** `FetchMode::Only` (serde `only`) in
  `loom/src/plan_session/web_fetch.rs`: a listed host is allowed without a card, every other host is
  refused without a card, and the session grant does not apply. Refusal text:
  `Web fetches are limited to the listed domains, and <host> is not one of them.` `with_host` keeps
  `Only`. `plan.web_fetch_mode` accepts `ask, listed, only, always, never` (`WEB_FETCH_MODES`,
  `loom/src/user_config/keys_hosted.rs:14`); its help text lists the values and says what
  `plan.web_fetch_hosts` does in each. Hosted check (`loom/src/plan_server/hosted/check.rs:137-148`)
  reports an unknown mode as a problem line instead of falling back to `ask`.
- **D6 (issue 5, UI).** Hosted Settings › Web fetches: the heading reads "Chosen by whoever runs this
  planner", shows the mode's title and one-sentence meaning, the host list only when the mode is
  `listed` or `only`, and the exact commands the operator runs to change it
  (`loom config --key plan.web_fetch_mode <value>`, `loom config --key plan.web_fetch_hosts
  "<host>,<host>"`). Solo Settings gains the fifth radio "Only listed domains". In hosted mode the
  fetch card does not offer "Always allow" (today it answers "Set by your operator.").
- **D7 (issues 6, 8). Pointers.** The pointer is the pointer: a selection never replaces its
  position. A pointer that leaves the document hides at once on every viewer. A late arrival on the
  page sees a sharer's last pointer. Sampling runs at 20 Hz, and the receiver moves the pointer at
  constant speed over each sample interval (no ease-out restarted per sample). The name label is
  always visible while the pointer shows, on a chip filled with the person's colour. A person whose
  chat panel is open beside a document still sends and receives pointers on that document. Pointers
  keep working while either side follows someone, and a follow navigation within one document does
  not drop them.
- **D8 (issue 7). Colours.** A new 24-entry palette (index 0 stays Claude's) with hues spread around
  the circle, mid lightness in each theme and enough chroma to read as colour; `assign` takes the
  free colour farthest from everyone present instead of the first one past the minimum, and the
  minimum rises. Any 8 people assigned in sequence are at least 0.25 apart on the server's distance.
  Avatars show the colour as a 2 px ring with a gap, image avatars included.
- **D9 (issue 9). Follow across features.** When a followed person's tab moves to another feature,
  the server sends each follower a new `LivePresenceMessage::FollowMoved { feature, target,
  to_feature }` (`feature` the old one); a follower without `SeePresence` on `to_feature` gets
  `Follow { target: None }` instead. The web navigates the follower to `/f/<to_feature>`, keeps
  `followTargetAtom` through that navigation, and re-issues `follow` once its own `here` lands.
- **D10 (issue 16). People UI.** The nickname dialog, the presence avatars, the person card and
  menus are redesigned. A person's card shows name, colour, where they are, and the actions
  "Go to", "Follow" ("Stop following" while on), and "Mention in chat". The own-avatar menu holds
  "Change nickname" and the two pointer switches with visible on/off state.
- **D11 (issues 10, 13).** The room composer gains file intake: a visible attach button with a menu
  ("Upload from your computer", "Attach a project document"), drag and drop, and paste, using the
  solo upload path (`web/src/plan/attachments/upload.ts`, `POST /api/attachments`). The server's
  room post accepts `{kind: "file", id, name}` attachments (`plan_session::attachments::AttachmentInput`)
  and refuses an upload id that the posting person did not upload (the same `UnknownFile` answer as an
  unknown id, so existence does not leak). The textarea gets a placeholder that says who reads the
  message. The accessible names "Message", "Send" and "to Claude" stay (frozen in
  `web/src/plan/chat/rooms.contracts.test.tsx` and used by hosted journeys).
- **D12 (issue 12).** The chat panel says how to talk to people: chats on a feature are shared with
  everyone on it; a message reaches Claude only with "to Claude" on or `@claude`; `@name` brings a
  person in (it lands in their inbox). The empty chat list says this and offers "Start a chat".
- **D13 (issue 11).** Asking for a review is visible: settleable documents always show a "Request
  review" button (icon and text) in their heading actions to everyone allowed to request one, also
  after reviews exist, and it opens the request picker directly; the request picker lists up to 50
  people with a scrolling list (server cap `collab/reviews/candidates.rs` raised from 10 to 50),
  and its empty state says people appear once they have opened this planner. Comments say in their
  composer that `@name` notifies someone.
- **D14 (issue 14).** The inbox empty state keeps the sentence "Your inbox is empty." (pinned by
  `web/src/plan/inbox/inbox-control.test.tsx:111`) as its heading and adds what arrives there
  (mentions, replies, review requests and answers, Claude prompts waiting for you) and how to get
  people's attention in return.
- **D15 (issue 15).** Help gains a topic "Working together" for hosted planners (nicknames, people
  and colours, pointers, following, shared chats and "to Claude", attachments, comments and
  mentions, review requests, the inbox, history, roles, the operator's web fetch policy), and the
  Chat, Findings and Getting around topics are brought up to date.

## Design direction (every UI worker)

Load `loom-frontend-design` (through the `loom-skills` skill) before writing UI code. Keep the
planner's design language: `web/src/plan/ui/DESIGN.md` (rules), `web/src/plan/ui/design.css`
(space and type scales), theme tokens in `web/src/aurora-ui/shared/styles/tokens*.css` (nine
themes, no colour literals, no gradients), Alegreya Sans for chrome, Commit Mono for paths, sentence
case, lucide-react icons, shadcn/Radix primitives in `web/src/components/ui/`. The reference screen
for composition is the `/new` threshold (`web/src/plan/new/threshold.css`,
`web/src/plan/new/empty-kickoff.tsx`). Verify rendered output at the skill's viewport widths in at
least two themes, one light and one dark. Record every design decision worth keeping with
`loom memory decision`; the help-and-docs stage folds them into `DESIGN.md`. Do not edit
`web/src/plan/ui/DESIGN.md` outside that stage.

## Tests and gates every stage keeps

- Lazy hosted chunks need `findBy` queries in tests.
- `help/topics.ts` parses sample sessions at import: a new required `SessionView` key breaks every
  suite importing the help footer.
- Hosted journeys (`web/scripts/hosted/journey-*.mjs`) cannot start in a stage session; keep their
  selectors working (accessible names above) and update a journey whose text you change.
- A new `ClientMessage` variant needs an arm in `hosted::access::commands::check_command` and in
  `wire/tests_schema.rs`.
- A fixture kept byte-identical in `loom/src/plan_server/wire/fixtures/` and
  `web/src/plan/api/fixtures/` is formatted with `oxfmt` on the web copy, then copied across.
- `loom/maintainability-baseline.txt`: a file or function you shrink lowers its own row in the same
  change; never raise a row. Files stay under 400 lines, functions under 50.
- Never rebuild `web/dist`; integration-verify does.

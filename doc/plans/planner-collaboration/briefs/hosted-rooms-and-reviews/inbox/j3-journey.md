# inbox J3: the inbox journey

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then plan
1's harness (`web/scripts/hosted/harness.mjs` and one existing `journey-*.mjs`) and section 08.
Every `interface-drift:` memory wins. Load `loom-e2e-testing`.

You own `web/scripts/hosted/journey-inbox.mjs` (`export default async function (h)`), using the
fake claude the `chat-rooms` stage added (`startHosted({ claude: "fake", script })`).

## Journey

Set roles with `h.grant(feature, personId, role)` and `config: { superowners: "dana" }`; step 6
lowers Sam through `POST /api/roles/set` as Dana, the route `h.grant` uses, and grants the group
`design` commenter.

Two browsers as Dana (superowner, who acts as owner of every feature) and Priya (editor) in one feature, a
third as Sam (commenter), a fourth as Ravi (no grant, so a viewer; signed in with group
`design`):

1. Sam mentions Priya in a chat message; Priya's Inbox shows "Inbox, 1 unread" within 2 seconds
   (measure and print the time); the tab title starts with `(1) `.
2. Sam mentions Priya three more times in the same chat: still one item, "4 mentions in chat".
3. Dana requests Priya's review: it appears under **Waiting on you**; Priya approves; it shows
   "Answered".
4. Priya addresses Claude; the fake claude asks a permission; Priya closes the chat room: the
   prompt appears in her Waiting on you and the pill says "your turn" (measure: 200 ms target from
   the prompt event); Dana, in the room, answers: Priya's item shows "Answered by Dana".
5. Priya opens an item in one browser; a second Priya browser shows it read.
6. Dana lowers Sam to viewer: Sam's inbox gains one role item ("viewer", by Dana) and keeps
   every earlier item of the feature readable. Dana grants the group `design` commenter: Ravi's
   inbox stays empty. Dana makes Priya an owner at the planner level in the People dialog:
   Priya's inbox gains one level item, which opens the People dialog.
7. Dana changes a document; Priya's "What changed since you last looked" lists it in both of
   Priya's browsers; opening its diff in one clears it in the other.

## Running here

Check with `node --check`; try `scripts/hosted-journeys.sh --only journey-inbox
loom/target/debug/loom <scratch>` once and report the exact error if the sandbox refuses it.

## Done when

`node --check` passes; `oxlint` and `oxfmt --check` pass for the file.

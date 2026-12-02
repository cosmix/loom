# 03 — Presence and live pointers

Settled: 8584bddbf275 stub d3eefceae5c8

Part of the [Planner Collaboration — Product Vision](index.md).

This section defines how people in a hosted feature see each other: who is present and where,
live pointers in reading views, cursors and selections in the editor, identity colours, and
following another person's view. It leans on [section 01](section_01.md#identity) for who a person is
(display name and picture), on [section 02](section_02.md) for membership, on
[section 04](section_04.md) for the shared editor that cursors live in, and on
[section 05](section_05.md) for who is in each chat. Everything here is hosted mode only.

## Solo mode keeps today's presence list

In solo mode presence is exactly what the planner has today
([feat-planner section 02](../feat-planner/section_02.md#several-people-one-author)): a header
list of connected browsers, self-named or "Viewer N", each with the document it reads, and no
follow mode ([feat-planner section 05](../feat-planner/section_05.md#several-viewers)). Nothing
in the rest of this section applies to solo mode.

## Who is present

- A person is **present** in a feature while they have it open in at least one browser tab. Every
  member is shown, whatever their role: viewers appear like everyone else.
- Presence is per person, never per browser. The same person in three tabs or on two machines is
  one avatar. Their location is the tab they used most recently. Identity comes from the sign-in
  provider, so a person is one participant however many tabs they open.
- Presence is per feature. Someone in another feature does not appear, and there is no
  planner-wide "who is online" list.
- A person whose tabs have all been closed or lost their connection stays shown as present for
  30 seconds, so a reload or a short network drop does not make them leave and rejoin.
- A present person with no input for 5 minutes, or whose every tab is hidden, shows as **away**:
  their avatar dims and its tooltip says "away since 14:02". Any input brings them back.
- Claude appears as a participant of its own while a chat turn runs: the Claude logo as its
  avatar, named "Claude", in Claude's orange, and as its location the document the turn is editing or, before it edits, the chat that
  started the turn. It leaves presence when the turn ends. People need to see where Claude is
  about to change text, which [section 04](section_04.md#claudes-edits) delivers.

## The presence bar

The feature header shows the **presence bar**: an avatar for each present person, in the order
they arrived, the viewer's own avatar first.

- An avatar is the person's picture from the sign-in provider, or their initials when there is
  none, drawn on their identity colour ([section 01](section_01.md#identity)); either way it is
  ringed in that colour. Away people are dimmed.
- Up to 8 avatars show; the rest collapse into "+N", which opens the full list.
- Hovering or focusing an avatar shows the person's name, their role in the feature, their
  location, and whether they are editing. Location names the place in the words the planner
  already uses: "Product overview", "section_04 summary", "section_04.md", "section_04.md
  (editing)", or a chat's name ("Chat: Draft section 06").
- Clicking an avatar offers **Go to** (open the same place once) and **Follow** (below).
- The navigation tree shows small avatars beside each document someone present is on, at most 3
  with "+N". The chat list's "who is in each chat" belongs to
  [section 05](section_05.md).
- A person joining, leaving or moving shows in the presence bar within 1 second.

## Identity colours

- Each member of a feature has an **identity colour** used for their avatar ring, pointer, cursor,
  selection tint and follow frame.
- The colour comes from who the person is, so the same person gets the same colour on every
  visit and teammates learn it.
- Two people present at the same time always have clearly different colours, never two that are
  merely similar shades. When a person's own colour would be too close to that of someone already
  present, the later arrival is shown in a clearly different colour for that visit and gets their
  own colour back on a later visit.
- Claude's colour is always Claude's orange. That colour is not reserved: a person may be given it
  too, and Claude's logo avatar and its name label tell them apart.
- The palette has at least 12 colours, each readable against the page in both the light and the
  dark theme, and distinguishable for the common forms of colour blindness.
- Colour is never the only sign of who someone is: every pointer and cursor carries a name label
  when it moves, and the presence bar names people on hover and to screen readers.

## Live pointers in reading views

Reading views are concept mode, a rendered document in file mode, and diffs. In each of them a
present person sees the **pointers** of everyone else viewing the same page.

- A pointer marks the place in the text the other person is pointing at, never a screen position.
  People have different window widths, fonts and zoom, so a pointer over the word "retention" in
  Dana's view sits over "retention" in yours.
- A pointer shows as an arrow in the person's colour with a name label. The label shows while the
  pointer moves and fades after 3 seconds of stillness; the pointer hides after 30 seconds of
  stillness and returns when it moves.
- When the text under someone's pointer is not on your screen (scrolled away, or inside a sentence
  you have folded in concept mode), a small marker at the edge of the reading column shows their
  name and the direction; clicking it scrolls there. In concept mode a pointer on a sentence you
  have folded shows on the nearest open sentence that contains it. Each person still
  opens and folds concept mode on their own
  ([feat-planner section 05](../feat-planner/section_05.md#several-viewers)).
- Text a person selects in a reading view shows to others as a light tint in their colour,
  because people point at passages by selecting them while they talk.
- Pointers move smoothly: while a pointer is moving, others see at least 8 updates a second, and
  the pointer glides between them. The rate is provisional: it is to be tuned by trying it in use.
- A **Show others' pointers** toggle in the presence bar hides everyone else's pointers and
  selections in this browser; presence and the avatars stay. It is remembered per browser.
- A **Share my pointer** toggle in the presence bar hides the person's own pointer and selections
  in reading views from everyone else. They still show as present, with their location, so
  nobody is in a feature unseen; the toggle only lets a person read without being watched. Their
  editor cursor stays shown while they edit, since co-editors need to see where text is changing.
  Followers of someone with sharing off still follow their place and scroll but see no pointer.

## Cursors and selections in the editor

In the shared editor ([section 04](section_04.md)) each person editing or reading the same
document's source sees everyone else's **cursor** and **selection**.

- A cursor is a caret in the person's colour with a name flag; a selection is a tint in their
  colour. The flag shows while the cursor moves or the person types, and fades after 3 seconds.
- Cursors sit at a place in the text, so they move with every edit around them, by anyone,
  including Claude ([section 04](section_04.md#positions-follow-edits)).
- Cursors show in both Live preview and Source, whichever mode each person chose; on a line where
  live preview hides Markdown markers, a cursor next to a hidden marker shows at the nearest drawn
  character.
- A person reading the rendered view of a document others are editing sees their cursors as
  pointers at the same places.
- Claude's edits show as described in [section 04](section_04.md#claudes-edits); Claude has no
  moving caret, because Claude's edits arrive whole and there is nothing to follow between them.

## Following another person

A person can **follow** another person's view, as when a teammate walks the room through a
document. This reverses feat-planner's "no follow mode" for hosted mode.

- **Follow** is chosen from a person's avatar. From then on the follower's view goes where the
  followed person goes: the same feature page, document, mode (concept or file), chat, and scroll
  position, and in concept mode the same opened and folded sentences.
- The follower sees what the followed person points at and, when they edit, their cursor kept in
  view. A follower who may edit is not put into editing mode: they see the editor read-only, with
  the followed person's cursor centred, until they stop following.
- A banner in the follower's colour frame reads "Following Dana" with **Stop**. Following stops
  when the follower presses Stop or Escape, scrolls, clicks into the text, types, or opens another
  place, and when the followed person leaves the feature. Any action of the follower's own means they
  want their view back.
- The followed person sees "2 following" beside their own avatar, with the followers' names on
  hover, so they know they are presenting.
- Following someone who is themselves following leads to the person at the front of the chain.
- Following never shows a follower anything their role hides. Every member may read every
  document and chat of the feature ([section 02](section_02.md)), so in practice the follower
  sees the same places; their own controls stay those of their role.
- Nobody can make others follow them, owners included: following is always the follower's choice,
  since forcing a view on people is intrusive. An owner's "Follow me" request that each person
  accepts or ignores is a possible later step if teams ask for it.

## Quality targets

- A pointer movement, cursor movement or selection reaches the other people on that page within
  200 ms at the 95th percentile, for people on the same continent as the planner (vision, Quality
  requirements).
- Up to 20 people present in one feature, all moving pointers, without missing that target.
- A followed person's change of place or scroll reaches followers within 200 ms at the 95th
  percentile.
- Presence, pointers and cursors are never stored: they exist only while people are present.
  They describe the moment, and a history of where people looked is not a feature anyone asked
  for.

## Accessibility

- The presence bar is a list a screen reader announces with each person's name, role, location
  and away state. Joins and leaves are not announced aloud, to avoid noise.
- Pointers, cursors and selection tints are hidden from screen readers.
- Under reduced motion, pointers jump to their new place instead of gliding, and labels appear and
  disappear without fading.
- Follow, Stop and Go to are reachable from the keyboard through the presence bar.

## Deferred to planning

- The Yjs presence from the vnkt project may be reused, but vnkt's mechanics of combining Yjs with
  a database need discussing before anything is copied from them. (User constraint.)
- Parts of the aurora-ui and vnkt projects may be copied where useful, including live shared
  pointers and presence. (User planning note.)
- A person's identity colour is picked by a hash-based algorithm from the person's unique id, and
  the colours of people present together must keep a significant delta between their HSB values
  so that no two are too similar. (User constraint.)
- Pointer, cursor and selection updates send only the minimum payload required. (User
  constraint.)

## Open questions

None.

## Out of scope for this section

- A person's identity, display name and picture, and how they reach the planner:
  [section 01](section_01.md).
- Membership and roles, including who may edit: [section 02](section_02.md).
- The shared editor, edits, and how Claude's and git's changes arrive:
  [section 04](section_04.md).
- The chat list and who is in each chat: [section 05](section_05.md).
- Comment highlights and threads in the margin: [section 06](section_06.md).
- Notifications, including mentions: [section 08](section_08.md).

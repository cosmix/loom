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
- The stack shows 3 avatars in the header cluster (5 from 1440px of window width) and 8 on the
  narrow header's own row; the rest collapse into "+N", which opens the full list.
- Hovering or focusing an avatar shows the person's name, their role in the feature, their
  location, and whether they are editing. Location names the place by its title, in the words the
  planner already uses: "On Product overview", "Reading Section 04: Example", "Editing Section 04:
  Example", a plan by its title, "Vision", "Metaplan", or a chat's name ("In the chat Draft
  section 06").
- Pressing an avatar opens that person's **card**, a menu with the person's name, colour ring,
  role and where they are, and the actions **Go to** (open the same place once), **Follow**
  (**Stop following** while it is on, below) and **Mention in chat** (starts a message to them in
  the open chat, or in a new one, and puts the cursor in the composer; it is offered to everyone
  who may post there). The card is a menu: arrow keys move between its actions and Escape closes
  it and returns focus to the avatar.
- The viewer's own avatar opens a menu with the viewer's name and colour ring, **Change nickname**
  in an open planner ([section 01](section_01.md#hosting-without-a-sign-in-provider)) or People
  and Sign out otherwise, and the two pointer switches (below), each showing whether it is on or
  off.
- The navigation tree shows small avatars beside each document someone present is on, at most 3
  with "+N" (the ring in the person's colour). The chat list's "who is in each chat" belongs to
  [section 05](section_05.md).
- A person joining, leaving or moving shows in the presence bar within 1 second.

## Identity colours

- Each member of a feature has an **identity colour** used for their avatar ring (a 2px ring with
  a 2px gap around the picture or initials, on every avatar), pointer, cursor, selection tint and
  follow frame.
- The colour comes from who the person is, so the same person gets the same colour on every
  visit and teammates learn it.
- Two people present at the same time always have clearly different colours, never two that are
  merely similar shades. The first person present gets the colour their identity hashes to; each
  later arrival gets the unused colour farthest from everyone already present, so the colours
  spread around the whole palette. Any 8 people who arrive in turn differ by at least 0.25 on the
  planner's colour distance, and no two colours of the palette are closer than 0.13. A person gets
  their own colour back when they are first to arrive.
- Claude's colour is always Claude's orange. That colour is not reserved: a person may be given it
  too, and Claude's logo avatar and its name label tell them apart.
- The palette has 24 colours, Claude's orange and 23 for people, with hues spread around the
  circle and a lightness chosen per theme, each readable against the page in both the light and
  the dark theme. A pointer's name chip is filled with the person's colour and carries the text
  colour paired with it, at least 4.5:1.
- Colour is never the only sign of who someone is: every pointer and cursor carries a name label,
  and the presence bar names people on hover and to screen readers.

## Live pointers in reading views

Reading views are concept mode, a rendered document in file mode, and diffs. In each of them a
present person sees the **pointers** of everyone else viewing the same page.

- A pointer marks the place in the text the other person is pointing at, never a screen position.
  People have different window widths, fonts and zoom, so a pointer over the word "retention" in
  Dana's view sits over "retention" in yours.
- A pointer shows as an arrow in the person's colour with a name label, a chip filled with that
  colour. The label shows whenever the pointer shows; it never fades on its own. The pointer
  hides after 30 seconds of stillness and returns when it moves, and hides at once on every
  viewer when the person's pointer leaves the document or the person moves to another page. A person who opens the page later sees each sharer's last pointer at
  once, without waiting for it to move. A selection never replaces the pointer's position: the
  arrow stays where the mouse is and the selected text is tinted beside it.
- When the text under someone's pointer is not on your screen (scrolled away, or inside a sentence
  you have folded in concept mode), a small marker at the edge of the reading column shows their
  name and the direction; clicking it scrolls there. In concept mode a pointer on a sentence you
  have folded shows on the nearest open sentence that contains it. Each person still
  opens and folds concept mode on their own
  ([feat-planner section 05](../feat-planner/section_05.md#several-viewers)).
- Text a person selects in a reading view shows to others as a light tint in their colour,
  because people point at passages by selecting them while they talk. The tint covers the same
  characters at any width, across sentences, paragraphs and list items, and only text: marks,
  chips and images between the ends stay untinted. In concept mode a selection end inside a
  sentence you have folded starts or stops the tint at that folded sentence, a selection wholly
  inside folded text tints the open sentence that holds it, and the sentences of a summary you
  opened between the ends are not tinted, since the person did not select them. A selection
  that starts or ends over an image or a gap starts or ends at the nearest selected text.
- A selection stays shown for as long as the text stays selected in the person's browser,
  whether or not their mouse is over the document: their pointer leaving the document hides
  the arrow and keeps the tint, and a selection with no arrow shows as the tint alone. It hides
  when the person clears or collapses it, moves to another page or reading mode, turns
  **Share my pointer** off, hides their tab (it shows again when the tab is visible), or leaves.
  A person who opens the page later sees the selections others hold.
- Pointers move smoothly: a moving pointer is sampled 20 times a second, and the other person's
  view moves the arrow at a constant speed across each 50 ms between samples, so a steady
  movement reads as one motion without stops. A person whose chat panel is open beside a
  document still sends and receives pointers on that document. Pointers keep working while
  either person follows someone, and a follow that moves within one document does not drop them.
- A **Show others' pointers** switch in the viewer's own avatar menu hides everyone else's
  pointers and selections in this browser; presence and the avatars stay. It is remembered per
  browser.
- A **Share my pointer** switch in the same menu hides the person's own pointer and selections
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

- **Follow** is chosen from a person's card. From then on the follower's view goes where the
  followed person goes: the same feature page, document, mode (concept or file), chat, and scroll
  position, and in concept mode the same opened and folded sentences.
- The follower sees what the followed person points at and, when they edit, their cursor kept in
  view. A follower who may edit is not put into editing mode: they see the editor read-only, with
  the followed person's cursor centred, until they stop following.
- Windows differ in height and width, so "the same scroll position" means the same text, by this
  rule. The first text in the followed person's view goes to the top of the follower's view,
  under the follower's own toolbars and banner. When everything down to the last text in the
  followed person's view fits in the follower's view, that is all: a taller follower sees the
  same text and more below it, and a quiet line in the followed person's colour marks where
  their view ends. When it does not fit (a shorter window, or a narrower one where the text wraps
  onto more lines), the follower's view moves down only as far as it takes to keep in view the
  line the followed person points at, or else the end of the text they selected, and never past
  the end of their view. With nothing pointed at or selected, the tops stay aligned. The rule
  holds again whenever the follower's window changes size or text loads above, and every move is
  instant, with no animation.
- A banner in the follower's colour frame reads "Following Dana" with **Stop**. Following stops
  when the follower presses Stop or Escape, scrolls, clicks into the text, types, or opens another
  place, and when the followed person leaves the feature altogether (closes the tab or goes to
  the project home). Any action of the follower's own means they want their view back.
- When the followed person moves to another feature, the follower is taken there too: the planner
  opens that feature at the place the followed person is, and the follow continues, with the
  banner still reading "Following Dana". When the follower may not see the feature the person
  moved to, the follow ends instead.
- The followed person sees who follows them beside the avatars of the people present: the
  followers' avatars in their own colours, and on hover each follower by name, so they know they
  are presenting. A person counts once however many tabs follow, in the order they began; a
  follower with no name yet is shown as "Someone".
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
  and away state. Joins and leaves are not announced aloud, to avoid noise. A person's card is a
  menu with the keyboard behaviour above; the own-avatar switches state on or off in words.
- Pointers, cursors and selection tints are hidden from screen readers.
- Under reduced motion, pointers jump to their new place instead of gliding.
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

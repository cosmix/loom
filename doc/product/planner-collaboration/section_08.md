# 08 — Notifications and activity

Settled: 5d59856cf125 stub 210f7a49620f

Part of the [Planner Collaboration — Product Vision](index.md).

This section covers the in-app inbox in hosted mode: what reaches a person's inbox, what each
item shows, how items are read and cleared, and how things waiting on a person show in the
header. It leans on [section 02](section_02.md#role-permissions) for who may see what,
[section 05](section_05.md) for the chat events (mentions and prompts) and
[section 06](section_06.md) for the comment and review events. Notifications exist only inside
the planner: there is no email, chat-app, browser or operating-system notification (vision,
Non-goals). Solo mode has no inbox and keeps today's activity pill unchanged
([feat-planner section 02](../feat-planner/section_02.md#several-people-one-author)).

## The inbox

Each signed-in person has one inbox covering every feature. It opens from an
**Inbox** control in the header, on Home and on every feature page, next to the activity pill.
The control shows the number of unread items; at zero it shows no number. The browser tab's
title starts with the same count in brackets, such as "(3)", while it is above zero, so a person
who keeps the tab in the background sees that something arrived.

The control opens a popover that says under its heading what the inbox is for ("Where people and
Claude ask for your attention"), then scrolls through every kept item, newest first, and filters
by feature and by kind. The filters appear once the inbox holds an item; a filter that matches
nothing reads "No matching items." with **Clear filters**.

An empty inbox says "Your inbox is empty." and then what arrives there, one line each under
"What arrives here", drawn with the same glyph the item uses: mentions, replies, review requests
and answers, prompts waiting for the person's answer in a chat they started, and role changes.
A last line says how to reach someone else in return: write `@name` in a chat or a comment, or
use Request review on a plan or section. There is no separate inbox page: so few events reach the inbox, and read
items leave after 30 days, that the list stays short enough for the popover. Home's feature cards add a "3 for you" line
when the person has unread items in that feature.

## What reaches the inbox

An item reaches a person's inbox for these events:

| Event | Who receives it | Raised by |
| --- | --- | --- |
| A chat message or comment mentions them by name | The person mentioned | [05](section_05.md), [06](section_06.md) |
| A reply in a comment thread they started or replied in, including a decision on their suggested edit | Each such participant | [06](section_06.md) |
| A review request naming them | The named reviewer | [06](section_06.md) |
| An answer (Approve or Request changes) to a review request they made | The owner who requested it | [06](section_06.md) |
| An unrequested answer (Approve or Request changes) on a document of the feature | Every owner of the feature; superowners who are not owners of it receive none, since they would otherwise get items from every feature; on a feature with no owners, every superowner receives it, since someone must hear of it and superowners run such features | [06](section_06.md#approve-and-request-changes) |
| A role granted or changed on a feature, or a change to their superowner or owner level | The person; a grant to a group reaches no one | [02](section_02.md#granting-roles) |
| A permission prompt in a turn they started, while they are not in the chat's room | The turn's starter | [05](section_05.md) |

Rules for those events:

- A person's own actions never reach their own inbox.
- A mention names a person known to the planner, picked from the composer's mention list (which
  offers everyone who has signed in) or typed as `@name` when exactly one person bears that
  display name. A name that matches nobody, or two people when neither was picked, is not turned
  into a mention. `@claude` addresses Claude and reaches no inbox. There are no role
  mentions: `@editors` or `@owners` is plain text and reaches no one, so every mention names one
  person.
- A chat's mentions of a person are one item (below). Opening that chat marks the item read, and a
  mention that arrives while the person has the chat open is read on arrival. The chat button's
  badge ([section 05](section_05.md#mentions-of-you)) counts the same unread mentions of the
  feature's chats, so it, the chat list's marks and the inbox count agree; the server pushes all
  of them from the one inbox summary.
- Mentioning a viewer is allowed, to direct their attention: they receive the item and can read
  the place it points to, though they cannot reply.
- A permission prompt reaches only the starter's inbox, even though, because the starter left the
  room, editors and owners in the room may answer it
  ([section 02](section_02.md#role-permissions)); they see it in the room itself. A starter who is
  in the room sees the prompt there and gets no inbox item.
- Changes to documents, settling and new versions do not reach the inbox; they show in the
  version history ([section 07](section_07.md)) and in
  [What changed since you last looked](#what-changed-since-you-last-looked).
- A person cannot mute a feature, a chat or a thread. So few events reach the inbox, and
  [grouping](#what-an-item-shows) keeps a busy chat to one item, that muting is left out of the
  first release; it can be added if teams ask for it.

## What an item shows

Each item shows the kind of event as a glyph and a word, who caused it (avatar and display name,
or Claude), the feature, the place (document and passage, or chat), an excerpt of at most 200
characters, and when it happened. Excerpts render as text, never as markup. Choosing an item
opens the place itself: the comment thread with its passage in view, the chat scrolled to the
message, the review panel, or the room holding the prompt, and marks the item read.

Several events of one kind in one place, unread, are one item that counts them: "4 mentions in
chat Kickoff" or "3 replies on 'Retention'", showing the latest excerpt, so a busy chat does not
fill the inbox.

## Waiting on you

Review requests addressed to the person and prompts waiting on them are items that need an
answer. They sit in a **Waiting on you** group at the top of the popover, oldest
first, until the person acts or the item stops waiting:

- A review request leaves the group when the person answers it, or when the owner withdraws it;
  it then shows "Answered" or "Withdrawn".
- A prompt leaves the group when someone answers it or the turn ends; it then shows "Answered by
  <name>", "Turn stopped by <name>" or "Turn ended".

A prompt waiting on the person also shows in the header activity pill as "your turn", as it does
today ([feat-planner section 02](../feat-planner/section_02.md#several-people-one-author)). Only
the person it waits on sees it there; today's pill is where a person already looks for their
turn.

## Read, unread and how long items stay

- An item is unread until the person opens it or marks it read. **Mark all read** clears the
  count. A read item can be marked unread again.
- Read items stay listed for 30 days, then leave the inbox; the operator may set another period
  ([section 01](section_01.md#what-an-operator-configures)). Unread items and items waiting on the
  person stay until read or answered. The comment, chat or review they point to is kept for the
  life of the feature regardless ([section 09](section_09.md)). The inbox is a list of pointers,
  and old read pointers are noise.
- Inbox items are kept by the planner, not the browser: the same inbox shows on every machine and
  browser a person signs in from, and items that arrive while a person is away are there when
  they return. Reading an item in one browser marks it read in all of them.

## What changed since you last looked

In hosted mode "What changed since you last looked"
([feat-planner section 10](../feat-planner/section_10.md#what-changed-since-you-last-looked)) is
kept per person by the planner, never per browser. Its baseline for each document is the version
the person last saw ([section 07](section_07.md)), so the same list shows on every machine and
browser they sign in from, and a cleared browser or a new laptop loses nothing. Opening a
document's diff marks that document seen for the person everywhere; **Mark all seen** moves every
document of the feature to its current version. The list covers the features the person
may open, which in hosted mode is every feature. Feat-planner's limits tied to the browser (local storage, port, the checkpoint commit
fallback) do not apply in hosted mode; comparing with a git ref stays as it is. The first time a
person opens a feature, every document in it counts as seen as of that moment, so a first visit
does not flag the feature's whole past as new. Hosted identity
makes the person the natural owner of what they have seen, and teammates switch machines.

Solo mode keeps today's per-browser record.

A feature has no activity feed, meaning no page listing new threads, settles, reviews and
role changes in order. A person catching up uses this list, the version history
([section 07](section_07.md)) and the chats. The question is revisited once the first teams use
the hosted planner.

## Timeliness

An item reaches the recipient's open planner, and its count updates, within 2 seconds of the
event at the 95th percentile. A prompt waiting on a person reaches the activity pill within the
live target of 200 ms (vision, Quality requirements: Live latency). Items get the looser
2 seconds because nothing about them is live editing.

## Accessibility

The Inbox control's count is part of its accessible name ("Inbox, 3 unread"), and a change in the
count is announced politely to screen readers. The popover, its filters included, is fully usable
from the keyboard; every item is a link. Glyphs always come with a word, so no kind is told by colour or
shape alone.

## Open questions

None.

## Out of scope for this section

- Who may mention, comment, chat or review: [section 02](section_02.md#role-permissions).
- How mentions are written in a chat and how prompts and turns work: [section 05](section_05.md).
- How threads, suggested edits and review requests work: [section 06](section_06.md).
- Document change history: [section 07](section_07.md).
- Keeping chats, comments and reviews, as the operator meets it: [section 09](section_09.md).
- Email and every notification outside the planner: excluded by the vision's Non-goals.

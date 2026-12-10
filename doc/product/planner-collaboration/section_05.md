# 05 — Feature chats and Claude

Settled: 5d0eb2e3b93c stub 084145b5e224

Part of the [Planner Collaboration — Product Vision](index.md).

This section covers chats in hosted mode: the feature's chat list, joining a chat as a room,
talking to people and addressing Claude, the queue of messages waiting for Claude, permission
prompts and who answers them, stopping a turn, and how a chat ends. It refines the chats of
feat-planner [section 07](../feat-planner/section_07.md) (session bridge) and
[section 08](../feat-planner/section_08.md) (chat interface), which describe solo mode, where
a feature's chats are rooms of one local author. Everything not stated here works as those
sections describe. It leans on
[section 01](section_01.md) for identity, names and avatars, [section 02](section_02.md#role-permissions) for
what each role may do, [section 03](section_03.md) for presence, [section 04](section_04.md) for
how Claude's edits reach open documents, [section 07](section_07.md) for the versions a turn
creates, [section 08](section_08.md) for the inbox, and [section 09](section_09.md) for restarts
and the Claude account.

## What a chat is in hosted mode

A chat is one Claude session together with its conversation, as today, and it is a room: every
member of the feature can open it, and everyone who has it open sees the same conversation live.
Nobody holds a chat. The authoring holder, its 10-minute grace period, the "Read-only · Dana is
authoring" line and "Send to author" do not exist in hosted mode. A person who wants to suggest
something without addressing Claude says it in the chat or leaves a comment
([section 06](section_06.md)).

Each message shows its author's name, avatar and identity colour ([section 01](section_01.md),
[section 03](section_03.md)). A message addressed to Claude carries a "to Claude" mark. Claude's
replies show as today, under the message that started the turn.

The chat keeps today's rendering, tool activity, attachments, viewed-document context, the
"What a turn changed" footer and the absence of token counts (feat-planner section 08). The turn
footer's changed files link to the turn's version of each document ([section 07](section_07.md));
the edits themselves reach people who have the document open as Claude's live edits
([section 04](section_04.md)).

## The chat list

Each feature has a chat list, opened from the chat panel's head. It shows the feature's live chats
first, then its ended chats, newest first. Each row shows:

- the chat's name (from its offer, as today: `loom plan: section 05`);
- its state in words when the state has something to say (Starting, Working, Needs an answer,
  Wrapping up, Stopped), else the last message's words (an idle chat), or who ended the chat (an ended one under Ended);
- the avatars of the people who have it open now;
- who started it and when, and the time of its last message.

Choosing a row opens that chat in the panel. Ended chats stay in the list, readable, for as long as
the feature exists. The vision keeps chats for the life of the feature, and a record nobody can
find is not kept in any useful sense.

The list updates live: a chat started, ended or joined by someone else shows within the latency
target below. With no chat yet the list is an empty state for everyone on the feature: "No chats
yet", then what chats here are: they are shared with everyone on the feature; `@name` brings a
person in, and the message lands in their inbox; Claude answers the reader's messages, and in talk
between people `@claude` asks it. For an editor or owner it ends in one action, Start a chat, which opens the new chat.
For a commenter or a viewer it ends in "Editors and owners start chats", with what they can do
once one exists: a commenter reads it and joins in, a viewer reads it.

The new chat shows one line in place of the transcript, above the box the first message is written
in: "Your first message starts the chat. Everyone on this feature can read it."

A passage or a file attached from a document while no chat is open waits in a tray under the list:
how many are held, each removable, and how to send them ("Start a new chat to send them."). They
belong to the feature's new chat and go with its first message; an open chat has a draft of its own.

## Joining and leaving a room

Opening a chat joins its room; closing the panel, switching to another chat or leaving the feature
leaves it. A person is in a room while at least one of their browsers has that chat open. A
dropped connection that comes back within 30 seconds does not count as leaving: long enough for a
reload or a network switch, short enough that a prompt does not wait on someone who is gone.

The chat head shows the avatars of the people in the room. While someone in the room types a
message, the others see "Dana is typing" under the transcript, for up to three names, then
"Several people are typing". In a shared room, people otherwise talk over each other and over
queued turns. This reverses feat-planner section 08's "never shows another browser
typing" for hosted mode.

What a person can do in a room follows their role ([section 02](section_02.md#role-permissions)):

| Role             | In a chat                                                                                       |
| ---------------- | ----------------------------------------------------------------------------------------------- |
| Viewer           | Reads the chat live; can stop a turn (below). No composer.                                      |
| Commenter        | As a viewer, plus sends messages to people, with attachments. Cannot address Claude.            |
| Editor           | As a commenter, plus addresses Claude, answers prompts, withdraws its own queued messages, starts and ends chats. |
| Owner            | As an editor.                                                                                   |

`@claude` is not offered in a commenter's mention list. A commenter's message that contains `@claude` is sent to people only, with a note under it:
"Only editors and owners can address Claude." Sending the words as written keeps the person's
message instead of refusing it. Slash commands count as addressing Claude.

## Starting a chat

Editors and owners start chats, from the same offers as today (feat-planner section 08,
"Starting a chat") or by sending a first message when no chat is open in the panel. A commenter
sees the offers without the button, with "Editors and owners start chats", and cannot start a chat.

A message reaches Claude when it says `@claude`, is a slash command, opens an offer, or
continues the sender's conversation with Claude and names nobody. The sender is in conversation
with Claude while nobody else has written in the chat, and right after their own message to
Claude, so an editor's or owner's first message starts Claude's session unless it names a person.
A message that names a person goes to people: the chat exists, the message shows in it for the
people who open it, and Claude stays idle. A commenter's `@claude` goes to people with the note
"Only editors and owners can address Claude." The first message that reaches Claude starts its
session, which reads everything said in the room so far. Accepting an offer starts the chat with
Claude, as the offer's opening addresses it. Discussion that Claude need not see can also go in
comments ([section 06](section_06.md)).

Accepting an offer while another chat is live starts the new chat
alongside it, and several chats can be live in one feature at once. When a live chat was started from
the same offer (the same document's offer), the app asks first: "Dana's chat on section 05 is
live. Join it, or start another?" with **Join** as the primary. Two chats rewriting the same
section at once is rarely intended, but co-editing ([section 04](section_04.md)) makes it safe, so
the app offers rather than refuses.

The person who starts a chat owns its opening turn: its opening message is theirs, and its
permission prompts are theirs (below).

## Talking and addressing Claude

People talk freely in a chat. A message reaches the other people in the room and nothing else
happens. Claude answers a message that reaches it by the rule under
[Starting a chat](#starting-a-chat): it says `@claude` as a whole word, is a slash command, opens an
offer, or continues the sender's conversation with Claude and names nobody. The same rule holds for
the message that starts a chat. A message shows a "to Claude" mark when it addressed Claude.

When Claude takes an addressed message, it reads the room's conversation since its last turn:
every message, from every person, with each author's name, followed by the addressed message
itself. It does not see a message that was withdrawn. The attachments and the viewed-document
context that go with Claude are those of the addressed message's author, as today.

A message that mentions a person by name (`@dana`) puts an item in that person's inbox when they
are a member of the feature ([section 08](section_08.md#what-reaches-the-inbox)). A name typed
after an `@` is a mention when it matches exactly one member of the feature, whether or not it was
picked from the list; a name that matches nobody, or two members with the same display name when
neither was picked, mentions no one. The longest name that matches is the one meant: on an open
planner, where nicknames are unique and a held one is numbered, `@Dana 2` mentions Dana 2 and not
Dana. Mentions of people do not address Claude.

### Mentions of you

The chat button shows a badge with the number of the person's unread mentions in this feature's
chats. In the chat list, the row of a chat that mentioned them names who did ("Dana mentioned
you"). Opening the chat clears the badge and the row's mark, and marks the chat's inbox item read,
so the badge, the row and the inbox count agree. A mention that arrives while the person has the
chat open is read at once.

A mention that arrives while the person's chat panel is open with no chat selected and an empty
composer opens that chat for them. Otherwise a notice reads "<Name> mentioned you in <chat title>"
with **Open**.

### Writing a message

The composer is one bordered box: the text above a row of tools. The text field's placeholder reads
"Message everyone here. @claude asks Claude, @name mentions a person". The tools are **Attach**
and **Send**; Enter sends and Shift+Enter breaks a line. Typing `@` opens a list of people to
mention above the composer; a typed `@name` that matches exactly one member is a mention without
being picked.

**Attach** opens a menu of two choices, each with a note on its limits or why it is off:

- **Upload from your computer** takes PNG, JPEG, GIF, WebP, PDF, text or Markdown files up to
  10 MiB each, for editors and owners. The same files can be dragged onto the composer or pasted
  into it, as in the solo composer.
- **Attach a project document** opens a searchable list of the project's documents by title and
  path.

A message carries at most 10 attachments. A person can attach only files they uploaded themselves:
the planner answers an upload id that belongs to someone else, or to nobody, with the same
refusal, so the answer does not say whether the file exists. Claude sees the attachments of an
addressed message ([above](#talking-and-addressing-claude)), and people in the room see them
under the message.

### Turns and the queue

A turn runs from the delivery of one addressed message to Claude's reply finishing, as today. The
person whose message started it is the turn's **asker**; the room shows "Dana asked" at the head of
the turn. Messages to people are never queued: they appear in the room at once, during a turn as
well as between turns.

An addressed message sent while Claude is starting, working or waiting on a prompt joins the
chat's **queue**. Everyone in the room sees the queue above the composer: each queued message with
its author's avatar, name and first line, in the order they were sent. Claude takes queued
messages one at a time, oldest first, each as its own turn with its own asker. One turn per
message keeps each prompt with the person who asked; merging them would leave a prompt with
several owners.

When the planner already runs as many Claude turns at once as its operator allows
([section 09](section_09.md#claude-sessions)), an addressed message waits in the chat's queue marked
"waiting for Claude to be free", even when its own chat is idle, and a new chat's opening message
waits the same way. An idle chat takes no part of that allowance.

Only the author of a queued message can withdraw it or take it back into their composer to edit,
until its turn begins. A queued message is a person's request; nobody else should remove it. Viewers and commenters see the queue but have no controls on it.

## Permission prompts

A permission prompt belongs to the turn's asker. Everyone in the room sees the prompt card, with
its tool, input and time left before the automatic deny, as today. The asker sees **Allow** and
**Deny**; everyone else sees "Waiting for Dana to decide". After the answer, the collapsed line
names who answered: "Allowed by Dana: Bash", "Denied by Priya: Bash", and the deny note when there
is one.

When the asker is not in the room, the prompt is also an item in their inbox
([section 08](section_08.md)), and anyone in the room who may address Claude can answer it; their
card then reads "Dana has left. You can answer." Commenters and viewers cannot answer,
because allowing a tool is acting through Claude, which their roles do not allow. If the asker
returns before anyone answers, the prompt is theirs again. The automatic deny after one hour
stays.

A `WebFetch` card keeps **Allow this session** for whoever may answer it; the grant covers that
chat's session only. The card has no **Always allow <host>** in hosted mode, because the fetch
policy and its listed hosts are set only by the operator
([section 01](section_01.md#planner-settings)).

## Stopping a turn

Anyone in the room can stop a turn, whatever their role: Stop shows for everyone while Claude
works or waits on a prompt. Stopping is the safe direction, so it needs no confirmation, as today.
The room shows "Stopped by Priya", and any open prompt collapses as denied by the stop.

Stopping a turn returns queued messages to their authors instead of delivering them: each queued
message goes back into its author's composer for that chat, and the room shows "2 queued messages
returned to their authors". An author not in the room finds the text in that chat's composer when
they next open it. On a solo planner the holder gets the whole queue back, because a stop usually
means a redirect; in a hosted room, each person decides about their own message.

## How a chat ends

A chat keeps running when the person who started it leaves, and when everyone leaves. It ends when:

- the agent finishes it after recording its decisions and open questions in the documents, as
  today; or
- an editor or owner ends it with **End chat** in the chat head, after confirming: "End this
  chat? Claude will write its open questions into the documents before it stops." The room shows
  "Ended by Dana".

There is no grace period: closing a tab never ends a chat, because the room shares the chat and
one person leaving should not end it for the others. A chat nobody is in stays live and idle until
the agent finishes it or an editor or owner ends it; an idle chat does not count against the
operator's limit on Claude turns ([section 09](section_09.md#claude-sessions)). Ending runs today's
closing write and Wrapping up state; while it runs, messages to people still reach the room, and
addressed messages are refused with "This chat is ending". An ended chat stays readable in the chat
list.

The conversation survives a planner restart. A turn that was running shows "interrupted by a
restart", and the room can address Claude again, which continues from the chat's record
([section 09](section_09.md#restart-and-recovery)).

## Quality targets

- A message reaches everyone in the room within 400 ms at the 95th percentile, for people on the
  same continent as the planner (vision, Quality requirements: Live latency). This is looser than
  the 200 ms for pointers and edits, to allow for the round trip from sender to planner and on to
  each reader.
- A room holds every person present in the feature, up to the vision's 20, without breaking that
  target.
- No message sent to a room is lost: a message the planner accepted appears for everyone, and a
  message it did not accept stays in the author's composer marked "Not sent" with **Resend**,
  extending today's "Not delivered".
- Chats, their messages, prompts and their answers, and who stopped or ended a chat are kept for
  as long as the feature exists.

## Open questions

None.

## Out of scope for this section

- Who may create features, granting roles and the full table of role powers:
  [section 02](section_02.md).
- Sign-in, display names, avatars, identity colours and planner settings access:
  [section 01](section_01.md) and [section 03](section_03.md).
- Presence outside the chat, pointers and follow mode: [section 03](section_03.md).
- How Claude's edits merge into open documents with people's edits: [section 04](section_04.md#claudes-edits).
- Comments, suggested edits, reviews and settling: [section 06](section_06.md).
- Versions created by a Claude turn and how they name Claude and the asker:
  [section 07](section_07.md).
- The inbox and how mentions and waiting prompts appear in it: [section 08](section_08.md).
- The Claude account, restarts, recovery of live chats, and pressure runs (not run from a hosted
  planner): [section 09](section_09.md).
- Solo-mode chat, which stays as feat-planner sections 07 and 08 describe it.

# Planner Room Panel And Inbox Ui

> Room composer, guide, inbox empty state, review entry in the heading

## Overview

The hosted room panel's composer and guide, the Inbox popover's empty state and the review entry in a document's heading. The room mechanics and wire: [Planner Rooms and Reviews](planner-rooms-and-reviews.md); the panel in the shell: [Planner Web Shell](planner-web-shell.md#chat-home-and-the-chat-panel).

## Room composer

- The tools (Attach, the "to Claude" switch, Send) sit on a row of their own under a two-line text field inside the one bordered box (`chat/room-composer.tsx`, `room.css`), because Attach with its word, the switch and a worded Send measure about 265px and the docked panel's box has 283px at its 21.25rem default. Send is a primary pill with the word alone, so Attach keeps its word at the default width.
- "to Claude" is a native checkbox with `role=switch` drawn as a 28x16 track: off a hollow track edged `--muted-foreground`, on a `--primary` fill edged `--accent-ink` with the thumb at the end (state is position plus fill, never hue; `--accent-ink` gives the on track a 3:1 edge where the amber fill alone is 1.5:1). The frozen room contract accepts a checkbox or switch of that name and no button. The placeholder follows it: "Message everyone on this feature, @name to mention someone" or "Ask Claude, everyone here sees the reply".
- Anything that floats from the composer is a popover surface outside the box: the Attach menu (Radix `DropdownMenu`, role menu, each choice a name over a muted note that states its limit or why it is off), the project document list (`room-attach-document.tsx`, a `Popover` anchored to Attach, search over title and path) and the mention list (`room-mentions.tsx`, `position: fixed`, measured over the box). The box and the composer clip their content, so an absolute list is a sliver. A size container must never wrap the mention list, because a fixed child inside a container is placed against it: the Attach word's container query sits on `.chat-room-tools` and drops Attach to its glyph below 16.75rem of tools row ([the mistake](../mistakes/planner-hosted-review-delivery.md#jsdom-tests-stayed-green-over-clipping-container-positioning-and-a-dropped-css-import)). A disabled choice dims its glyph and name to 50% and keeps its reason at full strength.
- Frozen contract `room_composer_sends_dropped_file` needs the room `post` command to carry files: `schema-rooms.ts` takes `anyAttachmentInputSchema` and the Rust `wire/chat.rs` post type takes the any-attachment input too.

## Guide and list

With no chat open the hosted panel shows `RoomGuide` (`chat/room-guide.tsx`) in the transcript's place, built on the solo greeting's `.chat-empty` anatomy: a title, three points (everyone on the feature reads the chats and commenters and above write in them; the first message starts a chat with Claude for an editor or owner, and in an open chat Claude answers only with "to Claude" on or `@claude`; `@name` lands in a person's inbox) and no pill: the panel head's New chat puts the caret in the box. The Chats disclosure opens by itself when the feature has chats and none is open; `chat-list.tsx` keeps the collapsed empty line to "No chats yet." so the guide's first point is said once (`CHATS_SHARED`, also read by `help/together-help.tsx`). Other hosted journeys and role tests select the head button by the name "New chat".

## Inbox empty state

`inbox/inbox-empty.tsx`: the compact `LoadState` figure and "Your inbox is empty.", a "What arrives here" legend that reuses each item kind's own lucide glyph from `inbox-item.tsx` (mentions, replies, review requests and answers, prompts, role changes), then one hairline-topped line on reaching others (`@name` in a chat or comment; an owner can request a review). A one-line lede under the popover heading says what the inbox is for. Filters hide while the inbox is empty; a filtered-empty list shows "No matching items." (`role=status`) with a secondary "Clear filters". No box sits inside the popover surface. At narrow widths the Inbox control lives inside the More popover, so `InboxControl announce={false}` passes a larger `sideOffset`.

## Review entry in the document heading

Owners always get a "Request review" toolbar button (a `ClipboardCheck` glyph and text) that opens the request picker directly; the status button beside it (`reviews/review-summary.tsx`) reads "Reviews" with no reviewers, for every role, or "N of M approved". It stays for owners so Approve, Request changes and open threads remain reachable when nobody was asked yet; the Reviews dialog keeps its own quiet Request review, and the two are never visible together because the dialog is modal. Picker rows (`reviews/request-picker.tsx`): checkbox, `PersonAvatar`, name and " · role", in a list scrolling at `min(18rem, 40dvh)`; the empty text says people appear once they have opened this planner.

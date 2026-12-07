# Planner Room Panel And Inbox Ui

> Room composer, guide, inbox empty state, review entry in the heading

## Overview

The hosted room panel's composer and guide, the Inbox popover's empty state and the review entry in a document's heading. The room mechanics and wire: [Planner Rooms and Reviews](planner-rooms-and-reviews.md); the panel in the shell: [Planner Web Shell](planner-web-shell.md#chat-home-and-the-chat-panel).

## Room composer

- The tools (Attach, Send) sit on a row of their own under a two-line text field inside the one bordered box (`chat/room-composer.tsx`, `room.css`). Send is a primary pill that says what pressing it does: "Ask Claude" once the draft says `@claude`, "Send" otherwise (`RoomTools`). The composer has no switch: Claude answers only a message that says `@claude` or is a slash command, so the draft's words are the whole address.
- The placeholder is "Message everyone here. @claude asks Claude, @name mentions a person". The foot line under the box is Send's reason while it is blocked, else "Claude will answer in this chat" when the words address Claude, else the keys; a draft with a file adds "Everyone in this chat can open the files you attach" (`RoomFoot`).
- Anything that floats from the composer is a popover surface outside the box: the Attach menu (Radix `DropdownMenu`, role menu, each choice a name over a muted note that states its limit or why it is off), the project document list (`room-attach-document.tsx`, a `Popover` anchored to Attach, search over title and path) and the mention list (`web/src/plan/mentions/mention-list.tsx`, a Radix `Popover` portalled out of the box, shared with the comment composer). The box and the composer clip their content, so an in-box list is a sliver. The Attach word's container query sits on `.chat-room-tools` and drops Attach to its glyph below 16.75rem of tools row ([the mistake](../mistakes/planner-hosted-review-delivery.md#jsdom-tests-stayed-green-over-clipping-container-positioning-and-a-dropped-css-import)). A disabled choice dims its glyph and name to 50% and keeps its reason at full strength.
- Frozen contract `room_composer_sends_dropped_file` needs the room `post` command to carry files: `schema-rooms.ts` takes `anyAttachmentInputSchema` and the Rust `wire/chat.rs` post type takes the any-attachment input too.

## Guide and list

The panel's first line is one bar (`chat/chat-bar.tsx` `ChatBar`) in every view: at its start the Chats button back to the list (wearing the count of mentions waiting in other chats) or, where there is nowhere to go back to, the view's title; at its end New chat for a person who may start one, and the collapse or close control in the corner. The list is a view of the panel (`roomViewAtom`: `list`, `chat`, `new`, `session`; [views](planner-rooms-and-reviews.md#rooms-and-the-room-block)), not a disclosure above the composer, so a list never competes with a composer for height. A request for the box in list view (the `c` key, Mention in chat) switches an editor to the new-chat view.

The `new` view shows `RoomGuide` (`chat/room-guide.tsx`) over the box, built on the solo greeting's `.chat-empty` anatomy, with three points and no heading of its own (the bar says "New chat"): your first message starts the chat and everyone on the feature can read it; Claude answers only messages that say `@claude`; `@name` notifies a person and opens the chat for them. Only a person who may start a chat sees it. The list (`chat-list.tsx`, `room-list.css`) shows "No chats yet" with the way to start one when the feature has none. Other hosted journeys and role tests select the bar's button by the name "New chat". Width, dock and sheet rules: [Planner Web Shell](planner-web-shell.md#chat-home-and-the-chat-panel).

## Inbox empty state

`inbox/inbox-empty.tsx`: the compact `LoadState` figure and "Your inbox is empty.", a "What arrives here" legend that reuses each item kind's own lucide glyph from `inbox-item.tsx` (mentions, replies, review requests and answers, prompts, role changes), then one hairline-topped line on reaching others (`@name` in a chat or comment; an owner can request a review). A one-line lede under the popover heading says what the inbox is for. Filters hide while the inbox is empty; a filtered-empty list shows "No matching items." (`role=status`) with a secondary "Clear filters". No box sits inside the popover surface. At narrow widths the Inbox control lives inside the More popover, so `InboxControl announce={false}` passes a larger `sideOffset`.

## Review entry in the document heading

Owners always get a "Request review" toolbar button (a `ClipboardCheck` glyph and text) that opens the request picker directly; the status button beside it (`reviews/review-summary.tsx`) reads "Reviews" with no reviewers, for every role, or "N of M approved". It stays for owners so Approve, Request changes and open threads remain reachable when nobody was asked yet; the Reviews dialog keeps its own quiet Request review, and the two are never visible together because the dialog is modal. Picker rows (`reviews/request-picker.tsx`): checkbox, `PersonAvatar`, name and " · role", in a list scrolling at `min(18rem, 40dvh)`; the empty text says people appear once they have opened this planner.

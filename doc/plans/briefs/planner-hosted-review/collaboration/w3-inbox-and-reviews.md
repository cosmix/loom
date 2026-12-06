# W3: the inbox's purpose and empty state; asking for reviews and comments

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decisions D13, D14 and "Design
direction"). Load `loom-frontend-design`, `loom-react` and `loom-typescript` through
`Skill(skill="loom-skills", args="loom-frontend-design loom-react loom-typescript")` before
anything else.

You run as opus at effort medium: the operator pinned that tier for the inbox.

## Files you own

- `web/src/plan/inbox/**` except the frozen `inbox.contracts.test.tsx` and the new
  `inbox-empty.contracts.test.tsx`
- `web/src/plan/reviews/**` except the frozen `reviews.contracts.test.tsx` and the new
  `review-entry.contracts.test.tsx`
- `web/src/plan/files/doc-heading-view.tsx` and its test
- `web/src/plan/comments/composer.tsx` and its test
- `web/scripts/hosted/journey-inbox.mjs`, `web/scripts/hosted/journey-reviews.mjs`

## The server interface this stage's codex unit delivers (pinned)

`GET /api/reviews/candidates` returns up to 50 people (was 10).

## What the operator said

- "The inbox empty state is poor. Make it beautiful and useful. It's unclear what its purpose is."
- "It's not clear how you can ask someone for comment/review in the anonymous hosted mode."

## Where things are

- `inbox/inbox-control.tsx`: the "Inbox" button (aria-label "Inbox, N unread").
- `inbox/inbox-popover.tsx`: 28rem popover, heading "Inbox", "Mark all read", `InboxFilters`, and
  the empty state `:175-177` `<p role="status">Your inbox is empty.</p>` (or "No matching items.").
  Item kinds (`inbox-item.tsx:11-25`): mention, reply, review_request, review_answer,
  unrequested_answer, role_change, level_change, prompt. Read items expire after
  `plan.inbox_read_days`; the newest 200 are kept.
- `files/doc-heading-view.tsx:216-236` `CollaborationActions`: `CommentCount` plus `ReviewSummary`
  only for hosted settleable plan and section documents.
- `reviews/review-summary.tsx:20-26`: "Request review" (owner, no reviewers) or "N of M approved".
  `review-panel.tsx:219` → `request-picker.tsx`: "Search reviewers", a checklist capped at 10, note,
  "Send review request"; empty text "No matching people.". Candidate rows read "Name · role".
- `comments/composer.tsx`: comment composer with an `@` mention list.

## Required outcome

1. Inbox empty state (D14): keep "Your inbox is empty." as its heading (pinned by
   `inbox-control.test.tsx:111`); below it, what arrives here (mentions, replies, review requests
   and answers, Claude prompts waiting for you), each with its icon from `inbox-item.tsx`, and one
   line on how to reach someone else (`@name` in a chat or comment, "Request review" on a plan or
   section). A filtered empty list keeps "No matching items." with a "Clear filters" action. A small
   lede under the popover heading says what the inbox is for. Beautiful, quiet, in the design
   language.
2. Review entry (D13): on settleable documents, the heading actions always show a "Request review"
   button (icon plus that visible text; the frozen contracts and `journey-reviews.mjs` use the name)
   to everyone allowed to request one, beside the review status ("N of M approved") when reviews
   exist. Today the button shows only while nobody has been asked; after that it hides inside the
   Reviews dialog. The button opens the request picker directly.
3. Request picker: a scrolling list of up to 50 people, each with avatar, name and role ("Name ·
   role" stays the row's text), and an empty state that says people appear once they have opened
   this planner.
4. Comment composer: a placeholder that says `@name` notifies someone.

## Verify

```bash
cd web && node_modules/.bin/vitest run src/plan/inbox src/plan/reviews src/plan/files src/plan/comments
cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check
```

Render the inbox (empty, filtered empty, a few items) and a section heading with the review entry at
the skill's widths in a light and a dark theme. Record design decisions with `loom memory decision`.
Report what changed and anything left.

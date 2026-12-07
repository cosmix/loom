# Planner Findings Selection And Import

> Bulk dismiss route and board selection, verify button, imported titles

## Overview

Bulk triage on the findings board, the verify button's gate, and how an imported run-review item gets its title. The ledger and board: [Planning Trace](planning-trace.md#findings-ledger) and [Coverage and Findings Pages](planning-trace.md#coverage-and-findings-pages).

## Bulk dismiss

- `POST /api/findings/status-many` (`plan_server/trace/status_many_route.rs`) takes `{feature, ids, hash, status}`, refuses an empty, duplicated or oversized id list (400; the bound is `MAX_STATUS_IDS`, 200), requires the triage permission and the ledger hash guard the single route has, and writes through `update_ledger` like `status`. The web mirror is `BULK_MAX` in `trace/findings-actions.ts`, whose comment points at the server constant.
- Selection (`trace/findings-select.tsx`, `findings-selection.ts`, `findings-select.css`) exists in To verify and Yours to decide only, for a reader who may triage: a checkbox (28px hit area) over each card's top-left corner named `Select F-n: <title>`, a "Select all in lane" row under the lane head, ticked cards with a `--foreground` edge and a 5% wash, and a sticky bar (`role=region`, "Selected findings") with "N selected", "Dismiss N selected" and "Clear selection". Dismiss opens one reason dialog over a snapshot of the ids. The ticked set is read through the lanes drawn now, so a reload prunes findings that moved. Unaddressed ("Could not address") cards stay selectable, because `findings-board.test.tsx` counts four checkboxes in Yours to decide; bulk dismissal therefore can dismiss what a single finding's dialog offers only Reopen for (open item in [follow-ups](../concerns/planner-hosted-review-followups.md#findings-board)).
- The count is announced by one `sr-only` polite region that stays mounted outside the `count > 0` branch, empty until the first tick; a region mounted together with its text is not announced ([the mistake](../mistakes/planner-hosted-review-delivery.md#a-live-region-mounted-with-its-text-was-never-announced-and-one-mounted-outside-its-bar-hid-the-bar)). The bar's own count is plain text. Because the live region is a sibling of the bar, an open dialog's `aria-hidden` pass hides the bar, so a test with the dialog open finds the bar by its label attribute.

## Verify with Claude

`trace/findings-verify.tsx` is the To verify lane's one action: a button through `DisabledReason` that runs the `review_feature` offer (`useOfferGate`) and, while no offer exists, the line `VERIFY_UNAVAILABLE` ("offered once a plan has started running"). It is a local button instead of `OfferButton` because `OfferButton` draws an offer whose handler is not registered (the chat panel registers them) as plain text, which hid the lane's one action. Revisit: give `OfferButton` a label prop and an always-button mode, then delete `findings-verify.tsx`.

## Imported titles

`imported_title` (`planning/findings/import.rs`) cuts a run-review item's title at word boundaries: at most `TITLE_CHARS - 1` characters then an ellipsis, a hard cut when the word prefix is under `MIN_WORD_PREFIX` (8) characters. `entry_text` (`planning/findings.rs`) re-applies `title()` to the heading, so a title that already carries its ellipsis must stay inside the limit or the heading loses it.

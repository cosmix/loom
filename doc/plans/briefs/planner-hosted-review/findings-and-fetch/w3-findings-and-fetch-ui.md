# W3: findings board that explains itself, and an honest web fetch pane

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decisions D4, D5, D6 and "Design
direction"). Load `loom-frontend-design`, `loom-react` and `loom-typescript` through
`Skill(skill="loom-skills", args="loom-frontend-design loom-react loom-typescript")` before
anything else.

## Files you own

- `web/src/plan/trace/findings-*.ts`, `web/src/plan/trace/findings-*.tsx`,
  `web/src/plan/trace/findings-*.css` and their non-contract tests
- `web/src/plan/settings/web-fetch-section.tsx`, `web/src/plan/settings/web-fetch-section.test.tsx`,
  `web/src/plan/settings/allowlist-panel.tsx`, `web/src/plan/settings/web-fetch-policy.ts`,
  `web/src/plan/settings/settings-dialog.tsx`
- `web/src/plan/api/schema-web-fetch.ts`
- `web/src/plan/chat/permission-fetch.tsx`, `web/src/plan/chat/permission-fetch.test.tsx`
- `web/src/plan/run/hosted.contracts.test.tsx` (one expected edit, below)

Do not edit the new contract files `web/src/plan/trace/findings-bulk.contracts.test.tsx` and
`web/src/plan/settings/web-fetch-hosted.contracts.test.tsx`.

## Interfaces the codex units deliver in this stage (pinned)

- `POST /api/findings/status-many` with `{feature, ids, hash, status}`; answers like
  `POST /api/findings/status` (same success and conflict shapes); 400 on unknown or duplicate ids.
- Web fetch mode value `only` in `GET /api/web-fetch`.

## Part A: findings board (issue 4)

The operator could not tell what "To verify" means or what to do. Today
(`findings-cards.tsx:28-57`) the lane note reads "No quote checked yet, or the quoted text has
changed. A review of the feature verifies them." Imported run-review notes always land there: they
have no Evidence quote and no Severity. The only actions are a lane-header "Review the feature"
offer (`findings-page.tsx:100-103`, shown only while the checklist offers `review_feature`) and a
one-at-a-time Dismiss with a typed reason.

Deliver:

1. A short lane explainer in plain words: "Nobody has checked these yet. Most come from the code
   review of a finished run. Claude can check each against the documents (Verify with Claude), or
   you can dismiss the ones that do not matter." Adjust wording to the design voice; keep the
   meaning. Stale cards say their quote no longer matches the document.
2. The lane's main action reads "Verify with Claude" and keeps starting the `review_feature` offer.
   When the offer is not available, say why in one line instead of showing nothing.
3. Selection: a checkbox per card in the To-verify and Yours-to-decide lanes, "Select all in lane",
   and a bar "Dismiss N selected" that opens the dismiss dialog once (one reason, at most 200
   characters as today) and sends ONE `status-many` request with every selected id and the ledger
   hash. Add `setFindingsStatus` beside `setFindingStatus` in `findings-actions.ts`; handle the
   conflict answer as the single action does.
4. Unverified and stale cards link to the passage their About nodes name ("Open the passage") in
   `findings-sheet.tsx` (`:134-146`).
5. Update `findings-board.test.tsx` and `findings-model.test.ts` for the new structure.

## Part B: web fetch pane (issue 5)

`web-fetch-section.tsx` has a hosted branch `HostedPolicy` (`:66-80`, heading "Set by your
operator", hosts always shown read-only) and a solo branch `SoloPolicy` (`:82-95`, four radios, the
host panel only for `listed`).

Deliver:

1. `schema-web-fetch.ts` accepts `only`. `MODES` gains "Only listed domains": "Claude may fetch the
   listed domains and nothing else."
2. Hosted: heading "Chosen by whoever runs this planner"; the mode title and sentence; the host list
   only for `listed` and `only`; then a quiet block "To change this, the operator runs" with the two
   commands, each in Commit Mono with a copy button:
   `loom config --key plan.web_fetch_mode <ask|listed|only|always|never>` and
   `loom config --key plan.web_fetch_hosts "example.com,docs.example.org"`.
3. Solo: the fifth radio; the host panel shows for `listed` and `only`.
4. `settings-dialog.tsx:70-73`: the description says where the setting lives in each mode.
5. `permission-fetch.tsx`: in hosted mode the card does not render "Always allow".
6. Expected test edits: `web/src/plan/run/hosted.contracts.test.tsx:180-205` asserts the old heading
   "Set by your operator" and that hosts show in every mode. Change only those assertions to the new
   heading and to hosts shown for `listed`; keep every other assertion. Record
   `loom memory decision "hosted.contracts.test.tsx web fetch assertions changed: the operator asked for the new copy (issue 5)"`.

## Verify

```bash
cd web && node_modules/.bin/vitest run src/plan/trace src/plan/settings src/plan/chat/permission-fetch.test.tsx src/plan/run
cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check
```

Render the findings page and Settings at the skill's widths in a light and a dark theme
(`scripts/plan-screens.sh`). Record design decisions with `loom memory decision`. Report what
changed and anything left.

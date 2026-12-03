# membership-and-roles / read-paths — every read path filtered by membership

Read `../common.md` first (hosted-core is merged; check the pinned names against the tree and
record drift in loom memory). Section 02 "Who sees which features" is your contract: search,
cross-references, overviews, summaries and diffs never show text from a feature the person does not
belong to, and a link into such a feature shows the same page as a feature that does not exist.

The enforcement worker writes `ctx.access()` in parallel with you; code against this pinned
surface: `ctx.access().visible(&person) -> Visible` (`feature(&str)`, `doc(&Path)`,
`target(&Target)`), `ctx.access().require(&person, &Target, Action, own) -> Result<(),
AccessDenied>`, and `hosted::access::enforce::denied_response(&AccessDenied) -> ApiResponse` (the
fixed 404/403 bodies). In solo mode `req.person` is `None`: skip every filter and every check, so
solo answers stay byte-identical.

## You own

The handlers (not the `RouteSpec` declarations, already set by hosted-core) of every route
declared `RouteAccess::Handler`, plus the list filters:

- `loom/src/plan_server/features.rs` (`/api/features`: visible features only; standalone plans for
  everyone; moves only for visible paths; each feature carries `role`, the person's role, so Home
  marks the card; the open planner marks every card `owner`)
- `loom/src/plan_server/files/tree.rs`, `files/mod.rs` (`/api/tree` keeps visible feature
  directories, standalone plans and project-wide documents), `files/diff.rs` (`/api/diff/turn`:
  refuse when any of the turn's paths is invisible)
- `loom/src/plan_server/search/mod.rs` (drop chunks of invisible documents before ranking, so
  counts and the cap of 50 never reveal them)
- `loom/src/plan_server/concept/routes.rs` (resolve the page key's feature; an invisible feature
  answers exactly what an unknown page answers, 404 `not_found`), and the cross-reference lists
  inside a visible page that point into an invisible feature (`implemented_by`, citations, `rests_on`
  links): drop them (`concept/links.rs`, `concept/body.rs` — only the filtering calls)
- `loom/src/plan_server/review/routes.rs`, `review/turn_routes.rs`, `review/compare.rs` handlers
  for `/api/hashes`, `/api/open-questions`, `/api/implemented-by`, `/api/built`,
  `/api/turn-sections`, `/api/compare`, `/api/at-commit`, `/api/ref` where declared `Handler`, and
  `/api/restore` (`RestoreVersion` on each path's target)
- `loom/src/plan_server/trace/status_route.rs` (`/api/findings/status`, `TriageFindings` on the
  ledger's feature)
- `loom/src/plan_server/summaries/routes.rs` (`/api/summaries/panel` lists only visible documents;
  the rebuild routes require `EditDocuments` on the summary's feature)
- `loom/src/plan_server/guidance/brief_route.rs`, `commands/mod.rs` (`JoinChat` on the session's
  home feature), `loom/src/plan_server/uploads/mod.rs` (`AddressClaude`),
  `loom/src/plan_server/chat/drafts.rs` (kickoff drafts: each person sees and changes only the
  kickoffs they started; record the starter `PersonId` with the draft)
- tests: `loom/src/plan_server/tests/hosted_reads.rs` (new) and its `mod` line

Locate each handler with `loom map --outline` before editing; when a route's handler lives in a
file this list does not name, it is yours too, and you name it in your report.

## Rules

- Filter before counting, ranking, truncating or hashing, so no number reveals a hidden feature.
- Never answer differently for "does not exist" and "exists but you are not a member": same status,
  same body, same headers. A test asserts byte equality of the two responses.
- Copy names out of `ctx.project()` and drop the guard before calling `ctx.access()`, which reads
  the records store (the knowledge records a deadlock risk from nested `ctx.project()` guards).

## Contracts this worker's code must pass

`non-member-reads-nothing` and `missing-and-forbidden-feature-look-alike` (see the plan).

## Report

Each route you changed and how it filters; any route you found that returns feature text and was
not on this list.

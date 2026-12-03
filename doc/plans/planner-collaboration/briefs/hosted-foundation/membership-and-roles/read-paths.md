# membership-and-roles / read-paths — handler checks, roles on features, missing features

Read `../common.md` first (hosted-core is merged; check the pinned names against the tree and
record drift in loom memory). Section 02 "What every person sees" and "Deleting a feature" are your
contract: every signed-in person reads every feature that exists, with the role they hold, and a
feature whose folders are missing answers exactly like a feature that never existed, records
included. Nothing else is hidden from a signed-in person, apart from kickoffs other people
started. Do not add a filter that hides an existing feature from anyone.

The enforce and membership workers write in parallel with you; code against the surfaces pinned
in `common.md` "Levels and roles interfaces": `ctx.access().visible(&person) -> Visible`
(`feature(&str)`, `doc(&Path)`, `target(&Target)`: every existing feature, standalone plan and
project-wide document), `ctx.access().require(..)`, `ctx.access().require_for_id(..)`,
`hosted::access::enforce::denied_response(&AccessDenied)` (the fixed 404/403 bodies) and
`membership::feature_flags`. From `enforce.md`: `chat::session_access(ctx, Some(session))` (a
chat session's feature, plan and starter) and `hosted::access::frames::filter_for(ctx, &Visible,
person, msg)`. In solo mode `req.person` is `None`: skip every check, so solo answers stay
byte-identical.

## You own

The handlers (the `RouteSpec` declarations are hosted-core's) of the routes declared
`RouteAccess::Handler` outside the role and level routes:

- `loom/src/plan_server/features.rs` (`/api/features`, below)
- `loom/src/plan_server/review/routes.rs`, `review/turn_routes.rs`, `review/compare.rs`: the
  `Handler` routes `/api/hashes`, `/api/open-questions`, `/api/implemented-by`, `/api/compare`
  (takes `commit`) and `/api/ref` (takes `name`; answers a commit and carries no feature text)
  drop the paths of a missing feature (`Visible::doc`), since git history still holds them;
  `/api/turn-sections` (the turn's paths decide: a session or turn of a missing feature, or a
  kickoff another person started, answers exactly as an unknown session); `/api/restore`
  (`RestoreVersion` on each path's target). The gate checks the rest: `/api/built` is
  `Feature { ReadDocuments, DocQuery("section") }`, and `/api/at-commit` takes a
  repository-relative `path` and is declared `Feature { ReadHistory, RepoDocQuery("path") }`, so a
  missing feature's path answers `NotFound` there.
- `loom/src/plan_server/trace/mod.rs`, `trace/status_route.rs` (`/api/findings/status`,
  `TriageFindings` on the ledger's feature)
- `loom/src/plan_server/summaries/routes.rs` (below); the rebuild facade
  (`summaries/rebuilds/**`) needs no edit, since its frames are filtered by the hub and the routes
  read what they need from `rebuilds.panel()`
- `loom/src/plan_server/guidance/brief_route.rs` and `commands/mod.rs` (`JoinChat` on the
  session's feature through `require_for_id`; an unknown session answers `NotFound`; a session
  with no feature and no plan answers only its starter), `loom/src/plan_server/uploads/mod.rs`
  (`AddressClaude` on the running chat's target, as `Send` is checked)
- kickoff drafts, `loom/src/plan_server/chat/drafts.rs`, `chat/drafts/store.rs`,
  `chat/drafts/encode.rs` and `chat/drafts/handlers.rs` (`chat/drafts/delete.rs` needs no edit):
  the stored `Draft` gains `#[serde(default)] starter: Option<PersonId>`, which `create` fills
  from `ChatState::starter_person(session)` (the enforce worker's); write
  `pub(in crate::plan_server) fn starter_of(ctx: &PlanContext, session: &str) -> Option<PersonId>`
  in `chat/drafts.rs` (the enforce worker re-exports it from `chat/mod.rs`). `GET /api/kickoffs`
  and `GET /api/kickoffs/<id>` are `Handler`: each person sees only the kickoffs they started, and
  another person's draft answers as an unknown draft. There are no POST or DELETE kickoff
  routes. `chat/drafts.rs` is at 393 lines: move `routes()` into `chat/drafts/handlers.rs` first
  so the additions fit under 400.
- tests: `loom/src/plan_server/tests/hosted_reads.rs` (new) and its `mod` line in
  `loom/src/plan_server/tests/mod.rs`

`/api/tree`, `/api/search`, `/api/doc`, `/api/concept/<key>` and the cross-reference lists inside
concept pages need no change: they read the checkout, which holds no missing feature, and every
signed-in person may read all of it. Locate each handler with `loom map --outline` before
editing; when a route's handler lives in a file this list does not name and it can carry a
missing feature's path or another person's kickoff, it is yours too, and you name it in your
report. Never edit `router.rs` or `chat/fetch_cmd.rs` (stage hosted-operation owns them in
parallel).

## `/api/features`

Every existing feature; standalone plans for everyone; moves as today. In hosted mode each
`FeatureView` carries `role` from `membership::feature_flags(ctx, person, &name)` (the person's
effective role: `owner` for a superowner, `viewer` when nothing is granted). In solo mode the
field is absent (`#[serde(skip_serializing_if = "Option::is_none")]`), so solo's body is
unchanged; the open planner marks every card `owner`. The membership worker writes the zod schema
and the fixture `web/src/plan/api/fixtures/features-hosted.json`; add a test in `features.rs`
that a hosted answer serializes to that fixture's shape.

## Summaries (`summaries/routes.rs`)

- `GET /api/summaries/panel` answers the panel rewritten as the hub rewrites a `SummaryPanel`
  frame (`frames::filter_for`), so the route and the frame agree.
- A summary id maps to a target: `overview/<feature>/product` is `Feature(feature)`; every other
  id goes through `planning::summary::store::source_of(&project, id)` and `Target::of_doc` (a
  plan inside a feature is that feature; a standalone plan is `Target::Standalone`). An id with no
  source answers `NotFound`.
- `rebuild` and `release` need `EditDocuments` on the target of every id in the body; `answer`
  needs it on every id of the open question (`rebuilds.panel().question` when its id matches).
  A standalone plan's summary therefore needs a superowner or owner level.
- `POST /api/summaries/auto` is `SoloOnly` (hosted-core's declaration): hosted mode refuses it
  before the handler runs.

## Rules

- A missing feature and a feature that never existed answer the same: same status, same body,
  same headers. `tests/hosted_reads.rs` sends the same browser cookie on both requests (a handler
  response can set a cookie when none is sent) and asserts byte equality.
- Drop a missing feature's paths before counting, ranking, truncating or hashing, so no number
  reveals its records.
- Copy names out of `ctx.project()` and drop the guard before calling `ctx.access()`, which reads
  the records store (the knowledge records a deadlock risk from nested `ctx.project()` guards).

## Contracts this worker's code must pass

`viewer-reads-every-feature` and `missing-and-unknown-feature-look-alike` (see the plan). The
first calls every GET route with real parameters as a person with no grant: `feature=alpha`,
`path=product/alpha/index.md`, `commit=<HEAD>` for `/api/compare` and `/api/at-commit` (with
`path=doc/product/alpha/index.md`), `name=` for `/api/ref`, `section=` for `/api/built`, alpha's
trace and concept keys, and `q=<alpha sentinel>`, and expects a non-error answer from each,
alpha's sentinel in `/api/doc` and `/api/search`, and `role` `viewer` for alpha in
`/api/features`. Tests run without Claude, so no real turn exists: `/api/diff/turn` and
`/api/turn-sections` are left out of that contract; in `tests/hosted_reads.rs` assert that a
session id of a missing feature answers byte-identically to one that does not exist, and that
another person's kickoff draft answers as an unknown draft.

## Report

Each route you changed and how it checks; any route you found that can return a missing feature's
paths or another person's kickoff and was not on this list.

# hosted-operation / surfaces — what a hosted planner hides, refuses and shows

Read `../common.md` first (hosted-core is merged; check pinned names and record drift in loom
memory). Section 09 "What a hosted planner does", "Commits" (the read-only paragraph), "Restart
and recovery" and "Records and retention", and section 01 "Planner settings" are your contract.

## You own

Server:

- `loom/src/plan_server/web_fetch/mod.rs`, `web_fetch/routes.rs` (it calls `settings.replace`),
  `web_fetch/store.rs` (deleted), `web_fetch/tests.rs`, `web_fetch/contract_tests.rs`
- `loom/src/plan_server/chat/fetch_cmd.rs` and
  `loom/src/plan_server/chat/tests_dispatch/fetches.rs`
- `loom/src/plan_server/prereq.rs`, `loom/src/plan_server/prereq_tests.rs`
- `loom/src/plan_server/hosted/run.rs` (hosted-core's file; this stage adds one call, below)

Web:

- `web/src/plan/header/banners.tsx`, `web/src/plan/header/banners.test.tsx`
- `web/src/plan/run/**`: `plan-run-actions.tsx` (`StartRunButton`, `PressureTestAction`,
  `PressureTestDetail`), `run-dialog.tsx` (including "Commit changes under doc/"),
  `abandon-dialog.tsx`, `dashboard-button.tsx` (`DashboardButton`, `DashboardLink`),
  `handoff-dialogs.tsx`, `use-run.ts`, their tests and the contract freeze's
  `run/hosted.contracts.test.tsx` (make it pass; never weaken it)
- `web/src/plan/feature/run-panel.tsx` (`RunRow`, the "Run" row of the metaplan page),
  `feature/run-scope.ts`, `feature/checklist-offers.ts` and `feature/use-feature.ts` (the offers
  below), and their tests (`run-panel.test.tsx`, `run-start-control.test.tsx`, a new
  `checklist-offers.test.ts`)
- `web/src/plan/chat/pressure/use-pressure.ts`
- `web/src/plan/settings/**`: `settings-dialog.tsx`, `web-fetch-section.tsx` (the pane),
  `allowlist-panel.tsx`, `paste-review.tsx`, `web-fetch-policy.ts`, `settings-pane.tsx`,
  `web-fetch.css` and their tests
- Never commit `web/dist`: build it, run the journeys and restore it exactly as `common.md`
  "The hosted harness" gives it; integration-verify rebuilds it once.

Journeys: `web/scripts/hosted/journey-restart.mjs`, `web/scripts/hosted/journey-stop.mjs`.

This stage does not edit `web/src/plan/state/atoms.ts`: hosted-core's web worker already made
`canAuthorAtom` ignore `read_only` in hosted mode, and stage membership-and-roles folds the role
into it. Stage membership-and-roles runs in parallel and owns `api/`, `members/`, `trace/`,
`files/`, `home/`, `header/header.tsx`, `header/overflow.tsx`, `header/feature-switcher.tsx`,
`state/atoms.ts`, `not-member.tsx`, `offers/offer-button.tsx`, `chat/start-chat.tsx`,
`chat/stop-control.tsx`, `chat/suggestion-cards.tsx`, `attachments/add-to-chat.tsx`,
`review/send-to-author.tsx` and `feature/feature-layout.tsx`; neither stage edits
`concept/page-heading.tsx`, `router.tsx`, `offers/actions-run.ts` or `offers/actions-pressure.ts`
(a change one of them needs goes in your report). Hide a control inside its own component, never by editing the page
that mounts it. A control you cannot hide in the files above goes in your report.

## Fetch policy in loom's configuration (both modes)

The policy is `plan.web_fetch_mode` and `plan.web_fetch_hosts`; nothing reads or writes
`web-fetch.json` in the runtime directory (delete `store.rs` and its tests, no migration).

- **Read at start.** Hosted: `ctx.hosted().config.web_fetch` (hosted-core's `check` already refused
  a bad value). Solo: `pub fn read_configured(root: &Path) -> anyhow::Result<FetchPolicy>` in
  `web_fetch/mod.rs`, which reads both keys the way `loom config --print` resolves them (project
  value per key, else user value, else the default) through hosted-core's
  `user_config::load_strict(base: &Path, spec: &KeySpec) -> anyhow::Result<ConfigValue>` (pinned
  in `common.md`; a free function, distinct from `UserConfig::load_strict()`), once per key. It
  returns an error for a bad value, so a typo can never turn `never` into `ask`. `plan_server/mod.rs::run` calls it first in solo
  (the stop-sequence worker adds that one line; coordinate through the signature above) and the
  planner refuses to start with the error text. `WebFetchSettings::load` takes the policy as an
  argument.
- **Write.** Solo only. The policy is saved as a whole: both keys in one
  `user_config::set_scoped_all(base, scope, &[(&mode_spec, &mode), (&hosts_spec, &hosts)])`, where
  `base` is `ctx.root()` (the served repository's root) and `scope` is `ConfigScope::Project`
  when `user_config::source_of(base, spec)` answers `Project` for either key or
  `.loom/work/config.toml` exists, else `ConfigScope::User`. Writing both keys to the project
  file when the user file held one of them keeps the effective policy equal to the one saved. The
  target is resolved again just before the write, inside `replace` and `allow_host`, so a key an
  operator moved meanwhile is accounted for. Validate with `FetchPolicy::validated` before
  writing. `set_scoped_all` replaces the file atomically, so a failed save leaves both keys as they
  were; `replace` and `allow_host` then return their error and do not apply the policy or bump the
  revision. A save wins over an earlier edit made with `loom config`; an edit made while the
  planner runs applies at the next start; the in-memory revision guards two browsers, not the
  file. Say all of this in a comment. Unit tests in `web_fetch/tests.rs`: mixed ownership (mode in
  the user file, hosts in the project file) saves both to the project file; a read-only target
  file leaves both files and the applied policy unchanged.
- `routes.rs`: `GET /api/web-fetch` answers the policy in both modes; `POST /api/web-fetch` is
  hosted-core's `SoloOnly`, so it never reaches `replace` when hosted.
- **Always allow.** In `chat/fetch_cmd.rs::allow_host` the hosted refusal is the first statement,
  before `settings(ctx)` and `on_chat`: `if ctx.is_hosted() { return Err("Set by your operator.".to_owned()); }`.
  `allow_session` and `ask_again` stay.
- **Existing tests.** `chat/tests_dispatch/fetches.rs` sends `AllowFetchHost` and reads
  `settings(&f.ctx).current()`; each such test isolates the user file with
  `user_config::redirect_user_config(<TempDir>/config.toml)` so none writes the developer's real
  `~/.loom/config.toml`. In-crate tests never use `LOOM_HOME`. `web_fetch/tests.rs` does the same.
  `cargo test --lib plan_server::chat::` joins this stage's tests.
- The pane's scope label "Saved for this project" is wrong when the policy sits in the user file:
  give `settings-pane.tsx` a scope label "Saved in loom's configuration" and use it for this pane.

## Prerequisite warnings

`prereq::emit_hosted_warnings(problems: &[MissingPrereq])` emits one `OpEvent::Warning` per
missing prerequisite, naming what is missing and its fix (`"<message>. <fix>"`, through
`lifecycle::safe`). Split it as `hosted_warnings(problems) -> Vec<OpEvent>` (pure; test it with
`serde_json::to_value`) and a loop that calls `oplog::emit`. The call sits in `hosted/run.rs`: the
`read_only` closure that `run_hosted` hands to `start_hosted` runs `ReadOnly::detect()`, calls
`emit_hosted_warnings(read_only.problems())` and returns it, so the warnings print once, on the
load's check thread, as solo's install step prints its lines. Wiring: `hosted/run.rs` contains
`emit_hosted_warnings(`. Prerequisite detail goes to the operator log only; the hosted
`ServerInfo.read_only` carries the fixed text and nothing else (hosted-core).

The read-only state blocks Claude only. Keep a test that a hosted planner with a missing
prerequisite still answers `POST /api/save` with 200 and answers a chat start with the banner text
"Claude is not available on this planner. Contact your administrator." (use the hosted fixture of
`tests/support.rs`; if it cannot take a read-only verdict, build the context with
`ReadOnly::from_problems` as `prereq_tests.rs` does).

## Hidden when hosted (`server.hosted != null`)

Each control renders `null` inside its own component, and the hooks that fetch `/api/run/state`
or `/api/pressure/options` do not fetch (the server answers 403 there). Solo renders exactly as
today. The files:

- `run/plan-run-actions.tsx`: `StartRunButton`, `PressureTestAction`, `PressureTestDetail`
  (`concept/page-heading.tsx` and `files/heading-parts.tsx` mount the last two and stay as they
  are).
- `run/run-dialog.tsx` (`RunDialog`, "Commit changes under doc/"), `run/abandon-dialog.tsx`,
  `run/dashboard-button.tsx` (`DashboardButton`, `DashboardLink`; `header/activity-rows.tsx`
  mounts the button and shows nothing without a run), `run/handoff-dialogs.tsx`, and `run/use-run.ts`
  (`fetchRunState` returns without a request).
- `chat/pressure/use-pressure.ts` (no `/api/pressure/options` request).
- `feature/run-panel.tsx`: `RunRow` returns `null`, so the "Run" row of the metaplan page is gone.
  `feature/run-scope.ts` has no start control to compute.
- The "Start a run" and "Pressure-test" offers in the checklist: `feature/checklist-offers.ts`
  gains `hideExecutionOffers(checklist: ChecklistView): ChecklistView`, which returns the checklist
  with every offer of kind `start_run` or `pressure_test` removed (`primary` becomes `null`, the
  `secondary` entries and each item's `offer` are dropped). `feature/use-feature.ts::useFeature`
  applies it, memoised on the checklist, when `serverInfoAtom` has `hosted`. Then find every other
  reader that draws an offer without `useFeature`:
  `rg -n "featuresAtom|projectAtom|\.primary|\.secondary" web/src/plan --glob '!*.test.*'`. Fix the
  ones in your files; report the ones in files stage membership-and-roles owns.

## Behaviour

- **Banners** (`header/banners.tsx`, `banners.test.tsx`). Read-only in hosted mode reads exactly
  "Claude is not available on this planner. Contact your administrator." for every person, naming
  nobody and carrying no fix line (the operator log names the cause); read the `read_only` entry's
  shape in `api/schema.ts` as hosted-core left it. Solo's read-only banner is unchanged. On
  `server_stopping` in hosted mode the banner reads "The planner is restarting"; solo keeps "loom
  plan is stopping.".
- **Settings.** In hosted mode the fetch policy and the always-fetchable hosts show read-only under
  the heading "Set by your operator", with no edit controls, no save and no paste review; settings
  that concern only the operator (listen address, provider) are not shown; personal settings
  (theme, layout, reading) stay editable. Solo unchanged.
- **Reconnect.** After a restart, open browsers reconnect by themselves (`api/socket.ts` backs off
  1, 2, 5, 10 s) and stay on the route they had; confirm no step of the reconnect needs a token or
  a reload in hosted mode. A fix the restart journey shows in your files is yours; one in
  `api/socket.ts` (stage membership-and-roles owns `api/`) goes in your report with the exact
  change.

## Journeys

Build, run and restore `web/dist` for both exactly as `common.md` "The hosted harness" gives it
(the web build, then `cargo build`, since the binary embeds `web/dist`, then the script with
`--only stop` or `--only restart`, then the `web/dist` restore).

- **stop**: two runs. (1) A held turn: `startHosted` with `claude: "fake"` and
  `config: { default_owner: "ada" }`; assert `server.read_only` is empty first and fail naming the
  missing prerequisite otherwise; ada has a document open and starts a chat on `alpha` through the
  page, which the fake `claude` never ends; send SIGTERM; within 2 s the page shows "The planner is
  restarting"; `/readyz` answers 503 while `/healthz` answers 200 until exit; the process exits
  between 25 s and 28 s after the signal with status 0, the log holds `stopping` then `stopped`, and
  no fake `claude` process remains (`fakeClaudePids()` of `plan-journeys-kit.mjs`). (2) No turn:
  `claude: "none"`, SIGTERM, exit within 5 s with status 0, `stopping` then `stopped` in the log.
  Both logs hold `start` and `ready` before the signal.
- **restart**: `startHosted({ identity: "open" })`; a visitor picks a nickname, has a document
  open at a scrolled position and sets `window.__hostedMarker`; `kill("SIGKILL")`, `restart()`;
  within 60 s of the restart the page is usable again on the same route without a new sign-in and
  without a reload (the marker is still there) and the person menu shows the same nickname. The
  member-list assertion is not here: stage membership-and-roles' `journey-membership.mjs` holds it.

## Contracts this worker's code must pass

`hosted-hides-run-controls` (the texts "Run" and "Start a run" are absent from the metaplan page
and no `/api/run/state` request is made), `operator-settings-read-only-when-hosted`,
`always-allow-refused-when-hosted` (the refusal text "Set by your operator." and an unchanged
store), `solo-fetch-policy-in-config` (see the plan). Run `cargo test --lib plan_server::web_fetch::`,
`plan_server::chat::`, `plan_server::prereq`, and `bun run test src/plan/run src/plan/feature
src/plan/chat/pressure src/plan/settings src/plan/header`.

## Report

Every control hidden and its file, any offer reader outside your files, the journeys' outcome
(`scripts/hosted-journeys.sh --only stop`, `--only restart`) or why they could not run.

# hosted-operation / surfaces — what a hosted planner hides, refuses and shows

Read `../common.md` first (hosted-core is merged; check pinned names and record drift in loom
memory). Section 09 "What a hosted planner does", "Commits" (the read-only paragraph), "Restart
and recovery" and "Records and retention", and section 01 "Planner settings" are your contract.

## You own

- Server: `loom/src/plan_server/web_fetch/mod.rs`, `web_fetch/store.rs`, `web_fetch/tests.rs` and
  `web_fetch/contract_tests.rs`. The fetch policy lives in `plan.web_fetch_mode` and
  `plan.web_fetch_hosts` in both modes (plan Decision 19): the store reads them from loom's
  configuration (hosted mode through `HostedConfig.web_fetch`) and no longer reads or writes
  `web-fetch.json` in the runtime directory; drop that file's code, with no migration. In solo,
  a save from Settings and chat's "Always allow" write the keys with `user_config::set_in` to the
  file `user_config::source_of` names, else the user file. `loom/src/plan_server/chat/fetch_cmd.rs`
  (`AllowFetchHost`, the "Always allow" path, refused in hosted mode with "Set by your operator.";
  `AllowSessionFetches` stays), `loom/src/plan_server/prereq.rs` (in hosted mode emit one
  `OpEvent::Warning` per missing prerequisite naming what is missing and its fix; the read-only
  state blocks Claude only — confirm by test that a hosted read-only planner still saves a document
  and refuses a chat start)
- Web: `web/src/plan/header/banners.tsx` (hosted texts), `web/src/plan/run/` (`plan-run-actions.tsx`,
  `use-run.ts` and whatever renders the run dialog, run controls, "Commit changes under doc/" and
  the dashboard link, including `PressureTestAction` and `PressureTestDetail`, which
  `concept/page-heading.tsx` mounts), `web/src/plan/chat/pressure/use-pressure.ts`,
  `web/src/plan/settings/settings-dialog.tsx` and
  `settings/allowlist-panel.tsx`. Never commit `web/dist`: build it locally for the journeys, then restore it (`git restore --source=HEAD --worktree web/dist` and remove untracked files under it); integration-verify rebuilds it once.
- Journeys: `web/scripts/hosted/journey-restart.mjs`, `web/scripts/hosted/journey-stop.mjs`

Locate each run, pressure and dashboard control with `rg -n "run/start|pressure/start|run/dashboard|run/commit|run/abandon" web/src/plan`
before editing. Hide each control inside its own component (it returns `null` in hosted mode), never
by editing the page that mounts it: stage membership-and-roles runs in parallel and owns
`trace/`, `files/`, `header/header.tsx`, `header/overflow.tsx`, `home/`, `offers/offer-button.tsx`
and `chat/start-chat.tsx`, and neither stage edits `concept/page-heading.tsx`. A control you cannot hide inside `run/`, `chat/pressure/`,
`settings/` or `banners.tsx` goes in your report instead of being edited.

## Behaviour

- **Hidden in hosted mode** (`server.hosted != null`): the run dialog and every control that opens
  it, run and pressure controls, Abandon run, "Commit changes under doc/", and the dashboard link.
  Hooks that fetch `/api/run/state` or `/api/pressure/options` do not fetch in hosted mode (the
  server answers 403 there). Solo renders exactly as today.
- **Banners.** Read-only in hosted mode reads "Claude is not available on this planner. Contact
  your administrator." for every person, naming nobody (the operator log names the cause); solo's
  read-only banner is unchanged. On `server_stopping` in hosted mode the banner reads "The planner
  is restarting".
- **Settings.** In hosted mode the fetch policy and the always-fetchable hosts show read-only under
  the heading "Set by your operator", with no edit controls; settings that concern only the operator
  (listen address, provider) are not shown; personal settings (theme, layout, reading) stay
  editable. Solo unchanged.
- **Reconnect.** After a restart, open browsers reconnect by themselves (`api/socket.ts` backs off
  1, 2, 5, 10 s) and stay on the route they had; confirm no step of the reconnect needs a token or
  a reload in hosted mode, and fix what the restart journey shows.

## Journeys

- **stop**: start hosted with `claude: "none"`; a signed-in person has a document open; send
  SIGTERM; within 2 s the page shows "The planner is restarting"; `/readyz` answers 503 while
  `/healthz` answers 200 until exit; the process exits within 25 s with status 0; the operator log
  holds `stopping` then `stopped`.
- **restart**: a person has a document open at a scrolled position; `kill("SIGKILL")`, `restart()`;
  within 60 s of the restart the page is usable again on the same route without a new sign-in and
  without a reload (assert `performance.navigation`-free: the page's `window.__hostedMarker` set
  before the kill is still there), and the member list and the person's name survive.

## Contracts this worker's code must pass

`hosted-hides-run-controls`, `operator-settings-read-only-when-hosted`,
`always-allow-refused-when-hosted`, `solo-fetch-policy-in-config` (see the plan).

## Report

Every control hidden and its file, and the journeys' outcome (`scripts/hosted-journeys.sh --only
stop`, `--only restart`) or why they could not run.

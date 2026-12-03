# hosted-core / harness — the hosted test harness and its first journeys

Read `../common.md` first. The precedent is `scripts/plan-journeys.sh` with
`web/scripts/plan-journeys.mjs` and `plan-journeys-kit.mjs`: a scratch clone of `HEAD` with the
worktree's `doc/` copied over it, `HOME` and `LOOM_HOME` in the scratch directory, a fake `claude`
first on `PATH`, `TMUX_TMPDIR` of the run's own, Playwright (`playwright-core`, already a
dependency) driving Chrome at `/usr/bin/google-chrome` or `CHROME_PATH`. Copy its cleanup and
scratch handling; do not import from it (it is the solo journeys' kit).

## You own

`scripts/hosted-journeys.sh`, `web/scripts/hosted/harness.mjs`,
`web/scripts/hosted/identity-proxy.mjs`, `web/scripts/hosted/run-journeys.mjs`,
`web/scripts/hosted/journey-http-smoke.mjs`, `web/scripts/hosted/journey-sign-in.mjs`,
`web/scripts/hosted/journey-open-planner.mjs`, `web/scripts/hosted/journey-assertion.mjs`,
`web/scripts/hosted/fixtures/` (the test signing keys), `.github/workflows/ci.yml` (the new job
"Hosted journeys" and two path-filter lines) and `scripts/tests/test_workflows.py`.

## `scripts/hosted-journeys.sh [--only <name>]... <loom-binary> <out-dir>`

The script is executable: run `chmod +x scripts/hosted-journeys.sh` (the Write tool creates mode
644); CI and the docs invoke it directly, and acceptance checks `test -x`.

Makes a scratch directory (and a short `TMUX_TMPDIR`) as `plan-journeys.sh` does, exports
`HOSTED_BINARY`, `HOSTED_SCRATCH`, `HOSTED_OUT`, and runs
`bun web/scripts/hosted/run-journeys.mjs [--only <name>]...`. No clone of the loom repository: each
`startHosted` call builds its own fixture repository (below), so journeys do not depend on loom's
own `doc/`.

`--only <name>` runs `web/scripts/hosted/journey-<name>.mjs`; several `--only` flags are allowed;
a name that matches no file exits non-zero and lists the known names (the file names without
`journey-` and `.mjs`). Later stages and plans spell it the same way (`--only membership`,
`--only stop`).

Exit status: non-zero when any journey prints `FAIL` or the runner throws. It never touches the
operator's `~/.loom`, `~/.claude` or tmux server. Run it from the repository root after
`cd web && bun run build` and `cargo build`: the binary embeds `web/dist` at compile time.

## `harness.mjs`

`export async function startHosted({ identity = "headers", claude = "none", config = {} })`:

0. Creates a fixture repository under `HOSTED_SCRATCH` (`git init`, isolated git config, one
   commit): features `alpha` and `beta`, each `doc/product/<f>/index.md` a short vision with a
   `## Specification sections` table and the sentinel sentence `Sentinel <f> 7f3a.`; one standalone
   plan named `PLAN-shelf` in the fixture's `doc/plans/`; one project-wide document
   `doc/loom/knowledge/INDEX.md`. Exports the sentinels as `h.sentinel(feature)`. `claude: "fake"`
   writes the fake `claude` of `plan-journeys.sh` into a scratch `bin` first on `PATH`; `"none"`
   leaves `claude` off `PATH`.
1. Writes `config` into `$LOOM_HOME/config.toml` as a `[plan]` table. `config` is an object whose
   keys are written without the `plan.` prefix (`{ default_owner: "ada", version_pause_secs: 2 }`)
   and whose JS values are written as typed TOML: a number as a number, a boolean as
   `true`/`false`, a string as a string. A key the binary does not know throws before the binary
   starts: take the known names from `<binary> config --list` (run with the scratch `LOOM_HOME`;
   the first column, names starting `plan.`). Then adds what the identity mode needs: `headers` ->
   `provider = "oauth2-proxy"`, `trusted_proxies = "127.0.0.1"`; `assertion` ->
   `provider = "pomerium"`, `key_source = "file:<scratch>/jwks.json"` (written from `fixtures/`),
   `public_url` = the proxy's address; `open` -> nothing. For `headers` and `assertion` this
   step runs after the proxy is bound (step 3 binds it and keeps the listener), so `public_url`
   is the proxy's real `http://127.0.0.1:<port>`; the order is: bind the proxy, write the
   config, start the planner, then attach the planner's bound address as the proxy's upstream.
2. Starts the identity proxy first (step 3) so its address is known, then starts
   `<binary> plan --hosted --host 127.0.0.1 --port 0` in `HOSTED_REPO` with the scratch
   environment, reads the operator log (JSON lines on stdout) until the `start` event names the
   bound address, and fails with the log when the process exits first or 30 s pass. The proxy's
   upstream is filled in from that address.
3. `identity-proxy.mjs` is a `Bun.serve` on `127.0.0.1:0` in front of the planner for `headers`
   and `assertion` modes; the open mode talks to the planner directly. It binds before the
   planner starts, so assertion mode's `public_url` and `aud` use its real address. The proxy
   forwards HTTP and WebSocket traffic; WebSocket frames keep their kind (a binary frame stays
   binary, a text frame stays text) and `Origin` is relayed unchanged (the hosted gate requires
   it on a WebSocket). It sets `X-Forwarded-Proto: http` and `X-Forwarded-Host`, removes any
   identity header the browser sent, and maps the `harness_person` cookie (a JSON-encoded profile,
   set per browser context) to oauth2-proxy headers (`X-Forwarded-User`, `X-Forwarded-Email`,
   `X-Forwarded-Preferred-Username`, `X-Forwarded-Groups`) or to a fresh ES256 assertion in
   `X-Pomerium-Jwt-Assertion` with `iss` and `aud` = the proxy's host name without a port, `exp` 5 minutes
   ahead, signed with the fixture key (`crypto.subtle`; no new dependency). A request without the
   cookie is forwarded with no identity, which is how a journey checks the not-signed-in screen.
4. Returns `{ url, repo, origin, plannerUrl, sentinel(feature), as(personId, profile),
   cookieFor(personId, { name, email, groups }), fetchAs(personId, path, init), kill(signal =
   "SIGKILL"), restart(), stop(), log() }`:
   - `url` and `origin` are the proxy's `scheme://host:port` (the address the gate must see as
     the public origin); `plannerUrl` is the binary's own address, for a run that must bypass the
     proxy (headers mode trusts 127.0.0.1, so such a run sends `X-Forwarded-User` itself).
   - `as(personId, profile)` opens a new Playwright browser context with the cookie set and
     returns it.
   - `cookieFor(personId, { name, email, groups })` returns the full `Cookie` header value for
     the proxy, so protocol-level clients (Bun's `new WebSocket(url, { headers })`, load
     generators) can sign in as a person. They send `Cookie`, and `Origin: <origin>` on a
     WebSocket.
   - `fetchAs(personId, path, init)` is `fetch` through the proxy with that cookie and, on a
     non-GET, `Origin: <origin>`.
   - `restart` starts the binary again on the same port and runtime directory after `kill`;
     `stop` sends SIGTERM and waits for exit; `log` returns the operator log so far.
   - Every process started is killed on exit, including on a thrown error. Chrome launches with
     `executablePath: process.env.CHROME_PATH ?? "/usr/bin/google-chrome"` and
     `args: ["--no-sandbox"]`, as `web/scripts/theme-preview-test.mjs` does (Ubuntu CI and stage
     sandboxes abort Chrome without it).

Later plans may add exports to `harness.mjs`; they name the file in their rows.

## Journeys (each `export default async function (h)`; print `PASS <name>` or `FAIL <name> <why>`)

- `journey-http-smoke.mjs` (headers, `claude: "none"`; no browser, so it runs inside a stage
  sandbox): a request to the proxy without a cookie answers 401 with JSON error `not_signed_in`;
  `fetchAs("ada", "/api/me")` answers 200 and the body's `person.id` is `ada`; a WebSocket to
  `/ws` through the proxy with `cookieFor("ada", ..)` and `Origin: <origin>` receives a text
  `hello` frame whose `server.hosted` is not null and whose `you.person.id` is `ada`.
- `journey-sign-in.mjs` (headers): ada and bo sign in through the proxy; each sees their own name
  in the header and the person menu holds "Sign out" pointing at `/oauth2/sign_out` on the proxy's
  host; a context without the cookie gets "You are not signed in." and no feature name anywhere
  in the page text; the operator log has a `refused` event with reason `missing` and no line holds
  the text of any document (grep the log for a sentinel sentence the journey wrote into a document
  of the scratch repository first).
- `journey-assertion.mjs` (assertion): a person signs in with a valid assertion, and the page's
  live connection through the proxy (with `Origin` equal to the proxy's origin) delivers a
  `hello` whose `you.person.id` is that person (read it from the page, or open a second
  WebSocket with `cookieFor` and `Origin: h.origin`); the proxy then
  sends a token signed by a second key (a fixture flag) and the person triggers an in-app request
  by clicking a link inside the app (an in-app navigation that fetches `/api/...`; a reload would
  return the server-rendered 401 page and never show `signed-out.tsx`); the page then shows the
  not-signed-in screen. The 5-minute lease path has no journey: the Rust contract
  `stale-lease-closes-connections` covers it.
- `journey-open-planner.mjs` (open): a first visit asks for a nickname; after it the banner "Open
  planner: anyone with this address can join under any name." shows on Home and on a document
  page, and there is no "Sign out", only "Change nickname"; the nickname survives `kill` and
  `restart`.

## CI job and workflow test

In `.github/workflows/ci.yml`, a job "Hosted journeys" on `ubuntu-latest`, `needs: changes`, run
when `needs.changes.outputs.rust == 'true' || needs.changes.outputs.web == 'true'`: checkout,
install Rust (`dtolnay/rust-toolchain`) and bun (`oven-sh/setup-bun`) with the pins the other jobs
use, install `tmux` (`sudo apt-get update && sudo apt-get install -y tmux`, as the test job does),
`bun install --frozen-lockfile` in `web`, `bun run build` in `web`,
`cargo build --locked --bin loom --manifest-path loom/Cargo.toml`, then
`./scripts/hosted-journeys.sh loom/target/debug/loom "$RUNNER_TEMP/hosted-journeys"`, uploading the
out directory as an artifact on failure. The `upload-artifact` pin
(`actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7`) is copied from
`.github/workflows/release.yml`, the only workflow that has one; never add another third-party
action. Every `uses:` line keeps the `@<40 hex> # <tag>` form.

The `changes` job's `rust` filter gains `scripts/hosted-journeys.sh` and `web/scripts/hosted/**`
(a change to the script alone matches only the `shell` filter, which does not start this job).

`scripts/tests/test_workflows.py` gains a test that: the `rust` filter covers
`scripts/hosted-journeys.sh` and `web/scripts/hosted/harness.mjs` (use the file's `covered` helper
with `filter_patterns(self.ci, "rust")`), and `key_block(self.ci, "hosted-journeys")` runs
`hosted-journeys.sh` and conditions on the `rust` and `web` outputs. The existing pin test already
checks the new job's `uses:` lines. Run `python3 scripts/tests/test_workflows.py`.

## Acceptance for this worker

`bash -n scripts/hosted-journeys.sh`, `test -x scripts/hosted-journeys.sh`, and, after
`cargo build` (the web bundle need not be rebuilt for it):
`scripts/hosted-journeys.sh --only http-smoke loom/target/debug/loom "${TMPDIR:-/tmp}/hosted-smoke"`.

## Report

The journeys' outcome from one local run (`scripts/hosted-journeys.sh` after `cargo build` and
`bun run build`), or the reason it could not run in your environment.

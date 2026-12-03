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
`web/scripts/hosted/journey-sign-in.mjs`, `web/scripts/hosted/journey-open-planner.mjs`,
`web/scripts/hosted/journey-assertion.mjs`, `web/scripts/hosted/fixtures/` (the test signing key),
and the new job "Hosted journeys" in `.github/workflows/ci.yml`.

## `scripts/hosted-journeys.sh [--only <journey>] <loom-binary> <out-dir>`

Makes a scratch directory (and a short `TMUX_TMPDIR`) as `plan-journeys.sh` does, exports
`HOSTED_BINARY`, `HOSTED_SCRATCH`, `HOSTED_OUT`, and runs
`bun web/scripts/hosted/run-journeys.mjs [--only <name>]`. No clone of the loom repository: each
`startHosted` call builds its own fixture repository (below), so journeys do not depend on loom's
own `doc/`.
Exit status: non-zero when any journey prints `FAIL` or the runner throws. It never touches the
operator's `~/.loom`, `~/.claude` or tmux server.

## `harness.mjs`

`export async function startHosted({ identity = "headers", claude = "none", config = {} })`:

0. Creates a fixture repository under `HOSTED_SCRATCH` (`git init`, isolated git config, one
   commit): features `alpha` and `beta`, each `doc/product/<f>/index.md` a short vision with a
   `## Specification sections` table and the sentinel sentence `Sentinel <f> 7f3a.`; one standalone
   plan named `PLAN-shelf` in the fixture's `doc/plans/`; one project-wide document `doc/loom/knowledge/INDEX.md`. Exports
   the sentinels as `h.sentinel(feature)`. `claude: "fake"` writes the fake `claude` of
   `plan-journeys.sh` into a scratch `bin` first on `PATH`; `"none"` leaves `claude` off `PATH`.
1. Writes `config` into `$LOOM_HOME/config.toml` as a `[plan]` table (keys without the `plan.`
   prefix), plus what the identity mode needs: `headers` -> `provider = "oauth2-proxy"`,
   `trusted_proxies = "127.0.0.1"`; `assertion` -> `provider = "pomerium"`,
   `key_source = "file:<scratch>/jwks.json"` (written from `fixtures/`), `public_url` = the proxy's
   address; `open` -> nothing.
2. Starts `<binary> plan --hosted --host 127.0.0.1 --port 0` in `HOSTED_REPO` with the scratch
   environment, reads the operator log (JSON lines on stdout) until the `start` event names the
   bound address, and fails with the log when the process exits first or 30 s pass.
3. Starts `identity-proxy.mjs` (a `Bun.serve` on `127.0.0.1:0`) in front of it for `headers` and
   `assertion` modes; the open mode talks to the planner directly. The proxy forwards HTTP and
   WebSocket traffic, sets `X-Forwarded-Proto: http` and `X-Forwarded-Host`, removes any identity
   header the browser sent, and maps the `harness_person` cookie (a JSON-encoded profile, set per
   browser context) to oauth2-proxy headers (`X-Forwarded-User`, `X-Forwarded-Email`,
   `X-Forwarded-Preferred-Username`, `X-Forwarded-Groups`) or to a fresh ES256 assertion in
   `X-Pomerium-Jwt-Assertion` with `aud` = the proxy's host, `exp` 5 minutes ahead, signed with the
   fixture key (`crypto.subtle`; no new dependency). A request without the cookie is forwarded with
   no identity, which is how a journey checks the not-signed-in screen.
4. Returns `{ url, repo, sentinel(feature), as(personId, { name, email, groups }),
   kill(signal = "SIGKILL"), restart(), stop(), log() }`: `as` opens a new Playwright browser context with the cookie set and returns it;
   `restart` starts the binary again on the same port and runtime directory after `kill`; `stop`
   sends SIGTERM and waits for exit; `log` returns the operator log so far. Every process started is
   killed on exit, including on a thrown error.

## Journeys (each `export default async function (h)`; print `PASS <name>` or `FAIL <name> <why>`)

- `journey-sign-in.mjs` (headers): ada and bo sign in through the proxy; each sees their own name
  in the header and the person menu holds "Sign out" pointing at `/oauth2/sign_out` on the proxy's
  host; a context without the cookie gets "You are not signed in." and no feature name anywhere
  in the page text; the operator log has a `refused` event with reason `missing` and no line holds
  the text of any document (grep the log for a sentinel sentence the journey wrote into a document
  of the scratch repository first).
- `journey-assertion.mjs` (assertion): a person signs in with a valid assertion; the proxy then
  sends a token signed by a second key (a fixture flag) and the page shows the not-signed-in
  screen.
- `journey-open-planner.mjs` (open): a first visit asks for a nickname; after it the banner "Open
  planner: anyone with this address can join under any name." shows on Home and on a document
  page, and there is no "Sign out", only "Change nickname"; the nickname survives `kill` and
  `restart`.

## CI job

In `.github/workflows/ci.yml`, a job "Hosted journeys" on `ubuntu-latest`, `needs: changes`, run
when the `rust` or `web` outputs are true: checkout, install Rust and bun with the same pinned
actions the other jobs use, `bun install --frozen-lockfile` in `web`, `bun run build` in `web`,
`cargo build --locked --bin loom --manifest-path loom/Cargo.toml`, then
`./scripts/hosted-journeys.sh loom/target/debug/loom "$RUNNER_TEMP/hosted-journeys"`, uploading
the out directory as an artifact on failure. Copy action pins from the existing jobs; never add a
new third-party action.

## Report

The journeys' outcome from one local run (`scripts/hosted-journeys.sh` after `cargo build` and
`bun run build`), or the reason it could not run in your environment.

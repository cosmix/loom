# W2: the `only` web fetch mode and honest configuration

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decision D5).

You are a codex unit. Run no git command that changes state and touch no `.loom/` path. Run only
the tests named below.

## Files you own

- `loom/src/plan_session/web_fetch.rs`
- `loom/src/plan_session/web_fetch_tests.rs` (additions only)
- `loom/src/user_config/keys_hosted.rs`
- `loom/src/plan_server/hosted/check.rs`
- `loom/src/plan_server/hosted/check_tests.rs` (additions only)
- `loom/src/plan_server/web_fetch/mod.rs`
- `loom/src/plan_server/web_fetch/tests.rs` (additions only)
- `loom/src/plan_session/bridge/fetches.rs` (only if the refusal path needs it)
- `loom/maintainability-baseline.txt` (lower your own rows only)

## Current behaviour (read each before changing it)

- `plan_session/web_fetch.rs`: `FetchMode { Ask (default), Listed, Always, Never }`; `settle`
  (`:90-112`) applies, first match wins: Never denies, Always allows an open host, Listed allows a
  listed host, then the session grant, else a card. `with_host` (`:128`) moves Ask to Listed.
  `TURNED_OFF` (`:24`) is the Never refusal message.
- `plan_session/bridge/fetches.rs:76-106, 140-170` apply the rule.
- `user_config/keys_hosted.rs:14` `WEB_FETCH_MODES = ["ask","listed","always","never"]`;
  `:130-139` the key definitions and help text.
- `plan_server/web_fetch/mod.rs:112-129` (`read_configured`) maps the solo mode string; an error
  there fails closed to Never (`:172-181`).
- `plan_server/hosted/check.rs:137-148` (`fetch_policy`) maps any unknown hosted mode to Ask
  silently.

## Change

1. Add `FetchMode::Only` (serde `only`, documented). In `settle`: `Only` with a listed host gives
   the Listed rule; `Only` with any other host (local and unreadable hosts included) is refused
   with a new `FetchRule` whose message is the constant
   `ONLY_LISTED = "Web fetches are limited to the listed domains, and {host} is not one of them."`
   (format the host in; an unreadable host reads `that address`). The session grant does not
   apply under `Only`. No card is shown for a refused fetch. `with_host` keeps `Only`.
2. `WEB_FETCH_MODES` gains `only` in the order `ask, listed, only, always, never`. The help text
   of `plan.web_fetch_mode` lists the five values with a few words each; the help text of
   `plan.web_fetch_hosts` says it is used by `listed` (allowed without asking) and `only` (the
   only hosts allowed).
3. Solo `read_configured` maps `only`.
4. Hosted `fetch_policy` reports an unknown mode as a problem line in the format of the other
   problem lines of `check.rs` (read them), naming `plan.web_fetch_mode`, the value, and the
   allowed values; it no longer falls back to Ask.
5. Tests: `settle` under `Only` for a listed host, an unlisted host, a local host and with a
   session grant; `with_host` keeps `Only`; hosted check with `plan.web_fetch_mode = "only"`
   yields `FetchMode::Only` and with `"sometimes"` reports the problem; solo config read of
   `only`.

Search the crate for every exhaustive `match` on `FetchMode` (`rg -n 'FetchMode::' loom/src`) and
give each the new arm; list them in your report.

## Rules (loom-rust skill, quoted)

- No `unwrap`/`expect` outside tests; errors carry context.
- Functions at most 50 lines, files at most 400 lines.
- `cargo fmt` clean, `cargo clippy --all-targets -- -D warnings` clean.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_session::web_fetch
cargo test --manifest-path loom/Cargo.toml --lib plan_server::web_fetch::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::hosted::
cargo test --manifest-path loom/Cargo.toml --lib user_config::
```

Write `report.md` beside your work: what changed, the test output summary, anything unresolved.

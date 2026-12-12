# Brief: web-fixture

Stage `foreground-timeout` of `doc/plans/PLAN-loom-priority-fixes.md`. The `config-key` worker has returned and the Rust crate compiles: `pressure.step_timeout_secs` exists as a number key after `pressure.rounds`. You regenerate one fixture and fix the web test count it changes. Every command and edit is given; change nothing else.

## Files you own (write)

`web/src/api/fixtures/config.json`, `web/src/components/settings-model.test.ts`, `web/src/components/settings-dialog.test.tsx`, `web/src/components/settings-plan-section.test.ts` (edit a test only when it fails for a reason named below).

## Read-only

Everything else. You cannot run `bun run build` (blocked for subagents); the stage's main agent rebuilds and stages `web/dist/`. Never run `cargo build --release`. No git commands.

## Interfaces pinned

The new key: `pressure.step_timeout_secs`, number, built-in 1800, minimum 1, help "Seconds a Claude or Codex step of loom pressure or loom knowledge bootstrap may show no progress before it is stopped (at least 1)". The web settings page renders an unknown key of a known section as a single row; no zod schema or web source changes.

## Steps

1. Regenerate the fixture (the test writes relative to the `loom/` package directory; procedure in `loom/src/commands/status/web/config_api/tests.rs` above `the_config_fixture_matches_a_real_payload`):

```text
REGEN_FIXTURE=../web/src/api/fixtures/config.json cargo test --manifest-path loom/Cargo.toml --lib -- commands::status::web::config_api::tests::the_config_fixture_matches_a_real_payload
cd web && ./node_modules/.bin/oxfmt src/api/fixtures/config.json
```

Run the same cargo test again without `REGEN_FIXTURE`; it must pass. `git diff web/src/api/fixtures/config.json` must show one new entry (`pressure.step_timeout_secs`) and nothing about `csrf_token`.

2. `web/src/components/settings-model.test.ts` (the test "pairs pressure into three rows labelled claude, codex, address with their captions, then the rounds key", lines 42-54): the pressure section now has 5 rows; rows 3 and 4 are single (rounds, step_timeout_secs). Change `toHaveLength(4)` to `5`, replace the `rows[3]` check by a loop over rows 3 and 4, and rename the test to "...then the rounds and step-timeout keys". Keep the pair assertions unchanged.

3. Run the web gate for the touched directories and fix only count or ordering assertions that the one new pressure row changed:

```text
cd web && ./node_modules/.bin/tsc -b --noEmit && ./node_modules/.bin/oxlint --deny-warnings && ./node_modules/.bin/oxfmt --check && ./node_modules/.bin/vitest run src/components src/api
```

If a test outside the four files you own fails, stop and report it; do not edit it.

## Traps

- Mistake "Web stages left the embedded bundle stale" (`doc/loom/knowledge/mistakes/plan-authoring.md`): the fixture is a web build input, so `web/dist` is stale after your edit until the main agent rebuilds; say so in your report.
- Other stages may also add keys to this fixture; regenerate from the tree you have, never hand-edit the JSON.
- Never write a machine path or a user name into a file.

## Check commands

The commands in steps 1 and 3, plus `cargo fmt --manifest-path loom/Cargo.toml --all -- --check`.

## Report

Files changed; the result of each command; any web test outside your four files that failed (named, not edited); a reminder that `web/dist` needs the rebuild.

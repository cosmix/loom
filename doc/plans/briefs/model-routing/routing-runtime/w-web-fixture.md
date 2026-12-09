# W: config fixture, settings rows and the rebuilt bundle

Agent: `loom-software-engineer`. Runs after K1, K2 and D have returned and the tree compiles.
Load `loom-frontend-design` before starting: the settings dialog shows these rows to a person.

## Files owned

- `web/src/api/fixtures/config.json`
- `web/src/components/settings-model.ts`
- `web/src/components/settings-model.test.ts`
- `web/src/components/settings-plan-section.test.ts`
- `web/dist/**` (rebuilt, never hand-edited)

Read-only: `loom/src/commands/status/web/config_api/tests.rs`,
`web/src/components/settings-dialog.test.tsx`, `web/src/components/settings-cards.tsx`,
`web/scripts/source-hash.mjs`, `loom/tests/web_bundle_fresh.rs`.

## Why

The config payload now carries seven new `models.*` keys and twelve changed defaults (listed in
`common.md` in this directory). `web/src/api/fixtures/config.json` is pinned to a real payload by
`the_config_fixture_matches_a_real_payload`. `web/dist` is tracked and embedded in the binary;
`web/scripts/source-hash.mjs:14-20` hashes every `web/` file except `dist/`, `output/`,
`node_modules/`, tests and markdown, so `config.json` and `settings-model.ts` are bundle inputs
and `loom/tests/web_bundle_fresh.rs` fails until the rebuilt `web/dist/.source-hash` is
committed beside them.

## Steps

1. Regenerate the fixture by the recipe in the doc comment above that test
   (`loom/src/commands/status/web/config_api/tests.rs`, near line 200): run the test with
   `REGEN_FIXTURE=<absolute path of web/src/api/fixtures/config.json>`. The fixture is an
   `include_str!` (`tests.rs:31`), so that first run writes the file and still fails; it is
   expected. From `web/` run `node_modules/.bin/oxfmt src/api/fixtures/config.json`. Then run
   the test without the variable (cargo rebuilds with the new fixture) and confirm it passes:
   `cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api`.
2. `web/src/components/settings-model.ts` groups `models.*` keys into rows. A `_model` /
   `_effort` pair becomes one pair row whose caption comes from `ROW_CAPTIONS` (the map near
   line 175 holds `"models.contract_writer": "contract test writer"`; it is read only for pair
   rows, `settings-model.ts:208`). Add captions for the three new pairs:
   `"models.adjudication": "dispute adjudication"`,
   `"models.adjudication_edit": "assertion-edit adjudication"`,
   `"models.merge": "merge resolver"`. `models.standard_code_reviewer_model` has no effort
   partner, so it is a single row labelled by its field name (`rowLabel` is
   `fieldOf(entry.name)` for a single row, `settings-model.ts:230-232`), with the registry help
   text K1 wrote as its caption (`settings-cards.tsx:171`), exactly like
   `models.code_reviewer_followup_model`. Add no `ROW_CAPTIONS` entry for it. Design language:
   the existing rows of the settings dialog; add no component, no style and no new row kind.
3. `web/src/components/settings-model.test.ts` lines 56-72 pin seven rows and their labels in
   order. The new keys follow the contract writer pair in the registry (K1 places them in this
   order: adjudication pair, adjudication-edit pair, merge pair, standard reviewer), so the
   list becomes eleven rows: the seven existing ones with the three pair rows and the single
   row inserted after the contract writer row in that order. Confirm the order against the
   regenerated fixture, and keep the `kind === "single"` assertion for each single-key row.
4. `web/src/components/settings-plan-section.test.ts` near lines 44-52 reads defaults from the
   fixture: `plan.overview_model` is now `haiku`.
5. From `web/`: `node_modules/.bin/vitest run src/components/settings-model.test.ts src/components/settings-dialog.test.tsx src/components/settings-plan-section.test.ts`,
   `node_modules/.bin/tsc -b --noEmit`, `node_modules/.bin/oxlint --deny-warnings`,
   `node_modules/.bin/oxfmt --check src/api/fixtures/config.json src/components/settings-model.ts src/components/settings-model.test.ts src/components/settings-plan-section.test.ts`.
6. Last, from `web/`: `bun run build` (`web/package.json:8`: `tsc -b && vite build`, the bundle
   check and `source-hash.mjs`). Then from the repository root:
   `cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh`. List every changed
   path under `web/dist` in your report; the main agent stages them with the source files.

If the grouping logic cannot place the `adjudication_edit` pair without a code change beyond
the caption map, stop and report what it does with those two keys: do not restructure the
grouping.

## Report

Files changed (with the `web/dist` paths), each command with its result, the final row list.

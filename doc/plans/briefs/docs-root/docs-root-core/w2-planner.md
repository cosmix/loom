# w2-planner — planning, planner server, config API, wire fixtures

Stage `docs-root-core` of `doc/plans/PLAN-docs-root.md`. Read the plan's **Decisions** and the
stage YAML's **PUBLIC SURFACE** (including **SEAMS**) first, by line range. w1 has landed
`crate::fs::docs_root` (`DocsRoot`, `docs_root_for`, `resolve_docs_root`,
`docs_root_preference`). w1b has landed the SEAMS signatures: `planning::kinds`,
`planning::slug`, `check_relpath_syntax` and `plan_server::wire::paths` already take a
`&DocsRoot`. Never change a SEAMS signature; never re-derive the root.

## Files you own (write nothing else)

`loom/src/planning/**`, `loom/src/plan_server/**`, `loom/src/commands/status/web/config_api.rs`,
`loom/src/commands/status/web/config_api/**` (except the frozen
`config_api/docs_root_contract_tests.rs`), `web/src/api/config.ts`,
`web/src/api/fixtures/config.json`, `web/src/plan/api/schema.ts`,
`web/src/plan/api/fixtures/server-info.json`,
`web/src/plan/api/fixtures/server-info-hosted.json`, `web/src/plan/api/fixtures/hello.json`,
`web/src/components/settings-model.test.ts`.

## Task

Replace every production spelling of the docs root in your territory with the resolved
`DocsRoot`. Re-run the locate sweep first, because other plans add sites:
`rg -n '"doc[/"]|doc/(plans|loom|product)|join\("doc"\)|Path::new\("doc"\)|"doc"' loom/src/planning loom/src/plan_server`.
Skip test files and inline `#[cfg(test)]` modules. The known sites below are a starting
point, not an inventory.

- `planning/paths.rs` (`PLANS`, `KNOWLEDGE`), `classify_write` (make `LockedSet` carry the
  `DocsRoot` that `LockedSet::scan` resolves).
- `planning/discover.rs` (`SUMMARIES`, `doc_dir_state`, the walk start in `walk_doc`,
  `canon_doc`, `allowed_link_target`, `read_doc_bytes`). Resolve once per `walk_doc` and per
  `read_doc_bytes` call and pass the root down: the check-then-use comments there depend on
  one root. Replace `SUMMARIES` and `planning/summary/store.rs`'s `STORE_DIR` with
  `DocsRoot::summaries()`.
- `planning/problems.rs` (the `doc-missing` problem names the resolved root),
  `planning/problems/features.rs`, `planning/problems/plans.rs`, `planning/xref.rs`,
  `planning/paths/scan.rs`, `planning/briefs.rs`.
- `planning/summary/evaluate.rs` (`same_source` tests `of.starts_with("doc/")`),
  `planning/summary/format/front.rs`.
- `planning/guidance/*`: `address.rs`, `opening.rs` (it builds the
  `/loom-plan:pressure <root>/plans/...` opening line), `start.rs`. Rust-rendered guidance
  names the resolved root.
- `{{DOCS}}` placeholder. In `planning/guidance/text/common_brief.md` and the `summary_*.md`
  texts, replace path mentions of `doc/` with `{{DOCS}}/`. Substitute it where they are
  rendered: `guidance/brief.rs` (`summary_brief()` and the common-brief renderer gain a
  `&DocsRoot` parameter) and `plan_server/summaries/codex_spawner.rs::render_prompt` (gains
  `&DocsRoot`; it already replaces `{{NAME}}` placeholders). Update their test callers
  (`planning/guidance/tests.rs`, `codex_spawner_tests.rs`, `codex_spawner/launch_tests.rs`)
  by passing `&DocsRoot::default()` only. The sentence in `common_brief.md` that says
  "`doc/` or `docs/`" becomes: under `doc/` or `docs/` (this project's docs root is
  `{{DOCS}}`). Add a test that no rendered text keeps a `{{DOCS}}` token.
- `plan_server`: `run/commit.rs` and `run/changes.rs` (the pathspec guard and
  `is_summary_temp`), `review/compare.rs` (`-- doc/` pathspecs in `git diff` and
  `git ls-files`), `trace/settle_commit.rs`, `search/index.rs`, `files/validate.rs`,
  `files/tree/knowledge.rs`, `files/texts.rs`, `files/doc.rs`, `run/abandon/plan.rs`,
  `chat/drafts/delete.rs`, `pressure/recover.rs`, `pressure/routes.rs`,
  `concept/delta.rs`, `chat/kickoff_*`, and anything under `plan_server/live/` or
  `plan_server/collab/` the sweep finds.
- Callers of the SEAMS functions where w1b passed `&DocsRoot::default()` in your territory:
  the orchestrator lists them in your follow-up if any remain.
- Take the root from the request's repo root (`PlanContext` holds one `root`), resolved once
  per request with `docs_root_for`.

## Wire additions

1. `ServerInfo` (`plan_server/wire/server.rs`, `deny_unknown_fields`) gains
   `pub docs_root: String`, always serialized. Fill it in `plan_server/context.rs::server_info`
   (the only literal): `docs_root_for(&self.root)`, and on error `tracing::warn!` and
   `"doc"`.
   - Add `"docs_root": "doc"` to `web/src/plan/api/fixtures/server-info.json`,
     `web/src/plan/api/fixtures/server-info-hosted.json` (both pinned by tests in
     `wire/server.rs`), `loom/src/plan_server/wire/fixtures/hello.json` (pinned), and the web
     `web/src/plan/api/fixtures/hello.json`.
   - `serverInfoSchema` (`web/src/plan/api/schema.ts`, a `z.strictObject`) gains
     `docs_root: z.string().nullish()`, as `summaries_auto` is declared. Not `z.string()`:
     production `web/src/plan/help/sample.ts` parses a literal without it at import, and test
     kits build typed `ServerInfo` literals.
2. `ConfigEntry` (`commands/status/web/config_api/wire.rs`) gains
   `#[serde(skip_serializing_if = "Option::is_none")] pub note: Option<String>`.
   - `config_api/entries.rs`: `all` and `entry` gain a `base: &Path` parameter (the project
     root `payload` and `apply_update` already receive). Compute the note only for
     `docs.root`: resolve with `resolve_docs_root(base, docs_root_preference(base)?.as_ref())`.
     On `mismatch`: `this project keeps its docs in <root>/; run loom docs move <preference>
     to move them`. On any resolver error (a conflict, an invalid preference): the error
     message, so the payload still renders. Otherwise none.
   - `web/src/api/config.ts`: the entry schema is a non-strict `z.object`, which silently
     drops undeclared keys; add `note: z.string().optional()`.
   - Regenerate `web/src/api/fixtures/config.json`: run
     `REGEN_FIXTURE=<abs path> cargo test --manifest-path loom/Cargo.toml --lib
     the_config_fixture_matches_a_real_payload`, then `node_modules/.bin/oxfmt
     src/api/fixtures/config.json` from `web/`. The fixture must now list `docs.root`.
   - `web/src/components/settings-model.test.ts` asserts the exact section list
     `["update","context","pressure","models","plan"]` (the codex section is gone with
     `PLAN-remove-legacy-codex-lane.md`); append `"docs"` and change the
     test name from five to six sections. Change nothing else in it.
   - The frozen `config_api/docs_root_contract_tests.rs` (`config-note-on-mismatch`) calls
     `super::payload(base)`; make it pass.

## Rules

- Behaviour for a checkout whose only tree is `doc/` must not change. Existing tests that
  assume `doc/` keep passing untouched, so never edit their assertions.
- Add focused unit tests for:
  - `classify_write` and `to_doc_rel` under a `docs` root;
  - the commit pathspec guard refusing `doc/x.md` when the root is `docs`;
  - `same_source` under a `docs` root.
- Run `cargo test --manifest-path loom/Cargo.toml --lib planning::`, `--lib plan_server::`,
  `--lib commands::status::web::config_api`, and from `web/`
  `node_modules/.bin/vitest run src/api src/plan/api src/components` and
  `node_modules/.bin/tsc -b --noEmit`. Never the full suite.
- Files stay under 400 lines and functions under 50; split rather than grow a ledger row.
- Report:
  - files changed;
  - every site you left as `doc` and why (doc comments, test-only);
  - literals you found outside your territory.

  Record surprises with `loom memory note`.

# live-versions W1: hidden refs, records and triggers

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` (the
`live::versions` block and `LiveEvent`), the plan's D4 and D5,
`doc/product/planner-collaboration/section_07.md` in full, and the "interface-drift:" memories
(records store registration, feature deletion hook, `plan.version_pause_secs` setting) first. You own
only the files listed for W1. W2 writes the routes in parallel against the API pinned in
common.md and the plan's CONTRACT SURFACE line.

## Grounding

- Git runner: `loom/src/git/runner.rs` `run_git_with_env(args, env, repo_root)` (sets `LC_ALL=C`,
  bounded timeout). Private index precedent: `loom/src/stage_cache/base_checkout.rs:227`
  (`GIT_INDEX_FILE`). Blob size guard precedent: `loom/src/plan_server/files/diff.rs` (`cat-file
  -s` against 1 MiB before `cat-file blob`, `./` revision expressions).
- Feature of a document and standalone plans: `planning::paths` / the `Project` model
  (`loom map --find-all feature_of` or `rg -n "fn feature" loom/src/planning`).

## What to build (`loom/src/plan_server/live/versions/`)

- `git.rs`: `ref_for(scope) -> String` (`refs/loom/versions/features/<feature>` or
  `refs/loom/versions/plans/<plan-stem>`, validated with `git check-ref-format`; a slug that
  fails is an error, never sanitized into another feature's ref); `commit_version(root, scope,
  rel, text) -> Result<String>`: `git hash-object -w --stdin`, a private index file in a
  `tempfile` directory (`GIT_INDEX_FILE`), `read-tree <previous version commit>` (none for the
  first), `update-index --add --cacheinfo 100644,<blob>,<rel>` (or `--force-remove` for a
  removal marker), `write-tree`, `commit-tree -p <previous>` with author and committer set by
  environment to "loom planner" and a fixed address, message `<kind> <rel>`, then `update-ref
  <ref> <new> <old>` (compare-and-swap; on a lost race re-read and retry once). Never touch
  `HEAD`, the user's index or the working tree. `blob_text(root, commit, rel)` with the 1 MiB
  guard. `delete_scope(root, scope)`: `update-ref -d`.
- `store.rs`: `pub const SCHEMA: records::schema::SchemaPart` added with one line to
  `records::schema::all_parts()` (whole-schema creation, no migration), every table carrying a
  `feature TEXT` column (empty for a standalone plan) listed in `feature_tables`, so plan 1's
  deletion removes the rows; access through `Records::of(ctx)` `read`/`write`:
  `live_versions(id TEXT PRIMARY KEY /*commit*/, feature, scope, path, kind TEXT, cause TEXT, made_at
  INTEGER, added INTEGER, removed INTEGER, turn TEXT, chat TEXT, restored_from TEXT, block_start
  INTEGER, block_end INTEGER)`, index on `(scope, path, made_at DESC)`;
  `live_version_people(version_id, feature, role TEXT /*contributor|asker|restorer|settler|
  suggester|accepter*/, kind TEXT /*person|claude|repository*/, person_id, chat)`;
  `live_version_spans(version_id PRIMARY KEY, feature, spans BLOB)`; `live_last_versions(feature,
  scope, path, version_id, text_hash, PRIMARY KEY (scope, path))`. An `Author::Suggestion` span
  credits the suggester as contributor and the accepter as accepter.
- `spans.rs`: D4 encoding of `Vec<AuthorSpan>` as a compact binary blob (varint length plus an
  author table index), never Yjs; `last_writer(spans, range) -> Author`.
- `mod.rs`: `Versions` with the common.md API and the CONTRACT SURFACE's `for_tests`, `timeline`,
  `compare`, `latest`, `changed_since`, `restore`, `delete_feature`. `latest` and `changed_since`
  consider hidden-ref versions and the branch's commits touching the path (plan 3 marks approvals
  stale with them). `make` returns `None` when the text's hash equals
  `live_last_versions.text_hash`. Line counts from `text::diff::hunks` over lines.
  `timeline` merges the SQLite rows with the checked-out branch's commits touching the path
  (`git log --format=%H%x1f%an%x1f%at%x1f%s -n <limit> HEAD -- ./<path>`) newest first, 50 per
  page, filters by kind and person; Commit rows carry the author, short id and message.
  `compare(path, from, to)` returns both texts and the passages of `to` changed since `from`,
  each named by `spans::last_writer` over the `to` side's spans (the current side uses the live
  document's spans when open). `restore` keeps the current `Settled:` line (find it in the
  current text and splice it into the restored text at the same line position), refuses a
  locked plan, recreates a removed document at its last path through `disk_io::write_text`,
  applies through `LiveDocs::apply_as(path, Person(by), text)` and makes a `Restore` version.
- `triggers.rs`: subscribes to `LiveEvents`: `Written` with reason `LastClose` → `make(Edit
  { LastClose })`; other `Written` arm a per-path pause timer (`HostedConfig.version_pause`, plan 1's `plan.version_pause_secs`, default 45 s)
  that makes `Edit { Pause }` when it expires without a newer `Written`; `TurnStarted` → `Edit
  { TurnStart }` for every open document of the turn's feature (the pre-turn write ran first);
  `TurnEnded` → `ClaudeTurn` for each changed path; `BeforeMerge` → `Edit { BeforeMerge }` from
  the event's text; `Merged` with `Author::Repository` → `RepositoryChange`; `Removed` → `Edit
  { Removed }` from `last_text`; `Moved` → the next version of `to` follows the last of `from`
  (store the old path in its row). Timers run on one thread `loom-plan-versions`; git work never
  runs on the emitting thread.
- Clearing a feature (a new feature takes a missing feature's name): `records::on_feature_deleted(ctx, "live-versions", ..)` runs `delete_scope`
  for the feature's hidden ref (the rows are already gone through `feature_tables`).

## Tests

`tests.rs` and `git_tests.rs` over a TempDir repository with isolated git config: chains of
versions, a lost update-ref race, removal markers, branch commits merged into the timeline,
paging, kind and person filters, spans round trip, pause timer with an injected clock. Contract
tests in `versions/contract_tests.rs` exist; never edit them.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::versions::` passes.

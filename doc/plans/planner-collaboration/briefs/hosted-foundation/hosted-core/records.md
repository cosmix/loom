# hosted-core / records — the SQLite records store

Read `../common.md` first. Section 09 "Records and retention" is your contract, with the
metaplan's "Where things are kept". The crate `rusqlite` (feature `bundled`) is added by the stage
foundation.

## You own

`loom/src/plan_server/records/` — `mod.rs` (`Records`, `on_feature_deleted`), `schema.rs`
(`SchemaPart`, `FeatureTable`, `all_parts()`, the hash), `people.rs` (the `people` table and its
functions), `deletion.rs` (`clear_rows`, `clear_feature`), and `*_tests.rs` beside them
(`deletion_tests.rs`, `people_tests.rs`, `records_tests.rs`).

## The store

- `Records::open(dir, parts)` opens `<dir>/records.sqlite`. Before opening, refuse a path whose
  final component is a symlink (`symlink_metadata`), so the file cannot be redirected out of the
  0700 runtime directory. Set `PRAGMA journal_mode=WAL`, `foreign_keys=ON`,
  `busy_timeout=5000`, then create the file with mode 0600 (set the process umask-independent
  mode with `std::fs::set_permissions` after creation, and on the `-wal` and `-shm` files once
  they exist).
- The schema is kept part by part: `all_parts()` returns every module's `SchemaPart` (`people`
  only; later stages and plans add one line each). A part's hash is the SHA-256 (`sha2`,
  already a dependency) of its name and SQL. A `meta(key TEXT PRIMARY KEY, value TEXT)` table
  holds `part:<name>` = the hash and `tables:<name>` = the comma-separated tables that part's SQL
  created (read from `sqlite_master` before and after running it). A table whose name starts with
  `sqlite_` (for example `sqlite_sequence`, created by `AUTOINCREMENT`) is never listed for a
  part, because SQLite refuses to drop it.
- Open sequence. SQLite refuses `VACUUM` inside a transaction, so the order is fixed:
  1. Read `meta` and compute the part diff with no transaction open: a listed part with no stored
     hash is new; a part whose hash matches is used as is; a part whose hash differs, and a
     stored part no longer listed, is reset (its recorded tables are dropped, and their indexes
     with them; if the part is still listed it is created afresh).
  2. When any drop is needed, write a copy of the whole database first with
     `VACUUM INTO ?1` (a bound parameter, a file name that does not exist yet:
     `records.sqlite.<UTC yyyymmddThhmmssZ>.old`, with `-2`, `-3` appended until the name is
     free, because `VACUUM INTO` refuses an existing file). Set the copy to mode 0600 (it is
     created 0644). Adding a part alone writes no copy.
  3. Open one transaction, apply the drops and creations, update `meta`, commit.

  A copy that fails (the directory is not writable, the disk is full) makes `open` return the
  error before step 3: no table is dropped and `meta` is unchanged, so the planner refuses to
  start and the operator still holds every row. `open` runs after `run_hosted` holds the planner
  lock, so no second process reads or writes the store meanwhile.

  The caller gets the reset part names and the copy's path for the start line
  (`pub fn open(..) -> Result<Records>` plus `pub fn reset_parts(&self) -> &[String]` and
  `pub fn backup(&self) -> Option<&Path>`, an absolute path inside the runtime directory); the
  config worker puts both in `OpEvent::Start`'s `records_reset` and `records_backup`. A part's SQL must not reference another part's tables
  (no cross-part foreign keys), so a reset stays local; add a unit test that fails on a
  `REFERENCES` to a table outside the part. No migration code, per the project's `CLAUDE.md`.
- One `rusqlite::Connection` behind a `Mutex`. The closures return the caller's own error type:

  ```rust
  pub fn read<T, E>(&self, f: impl FnOnce(&rusqlite::Connection) -> Result<T, E>)
      -> anyhow::Result<T> where E: Into<anyhow::Error>;
  pub fn write<T, E>(&self, f: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T, E>)
      -> anyhow::Result<T> where E: Into<anyhow::Error>;
  ```

  `read` runs the closure on the connection; `write` runs it inside a transaction, commits on
  `Ok` and rolls back on any `Err`. Add context naming the operation to every error. A poisoned
  mutex is recovered (`into_inner`), because every write is a committed or rolled-back
  transaction. Unit tests: a write closure returning an `anyhow::Error` rolls back, and one
  returning a `rusqlite::Error` rolls back.
- `Records::of(ctx)` returns `ctx.hosted().map(|h| Arc::clone(&h.records))` (the gate worker adds
  `Hosted`; write against the pinned shape).
- The hook lists live inside `Records` (there is no extension map on the context): one
  `Mutex<Vec<(&'static str, Arc<dyn Fn(..) + Send + Sync>)>>` for feature deletion and one for
  new people. `on_feature_deleted(ctx, name, hook)`: the `name` labels the warning logged when
  the hook panics, and registering the same `name` again replaces the earlier hook. Registering
  in solo is a no-op, because `Records::of` is `None`. A runner copies the
  `Arc`s out of the mutex before it calls them (a hook may register another hook), calls each in
  registration order under `catch_unwind`, and on a panic emits `OpEvent::Warning` naming the
  hook's `name`; the other hooks still run.

## People

```sql
CREATE TABLE people (
  id TEXT PRIMARY KEY, display_name TEXT NOT NULL, email TEXT, avatar TEXT,
  groups_json TEXT NOT NULL, first_seen TEXT NOT NULL, last_seen TEXT NOT NULL);
CREATE INDEX people_email ON people(lower(email));
```

`upsert_person` inserts or updates every field and `last_seen`, returning `true` when the row is
new and also when the update changes the person's email (so pending invitations can match an
email the provider sends late). `pub fn on_new_person(ctx: &PlanContext, hook: Box<dyn Fn(&PlanContext, &Person) + Send +
Sync>)` appends a hook to the new-person list in `Records` (no name, so no replacement; a panic is
logged as "new-person hook") and `pub fn new_person_seen(ctx: &PlanContext, person: &Person)`
runs them in registration order under the same `catch_unwind` runner; the gate worker calls
`new_person_seen` whenever `upsert_person` returns `true`. Stage membership-and-roles turns pending
invitations into memberships there. An open-planner nickname is a `display_name` update through
the same function. `suggest` matches a case-insensitive prefix of display name or email, ordered
by display name, at most `limit` rows. `last_seen` returns the stored instant. Times are RFC 3339
UTC strings.

Lookups by id, for later plans that hold a `PersonId` and need the person:

```rust
pub fn get(records: &Records, id: &PersonId) -> anyhow::Result<Option<Person>>;
pub fn get_many(records: &Records, ids: &[PersonId]) -> anyhow::Result<Vec<Person>>;
```

Both rebuild the `Person` from the row, including `groups` from `groups_json`. `get_many` returns
the people it finds in the order of `ids` and skips an unknown id. Unit tests: an unknown id gives
`None`; groups round-trip; `get_many` keeps the input order and skips unknown ids.

## Clearing a feature's records (`deletion.rs`)

The rule (the plan's Decision 10, section 02 "Deleting a feature"): nothing deletes a feature's
records when its directory leaves the checkout. A missing feature is hidden by the access check
(the membership-and-roles stage), and its rows come back into view when the directory returns.
Do not watch the tree or run git here.

- `pub fn clear_rows(records: &Records, parts: &[SchemaPart], feature: &str) -> anyhow::Result<usize>`
  deletes the rows of every `FeatureTable` of every part in `parts` for `feature` in one `write`
  transaction and returns the number of rows deleted. The table and column names come from the
  parts' `&'static str` values, never from input.
- `pub fn clear_feature(ctx: &PlanContext, name: &str) -> anyhow::Result<()>` calls
  `clear_rows(&records, &all_parts(), name)`, then runs every hook registered with
  `on_feature_deleted`, then
  `oplog::emit(&OpEvent::Note { message: "records of feature <name> cleared: a new feature took its name" })`.
  Its only caller is feature creation (membership-and-roles), when a new feature's directory
  appears with a pending creation under a name that still has rows.
- Hooks registered with `on_feature_deleted(ctx, name: &'static str, hook)` live in `Records`
  (above); a panicking hook is caught and logged, so one bad hook cannot stop the others (the
  plan-server knowledge records that batch hooks have no such guard).

## Contracts this worker's code must pass

`records-schema-change-resets-only-its-part` and `records-kept-until-cleared` (see the plan). The
second opens `Records` on a `TempDir` with two test parts, each with a `FeatureTable`, writes rows
for two features, reopens (rows kept), calls `clear_rows` for one feature (only its rows go), and
needs no `PlanContext`. The proof that a feature directory removed from the checkout keeps its
rows is the membership-and-roles contract `missing-feature-hidden-then-returns`.

Unit tests cover the symlink refusal, the 0600 mode of the database and of the `.old` copy, the
open sequence (no `VACUUM` inside a transaction; a second open within one second picks a free
copy name; a copy that fails, forced by making the directory read-only after the first open, returns `Err` and a later open with the original parts finds every row and the old hashes), that `sqlite_sequence` is never recorded for a part, rollback on a failing write
closure, `upsert_person` returning `true` for a new row and for a changed email and `false`
otherwise, `suggest`'s prefix matching, and the hook runner (registration order, replacement by
name, a panicking hook does not stop the next; these use a context from
`tests::support::serve_hosted(HostedConfig::for_tests(..))`). Tests that run git use a `TempDir`
repository with isolated git config.

## Report

The final per-part reset rule, the copy's naming, and the hooks' order and error handling in
`clear_feature`.

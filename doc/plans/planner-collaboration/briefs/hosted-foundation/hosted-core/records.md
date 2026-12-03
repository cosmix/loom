# hosted-core / records — the SQLite records store

Read `../common.md` first. Section 09 "Records and retention" is your contract, with the
metaplan's "Where things are kept". The crate `rusqlite` (feature `bundled`) is added by the stage
foundation.

## You own

`loom/src/plan_server/records/` — `mod.rs` (`Records`, `on_feature_deleted`), `schema.rs`
(`SchemaPart`, `FeatureTable`, `all_parts()`, the hash), `people.rs` (the `people` table and its
functions), `deletion.rs` (`clear_feature`), and `*_tests.rs` beside them.

## The store

- `Records::open(dir, parts)` opens `<dir>/records.sqlite`. Before opening, refuse a path whose
  final component is a symlink (`symlink_metadata`), so the file cannot be redirected out of the
  0700 runtime directory. Set `PRAGMA journal_mode=WAL`, `foreign_keys=ON`,
  `busy_timeout=5000`, then create the file with mode 0600 (set the process umask-independent
  mode with `std::fs::set_permissions` after creation, and on the `-wal` and `-shm` files once
  they exist).
- The schema is kept part by part: `all_parts()` returns every module's `SchemaPart` (today
  `people` only; later stages and plans add one line each). A part's hash is the SHA-256 (`sha2`,
  already a dependency) of its name and SQL. A `meta(key TEXT PRIMARY KEY, value TEXT)` table
  holds `part:<name>` = the hash and `tables:<name>` = the comma-separated tables that part's SQL
  created (read from `sqlite_master` before and after running it). On open, in one transaction:
  a listed part with no stored hash is created; a part whose hash matches is used as is; a part
  whose hash differs, and a stored part no longer listed, has its recorded tables dropped (their
  indexes go with them) and, if listed, is created afresh. Before the first drop, write a copy of
  the whole database with `VACUUM INTO 'records.sqlite.<UTC yyyymmddThhmmssZ>.old'` (mode 0600),
  so nothing is lost without a copy; adding a part alone writes no copy. The caller gets the
  reset part names and the copy's path for the start line (`pub fn open(..) -> Result<Records>`
  plus `pub fn reset_parts(&self) -> &[String]` and `pub fn backup(&self) -> Option<&Path>`). A
  part's SQL must not reference another part's tables (no cross-part foreign keys), so a reset
  stays local; add a unit test that fails on a `REFERENCES` to a table outside the part. No
  migration code, per the project's `CLAUDE.md`.
- One `rusqlite::Connection` behind a `Mutex`. `read` runs the closure on the connection; `write`
  runs it inside a transaction and commits, rolling back on error. Map `rusqlite::Error` to
  `anyhow` with context naming the operation. A poisoned mutex is recovered
  (`into_inner`), because every write is a committed or rolled-back transaction.
- `Records::of(ctx)` returns `ctx.hosted().map(|h| Arc::clone(&h.records))` (the gate worker adds
  `Hosted`; write against the pinned shape).

## People

```sql
CREATE TABLE people (
  id TEXT PRIMARY KEY, display_name TEXT NOT NULL, email TEXT, avatar TEXT,
  groups_json TEXT NOT NULL, first_seen TEXT NOT NULL, last_seen TEXT NOT NULL);
CREATE INDEX people_email ON people(lower(email));
```

`upsert_person` inserts or updates every field and `last_seen`, returning `true` when the row is
new. `pub fn on_new_person(ctx: &PlanContext, hook: Box<dyn Fn(&PlanContext, &Person) + Send +
Sync>)` registers a hook (same extension-slot pattern and `catch_unwind` as the deletion hooks) and
`pub fn new_person_seen(ctx: &PlanContext, person: &Person)` runs them; the gate worker calls
`new_person_seen` when `upsert_person` returns `true`. Stage membership-and-roles turns pending
invitations into memberships there. An open-planner nickname is a `display_name` update through the same function. `suggest`
matches a case-insensitive prefix of display name or email, ordered by display name, at most
`limit` rows. `last_seen` returns the stored instant. Times are RFC 3339 UTC strings.

## Clearing a feature's records (`deletion.rs`)

The rule (the plan's Decision 10, section 02 "Deleting a feature"): nothing deletes a feature's
records when its directory leaves the checkout. A missing feature is hidden by the access check
(the membership-and-roles stage), and its rows come back into view when the directory returns.
Do not watch the tree or run git here.

- `pub fn clear_feature(ctx: &PlanContext, name: &str) -> anyhow::Result<()>`: delete the rows of
  every `FeatureTable` of every part for `name` in one `write` transaction, then run every hook
  registered with `on_feature_deleted`, then
  `oplog::emit(&OpEvent::Note { message: "records of feature <name> cleared: a new feature took its name" })`.
  Its only caller is feature creation (membership-and-roles), when a new feature's directory
  appears with a pending creation under a name that still has rows.
- Hooks registered with `on_feature_deleted` live in `ctx.extensions()` (one typed slot holding a
  `Mutex<Vec<..>>`); a panicking hook is caught with `catch_unwind` and logged, so one bad hook
  cannot stop the others (the plan-server knowledge records that batch hooks have no such guard).

## Contracts this worker's code must pass

`records-schema-change-resets-only-its-part`, `records-kept-until-cleared` (see the plan). Unit
tests cover the symlink refusal, the 0600 mode, rollback on a failing write closure, and
`suggest`'s prefix matching. Tests that run git use a `TempDir` repository with isolated git
config.

## Report

The final per-part reset rule, the copy's naming, and and the hooks' order and error handling in `clear_feature`.

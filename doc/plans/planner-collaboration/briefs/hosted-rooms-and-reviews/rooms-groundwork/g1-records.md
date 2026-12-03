# rooms-groundwork G1: record tables, document key, event bus

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` in full first
(`## Records`, `## Shared Rust interfaces`, `## Module layout`), then the drift notes your prompt
carries: where they name a landed plan 1 or plan 2 symbol differently, the landed name wins. You
own only the files listed for G1 in the stage table.

## Before coding

- `loom map --outline loom/src/plan_server/records/schema.rs` and read `all_parts()` and one
  existing `SchemaPart` (plan 1's people part or its roles part with `role_grants`): copy its form exactly, including how
  `feature_tables` is written. Read plan 1's records tests to see how a test opens the store on a
  `TempDir` file; the contract tests use the same constructor.
- `loom map --find-all plan_slug` and read `loom/src/planning/slug.rs`, then the summary engine's
  same-source rule (`loom map --find-all same_source`, `planning/summary/evaluate.rs`): a plan is
  identified by its slug whatever its lifecycle prefix (`PLAN-`, `IN_PROGRESS-PLAN-`, `DONE-PLAN-`,
  and the others `planning::kinds` knows) and whether it sits in `archive/`.

## What to build

1. `loom/src/plan_server/collab/mod.rs`: `pub mod doc_key; pub mod events; pub mod rooms; pub mod
   comments; pub mod reviews; pub mod inbox;` plus `#[cfg(test)] mod tests;`. Declare `pub mod
   collab;` once in `loom/src/plan_server/mod.rs`.
2. Each of `collab/{rooms,comments,reviews,inbox}/mod.rs` declares `pub mod records;` only; later
   stages add their own lines.
3. Each `records.rs`: `pub const SCHEMA: SchemaPart` holding exactly the `CREATE TABLE` and
   `CREATE INDEX` statements of common.md for that part, with every table in `feature_tables`
   under its `feature` column. Then typed row structs and functions over `&rusqlite::Connection`
   (reads) and `&rusqlite::Transaction` (writes), bound parameters only:
   - rooms: the CONTRACT SURFACE functions in the stage description (`insert_chat`,
     `insert_message` assigning `seq` as max + 1 inside the transaction, `set_message_state`,
     `insert_turn`, `messages`, `turns`), plus `chat(conn, id)`, `chats_of(conn, feature)`,
     `set_chat_state`, `set_chat_session`, `end_chat`, `update_turn(tx, id, outcome, ended_at,
     stopped_by, items_json)`, `running_turns(conn)`, `insert_prompt`, `answer_prompt`,
     `open_prompts(conn)`, `queued(conn, chat)` (Queued and WaitingForClaude in `seq` order),
     `insert_returned`, `take_returned(tx, chat, person)`. Enums `MessageState`, `TurnOutcome`,
     `PromptAnswer::{Allowed, Denied, Stopped, Withdrawn, Timeout, TurnEnded}` with `as_str` /
     `parse` matching the column comments; an unknown stored string is an error, never a panic.
   - comments: `insert_thread`, `thread`, `threads_of(conn, feature, doc_key: Option<&str>)`,
     `set_anchor(tx, id, start, end, version, placement)`, `set_state(tx, id, state, by, at)`,
     `touch(tx, id, at)`, `insert_comment`, `comments_of(conn, thread)`, `edit_comment`,
     `delete_comment` (sets `deleted`, keeps the row), `insert_suggestion`, `suggestion`,
     `answer_suggestion`, `rekey_doc(tx, feature, old_key, new_key, new_path)`. Enums `ThreadKind`,
     `Placement`, `ThreadState`, `SuggestionState`.
   - reviews: `insert_request`, `requests_of(conn, feature, doc_key)`, `withdraw(tx, id, by,
     reason, at)`, `insert_answer`, `answers_of(conn, feature, doc_key)`, `insert_snapshot`,
     `snapshot(conn, version)`; row types `RequestRow` and `AnswerRow` (the reviews contracts use
     them); enums `Verdict::{Approve, Changes}`, `WithdrawReason::{Owner, CannotComment}` (`cannot_comment`: the reviewer's effective role
     dropped to viewer, shown "withdrawn: can no longer comment").
   - inbox: `set_read(tx, person, feature, key, read_at: Option<&str>)`, `reads(conn, person)`,
     `set_seen(tx, person, feature, doc_key, doc_path, version, at)`, `seen(conn, person,
     feature)`.
4. Add one line per part to `records::schema::all_parts()` in plan 1's form, so the wiring checks
   find `collab::rooms::records::SCHEMA`, `collab::comments::records::SCHEMA`,
   `collab::reviews::records::SCHEMA` and `collab::inbox::records::SCHEMA` there.
5. `collab/doc_key.rs`: `pub fn doc_key(rel: &Path) -> String` returning `plan:<slug>` for a
   plan document (any lifecycle prefix, inside or outside `archive/`) and `path:<rel>` for every
   other path; it never panics (non-UTF-8 components are rendered lossily).
6. `collab/events.rs`: `CollabKind`, `CollabEvent`, `CollabEvents` exactly as common.md pins them.
   `CollabEvents::of(ctx)` gets or initialises a `collab_events: Slot<CollabEvents>` field you add
   to `Services` in `loom/src/plan_server/services.rs` (there is no extension map; use
   `Slot::get_or_init`, and copy how plan 2's `live` slot is declared); `emit` calls each subscriber in
   `std::panic::catch_unwind(AssertUnwindSafe(..))` and logs a panic with `tracing::error!`
   without the event's text.

## Tests (`collab/tests.rs` and a `#[cfg(test)]` module per `records.rs`)

Round trips for every function on a `TempDir` store; `seq` increases per chat and is unique under
two inserts in one transaction; an unknown state string is an error; `doc_key` cases for every
lifecycle prefix; a panicking subscriber does not stop the next one. Names
`test_<action>_<condition>`.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::` and
`--lib plan_server::records::` pass, `cargo clippy --all-targets -- -D warnings` is clean for your
files, and every file is under 400 lines (split `rooms/records.rs` into `records.rs` plus
`records/` submodules if it grows past it). Report the functions you added beyond this list.

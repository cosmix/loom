# live-spike W2: the yrs merge core

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` and the plan's
Decision D1 first. You own only the files listed for W2. W1 writes `live/text/` in parallel;
use its signatures from common.md as pinned and do not edit its files.

## Module wiring

- `loom/src/plan_server/mod.rs`: add `pub mod live;` in alphabetical order.
- `loom/src/plan_server/live/mod.rs`: `pub mod merge; pub mod text;` and a module doc that says
  live documents exist only in memory and are rebuilt from the file (no Yjs persistence).
- `merge/mod.rs`: `pub use fork::{Base, DiskMerge, merge_disk, new_doc};` plus test modules
  (`tests`, `fuzz_tests`, `contract_tests`, `interop_tests`; the last two are written by others,
  declare them only).

## What to build (`merge/fork.rs`)

- `pub fn new_doc(text: &str) -> yrs::Doc`: `Options { offset_kind: OffsetKind::Utf16,
  skip_gc: true, ..Default::default() }`, one `TextRef` named `"text"` holding `text`. Read the
  `yrs` version `cargo add` resolved (`loom/Cargo.lock`) and its docs under `~/.cargo/registry`
  for the exact names; never recall them. The browser's `y-codemirror.next` indexes text by
  JavaScript string (UTF-16) index; byte offsets would misplace every edit after a non-ASCII
  character.
- `pub struct Base` holding the document's text and a `yrs::Snapshot` at the last disk sync;
  `Base::capture(doc)`.
- `pub fn merge_disk(doc: &Doc, base: &Base, disk: &str, client: u64) -> Result<DiskMerge>`:
  D1. Build a fork: a new `Doc` with client id `client`, same options, fed with the state of
  `doc` at `base`'s snapshot (`encode_state_from_snapshot`); compute
  `live::text::diff::hunks(&base.text, disk)`; apply them to the fork in reverse order,
  converting byte offsets to UTF-16 indices; encode the fork's changes since the snapshot state
  vector; apply that update to `doc`; return it in `DiskMerge.update` for broadcasting.
  `collisions`: ranges (byte offsets in the merged text) where a hunk of base→disk overlaps a
  hunk of base→(live text before the merge), mapped into the merged text.
- If the snapshot fork cannot be built with the resolved `yrs` (missing API, or a contract
  fails), implement the fallback and say so in your report: map each base→disk hunk through the
  hunks of base→live with `live::text::position::map_range` and apply the mapped edits to `doc`
  directly in one transaction with origin `client`; a mapped range that collides with a
  person's edit keeps the person's text and inserts the disk text after it.
- Errors with `anyhow` and context; no panics on any input; never mutate `doc` except by
  applying the returned update (fork path) or the one transaction (fallback).

## Tests

- `tests.rs`: build, capture, merge with no concurrent edit, merge after a concurrent insert
  before/inside/after the hunk, a deleted paragraph, a whole-file replacement (still minimal
  hunks), multi-byte text.
- `fuzz_tests.rs`: seeded (fixed seeds, small xorshift) simulation: one server doc, 10 client
  docs exchanging updates through a shuffled queue, random inserts of unique tokens and deletes,
  and 20 disk changes produced from the server's base text; after delivery of everything all docs
  converge, and every token inserted by a client or a disk change is present unless a later
  delete removed it (track deletes). Print the merge time for a 1 MiB document with 10 typists
  (`eprintln!`), which the orchestrator records; do not assert a time.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::merge::` passes for your
tests. Report: the approach used (fork or fallback) and why, the yrs API names used, the timing
printed.

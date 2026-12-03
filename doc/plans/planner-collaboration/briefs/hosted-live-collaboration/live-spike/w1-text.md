# live-spike W1: the pure text module

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` first. You own
only the files listed for W1 in the stage table. No git, no `.loom/` paths.

## What to build

`loom/src/plan_server/live/text/` with no `yrs` dependency, used by the disk merge, the offline
return, position mapping for plan 3's comment anchors, and version attribution.

- `mod.rs`: `pub mod diff; pub mod merge3; pub mod position;` plus `#[cfg(test)] mod tests;`
  and `#[cfg(test)] mod contract_tests;` (the contract file exists already, written before you
  start; never edit it).
- `diff.rs`: `pub struct Hunk { pub old: Range<usize>, pub new: Range<usize> }` and
  `pub fn hunks(old: &str, new: &str) -> Vec<Hunk>`. Use the `similar` crate (already added):
  a line diff (`TextDiff::configure().algorithm(Algorithm::Patience).deadline(...)` with a
  100 ms deadline), then a word-level refinement inside each changed line run, so a one-word
  edit yields a one-word hunk. Ranges are byte offsets and must lie on char boundaries of their
  text (`str::is_char_boundary`); merge adjacent hunks. Applying the hunks in order to `old`
  must give `new` exactly (write that as a helper `apply(old, &hunks, new) -> String` used by
  tests).
- `merge3.rs`: `pub struct Merge3 { pub text: String, pub overlaps: Vec<Range<usize>> }` and
  `pub fn merge3(base: &str, ours: &str, theirs: &str) -> Merge3`. Hunks of base→ours and
  base→theirs; non-overlapping hunks both apply; identical hunks apply once; overlapping hunks
  keep both sides, theirs first then ours, and the result range covering both goes in
  `overlaps`. Never drop either side. "ours" is the returning tab's text; "theirs" is the live
  document's.
- `position.rs`: `Bias`, `Mapped`, `MappedRange`, `map_offset`, `map_range`, `rematch_quote`
  as pinned in common.md, implementing section 04's "Positions follow edits": a position outside
  every hunk moves by the length deltas before it; a position inside a hunk whose old text is
  replaced moves to where the words around it are found in the new text of that hunk (search the
  hunk's new text for the longest run of the old words containing the position, at least one
  whole word), otherwise to the start of the replacement; a range whose whole text was deleted
  and not found again is `Removed`. `map_range` returns `Kept` when both ends moved only by
  deltas, `Moved` otherwise. `rematch_quote(text, quote, hint)` finds the occurrence of `quote`
  nearest `hint`, then falls back to the longest common run of its words (at least half of
  them), else `None`.

## Tests

`tests.rs`: table tests for each function including empty texts, CRLF, multi-byte characters,
a hunk at the start and at the end, and 200 seeded random edit pairs (a small xorshift with fixed
seeds, no new crate) asserting `apply(old, hunks(old, new)) == new` and char boundaries.
Names `test_<action>_<condition>`. Keep each file under 400 lines and each function under 50.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::text::` compiles your
module; you run only your module's tests (Codex: compile only, the orchestrator runs them).
Report the public signatures you wrote and any deviation from common.md.

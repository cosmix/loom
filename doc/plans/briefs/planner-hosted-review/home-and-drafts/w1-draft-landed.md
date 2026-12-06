# W1: committed kickoff drafts land; Delete for good spares committed work

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decisions D1 and D2).

You are a codex unit. Run no git command that changes state and touch no `.loom/` path. Run only
the tests named below.

## Files you own

- `loom/src/plan_server/chat/drafts/store.rs`
- `loom/src/plan_server/chat/drafts/delete.rs`
- `loom/src/plan_server/chat/tests_dispatch/drafts.rs` (additions only)
- `loom/maintainability-baseline.txt` (lower your own rows only)

## Problem

`Files::landed` (`store.rs:93-102`) clears a feature-size draft only when its session ended with the
done fence (`draft.finished`) and the target exists. A session ended any other way (set aside,
restart, crash) leaves `finished = false` forever, so the draft for a feature that was later
finished and committed through other sessions shows on Home as unfinished. `locked_spellings`
returns nothing for a feature target (`doc/product/<name>/index.md`), so no other rule clears it.

## Change

1. In `store.rs`, `landed` gains a third rule: the draft is not `live` and `target` is committed at
   `HEAD`. Implement the committed check by reusing the pattern of
   `loom/src/plan_server/hosted/membership/creation.rs:280` (`git cat-file -e HEAD:./<path>` run in
   `self.root`). Read that function first and copy its process handling (no shell, explicit args,
   a failed or missing git counts as not committed). If a helper there is private, move the
   committed check into one small `pub(in crate::plan_server)` function both call, rather than
   duplicating it; keep `creation.rs` behaviour identical.
2. Update the doc comment of `landed` to state all three rules.
3. In `delete.rs::remove_written`, before anything is removed, refuse when the grant's document is
   committed at `HEAD`, with an error string that names the path and contains `is committed`.
   The existing `refuse_locked` check shows where; keep the "look up every path before anything goes"
   order.
4. Add tests to `tests_dispatch/drafts.rs` (follow the helpers already there): a not-live draft
   whose committed target exists disappears from the list; the same draft with the target present
   but uncommitted stays; a live draft with a committed target stays.

## Rules (loom-rust skill, quoted)

- No `unwrap`/`expect` outside tests; errors carry context.
- Functions at most 50 lines, files at most 400 lines.
- `cargo fmt` clean, `cargo clippy --all-targets -- -D warnings` clean.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
```

Write `report.md` beside your work: what changed, the test output summary, anything unresolved.

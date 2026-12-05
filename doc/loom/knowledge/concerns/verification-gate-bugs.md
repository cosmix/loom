# Verification Gate Bugs

> Bugs: approve keeps dispute budget, stale aggregated wiring, ignored-file scan

## BUG: `human-review --approve` Leaves the Dispute Budget Spent

`loom stage human-review <id> --approve` resets fix attempts and queues a fresh session, but `dispute_count` stays at its cap. `stage_service/dispute.rs:126` increments it and nothing in `commands/stage/human_review*.rs` resets it. A stage parked for "Dispute budget exhausted (3 of 3 disputes filed)" reaches the same state after one more dispute, so approve cannot unblock a stage whose remaining failure needs a dispute. Seen on integration-verify of PLAN-hosted-rooms-and-reviews: every dispute was accepted, and the fresh session's fourth was refused for budget again.

**Expected:** approve grants a fresh dispute budget, or the review prompt names the budget and offers a way to raise it.

## BUG: Aggregated Wiring Re-Checks Patterns a Later Reviewed Fix Renamed

At integration-verify, completion re-runs every completed stage's wiring checks against the merged tree (`verify/completion/aggregated.rs::aggregated_wiring`). When a later stage's reviewed fix renames a symbol an earlier stage's pattern names, the earlier check fails even though the behaviour is wired. Example: the inbox stage's wiring check 6 searched `rooms/post.rs` for `thread_lines::append(`; integration-verify's reviewed fix `b4b722ef1` renamed it to `append_authorized(`. Every such pattern costs one dispute, and the adjudicator accepted the chat-rooms correction while sending the inbox one, with the same cause, to a dispute of its own.

**Expected:** one adjudication corrects every stale pattern a single rename causes, and a reviewed rename updates or flags the earlier stages' wiring patterns it breaks, without spending the dispute budget.

## BUG: Leftover-File Scan Flags Ignored Build Temporaries

A `loom stage complete` attempt was refused over an untracked file under `loom/target/`, which `loom/.gitignore` ignores (`/target/`). The leftover-file scan caught a temporary file a running cargo build created; the rerun passed. Gitignored paths must never count as leftovers.

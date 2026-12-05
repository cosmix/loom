# Live Collaboration Delivery

> yrs fork bugs, merge preconditions, disk base, gate and fixture traps

## The yrs Snapshot Fork Produced Malformed Updates

**What happened:** the planned disk merge forked a document with `encode_state_from_snapshot`. Under typing that continued after the snapshot, `Update::decode_v1` failed with `invalid UTF-8 sequence`.

**Why:** yrs 0.28.2 `ItemSlice::encode` sets the right-origin flag from the item but writes the id only for an adjacent right, so a block cut by a snapshot is malformed. Separately, blocks integrated past a per-client clock gap show in `get_string` while snapshots and full-state encodings omit them.

**Prevention:** prove a CRDT mechanism with a fuzz test in a spike before a plan depends on it. On this yrs version never use `Snapshot` encoding for forks, and treat a document with out-of-order updates as unforkable. Pre-parse client ids from wire bytes: `ClientID::new` debug-asserts 53 bits and is reached by state vector, awareness and sticky index decoding.

**Fix:** the fork is built from the full encoded state; inbound updates with missing dependencies are refused.

## A Merge Trusted Its Caller and the Visible Text

**What happened:** the first `merge_disk` returned `Ok` while shifting edits past non-text content in the root, dropping disk text for a reused client id or a base from another document, and re-anchoring deleted text onto a duplicate. A merged result over the edit limit reached the live document and made every later write fail.

**Why:** the restore check compared only visible text, preconditions were documented without being checked, and yrs has no transaction rollback.

**Prevention:** every precondition of a mutation is a check that errors before the live document is touched; a size limit is checked on a preview replica, never after applying.

**Fix:** `merge/fork.rs` checks them; `docs/disk_merge.rs::preview_merge` checks size first.

## The Disk Base Advanced to the Merged Text

**What happened:** after a disk merge the merged live document became the next base, so a second outside change deleted unwritten typing; the revision check used `normalized_hash` and missed whitespace-only edits; a stale disk read merged after a write reverted written edits.

**Why:** "last synced state" was read as "current state", and read-merge and take-write ran without one shared exclusion.

**Prevention:** a sync base is exactly the bytes on disk; compare revisions byte-exactly; hold one per-path lock across file read to merge and take to replace.

**Fix:** `DiskMerge::disk_base` and `LiveDocs::with_disk_lock`.

## A Pressure-Test Amendment Silently Overrode the Product Spec

**What happened:** an amendment made the 2 s pause write the version "Pause" moment, closing a timeline burst every 2 s; the product section asks for a 45 s version pause. Frozen contract tests pinned the amendment, and integration-verify had to change them.

**Why:** the amendment did not say it overrode the section, so no stage compared them.

**Prevention:** an amendment that changes behaviour a product section states names the section and says it overrides it; a contract writer reads the section before pinning a number or moment.

**Fix:** writer pauses are `Interval` checkpoints; bursts close by `plan.version_pause_secs`.

## Parallel Web and Server Jobs Disagreed on a Wire Field

**What happened:** one job wrote `restored.from`, the other `restored.version`, although both briefs spelled it; the shared fixture test caught it only after both returned.

**Why:** each side wrote its own copy of the shape.

**Prevention:** give parallel jobs one pins file with types and wire shapes, and have the web job parse the shared fixture in the same wave.

**Fix:** the shared fixture is the single shape.

## Integration-Verify Gates That Could Not Pass or Finish

**What happened:** completion refused on three test-integrity events before running any criterion; the full-suite criterion failed on 26 host-tool skips under `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`, and its amended form had no timeout and was killed at the 300 s default with no test failed. `cargo deny --offline check advisories` could not lock the read-only advisory database.

**Why:** the criterion assumed host tools (sandbox runtime, ccache, Go, Gradle and Maven seeds) and a default timeout.

**Prevention:** a full-suite criterion sets a timeout and does not require sandbox-free probes the host lacks; dispute integrity events before the gate. For advisories in a sandbox, point a copy of `loom/deny.toml` at a scratch copy of the local database with `--config`.

**Fix:** disputes and an amended criterion.

## Date-Fixed Fixtures Expired

**What happened:** two draft tests started failing with no code change.

**Why:** fixtures carried fixed dates and a 30-day sweep removes drafts at server start.

**Prevention:** a fixture that passes through a retention sweep takes dates relative to now.

**Fix:** relative dates.

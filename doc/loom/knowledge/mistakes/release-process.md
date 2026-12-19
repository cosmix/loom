# Release Process

> Release-cut mistakes: CI cancellation by a later push

## A Changelog Push Cancelled the Fix Commit's macOS CI Job

**What happened:** During a release, the changelog commit was pushed to `main` while push CI for the fix commit was still running. CI's `ci-${{ github.ref }}` concurrency group with `cancel-in-progress: true` cancelled the older run's Flake check (macos). The changelog commit only touched docs, so its own run skipped every Rust job, and no run on `main` covered that job until it was rerun.

**Why:** The release order puts the changelog first, but that step ran after the fix commit had already been pushed.

**Prevention:** Write the changelog entry before pushing the code it describes, or wait for the earlier push's CI to finish before pushing the changelog commit.

**Fix:** `gh run rerun <run-id> --failed` on the older run once the newer run finished; rerunning while the newer run is active would cancel it in turn.

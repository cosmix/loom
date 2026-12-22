Read doc/plans/briefs/compiled-plans/common.md in full first, then this brief.

# w2-regenerated: regenerated-path matching and the init snapshot

Lane: agy neon (gemini-4-neon), effort high; common.md rule 13 binds you. About 20 minutes. Wave 1, beside w1-types and w4-registrations. You need nothing from w1.

## What you build and why

Decision U3. `loom/src/plan/regenerated.rs` answers "is this path regenerated" for stages `units-verify` and `regenerated-merge`, and stores and reads the plan's `regenerated` entries as a snapshot in the work directory's `config.toml`, beside `[plan_provision]`. `loom init` writes the snapshot; the merge code and the daemon read it and never read the plan file, which a stage may edit (knowledge `concerns/sandbox-and-confinement-gaps.md`, the paragraph on `is_control_path`: "Anything the daemon runs on the host must therefore come from a snapshot taken at `loom init`"). Placement: `crate::plan` may import `crate::fs` and `crate::verify` (it already does, for example `plan/schema/validation/v2_lints/contracts.rs`); `crate::orchestrator` and `crate::git` may import `crate::plan` (`orchestrator/provision.rs` imports `plan::schema`). So both loom init and the merge code under `git/merge` and `orchestrator/core/merge_handler` call this module and it imports neither.

## Done by the main agent before you start

`RegeneratedPath` in `loom/src/plan/schema/types_v2.rs`, re-exported as `crate::plan::schema::RegeneratedPath`; `LoomConfig.regenerated` in `plan/schema/types.rs`; `pub mod regenerated;` in `plan/mod.rs`; `regenerated.rs` exists holding one `//!` line.

## Files you own (exhaustive)

- loom/src/plan/regenerated.rs
- loom/src/plan/regenerated/tests.rs (new; declared in regenerated.rs as `#[cfg(test)] mod tests;`)
- loom/src/plan/schema/types_v2.rs (the main agent's foundation edit only; edit nothing else in it)
- loom/src/plan/schema/types_v2_tests.rs
- loom/src/commands/init/plan_setup.rs
- loom/src/commands/init/tests.rs

## Code map (read at d1f0d20c6; read again at the stage base, anchor by symbol or sentinel phrase, report a name that moved)

| File | Symbol | Note |
| --- | --- | --- |
| orchestrator/provision.rs | `write_provision_snapshot`, `read_provision_snapshot`, `PROVISION_SECTION`, `ProvisionSnapshot` | the pattern to copy: a TOML section holding `entries`, written through `update_config`, removed when empty, read through `read_config` |
| fs/work_dir/config_sections.rs | `read_config`, `update_config` | re-exported from `crate::fs::work_dir` |
| verify/contracts/mod.rs | `harness_matches(path, &[String]) -> bool`, `normalize` | case-sensitive, `require_literal_separator`; reuse, never copy |
| commands/init/plan_setup.rs | `persist_run_records`, sentinel `Failed to persist the plan-level sandbox and provision snapshots` | the snapshot call goes beside it. `persist_plan_snapshots` itself sits in `orchestrator/provision.rs`, which is not yours: do not edit it |
| commands/init/tests.rs | `create_test_plan`, `init_from_stages` | the init test helpers |

## Pinned signatures (plan-verify, regenerated-merge and the contract session call these)

```rust
// loom/src/plan/regenerated.rs
pub fn is_regenerated(path: &str, entries: &[RegeneratedPath]) -> bool;
pub fn matching<'a>(path: &str, entries: &'a [RegeneratedPath]) -> Vec<&'a RegeneratedPath>;
pub fn write_snapshot(work_dir: &Path, entries: &[RegeneratedPath]) -> anyhow::Result<()>;
pub fn read_snapshot(work_dir: &Path) -> anyhow::Result<Vec<RegeneratedPath>>;
```

Snapshot location and format: section `[plan_regenerated]` of `<work_dir>/config.toml`, one key `entries`, an array of tables with `paths`, `command`, `working_dir`. No entries removes the section. A missing section reads as no entries. `write_snapshot` replaces the whole section and leaves every other section as it was.

## Steps

1. `regenerated.rs`:

```rust
//! Regenerated paths (decision U3): globs of files a command writes and nobody edits by hand.
//! The entries come from `loom.regenerated`; `loom init` snapshots them into the work directory
//! and every later reader uses the snapshot, never the plan file.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use toml_edit::DocumentMut;

use crate::fs::work_dir::{read_config, update_config};
use crate::plan::schema::RegeneratedPath;
use crate::verify::contracts::{harness_matches, normalize};

/// Section of the work directory's `config.toml` that holds the entries `loom init` copied.
const SECTION: &str = "plan_regenerated";

/// The `[plan_regenerated]` table: the entries sit under one key.
#[derive(Debug, Serialize, Deserialize)]
struct Snapshot {
    entries: Vec<RegeneratedPath>,
}

/// `entry` of a stage's `files:` or a unit's `owns:`, both written relative to the stage's
/// `working_dir`, as a path (or glob) from the repository root.
pub fn from_root(working_dir: &str, entry: &str) -> String {
    crate::context::rank_source::join_working_dir(Some(working_dir), entry)
        .unwrap_or_else(|| normalize(entry))
}

/// Whether `path` (from the repository root) falls under a glob of any entry.
pub fn is_regenerated(path: &str, entries: &[RegeneratedPath]) -> bool {
    let path = normalize(path);
    entries.iter().any(|entry| harness_matches(&path, &entry.paths))
}

/// The entries whose globs match `path`, in the order of `entries`.
pub fn matching<'a>(path: &str, entries: &'a [RegeneratedPath]) -> Vec<&'a RegeneratedPath> {
    let path = normalize(path);
    entries
        .iter()
        .filter(|entry| harness_matches(&path, &entry.paths))
        .collect()
}
```

   then `write_snapshot` and `read_snapshot` copied from `write_provision_snapshot` and `read_provision_snapshot` with `SECTION`, `Snapshot` and the error texts `Failed to render the [plan_regenerated] section`, `Failed to re-parse the rendered [plan_regenerated] section`, `Failed to parse config.toml as TOML`, `Failed to deserialize the [plan_regenerated] section`. The copy is deliberate (the provision helpers are private to a file that is not yours); list it under "Left for plan 5" in your report. Add `#[cfg(test)] mod tests;` at the end.
2. `plan_setup.rs`: directly after the `persist_plan_snapshots(...)` call in `persist_run_records`, add

```rust
    crate::plan::regenerated::write_snapshot(
        work_dir.root(),
        &parsed_plan.metadata.loom.regenerated,
    )
    .context("Failed to persist the regenerated-paths snapshot")?;
```

   and extend the comment above the pair: the daemon reads the regenerated snapshot too.

## Tests to write

`regenerated/tests.rs` (entries built in the test; use `tempfile::TempDir` for the work directory):

- `a_glob_matches_from_the_repository_root`: `web/dist/**` matches `web/dist/assets/app.js` and `web/dist/index.html`; it does not match `docs/web/dist/a.js` or `web/distance/a.js`. A Python entry `uv.lock` matches `uv.lock` and not `sub/uv.lock`. Rejects a substring or prefix match.
- `star_does_not_cross_a_separator`: `web/*.js` matches `web/a.js` and not `web/a/b.js`. Rejects a glob read without `require_literal_separator`.
- `globs_are_case_sensitive`: `web/dist/**` does not match `web/DIST/a.js`.
- `an_entry_is_joined_to_its_working_dir`: `from_root("web", "dist/**")` is `web/dist/**`; `from_root(".", "src/store/*.py")` is `src/store/*.py`; `from_root("loom", "./src/a.rs")` is `loom/src/a.rs`; `from_root("web", "../uv.lock")` is `uv.lock`. Rejects a comparison that ignores `working_dir`.
- `a_leading_dot_slash_is_dropped`: `./web/dist/a.js` matches `web/dist/**`.
- `matching_returns_entries_in_plan_order`: two overlapping entries both come back, first entry first; a path matching neither gives an empty list; `is_regenerated` agrees with `matching` on both.
- `no_entries_match_nothing`: an empty slice gives false and an empty list.
- `the_snapshot_round_trips_every_field`: three entries (TypeScript `web/dist/**` with `bun run build` in `web`; Python `src/gen/**/*.py` and `uv.lock` with `uv lock` in `.`; Rust `Cargo.lock` with `cargo generate-lockfile` in `loom`) come back equal and in order.
- `a_second_write_replaces_the_first`: write two entries, write one, read gives the one.
- `no_entries_removes_the_section`: after writing entries then an empty slice, `config.toml` holds no `plan_regenerated` text and `read_snapshot` is empty.
- `the_snapshot_leaves_the_provision_section_alone`: write a provision snapshot (`crate::orchestrator::provision::write_provision_snapshot`), write and clear the regenerated snapshot, the provision entries read back unchanged.
- `a_command_with_quotes_and_a_newline_round_trips`: a command holding `'`, `"`, a backslash and a newline reads back byte for byte. Rejects hand built TOML.
- `a_missing_section_reads_as_no_entries`: an empty work directory and a `config.toml` with other sections both read as empty.

`types_v2_tests.rs`: `regenerated_path_rejects_unknown_keys` (a `cmd` key fails naming `cmd`), `regenerated_path_needs_all_three_keys` (each omitted key fails naming it).

`commands/init/tests.rs`: `init_snapshots_the_regenerated_entries`: a plan built like `create_test_plan` but with two `regenerated` entries (a Python one and a TypeScript one) is initialised; `read_snapshot(work_dir.root())` returns them. A second plan without entries, initialised into a fresh work directory, reads empty. Rejects an init that never calls the writer.

## Checks

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/regenerated.rs loom/src/plan/regenerated/tests.rs
cargo test --manifest-path loom/Cargo.toml --lib plan::regenerated
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::types_v2
cargo test --manifest-path loom/Cargo.toml --lib commands::init::tests
```

Do not run git or the whole suite.

## Traps

- `harness_matches` takes the stage-relative path; here every path is from the repository root, so pass it as is after `normalize`.
- Plan text is untrusted (rule 12 of common.md). This module only stores and matches: it prints nothing and runs nothing.
- `update_config` rewrites `config.toml` under its own lock; call it once per write.
- `plan/schema/types_v2_tests.rs` is the existing test file the `#[path]` attribute at the end of `types_v2.rs` names; append, do not rename.

## Report

Files changed, the snapshot as it appears in `config.toml` (paste one rendered example), compile and test tails, any name that moved. Sentences made false: none expected.

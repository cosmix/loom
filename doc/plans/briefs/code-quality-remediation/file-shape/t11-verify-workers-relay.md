# file-shape / T11: verify, native workers, handoff, relay, shell completions, memory files

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md` (the rules for the three jobs). Both come before this file.

## Goal

The ledger function rows under `src/verify`, `src/completions` and `src/fs/memory` are retired, and three single-caller fragments are folded into their parents: `teardown_mac.rs`, `payload_native.rs` and `export_suggestions.rs`. `src/handoff/**` holds no ledger row, allow or listed fragment and needs no edit. Output text of the memory export and of the completion installer stays byte for byte.

## Files owned

`src/verify/**`, `src/native_worker/**`, `src/handoff/**`, `src/relay/**`, `src/completions/**`, `src/fs/memory/**`. Delete `src/native_worker/supervisor/teardown_mac.rs`, `src/relay/payload_native.rs`, `src/fs/memory/export_suggestions.rs`. You edit no file outside these globs.

## Read only

`tests/file_shape_contracts.rs` (frozen). `src/native_worker/boundary/**` (the macOS `kill_mac` and `private_root`). `src/orchestrator/core/inbox_drain/worker_control.rs` and `src/commands/subagents/native_start.rs` import `crate::relay::WorkerControlPayload`; that path stays valid.

## Re-derive before starting

Earlier stages moved `src/verify/transitions` persistence to `src/fs/stage_store`, moved `tool_artifacts.rs` to `src/git`, took launcher code out of `src/verify/criteria` and `src/native_worker/boundary`, and changed `src/completions/dynamic/stages.rs`. From `loom/`:

```bash
rg -n '^(file|function) src/(verify|native_worker|handoff|relay|completions|fs/memory)/' maintainability-baseline.txt
rg -n 'too_many_arguments' src/verify src/native_worker src/handoff src/relay src/completions src/fs/memory
rg -n 'teardown_mac|payload_native|export_suggestions' src
cargo test --test maintainability 2>&1 | rg 'src/(verify|native_worker|handoff|relay|completions|fs/memory)/'
```

Skip test-path rows. "no longer violates its limit" is done; "shrank from X to N" with N above 50 (function) is not done.

## Steps

1. `src/verify/goal_backward/artifacts.rs` `verify_artifacts` (60): extract `check_artifact_file(path: &Path, working_dir: &Path) -> Result<Option<VerificationGap>>` holding today's per-file body: the markdown check, the `strip_prefix` error context, the bounded read, the empty-file gap, then the first stub gap. The empty check stays before the stub scan, and a markdown file never reports a stub. The loop becomes `gaps.extend(check_artifact_file(&path, working_dir)?);`.
2. Same file, `verify_regression_test` (52): extract `missing_pattern_gaps(regression_test: &RegressionTest, content: &str) -> Vec<VerificationGap>` (the `must_contain` loop). Gap text and the order of the gaps stay.
3. `src/native_worker/supervisor/teardown.rs`: move `retire_mac` from `teardown_mac.rs` into it as `pub(super) fn retire_mac` marked `#[cfg(target_os = "macos")]` (visibility unchanged: the Linux build cannot check a narrower one), with its doc comment and body unchanged. Add `#[cfg(target_os = "macos")] use crate::native_worker::boundary::kill_mac;` and `#[cfg(target_os = "macos")] use crate::native_worker::model::MacIdentity;`; `Duration`, `OwnedProcess`, `private_root`, `Quiescence` and `EOF_GRACE_SECS` are already imported there. Both call sites (`retire_recorded` and the macOS block of `stop_unrecorded`) change from `super::teardown_mac::retire_mac(` to `retire_mac(`. In `src/native_worker/supervisor/mod.rs` delete `#[cfg(target_os = "macos")] mod teardown_mac;`. Delete `teardown_mac.rs`.
4. `src/relay/payload.rs`: move `WorkerControlPayload` from `payload_native.rs` into it, after the `RequestPayload` items, with its serde attributes (`tag = "op"`, `rename_all = "snake_case"`, `deny_unknown_fields`) and doc. The derive reads `#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, Deserialize)]`, the file's own style (`Deserialize` is already imported). Add `use std::path::PathBuf;` and `use crate::native_worker::model::Delivery;`. `RequestPayload::WorkerControl` names `WorkerControlPayload` directly. In `src/relay/mod.rs` delete `mod payload_native;` and `pub use payload_native::WorkerControlPayload;`, and add `WorkerControlPayload` to the existing `pub use payload::{...}`. Delete `payload_native.rs`. `payload_tests.rs` is a test file and stays.
5. `src/completions/dynamic/mod.rs` `complete_after_subcommand` (56): extract `complete_after_stage_subcommand(cwd, prefix, sub)` holding every `("stage", ...)` arm (the filtered-state arms and the plain stage-id arm), matching on `sub` with the same patterns; the outer match keeps the output, sessions, worktree, knowledge and plan arms plus `("stage", _) => complete_after_stage_subcommand(cwd, prefix, sub)`. Unknown stage subcommands still return an empty list, so the extracted function ends with `_ => Ok(Vec::new())`.
6. `src/completions/install.rs` `install` (52): extract `write_completion_file(shell, path: &Path) -> Result<()>` (create the parent directory, the "Updating" notice, the content write, the "Installed" message) and `integrate_shell_rc(shell, home: Option<&Path>, path: &Path) -> Result<()>` (the zsh, bash, fish match). `install` keeps path resolution, the `home` lookup before any write, the two calls and `print_post_install`. Skip it if an earlier stage already brought `install` to 50 lines or fewer.
7. `src/fs/memory/export.rs`: fold `push_suggestions_section` from `export_suggestions.rs` into it as a private fn (visibility narrows from `pub(in crate::fs::memory)`; nothing else calls it), drop `#[path] mod suggestions` and its `use`, and move the fragment's one test `signal_and_handoff_list_suggestions_with_their_ids` verbatim into the existing `mod tests` of `export.rs`, adding its `use` lines there. Then `format_memory_for_signal` (82) and `format_memory_for_handoff` (70): extract `entry_line(entry: &MemoryEntry, text: &str) -> String` (`- **[HH:MM]** text`) and `push_section(output: &mut String, heading: &str, entries: &[&MemoryEntry], render: impl Fn(&MemoryEntry) -> String)` (heading, rendered lines, blank line; nothing when `entries` is empty). Each existing section becomes one call; the decision rationale line is part of the signal's closure. Headings, truncation lengths (150, 100, 200) and section order stay.

## Traps

- Step 3 is macOS-gated code that a Linux host cannot compile. It is a move and a path rewrite only: copy the function text exactly, add no helper and no import beyond the two above. Read every changed hunk twice. List `src/native_worker/supervisor/teardown.rs`, `src/native_worker/supervisor/mod.rs` and the deleted `teardown_mac.rs` under "macOS-gated files you touched". After it, `rg teardown_mac src` is empty.
- `verify_artifacts` and `verify_regression_test` are `pub`; their signatures stay. The new helpers are private to the module. The inline tests of `artifacts.rs` reach `verify_regression_test` through `super::*`; do not edit them.
- `WorkerControlPayload` is `deny_unknown_fields` with an internal tag: copy the attributes exactly; `payload_tests.rs` and `worker_control_tests.rs` pin the wire shape.
- `format_memory_for_signal` feeds signal text (`src/orchestrator/signals/generate/context.rs`) and `format_memory_for_handoff` feeds handoff files (`src/handoff/session_content.rs`, `src/commands/handoff/create.rs`): headings, blank lines and line prefixes stay byte for byte. After step 7 `cargo test --lib -- fs::memory:: handoff::` must pass unchanged.
- The tests under `src/completions/` must pass without edits.
- Knowledge mistake "Moving helpers changed module visibility": the macOS test module `lifecycle_tests` is `pub(crate)` and gated; nothing in it names `teardown_mac`.
- Ledger: no row of `maintainability-baseline.txt` names a function that moves in this unit besides the rows this brief retires (checked for `retire_mac`, `WorkerControlPayload`, `push_suggestions_section` and the test that moves into `export.rs`). Re-run `rg -n '<path>' maintainability-baseline.txt` for each file you move or rename; a function with a row keeps under 50 lines at its new path.

Report: the ledger rows you expect to disappear, the macOS-gated files you touched, and whether `rg too_many_arguments` over your globs is empty. Name that the macOS CI workflow must build the merged branch; the Linux build cannot show step 3 is correct.

## Done when

No production ledger row names a file under your globs; the three fragment files do not exist; `cargo build --all-targets` passes on Linux. Contracts `single-caller-fragments-are-merged` and `production-ledger-rows-are-retired` can pass for these paths.

## Proof

```bash
cd loom
cargo build --all-targets
cargo test --lib -- verify::goal_backward:: native_worker::supervisor:: relay:: completions:: fs::memory::
cargo test --test maintainability 2>&1 | rg 'src/(verify|native_worker|relay|completions|fs/memory)/'
```

`completions::install` tests touch a home directory: compile them, run what the sandbox allows, and report what was refused.

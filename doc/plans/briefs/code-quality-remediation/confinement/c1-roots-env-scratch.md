# confinement / C1: cargo scratch, namespace and developer-tools copied into os_confine

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal
`crate::os_confine` exists (Part A of worker S1 created `src/os_confine/mod.rs`, `roots.rs`, `seatbelt.rs`, `env.rs` before you started; there is no `bwrap.rs` yet and you do not need one). You add the three modules that hold the cargo scratch, the pid-namespace reader and the macOS developer-tools roots, so the module imports neither `crate::verify` nor `crate::native_worker`. You copy; the old files stay and stay in use until S1 Part B (wave 3) repoints their users and deletes them. Behaviour does not change, except the one deletion in step 5.

## Files owned
- Create `src/os_confine/scratch.rs`, `src/os_confine/scratch/{overlay,reclaim,marker,removable}.rs`, their test files `src/os_confine/scratch/{tests,cache_tests,reclaim_tests}.rs`, `src/os_confine/scratch/linked_home.rs`, `src/os_confine/pid_namespace.rs`, `src/os_confine/developer_tools.rs`.
- Edit `src/native_worker/supervisor/teardown_tests.rs` (one import).
- Edit `src/os_confine/mod.rs` to append lines (outside your row; the only edit you make to it; no other unit of this wave writes it). Part A left it as the module root; it holds `#[cfg(test)] mod contract_tests;`, which you keep.
- Do not touch `src/verify/criteria/**` (the old copies and the two `warm_cache*_tests.rs` files stay), `src/native_worker/boundary/**`, `src/os_confine/contract_tests.rs`, `src/fs/no_follow_tree.rs`, `src/stage_cache/**`.

## Read only
`src/os_confine/roots.rs`: you call `crate::os_confine::roots::{overlaps, environment_path, cargo_home}`, with `overlaps(a: &Path, b: &Path) -> bool`, `environment_path(command: &Command, key: &str) -> Option<PathBuf>`, `cargo_home(command: &Command) -> Option<PathBuf>`. `src/os_confine/env.rs` has `fixed_tool_env`; S1 Part B calls it, you do not.

## Start from
`src/verify/criteria/confine_scratch.rs` (`CargoScratch`, `overlaps`, `linked_sources`, `host_cargo_home`, `apply_environment`), `confine_scratch/{overlay,reclaim,marker,removable}.rs`, `confine_linked_home.rs` (`STATE_FILES`), `pid_namespace.rs` (`members`), `confine_developer_tools.rs`.

## Steps
1. Copy each source file to its new path, then adjust. `confine_scratch.rs` becomes `scratch.rs`: its `#[path = "confine_scratch/overlay.rs"] mod overlay;` becomes `mod overlay;` and likewise `mod reclaim;`, `#[cfg(test)] mod tests;`, `mod cache_tests;` (resolving to `scratch/`). Keep every `#[cfg(...)]` line on a `mod` declaration exactly as it is (`overlay` is Linux only, `linked_home` is `unix`, `tests` have their own). `confine_linked_home.rs` becomes `scratch/linked_home.rs`, declared `#[cfg(unix)] pub(crate) mod linked_home;`. `reclaim.rs` keeps its `#[path = "marker.rs"]`, `#[path = "removable.rs"]` and `#[path = "reclaim_tests.rs"]` lines (they resolve beside `reclaim.rs`).
2. Visibility, because S1 Part B calls these from `crate::verify::criteria` and `crate::native_worker`: change `pub(super)` to `pub(crate)` on `CargoScratch::{sccache_socket_dir, cargo_mount, host_cargo_home, apply_environment, cache_overlays}` and on the `linked_home` module. `STATE_FILES` stays `pub(crate)`. `pid_namespace::members` and `developer_tools::developer_tools` are `pub(crate)`. Leave the `pub(super)` and `pub(in super::super)` items inside `reclaim`, `marker`, `removable`, `overlay` as they are: their `super` chain is the same after the move.
3. Rewrite imports that pointed at the criteria module: in `scratch.rs` `use super::host::cargo_home;` becomes `use crate::os_confine::roots::cargo_home;`; in `scratch/overlay.rs` `super::super::host::environment_path` becomes `crate::os_confine::roots::environment_path`; in `scratch/marker.rs` `crate::verify::criteria::pid_namespace::members` becomes `crate::os_confine::pid_namespace::members`. Fix only what the compiler reports in the moved test files.
4. In `scratch.rs` delete the local `fn overlaps(host, tree)` and call `crate::os_confine::roots::overlaps(host, tree)` where the Cargo home is refused inside the tree or the tree inside the Cargo home. The shared predicate resolves the longest existing ancestor of both arguments; the local one resolved only `host`.
5. In `CargoScratch::apply_environment` delete the `for key in ["TMPDIR", "TMP", "TEMP"]` loop: S1 Part B sets those variables through `os_confine::env::fixed_tool_env`, after the scratch and cache variables. No test calls this method.
6. Append to `src/os_confine/mod.rs`: `#[cfg(target_os = "linux")] pub(crate) mod pid_namespace;` (the old module is Linux only), `pub(crate) mod scratch;` and `#[cfg(target_os = "macos")] pub(crate) mod developer_tools;`. Do not reorder or edit other lines.
7. `src/native_worker/supervisor/teardown_tests.rs`: `use crate::verify::criteria::pid_namespace::members;` becomes `use crate::os_confine::pid_namespace::members;`.
8. Moved tests keep their names and attributes.

## Traps
- Old and new copies coexist until Part B; both must compile. Give the new modules no `pub use` of the old ones, and the old ones no import of the new ones.
- `scratch/marker.rs` and `removable.rs` use `nix`/`libc` with `O_NOFOLLOW` opens and `fchmod`; copy them byte for byte apart from step 3. Never weaken a no-follow open or the same-device check.
- `PREFIX` (`.loom-command-`), the marker file name and the reclaim sweep match scratches abandoned by older processes; do not rename them.
- Code under `cfg(target_os = "macos")` (`host_cargo_home`, all of `developer_tools.rs`, the macOS arms of `reclaim.rs`) moves or changes a `use` path only; the one other change is the `pub(super)` to `pub(crate)` widening of `host_cargo_home` in step 2, which S1 Part B needs. A Linux build does not compile it: read each moved hunk against its source, line by line, list the files in your report and record them with `loom memory note`.
- `scratch.rs` must stay under 400 lines (330 today).
- Platform and sequence: the stage runs on a Linux host. Part A's `os_confine/roots.rs` already names `crate::os_confine::developer_tools` on its macOS line, so a macOS build is broken until your `developer_tools.rs` and its `mod` line exist; nothing builds for macOS during the waves, and the main agent runs the macOS cross-clippy recipe after wave 3. Do not run a macOS build yourself.
- The new items have no user yet, so `dead_code` warnings on `os_confine::{scratch, pid_namespace, developer_tools}` are expected; add no `allow`.

## Done when
- `rg 'verify::|native_worker' src/os_confine/scratch.rs src/os_confine/scratch src/os_confine/pid_namespace.rs src/os_confine/developer_tools.rs` prints nothing.
- `cargo check --lib` passes on the whole tree.
- The moved tests are not run by you. The frozen contract file `src/sandbox/settings/emit_contract_tests.rs` is compiled into the library's test target and names `crate::sandbox::settings::emit::abs_rule`, which C2 creates in this same wave; until C2 has returned, `cargo check --all-targets`, `cargo clippy --all-targets` and every `cargo test --lib` fail on that file. Report `cargo test --lib os_confine::scratch::` and `cargo test --lib native_worker::supervisor::` as not run because contract `emit_contract_tests.rs` waits on `sandbox::settings::emit`; the main agent runs them after the wave. Never create, stub or alias `emit`, and never edit a contract file.

## Proof
```bash
cd loom
cargo check --lib
cargo clippy --lib
cargo fmt --check
```
Run clippy without `-D warnings` and read its output: every diagnostic other than `dead_code` on the three new modules is yours.

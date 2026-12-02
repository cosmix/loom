# test-suite / W1: test-only `extract_permissions` copy, Perl probes on Linux, hand-rolled executables

Tier: sonnet. Read `doc/plans/briefs/code-quality-remediation/common.md` first. You may run tests of your own modules (proof below); never the whole suite. The library's test build fails until the C1 unit has added `write_executable` and the C2 unit has created `crate::codex::limits` (both are their first steps; errors naming either in `src/test_support/contract_tests.rs` or `src/codex/limits_contract_tests.rs` are theirs). Work with `cargo check --lib` meanwhile, and retry the test filters at the end of your work; name every filter that still could not build in your report so the main agent runs it after the wave.

## Goal

`git/worktree/settings.rs` stops carrying a `#[cfg(test)]` copy of `extract_permissions` that two tests exercise instead of the real function. The Linux-compiled tests that spawn `perl` stop needing it. Test files under `src/git/` and `src/verify/criteria/` that write an executable by hand use `crate::test_support::write_executable`. The stale history comments in `settings.rs` state the current behaviour.

## Files owned

- `src/git/**` (settings, the executable adopters), `src/verify/criteria/**` (the two perl tests, the executable adopters).
- `src/fs/permissions/sync.rs` and `src/fs/permissions/mod.rs` (the plan row names `src/fs/permissions/sync/**`; the real function lives in `sync.rs` and is re-exported from `mod.rs`).

## Read only

- The root of `crate::test_support` (`src/test_support/mod.rs` or `src/test_support.rs`; the contract session created it and a wave-mate adds the function): `pub(crate) fn write_executable(path: &Path, body: &str)` writes the file and sets mode `0o755`, panicking on failure. Its name and signature are pinned; rely on them.
- `src/fs/permissions/sync/tests.rs`: `test_extract_permissions` and `test_extract_permissions_empty` already test the real function with the same bodies.
- Macros `require_orphan_signals!` and `require_process_control!` in `src/test_stand_in.rs`/`src/process/sandbox_probe`: tests skip where the host cannot signal or inspect processes.

## Start from

`extract_permissions` in `src/git/worktree/settings.rs` (a `#[cfg(test)]` function documented as an assertion helper) and in `src/fs/permissions/sync.rs`; `rg -n 'extract_permissions' src` lists every caller. `escaping_criterion` and `leave_an_orphan` in `src/verify/criteria/escapees_tests.rs`; `a_confined_command_binds_and_connects_on_its_own_loopback` in `src/verify/criteria/confine_host_tests.rs`.

## Steps

1. Delete the `#[cfg(test)] fn extract_permissions` and its doc comment from `src/git/worktree/settings.rs`. In `src/fs/permissions/sync.rs` make the real one `pub(crate) fn extract_permissions`; in `src/fs/permissions/mod.rs` add `#[cfg(test)] pub(crate) use sync::extract_permissions;` beside `pub use sync::fold_back_approvals;` (a non-test build has no second user, so the re-export is test-only).
2. In `src/git/worktree/tests_settings.rs` delete `test_extract_permissions` and `test_extract_permissions_empty` (byte-equal to the two tests in `sync/tests.rs`, which keep covering the real function). Two other tests of that file call the helper to read generated settings: `use crate::fs::permissions::extract_permissions;` serves them. Expect integrity events `TI-decl-rust` for the two deleted tests and `TI-assert-rust` for their assertions; the orchestrator files them in one dispute. Report both names.
3. Rewrite the two history comments in `settings.rs` to describe what holds now: the doc of `setup_claude_directory` (it says "now" and "no longer copies"): state that sessions launch from a per-session capsule and that `.claude/settings.local.json` is not copied; and the doc of the function that writes the worktree exclude patterns (it says "A previous version of this function wrote to ..."): state that git reads only the common `.git/info/exclude`, so the patterns go there, and that a file under `.git/worktrees/<stage-id>/info/` is never read. In the same doc comment, reword "even though loom no longer does" to say that loom writes no `.claude/settings.local.json`.
4. `src/verify/criteria/escapees_tests.rs`: remove `perl` from `escaping_criterion` and `leave_an_orphan`. `perl -e 'setpgrp(0, 0); exec @ARGV' CMD` makes the process the leader of a new process group (`setpgid(0, 0)`) and execs CMD in it, in the same session. Shell job control cannot stand in for it: `/bin/sh` is dash on Debian and Ubuntu, and `set -m` fails there without a controlling terminal (`can't access tty; job control turned off`), which leaves the child in the shell's group and the test proving nothing. Do the same in Rust:
   - Add `const EXEC_ENV: &str = "LOOM_ESCAPEES_EXEC";` and `#[test] fn escape_group_exec()`. It returns at once unless `EXEC_ENV` is set; otherwise it calls `nix::unistd::setpgid(nix::unistd::Pid::from_raw(0), nix::unistd::Pid::from_raw(0))` (the `nix` `process` feature is enabled), panicking with the error on failure, then replaces itself with `Command::new("sh").arg("-c").arg(<value of EXEC_ENV>)` through `std::os::unix::process::CommandExt::exec`, panicking with the returned error. Its doc comment says it is the helper process of the two functions below and does nothing when run as an ordinary test; neither the comment nor the code names `perl`.
   - Add `fn in_new_group(script: &str) -> String`, the shell text that runs `sh -c <script>` as the leader of a new group: `format!("{EXEC_ENV}={} {} --exact verify::criteria::escapees::tests::escape_group_exec --nocapture", shell_escape::escape(script.into()), shell_escape::escape(std::env::current_exe().unwrap().to_string_lossy()))`. (`run_in_copy` in this file starts the test binary the same way; the helper exits through `exec`, so the harness never reports on it.)
   - `escaping_criterion` builds `cd {dir}; {first} & {second}; sleep 30` with `first = in_new_group("echo $$ > child.pid; exec sleep 30")` and `second = in_new_group("(sleep 30 & echo $! > orphan.pid)")`. The final foreground `sleep 30` stays in the leader's group, as before; the doc comment of the function stays true.
   - `leave_an_orphan` keeps its structure: `sh -c` with the argument `format!("{} &", in_new_group("echo $$ > earlier.pid; exec sleep 30"))`, the `.status()` call and `assert!(status.success());` as they are. The earlier process then leads a group of its own and its parent has exited, as the perl version did.
   Nothing in the two tests that use these functions changes. Run `a_timeout_kills_what_left_the_leaders_group` and `a_host_childs_timeout_kills_what_left_the_anchors_group` and read the output for `SKIP`: a skipped test proves nothing, so run them in a way that does not skip or say so in the report. A failure `no child.pid process was seen` or `no orphan.pid process was seen` means the helper was still starting when the 1 s criterion timeout fired: report it with the observed timing; do not lengthen the timeout.
5. `src/verify/criteria/confine_host_tests.rs`, `a_confined_command_binds_and_connects_on_its_own_loopback` (compiled on Linux): replace the `perl -MIO::Socket::INET` probe. Bash cannot listen, so the probe becomes a copy of the running test binary (it re-runs one test of the binary by name, as `run_in_copy` in `escapees_tests.rs` does, but from a copy because the confined command cannot read the build directory): copy `std::env::current_exe()` into the command's working directory (the debug test binary is several hundred MB, so the copy takes a moment and lives in the temporary directory until the test ends; a failed copy fails the test), then the confined shell line runs `<copy> --exact verify::criteria::confine_host::tests::loopback_probe_child --nocapture` with `LOOM_LOOPBACK_PROBE=1` set inline in the shell line. Add `loopback_probe_child`: it returns at once unless `LOOM_LOOPBACK_PROBE` is set; when set it binds `127.0.0.1:0` with `std::net::TcpListener`, connects a `TcpStream` to that port, and prints `LOOPBACK_OK`. Drop the `NO_PERL` skip and its doc sentence. The read roots of a confined command do not include the build directory, only the working directory's writable root, which is why the binary is copied. Run the test. If the confined child cannot execute the copy (a `Permission denied` or `not found` in the output), restore the perl probe for this one test, keep step 4 and report the observed error; do not leave a half-converted test.
6. Adopt `crate::test_support::write_executable` for hand-rolled "write then chmod 0o755" sequences that create an executable file, in `src/git/hooks/tests.rs` (the `(repo, hook)` fixture helper and the two later sites), `src/git/merge/checkout_files/displace/tests.rs`, `src/git/runner/tests.rs`, `src/git/signing/tests.rs`, `src/git/stage_commit/tests.rs`, `src/git/target_guard/attestation_tests.rs`, `src/git/target_guard/test_support.rs`, `src/git/user_git_tests.rs` (`fn hook`), `src/verify/criteria/runner_timeout_tests.rs`, `src/verify/criteria/tests/confine_tests.rs` and `src/verify/criteria/tests/cache_tests.rs` (`make_executable`, which exists as a `cfg(unix)` and a `cfg(not(unix))` pair: replace the unix one's callers by the helper and delete both; `make_executable` sets mode `0o700` on an existing file, so the swap changes the mode bits to `0o755`, which the code under test does not read beyond `& 0o111`). A site that creates parent directories keeps that call. Leave every `0o755` that sets a directory, asserts a mode, or is production code (`src/git/hooks.rs`, `src/git/hooks/reference_transaction.rs`).

## Traps

- Seatbelt tests (`confine_seatbelt_tests.rs`, `confine_seatbelt_loopback_tests.rs`, `confine_seatbelt_signal_tests.rs`, the `cfg(target_os = "macos")` tests of `confine_stage_cache_tests.rs`) keep their `/usr/bin/perl` probes: they run only on macOS and Perl is part of its base system. Do not edit them.
- Do not use `set -m`, `setsid` or a shell-only construct for the escape in step 4: it must work under dash without a terminal and on macOS.
- Moving a test: when a helper's callers change, do not alter an assertion of those tests.
- Python spawns stay (the three hook tests exercise a hook that is Python).
- `cargo test --lib git::worktree::` is an acceptance filter of the stage; it must compile and pass.

## Done when

- `rg -n 'extract_permissions' src` shows the real function, its re-export, its two tests in `sync/tests.rs` and the two callers in `tests_settings.rs`.
- `rg -n -i 'perl' src/verify/criteria/escapees_tests.rs src/verify/criteria/confine_host_tests.rs` finds nothing, comments included (or, in `confine_host_tests.rs` only, the restored probe, with the observed error reported).
- Once the test build compiles, `cargo clippy --all-targets -- -D warnings` shows nothing for your files; `cargo fmt --check` passes on them.

## Proof

```bash
cargo check --lib
cargo test --lib git::worktree::
cargo test --lib fs::permissions::sync
cargo test --lib verify::criteria::escapees
cargo test --lib verify::criteria::confine_host
cargo test --lib git::hooks
```

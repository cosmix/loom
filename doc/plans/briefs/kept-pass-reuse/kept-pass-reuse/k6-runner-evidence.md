# k6-runner-evidence: what a runner adapter can prove about a run

Agent: `loom-software-engineer`. Wave 1, beside k1, k2, k3, k4 and k5.

## Goal

Completion will accept an earlier pass of a test criterion without running it when the
impact-selected tests gate (`loom/src/verify/impact_tests.rs`) vouches for the change since.
The gate builds its own command from a runner adapter and knows only whether at least one test
ran. Two facts are missing, and only an adapter can supply them:

- which tests a run executed and passed, so a changed file is vouched for by a test that ran;
- whether a criterion's command is one the gate's command stands in for, so
  `cargo test --features slow` is never kept on the strength of a run without the feature.

You add both to the adapter trait, failing closed by default, and implement them for
`cargo test`. Every other adapter keeps the default, so its criteria run at every completion
as today.

## Files you own

- `loom/src/testrun/mod.rs` (233 lines): two provided methods on `TestRunnerAdapter`
- `loom/src/testrun/adapters/cargo_test.rs` (360 lines)
- `loom/src/testrun/adapters/cargo_test/evidence.rs` and
  `loom/src/testrun/adapters/cargo_test/evidence_tests.rs` (new; declare them from
  `cargo_test.rs`, the code as `mod evidence;` and the tests from `evidence.rs` with
  `#[cfg(test)] #[path = "evidence_tests.rs"] mod tests;`)
- `loom/src/testrun/tests.rs` (one test of the defaults)

Read only: every other adapter under `loom/src/testrun/adapters/`,
`loom/src/testrun/command.rs`, `loom/src/verify/impact_tests/**` (codex unit k2 calls
`passed_tests`), `loom/src/host_verify/**` (worker k3 calls `selection_equivalent`).

## Ground truth

- `TestRunnerAdapter` (`testrun/mod.rs:128-233`): `recognizes(argv)`, `is_full_run(argv)`,
  `select_command`, `scoped_select_command`, `parse(out) -> RunSummary`, and the provided
  `failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>>` (default `None`).
  `RunSummary` holds counts only.
- `cargo_test.rs:104-106` `recognizes` is `command_args(argv, ["cargo","test"]).is_some()`:
  it strips `VAR=x`, `env` and `+toolchain` prefixes and checks no flag. `:151-163` builds the
  gate's scoped command, `cargo test <--lib | --bin X | --test X> -- --exact <name>...`;
  `:143-146` the unscoped one, `cargo test -- <names>`. Neither carries a feature, a profile,
  a package or `--ignored`. `:171-189` sums counts over test binaries; `:201-203`
  `failed_tests` reads names from the failed lines.
- libtest prints one line per test: `test <name> ... ok`, `... FAILED`, `... ignored`, and
  `... ignored, <reason>`; a `should_panic` test prints `test <name> - should panic ... ok`.

## The interface (pinned: k2 and k3 compile against it)

```rust
// loom/src/testrun/mod.rs, provided methods of `TestRunnerAdapter`

/// The names of the tests this output reports as run and passed, in the form
/// `select_command` takes them; `None` when the adapter cannot tell.
fn passed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
    None
}

/// Whether the command the impact-selected tests gate builds from this adapter stands in
/// for `argv`: same build configuration, same environment, no test the gate's command
/// would leave out for a reason other than its name. `false` unless the adapter is sure.
fn selection_equivalent(&self, argv: &[String]) -> bool {
    false
}
```

Add the two methods first and compile, so k2 and k3 can call them; then the cargo
implementation.

## The cargo rules

`passed_tests`: every name on a `test <name> ... ok` line of the output, with a trailing
` - should panic` removed from the name. An ignored or failed line contributes nothing. Return
`Some` (possibly empty) whenever the output holds at least one `running <n> test` line, and
`None` otherwise (a build failure, no output).

`selection_equivalent(argv)` is true only when ALL of these hold; write it as an allowlist, so
a flag this list does not name answers `false`:

1. `argv[0]` is `cargo` and `argv[1]` is `test`, literally: no `VAR=x` assignment, no `env`,
   no `+toolchain` before them.
2. Every argument before `--` is one of: `--lib`, `--bins`, `--tests`, `--all-targets`,
   `--bin <name>`, `--test <name>`, `--manifest-path <path>` (each also in its `--flag=value`
   spelling), `--no-fail-fast`, `-q`, `--quiet`, `--locked`, `--offline`, `--frozen`, or one
   positional filter.
3. Every argument after `--` is one of: `--exact`, `--nocapture`, `--show-output`, `-q`,
   `--quiet`, `--test-threads <n>` (also `--test-threads=<n>`), `--skip <filter>`, or a
   positional filter.

So these answer `false`: `--features`, `--all-features`, `--no-default-features`, `--release`,
`--profile`, `--target`, `-p`, `--package`, `--workspace`, `--doc`, `--benches`, `--examples`,
`--config`, `-Z ..`, `--ignored`, `--include-ignored`, and anything unknown.

## Constraints

- `cargo_test.rs` is at 360 lines and the limit is 400: the new code goes in `evidence.rs`,
  and `cargo_test.rs` gains only the `mod` line and the two trait methods delegating to it.
  Functions under 50 lines.
- Do not change `recognizes`, `is_full_run`, `parse` or any other adapter.
- `cargo clippy --all-targets -- -D warnings` stays clean. A placeholder such as `<n>` in a doc
  comment goes in backticks.

## Tests

`evidence_tests.rs`:

- `passed_tests` over an output with two binaries: passed names from both are returned; an
  `ignored` line, an `ignored, <reason>` line and a `FAILED` line are not; a `should panic`
  pass is returned under its plain name; an output with no `running` line gives `None`; an
  output where every test is ignored gives `Some` of an empty list.
- `selection_equivalent`, one case per row: `cargo test` (true), `cargo test --lib a::b`
  (true), `cargo test --manifest-path loom/Cargo.toml --test e2e -- --exact a --test-threads=1`
  (true), and false for each of `--features x`, `--all-features`, `--no-default-features`,
  `--release`, `-p core`, `--doc`, `-- --ignored`, `-- --include-ignored`,
  `RUN_E2E=1 cargo test`, `env CI=1 cargo test`, `cargo +nightly test`, and an unknown flag
  `--frobnicate`.

`testrun/tests.rs`: for every adapter in `registry::all()` other than `cargo-test`,
`selection_equivalent` of a command it recognises is `false` and `passed_tests` of an empty
output is `None`. Use each adapter's simplest recognised command; the existing tests in that
file show them.

## Verify before you return

```bash
cargo test --manifest-path loom/Cargo.toml --lib testrun::
```

Read the test count in the output. If the crate does not compile only because other workers
are mid-change in `loom/src/host_verify/` or `loom/src/verify/`, say so and name the errors.
Record with `loom memory note` that every adapter but `cargo-test` answers the defaults, so
knowledge-distill lists it as open work. Report: files changed, the result with its test
count, any libtest line shape you found that the rules above do not cover.

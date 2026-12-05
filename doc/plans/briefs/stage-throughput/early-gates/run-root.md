# Brief: run-root (D1, D2, D3)

Read `doc/plans/briefs/stage-throughput/common.md` first. Working directory of the stage is `loom`; every path
below is relative to it. Agent type: `loom-software-engineer`.

DEVIATION: D2 says the refusal "names the run directory". `judge_prepared_result` and `judge_run` are signatures
frozen contract tests call (`freeze_red_contract_tests.rs`, `freeze_environment_tests.rs`, `freeze_tests.rs`), so
they do not change. The run directory travels through a new wrapper `judge_prepared_result_at` that
`run_prepared` calls; the old function delegates to it with no directory.

## Goal

1. A vitest, jest, mocha, bun-test or node-test contract whose file sits below a `package.json` runs from that
   package directory (D1 step 4), and the writer's `--cwd` naming such a directory is accepted.
2. The freeze refuses a red whose output shows an unresolvable bare package when no test ran (D2).
3. The vitest `-t` pattern matches a test title joined with either ` > ` or a single space (D3).

## Files owned (only these)

| File | Change |
| --- | --- |
| `src/verify/contracts/run_dir.rs` | step 4 in `resolve_run` |
| `src/verify/contracts/run_dir_tests.rs` | unit tests for step 4 |
| `src/verify/contracts/choices_validate.rs` | `committed_marker` accepts a package root |
| `src/verify/contracts/choices_tests.rs` | unit tests for the writer `--cwd` |
| `src/verify/contracts/freeze.rs` | one `#[cfg(test)] pub(crate) use` line |
| `src/verify/contracts/freeze/prepared.rs` | `judge_prepared_result_at`, `run_prepared` calls it |
| `src/verify/contracts/mod.rs` | one line: `#[cfg(test)] mod freeze_unresolved_guard_tests;` (the contract session adds the two plain contract `mod` lines) |
| `src/verify/contracts/freeze_unresolved_guard_tests.rs` | new: the two non-contract `judge_prepared_result_at` tests below |
| `src/skills/project.rs` | `package_runner_in` |
| `src/testrun/unresolved.rs` | new detector |
| `src/testrun/mod.rs` | `mod unresolved;` and the `pub(crate) use` (the contract session adds the plain `vitest_title_contract_tests` line) |
| `src/testrun/command.rs` | `exact_title_regex` and its unit tests |
| `src/testrun/adapters/vitest.rs` | use `exact_title_regex`, update its four existing assertions |
| `maintainability-baseline.txt` | lower a row only for a function of yours that shrank; never raise a row |

Frozen, read-only (written by the contract session; `doc/plans/briefs/stage-throughput/early-gates/contracts.md` lists what each
asserts): `src/verify/contracts/run_dir_package_contract_tests.rs`, `src/verify/contracts/freeze_unresolved_contract_tests.rs`,
`src/testrun/vitest_title_contract_tests.rs`. They call `judge_prepared_result_at` through the `#[cfg(test)] pub(crate) use` in
`freeze.rs`.

Read-only: `src/testrun/environment.rs`, `src/testrun/recognize.rs`, `src/verify/environment.rs`,
`src/host_verify/freeze.rs`, `src/stage_service/contracts_choices.rs`, `src/verify/contracts/test_support.rs`,
`src/testrun/adapters/{jest,bun_test,node_test,mocha}.rs` (unchanged). Never edit the frozen files
`freeze_red_contract_tests.rs`, `freeze_environment_tests.rs`, `src/commands/stage/contracts/freeze_tests.rs`.

## D1: run directory

Property to keep: a contract's own `cwd`, then the recorded cwd, then the adapter's `run_root_markers` still win in
that order. Step 4 runs only when all three found nothing, and only for an adapter whose `language()` is
`"javascript"`. A `vite.config.*` stays a non-marker (vitest `run_root_markers` unchanged).

1. `src/skills/project.rs`: add

   ```rust
   /// The test-runner adapter name `dir` itself runs (its `package.json` and lockfile decide), or `None`
   /// when `dir` holds no package manifest or no adapter applies. One directory, no scan.
   pub(crate) fn package_runner_in(dir: &Path, checkout_root: &Path) -> Option<&'static str>
   ```

   Body: `let kinds: Vec<String> = markers::detect(dir).into_iter().collect();
   runners::detect_runner(dir, checkout_root, &kinds)`. `markers::detect` is `pub(super)`, so the call lives in
   `project.rs`, which is the parent module. Follow `ProjectProfile::package_details` (same file) for the two
   calls. Do not copy its use of `scan::discover`: the scan is a bounded breadth-first walk of the whole checkout
   and is too costly here. `src/skills/project/tests.rs` is not yours: cover this function through the `run_dir`
   tests below.

2. `src/verify/contracts/run_dir.rs`, next to `marker_dir` (L169) add

   ```rust
   /// The nearest ancestor of `file`, from its parent up to `root` inclusive, whose `package.json` is a regular
   /// file and whose detected runner is `adapter`. `None` for an adapter that is not a JavaScript runner.
   fn package_dir(file: &Path, root: &Path, adapter: &dyn TestRunnerAdapter) -> Option<PathBuf>
   ```

   Walk exactly as `marker_dir` does (`file.ancestors().skip(1).take_while(|dir| dir.starts_with(root))`).
   Test each directory with `is_regular_no_follow(&dir.join("package.json"))` (already imported, used by
   `has_marker`) and then `package_runner_in(dir, root) == Some(adapter.name())`. Property NOT to copy from
   `has_marker`: it accepts any marker; here a directory with a `package.json` whose runner is another adapter is
   skipped, not returned.

3. `resolve_run` (L70-114) is 45 lines; step 4 must not push it past 50. Move the `None => ...` arm into a helper
   `fn default_run_dir(file, root, working, adapter) -> PathBuf` that returns
   `adapter.and_then(|a| marker_dir(...).or_else(|| package_dir(file, root, a))).unwrap_or(working)`. `working` is
   the canonical stage working directory. Signature of `resolve_run` is unchanged.

4. `src/verify/contracts/choices_validate.rs`, `committed_marker` (L274-307, 34 lines). Today it bails when the
   adapter has no markers (the `markers.is_empty()` branch) and when no marker file is committed in the listing.
   New behaviour: for an adapter with `language() == "javascript"`, a regular `package.json` entry in the base
   listing is also accepted when `package_runner_in(&place.root.join(dir...), &place.root) == Some(adapter.name())`
   (live directory, `place.root` is canonical). Implement as a helper `fn is_package_root(place, dir, adapter,
   names: &[&str]) -> bool` so `committed_marker` stays under 50 lines; collect the regular entry names once
   (`listing.split('\0').filter_map(regular_entry_name)`) and reuse them for both the marker test and the package
   test. Keep the "has none" refusal for an adapter with no markers and no JavaScript language (pytest stays
   refused: the existing test `a_writer_cwd_needs_an_adapter_with_markers` in `choices_tests.rs` asserts "pytest
   has none"). Update the doc comment of `check_cwd` and the final refusal text so they say "a run-root marker or,
   for a JavaScript runner, a package.json".

Steps in order: 1 (`package_runner_in`), 2-3 (`run_dir.rs`), `cargo test --lib verify::contracts::run_dir`,
4 (`choices_validate.rs`), `cargo test --lib verify::contracts::choices`.

### D1 tests

- `run_dir_tests.rs`, `a_package_json_below_the_working_dir_is_the_run_dir_for_a_javascript_adapter`: build a
  `worktree(&["web/src"], &[])`, write `web/package.json` with `{"devDependencies":{"vitest":"^3"}}`, resolve a
  `spec("web/src/a.test.ts", None)` with `registry::by_name("vitest")` and `working_dir "."`. Assert
  `run.cwd == "web"` and the command starts `npx vitest run src/a.test.ts`. Fails an implementation that skips
  step 4 (cwd would be `.`).
- same file, `a_package_json_of_another_runner_is_skipped`: `web/package.json` declares `jest` only; vitest adapter;
  assert cwd is `.`. Fails an implementation that accepts any `package.json`.
- same file, `a_marker_still_beats_the_package_json`: `web/vitest.config.ts` at `web/`, a vitest `package.json` at
  `web/src/` (nearer the file); assert cwd is `web`, because the marker step precedes step 4 and the nearer
  `package.json` does not displace it.
- same file, `a_non_javascript_adapter_never_uses_step_4`: the existing `Marked` adapter returns `typescript` as
  language, so use `registry::by_name("pytest")` with `web/package.json` present; cwd stays the working directory.
- `choices_tests.rs`, `a_writer_cwd_may_name_a_committed_package_root`: use `Repo`, commit `web/package.json`
  (vitest dependency) and `web/src/a.test.ts` as the base, run `validate_choices` with `cwd: "web"` and
  `runner: "vitest"`; assert `Ok`. Second test `a_writer_cwd_without_a_committed_package_json_is_refused`: the
  `package.json` is written after the base commit; assert the refusal text contains the directory.

## D2: unresolved bare package

Property to keep: a relative or absolute import that does not resolve stays an accepted red (the implementation
does not exist yet). The refusal applies only when no test executed (`summary.executed` is `None` or `Some(0)`) and
the run was not a compiler rejection, so a real failing test whose message mentions a package is accepted.

1. New `src/testrun/unresolved.rs` (add `mod unresolved;` and `pub(crate) use unresolved::unresolved_package;` to
   `src/testrun/mod.rs`):

   ```rust
   /// The bare package name the output reports as unresolvable, or `None`.
   pub(crate) fn unresolved_package(stdout: &str, stderr: &str) -> Option<String>
   ```

   Recognise three forms, case-sensitive, on `format!("{stderr}\n{stdout}")` after `strip_ansi` (from
   `recognize.rs`): `Cannot find package '<name>'`, `Cannot find module '<name>'`,
   `Failed to resolve import "<name>"`. Compile the regexes once with the file's neighbours' pattern
   (`recognize::pattern`, a `LazyLock<Regex>`). Return the first name that does not start with `.` or `/` and is
   non-empty. Property NOT to copy from `environment_marker`: it matches substrings anywhere; this matches the
   quoted name so a relative import never counts.

2. `src/verify/contracts/freeze/prepared.rs`: add

   ```rust
   pub(crate) fn judge_prepared_result_at(
       contract: &ContractSpec,
       adapter: Option<&dyn TestRunnerAdapter>,
       run: &CriterionResult,
       run_dir: Option<&str>,
       emit: fn(&str),
   ) -> JudgedRun
   ```

   It is the old body. `judge_prepared_result` becomes `judge_prepared_result_at(contract, adapter, run, None, emit)`.
   After `judge_run(...)` returns, when `judged` is `Ok`, the adapter's `language()` is `"javascript"`, `summary.executed`
   is `None | Some(0)`, `!compile_failed`, and `unresolved_package(...)` is `Some(name)`, replace `judged` with
   `Err(text)`. Text (exact shape):
   ``contract `<id>`: the run could not resolve the package `<name>`<in `<run_dir>`>, so its red proves the run
   directory or the install is wrong, not that the behaviour is missing: run it from the package root (name it
   with --cwd) or install the dependencies``. The `<in ...>` part is present only when `run_dir` is `Some`.
   `run_prepared` passes `Some(&resolved.cwd)`. Put the replacement step in a small private fn
   `refuse_unresolved(...)` to keep `judge_prepared_result_at` under 50 lines.

3. `src/verify/contracts/freeze.rs`: next to the existing `#[cfg(test)] pub(crate) use prepared::judge_prepared_result;`
   (L363-364) add the same re-export for `judge_prepared_result_at`.

### D2 tests

- unit, `a_bare_package_is_reported_in_each_form`: three outputs, one per form, return the name;
  `@scope/pkg` is returned whole.
- unit, `a_relative_or_absolute_specifier_is_not_a_package`: `Cannot find module './util'`,
  `Cannot find module '/abs/x'`, `Failed to resolve import "../x"` return `None`. Fails a detector that skips the
  prefix check.
- contracts (frozen): `an_unresolved_bare_package_is_refused` and `an_unresolved_relative_import_stays_an_accepted_red`
  in `freeze_unresolved_contract_tests.rs`, built as `contracts.md` items 2 and 3 describe.
- `freeze_unresolved_guard_tests.rs` (yours, `use` the same crate-visible items as the contract file, copy the `run` and
  `ignore` helpers from `freeze_red_contract_tests.rs`): `a_failing_test_that_mentions_a_package_is_not_refused` (stdout
  carries a vitest summary line `Tests  1 failed (1)` and the failure text `Cannot find package 'zod'`; `is_ok()`, a
  test executed) and `a_rust_adapter_is_never_refused` (cargo-test adapter, same stderr text; `is_ok()`).

## D3: vitest title separator

1. `src/testrun/command.rs`, next to `exact_regex_literal` (L63):

   ```rust
   /// A JavaScript regex matching the whole test title whether the runner joins suite and test names with
   /// ` > ` or with a space: ` > ` in `value` becomes a space, the value is split on single spaces, each word is
   /// escaped with `regex_literal`, and the words join with `(?: > | )`, anchored at both ends.
   pub fn exact_title_regex(value: &str) -> String
   ```

   Split with `.split(' ')` and do not drop empty words, so a literal double space in a title still matches.
   Example: `math > adds values` and `math adds values` both give `^math(?: > | )adds(?: > | )values$`.

2. `src/testrun/adapters/vitest.rs` `single_test_command` (L93): replace `exact_regex_literal(test)` with
   `exact_title_regex(test)`; fix the import list at the top (drop `exact_regex_literal` only if nothing else in the
   file uses it: `rg exact_regex_literal src/testrun/adapters/vitest.rs`). `bun_test.rs` and `jest.rs` keep
   `exact_regex_literal`.

3. Update the four existing vitest assertions that pin `'^math adds values$'` (L163, L169, L175) and the hostile
   name test (L243, uses `assert_one_word`): the expected string becomes
   `'^math(?: > | )adds(?: > | )values$'`; the hostile test must still pass `assert_one_word`. `vitest.rs` is 375
   lines: add no new test there.

### D3 tests

- `command.rs` inline tests: `title_regex_joins_words_with_either_separator` (exact string above),
  `title_regex_replaces_the_arrow_before_splitting` (`a > b` equals `a b` output),
  `title_regex_escapes_each_word` (`a.b c(d)` gives `^a\.b(?: > | )c\(d\)$`).
- contract (frozen), `testrun::vitest_title_contract_tests::a_test_written_with_spaces_selects_both_title_joins`
  in `src/testrun/vitest_title_contract_tests.rs`: `contracts.md` item 4.

## Errors and traps

- `resolve_run` errors stay `anyhow` with the existing `contract '<id>'` context; step 4 adds no new error.
- `package_dir` reads the filesystem per ancestor; keep it bounded by the `take_while` on `root`.
- `choices_validate.rs` is 354 lines: put new logic in short helpers; the file must stay at or under 400.
- `run_dir_tests.rs` uses `use super::*`; `package_runner_in` is not in scope there, so call `resolve` only.
- `registry::by_name("vitest")` returns `Option<&'static dyn TestRunnerAdapter>`, which the helpers accept as
  `Option<&dyn TestRunnerAdapter>` directly.
- The contract files are plain modules declared by the contract session in `src/verify/contracts/mod.rs` and
  `src/testrun/mod.rs`; never declare one with `#[path]` and never edit one.
- `judge_prepared_result_at` is `pub(crate)`; the frozen contract reaches it only through the `#[cfg(test)] pub(crate) use`
  in `freeze.rs` (`crate::verify::contracts::freeze::judge_prepared_result_at`). Keep that line.

## Verify (module filters only, never the full suite)

```text
cargo test --lib verify::contracts::run_dir
cargo test --lib verify::contracts::choices
cargo test --lib verify::contracts::freeze
cargo test --lib verify::contracts::run_dir_package_contract_tests
cargo test --lib verify::contracts::freeze_unresolved_contract_tests
cargo test --lib verify::contracts::freeze_unresolved_guard_tests
cargo test --lib testrun::
cargo test --lib skills::project
cargo test --lib commands::stage::contracts
cargo test --lib host_verify::tests_freeze
cargo test --test completion_gates_contracts
cargo test --test freeze_static_gate_contracts
cargo clippy --lib -- -D warnings
cargo fmt --check
```

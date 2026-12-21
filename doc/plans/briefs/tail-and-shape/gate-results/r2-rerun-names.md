Read doc/plans/briefs/tail-and-shape/common.md first (section "Stage `gate-results`" and the rules of the plan).

# gate-results / r2-rerun-names

Lane: codex terra (gpt-6.1-terra), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. All six workers of this stage start together. Every decision is settled below; if one is not, stop and report it instead of choosing.

Statements about the repository in this brief were read at eb75f61ec. Where your tree differs, the symbol names win over any description here; report the difference.

## Problem

Decision G-R4: when a failed check is one plain test-runner command and the adapter named its failed tests, the continued run executes those tests only, through the criterion's own command with its other arguments kept. At eb75f61ec `TestRunnerAdapter::select_command` and `single_test_command` build a fresh command from a file and a name, so they drop the criterion's package, flags and config, and go-test and jest names carry no file. You add one adapter method that narrows the criterion's own argv, the helper that decides whether a criterion is one plain invocation, and the six adapters' rules. You also delete the two adapter methods the kept-pass ledger used (`selection_equivalent`, `selection_closed`) and the code behind them, as your last step.

## Files you own (all under loom/src/testrun)

- mod.rs (the trait method, three module lines, the deletion of two trait methods)
- rerun.rs (new)
- rerun_argv.rs (new)
- rerun_tests.rs (new)
- adapters/cargo_test.rs, adapters/cargo_nextest.rs, adapters/go_test.rs, adapters/jest.rs, adapters/pytest.rs, adapters/vitest.rs (one method each; cargo_test.rs also loses two methods and `mod closed;`)
- adapters/cargo_test/evidence.rs, adapters/cargo_test/evidence_tests.rs (deletions)
- adapters/cargo_test/closed.rs, adapters/cargo_test/closed_tests.rs (deleted)
- tests.rs (one assertion line)

rerun_argv.rs is not in the plan's first list; it holds the six narrowing rules so rerun.rs and the adapter files stay small. No other file is yours. Read-only: the fixtures under fixtures/<adapter>/ and fixture_support.rs (`fixture_support::load(adapter, scenario)` gives `(stdout, stderr, exit)` of a recorded run; it is `#[cfg(test)]` and private to `testrun`, so rerun_tests.rs reaches it as `super::fixture_support`).

## Settled decisions this brief rests on

- G-R4: "The continued run executes the failed tests by name through the adapter's own argv rule; the whole command runs when the adapter names no test, when the narrowed command selects nothing, when more than 50 tests failed, when the recorded failure was a build failure or unreadable output, or when the criterion is more than one plain runner invocation."
- G-R4 settles the shape of the method: `fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>`, default `None` (the whole command runs), overridden by the six adapters that name failed tests (cargo-test, cargo-nextest, go-test, jest, pytest, vitest). `argv` is the words of the one simple command with any runner prefixes still in place (`env`, `uv run`, `bunx`, `cargo +nightly`). `failed` is what `failed_tests` returned for the recorded run. The result keeps the criterion's other arguments.
- G-R4 settles what a name looks like per adapter (the readers in `failed.rs`): cargo-test `tests::beta_fails`; nextest `<binary-id> <libtest path>`; go-test `TestBetaFails` and `TestX/sub`; pytest the node id `test_fixture.py::test_beta_fails`; vitest `<file> > <title>`; jest the title, with `suite › test` for a nested one.
- Wording in code comments holds for any language; a toolchain name appears only where a rule needs it.

## The pinned API

In loom/src/testrun/mod.rs, inside `trait TestRunnerAdapter`, after `failed_tests`:

```rust
    /// The command that reruns only `failed` ...
    fn failed_only_argv(&self, _argv: &[String], _failed: &[String]) -> Option<Vec<String>> {
        None
    }
```

Write the doc comment in plain words: it returns the criterion's own argv narrowed to the failed tests, keeping every other argument, or `None` when the runner cannot name them; the caller then runs the whole command.

In mod.rs add `pub mod rerun;`, `mod rerun_argv;` and, next to the other test modules, `#[cfg(test)] mod rerun_tests;`.

In rerun.rs (public items, because the host child calls them):

```rust
pub struct SoleInvocation {
    pub dir: PathBuf,                              // the directory the simple command runs in
    pub argv: Vec<String>,                         // its words, prefixes in place
    pub adapter: &'static dyn TestRunnerAdapter,
}
pub fn sole_runner_invocation(command: &str, cwd: &Path) -> Option<SoleInvocation>;
pub fn narrowed_command(sole: &SoleInvocation, cwd: &Path, failed: &[String]) -> Option<String>;
```

In rerun_argv.rs (each function is `pub(in crate::testrun)`; the adapters call them):

```rust
pub(in crate::testrun) fn pytest(argv: &[String], failed: &[String], value_flags: &[&str]) -> Option<Vec<String>>;
pub(in crate::testrun) fn go_test(argv: &[String], failed: &[String], value_flags: &[&str]) -> Option<Vec<String>>;
pub(in crate::testrun) fn jest(argv: &[String], failed: &[String], value_flags: &[&str]) -> Option<Vec<String>>;
pub(in crate::testrun) fn vitest(argv: &[String], failed: &[String], value_flags: &[&str]) -> Option<Vec<String>>;
pub(in crate::testrun) fn cargo_test(argv: &[String], failed: &[String], cargo_value_flags: &[&str], libtest_value_flags: &[&str]) -> Option<Vec<String>>;
pub(in crate::testrun) fn nextest(argv: &[String], failed: &[String], value_flags: &[&str], filter_flags: &[&str]) -> Option<Vec<String>>;
```

Each adapter passes its own private constants (`VALUE_FLAGS`; cargo-test `CARGO_VALUE_FLAGS` and `LIBTEST_VALUE_FLAGS`; nextest `VALUE_FLAGS` and `FILTER_FLAGS`), so no list is copied. Each adapter's override is exactly this, for example in pytest.rs after `failed_tests`:

```rust
    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        crate::testrun::rerun_argv::pytest(argv, failed, VALUE_FLAGS)
    }
```

## The two helpers of rerun_argv.rs (private)

- `split_args(argv, words) -> Option<(Vec<String>, Vec<String>)>`: `args = recognize::command_args(argv, words)?`; `head = argv[..argv.len() - args.len()]` (the prefix words and the command words; `args` is a suffix of `argv`, which a test pins); returns `(head, args)`.
- `operand_indices(args, value_flags) -> Vec<usize>`: the index of every word that does not start with `-` and is not the value that follows a flag listed in `value_flags` (a flag written `--flag=value` takes no following word). It is the index form of `recognize::positionals`.

Every function returns `None` first when `failed` is empty or a failed name contains a newline or a NUL.

## The six rules (exact)

1. **pytest.** `(head, args) = split_args(argv, &["pytest"])?`. `None` when `args` holds `--` or a failed name starts with `-`. Remove every operand of `args` (by `operand_indices`); keep every other word in order. Result: `head + kept + failed` (each failed name, a node id, as one word).
2. **go-test.** `split_args(argv, &["go", "test"])?`. `None` when `args` has any of the flags `-fuzz`, `-list`, `-bench`, `-test.fuzz`, `-test.list`, `-test.bench` (use `recognize::has_flag`). Remove each `-run`, `-test.run` with the word after it, and each `-run=...`, `-test.run=...` word. Names: drop every name that has an ancestor in the list (a name `P` with another name starting `P/`), because a parent that failed because of a child must rerun whole. Pattern: split each kept name on `/` and escape each segment with `command::regex_literal`. When every kept name has the same first segment and the same number of segments, the pattern is the levels joined by `/`, each level `^(` the distinct segments of that level joined by `|` `)$` (for one segment: `^(TestX)$`); otherwise the pattern is `^(` the distinct first segments joined by `|` `)$` (each failing top-level test reruns whole). Result: `head + kept args + ["-run", pattern]`.
3. **jest.** `split_args(argv, &["jest"])?`. `None` when `args` holds `-t`, `--testNamePattern` or a word starting `--testNamePattern=`. Each name: replace `" › "` by a space, then `command::regex_literal`. Pattern `^(?:` names joined by `|` `)$`. Result: `argv + ["-t", pattern]` (nothing removed; the file operands stay).
4. **vitest.** `split_args(argv, &["vitest"])?`. `None` when `args` holds `-t`, `--testNamePattern`, a word starting `--testNamePattern=`, or its first word is `watch`. Each name must contain `" > "`, else `None`; its title is the text after the first `" > "`. Pattern: the titles mapped through `command::exact_title_regex` and joined by `|`. Result: `argv + ["-t", pattern]`.
5. **cargo-test.** `split_args(argv, &["cargo", "test"])?`; `(cargo_args, libtest_args) = recognize::split_double_dash(&args)`. `None` when a failed name starts with `-`. Remove the operands of `cargo_args` (against `cargo_value_flags`), the operands of `libtest_args` (against `libtest_value_flags`) and every `--exact` of `libtest_args`. Result: `head + cargo_kept + ["--"] + libtest_kept + ["--exact"] + failed`.
6. **nextest.** `nextest_args` is `command_args(argv, &["cargo","nextest","run"])` or else `&["cargo","nextest","r"]`; `split_args` over the one that matches. `None` when `args` holds `--` or any flag of `filter_flags` (`has_flag`). Each failed name must split on its first space into a binary id and a path; the path must be non-empty and made only of `[A-Za-z0-9_:]`, else `None`. Remove the operands of `args` (against `value_flags`). Filter: `test(=path)` for each distinct path, joined by `" or "`. Result: `head + kept + ["-E", filter]`.

## rerun.rs

`sole_runner_invocation(command, cwd)` returns `Some` only when all hold, in this order:

1. `command` holds none of `$`, a backtick, `{`, `}`, `~`, `*`, `?`, `[`, `|`, `;`, `<`, `>`, and holds `&` only inside `&&` (remove every `&&`, then no `&` may remain). This is the rule of `host_verify::child_kept::is_test_runner` (deleted by r6) with `&&` allowed so that `cd sub && runner args` qualifies.
2. The raw simple commands of `command` are read as `recognize.rs` reads them (`crate::parser::shell_lex::{lex, simple_commands}`, each word's `.value`). A simple command that is `cd <dir>` (two words, the first's program name `cd`) is skipped. Exactly one other simple command remains.
3. `recognize::located_invocations(command, cwd)` holds exactly one entry and its argv equals that raw argv (a package-script expansion such as `npm test` changes the argv or the count, so it fails here).
4. Some adapter in `registry::all()` has `recognizes(&argv)` (take the first).

It returns `SoleInvocation { dir, argv, adapter }` with `dir` the located directory.

`narrowed_command(sole, cwd, failed)`: `argv = sole.adapter.failed_only_argv(&sole.argv, failed)?`; `words = command::shell_words(argv.iter().map(String::as_str))`; when `sole.dir == cwd` return `Some(words)`; else `rel = sole.dir.strip_prefix(cwd).ok()?` and return `Some(format!("cd {} && {words}", command::shell_word(rel.to_str()?)))` (a directory outside `cwd` gives `None`). Never return a command containing a newline.

## Steps, in order

1. mod.rs: the trait default method, the three module lines. rerun.rs and rerun_argv.rs with the signatures above (bodies after you write them). Run `cargo check --manifest-path loom/Cargo.toml --lib`.
2. rerun_argv.rs: the two helpers and the six functions. Functions stay under 50 lines; split a rule into helpers when it grows. The file stays under 400 lines.
3. rerun.rs.
4. The six adapter overrides.
5. rerun_tests.rs, then the compile and format checks below. Tests (names pinned, the stage's acceptance names the first six):
   - `pytest_keeps_its_arguments_and_names_the_node_ids`: `uv run pytest tests/ -q -k fast` with `["tests/test_a.py::test_x", "tests/test_b.py::test_y[1-2]"]` gives `uv run pytest -q -k fast tests/test_a.py::test_x tests/test_b.py::test_y[1-2]` (as argv words); `python3 -m pytest tests` with one id gives `python3 -m pytest <id>`; a name starting with `-`, an empty list and an argv with `--` give `None`; the same call through `registry::by_name("pytest")` gives the same words; the failed name `failed_tests` reads from `fixture_support::load("pytest", "one-fail")` (`test_fixture.py::test_beta_fails`) narrows `python3 -m pytest test_fixture.py -q` to `python3 -m pytest -q test_fixture.py::test_beta_fails`.
   - `go_test_adds_a_run_pattern`: `go test ./... -count=1` with `["TestBetaFails", "TestOther"]` gives `go test ./... -count=1 -run ^(TestBetaFails|TestOther)$`; `go test -run ^TestAlpha$ ./pkg` and `go test -run=^TestAlpha$ ./pkg` lose their filter: `go test ./pkg -run ^(TestBetaFails)$`; `["TestX/sub_a", "TestX/sub_b"]` gives `-run ^(TestX)$/^(sub_a|sub_b)$`; `["TestX", "TestX/sub_a"]` gives `^(TestX)$`; `["TestA/s1", "TestB/s2"]` gives `^(TestA|TestB)$`; `TestX/a.b` is escaped `a\.b`; `-fuzz`, `-list` and `-bench` give `None`; the name `go-test` reads from `fixture_support::load("go-test", "one-fail")` is `TestBetaFails`.
   - `jest_and_vitest_add_a_title_pattern`: `bunx jest fixture.test.js` with `["beta_fails", "suite › inner test"]` gives the same words plus `-t` and `^(?:beta_fails|suite inner test)$`; jest with `-t` or `--testNamePattern=x` gives `None`; `bunx vitest run fixture.test.js` with `["fixture.test.js > beta_fails", "fixture.test.js > outer > inner"]` gives the same words plus `-t` and `^beta_fails$|^outer(?: > | )inner$`; a vitest name without `" > "` and `vitest watch` give `None`.
   - `cargo_test_appends_exact_names`: `cargo test --lib parse -- --nocapture` with `["tests::beta_fails", "a::b::c"]` gives `cargo test --lib -- --nocapture --exact tests::beta_fails a::b::c`; `cargo test` with one name gives `cargo test -- --exact <name>`; `cargo test -p foo --test api -- --exact old` with `["n"]` gives `cargo test -p foo --test api -- --exact n`; `cargo +nightly test` keeps its prefix; a name starting with `-` gives `None`.
   - `nextest_strips_the_binary_id`: `cargo nextest run --lib` with `["fixture tests::beta_fails", "fixture tests::gamma"]` gives `cargo nextest run --lib -E` and the one word `test(=tests::beta_fails) or test(=tests::gamma)`; `cargo nextest r beta` drops the operand; an argv with `-E`, a name without a space and a path with `(` give `None`.
   - `a_script_or_compound_command_is_not_one_invocation` (a `tempfile::TempDir` as `cwd`): `npm test` with a `package.json` whose `scripts.test` is `jest` gives `None`; `ruff check . && pytest tests`, `pytest tests | tee out`, `cd sub; pytest`, `pytest tests/*.py` and `echo hi` give `None`; `pytest -q` and `FOO=1 pytest -q` give `Some` with `dir == cwd`; `cd sub && pytest -q` gives `Some` with `dir == cwd.join("sub")`.
   - `a_narrowed_command_keeps_its_directory_and_quotes_its_words`: for `cd sub && pytest -q` and one id `a.py::t[1]` the command is `cd sub && pytest -q 'a.py::t[1]'` (the id is quoted by `shell_word`); for `pytest -q` it has no `cd`; a sole invocation whose adapter rule declines it (use `go test` with `-fuzz`) gives `None`. Do not use an adapter without an override for this case: a later plan gives every adapter the method.
   - `every_adapter_declines_an_empty_name_list`: for every adapter in `registry::all()`, `failed_only_argv(&["x".into()], &[])` is `None` (the default body for an adapter without a rule, the first check of every rule for the others). The test names no adapter, so it needs no edit when a later plan gives another adapter the method.
   - `args_are_a_suffix_of_argv`: for each of the six adapters' command words, `split_args` keeps the prefix words in `head` (`env FOO=1 uv run pytest`).
6. Last, the deletions. They come last because r6 deletes the only caller of the two methods (`host_verify/child_kept.rs`) and r3 removes the references to it, so the crate compiles only once both have done it; run `cargo check --lib` after them and report whether it compiles.
   - mod.rs: delete `fn selection_equivalent` and `fn selection_closed` with their doc comments from the trait. Keep `passed_tests`.
   - adapters/cargo_test.rs: delete `mod closed;` and the methods `selection_equivalent` and `selection_closed`. Keep `mod evidence;` (`passed_tests` uses it). Remove an import that became unused.
   - adapters/cargo_test/evidence.rs: delete `CARGO_BARE_FLAGS`, `CARGO_VALUE_FLAGS`, `LIBTEST_BARE_FLAGS`, `selection_equivalent`, `cargo_args_allowed`, `libtest_args_allowed` and `value_word`. Keep `OK_LINE`, `passed_tests` and the test module line. Rewrite the module doc to say only that it reads the tests a run shows passed.
   - adapters/cargo_test/evidence_tests.rs: delete the three tests `selection_equivalent_accepts_the_gates_own_shapes`, `selection_equivalent_rejects_anything_the_gate_command_lacks` and `selection_equivalent_rejects_a_lib_command_with_an_option_the_gate_lacks` and any helper only they used. Keep the three `passed_tests` tests.
   - Delete adapters/cargo_test/closed.rs and adapters/cargo_test/closed_tests.rs.
   - tests.rs: delete the line `assert!(!adapter.selection_equivalent(&argv), "{name}");` (in the test that walks the simplest command of every adapter).
   `passed_tests` stays on the trait: zero_tests.rs still calls it.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/testrun/mod.rs loom/src/testrun/rerun.rs loom/src/testrun/rerun_argv.rs loom/src/testrun/rerun_tests.rs loom/src/testrun/tests.rs loom/src/testrun/adapters/cargo_test.rs loom/src/testrun/adapters/cargo_nextest.rs loom/src/testrun/adapters/go_test.rs loom/src/testrun/adapters/jest.rs loom/src/testrun/adapters/pytest.rs loom/src/testrun/adapters/vitest.rs loom/src/testrun/adapters/cargo_test/evidence.rs loom/src/testrun/adapters/cargo_test/evidence_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::
wc -l loom/src/testrun/rerun.rs loom/src/testrun/rerun_argv.rs loom/src/testrun/adapters/go_test.rs
```

The `cargo test` line runs only your module; it needs the crate to compile, which needs r3 and r4. Run it after the check passes, and report if it cannot yet compile because of a file outside yours. Each override is the four lines pinned above (a blank line, the signature, the one call into rerun_argv, the closing brace) with no doc comment, because the trait method carries it. `go_test.rs` is 394 lines at eb75f61ec and the cap is 400 (`loom/tests/maintainability.rs` fails a production file past it, and `loom/maintainability-baseline.txt` has no row for it), so it ends at 398: add no other line to it, no import and no comment, and report its count. If it is above 400 you wrote more than the four lines: remove the extra.

## Traps

- `recognize::command_args` compares the first word by program name, so `/usr/bin/go` and `./bin/go` match; your head keeps the original first word.
- A pytest node id holds `[` and `]`: it is one argv word and `shell_words` quotes it for the shell.
- Do not write a rule for another adapter. The other 17 stay on the default `None` until plan 2.
- Rust test names and comments in rerun_tests.rs say "the runner" where a rule holds for all; the adapter names are data.

## Report

Files written or changed with line counts; each command above and its result; whether the crate compiled after step 6; anything left undone.

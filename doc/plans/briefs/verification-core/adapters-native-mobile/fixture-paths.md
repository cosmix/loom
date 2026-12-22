Read doc/plans/briefs/verification-core/common.md first (the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# adapters-native-mobile / fixture-paths

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. A mechanical edit of recorded runs; you write no code.

Statements about the repository were read at commit 62beb743c. Plan 1 has run and changed no file under `testrun/fixtures/`; list them again at your stage base with the command of step 1.

## What and why

The recorded runs of four adapters this plan does not otherwise touch hold the working directory of the session that captured them: every path in them that ends in `runner-projects/<adapter>` starts with a temporary directory whose name carries a numeric user id, a session id and the name of the tool that made it. Such a path does not belong in tracked files. The other six directories that hold it are edited by their adapters' workers in this plan's three adapter stages; these four have no other worker here.

## Files you own (16 at 62beb743c)

- loom/src/testrun/fixtures/cargo-test/build-error.stderr
- loom/src/testrun/fixtures/go-test/build-error.meta
- loom/src/testrun/fixtures/go-test/no-match.meta
- loom/src/testrun/fixtures/go-test/one-fail.meta
- loom/src/testrun/fixtures/go-test/one-pass.meta
- loom/src/testrun/fixtures/go-test/suite.meta
- loom/src/testrun/fixtures/pytest/no-match.nocolor.stderr
- loom/src/testrun/fixtures/pytest/no-match.stderr
- loom/src/testrun/fixtures/vitest/no-match.nocolor.stdout
- loom/src/testrun/fixtures/vitest/no-match.stdout
- loom/src/testrun/fixtures/vitest/one-fail.nocolor.stdout
- loom/src/testrun/fixtures/vitest/one-fail.stdout
- loom/src/testrun/fixtures/vitest/one-pass.nocolor.stdout
- loom/src/testrun/fixtures/vitest/one-pass.stdout
- loom/src/testrun/fixtures/vitest/suite.nocolor.stdout
- loom/src/testrun/fixtures/vitest/suite.stdout

No other file. If step 1 lists a file under these four directories that is not above, stop and report it: it is not in the stage's files.

## Steps

1. `rg -l -F '/runner-projects/' loom/src/testrun/fixtures/cargo-test loom/src/testrun/fixtures/go-test loom/src/testrun/fixtures/pytest loom/src/testrun/fixtures/vitest` lists the files; compare with the list above. The pattern starts with a slash on purpose: each directory's `TESTS.md` names the capture project as `runner-projects/<adapter>` without one, and stays as it is.
2. For each directory, `rg -n -m1 -F 'runner-projects/<adapter>' <one of its files>` shows one occurrence. The text to replace is the whole path prefix from its first `/` up to and including `runner-projects/<adapter>` (the adapter's directory name: `cargo-test`, `go-test`, `pytest`, `vitest`). It is the same string in every file of that directory.
3. In each file replace every occurrence of that exact prefix with `/home/user/project` (with a replace-all that changes these bytes alone, for example `perl -pi -e 's{\Q<the prefix>\E}{/home/user/project}g' <files>`; an editor that normalises line endings is not one: carriage returns and long lines stay). Change nothing else: no line added, removed or wrapped, no escape sequence touched, the final newline kept. The `.meta` files of go-test are edited the same way.
4. The search of step 1 prints nothing, and `git diff --stat -- loom/src/testrun/fixtures/cargo-test loom/src/testrun/fixtures/go-test loom/src/testrun/fixtures/pytest loom/src/testrun/fixtures/vitest` shows as many lines added as deleted.
5. Once the crate compiles (the other workers of the stage are adding code beside you; `cargo check --manifest-path loom/Cargo.toml --lib --profile test` tells you), run the four adapters' existing tests and the classification test over every fixture:

```bash
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::cargo_test
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::go_test
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::pytest
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::vitest
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests::every_fixture_classifies_as_expected
```

They pass on the changed text. A test that fails because it expected the old path (one of plan 1's, for instance): stop and report it with its name, and change no assertion.

## Report

The files changed with the number of lines each (added equals deleted), the result of each command, and any file step 1 listed that this brief does not.

# What each test-runner adapter can select and report

Question: for which test runners can loom run a chosen subset of tests by name, and tell which tests failed from the output of a run? Read from the code at 561e89f03 on 2026-12-20 by a read-only agent. Paths are relative to `loom/src/testrun/` unless they start at the repository root.

All 23 adapters are in scope. Only `cargo-test` and `cargo-nextest` can select by test name in the selection command. Six adapters name failed tests from output. Paths are under `loom/src/testrun/` unless absolute.

## 1. TestRunnerAdapter methods (mod.rs)

| Method | Line | Meaning | Default |
|---|---|---|---|
| `name` | 130 | adapter name | required |
| `language` | 133 | language profile | required |
| `recognizes(argv)` | 137 | argv runs this runner | required |
| `is_full_run(argv)` | 141 | runs the whole suite, no filter | required |
| `single_test_command(file,test,pkg_dir)` | 152 | command for one test | required |
| `scoped_test_command` | 157 (body 163-165) | single test restricted to a build target | delegates to single_test_command |
| `run_root_markers` | 172 | files that make a dir the run root | `[]` |
| `selection_names` | 177 (body 178) | `Files` or `LibtestPaths` | `Files` |
| `required_environment(root,pkg_dir)` | 185 | installed dir the run needs | `None` |
| `select_command(targets,pkg_dir)` | 191 | one command for many targets, or None | required |
| `scoped_select_command` | 198 (body 204) | select restricted to a build target | `None` |
| `parse` | 208 | counts and build status | required |
| `compile_rejected` | 214 | compiler rejected the code | `parse().build_failed` |
| `unfinished_tests` | 222 | tests started, not finished | `None` |
| `failed_tests` | 230 | names of failed tests | `None` |
| `passed_tests` | 236 | names of passed tests | `None` |
| `selection_equivalent(argv)` | 244 | gate command stands in for argv | `false` |
| `selection_closed(argv,dir)` | 252 | runs only the gate's own code | `false` |

`SelectionNames` is at mod.rs:115.

## 2. Per-adapter table

Abbreviations for "left at default": sc=scoped_test_command, rm=run_root_markers, sn=selection_names, re=required_environment, ss=scoped_select_command, cr=compile_rejected, ut=unfinished_tests, ft=failed_tests, pt=passed_tests, se=selection_equivalent, sx=selection_closed.

Single-test column is `single_test_command`. Select column is `select_command`, which takes the targets it is given.

| adapter (adapters/…) | language (line) | by name, single (line) | select_command takes (line) | whole file | names failed tests | left at default |
|---|---|---|---|---|---|---|
| bun_test.rs | javascript (63) | `bun test FILE -t NAME` (90-94) | files only (98-106) | yes | no | sc sn ss cr ut ft pt se sx |
| cargo_nextest.rs | rust (110) | `cargo nextest run -E test(=NAME)` (140-142) | names as `test(=name)` filterset (157-165) | no | yes (204) | re ss ut pt se sx |
| cargo_test.rs | rust (94) | `cargo test NAME -- --exact` (126-128) | libtest names, `cargo test -- names` (146-149) | no | yes (204) | re |
| ctest.rs | cpp (54) | `cmake --build build && ctest -R ^NAME$` (77-79) | none, None (82-84) | no | no (ut only, 103) | sc rm sn re ss cr ft pt se sx |
| dart_test.rs | dart (80) | `dart test FILE --name` (102-106) | files (111-113) | yes | no | sc sn re ss cr ut ft pt se sx |
| dotnet_test.rs | csharp (84) | `dotnet test --filter FullyQualifiedName=` (115-117) | none (120-122) | no | no | sc sn re ss cr ut ft pt se sx |
| flutter_test.rs | dart (69) | `flutter test FILE --name` (91-95) | files (101-103) | yes | no | sc sn re ss cr ut ft pt se sx |
| go_test.rs | go (79) | `go test PKG -run ^NAME$ -v` (105-109) | packages from file paths (114-121) | package only | yes (158) | sc sn re ss cr pt se sx |
| gradle.rs | java (74) | `gradle test --tests NAME` (91-93) | none (96-98) | no | no | sc rm sn re ss cr ut ft pt se sx |
| jest.rs | javascript (54) | `RUNNER jest FILE -t` (93-97) | files (101-107) | yes | yes (131) | sc sn ss cr ut pt se sx |
| maven.rs | java (105) | `mvn test -Dtest=NAME` (122-123) | none (126-128) | no | no | sc rm sn re ss cr ut ft pt se sx |
| minitest.rs | ruby (91) | `ruby -Itest FILE -n /^NAME$/` (120-123) | one run per file (127-132) | yes | no | sc sn re ss cr ft pt se sx |
| mix_test.rs | elixir (55) | `mix test FILE --only test:NAME` (77-79) | none (82-84) | no | no | sc sn re ss cr ft pt se sx |
| mocha.rs | javascript (63) | `RUNNER mocha FILE --grep` (99-103) | files (107-113) | yes | no | sc sn ss cr ut ft pt se sx |
| node_test.rs | javascript (54) | `node --test --test-name-pattern=^NAME$ FILE` (82-85) | files (89-94) | yes | no | sc rm sn ss cr ut ft pt se sx |
| pest.rs | php (65) | `vendor/bin/pest --filter NAME FILE` (89-91) | none (94-96) | no | no | sc sn re ss cr ut ft pt se sx |
| phpunit.rs | php (74) | `vendor/bin/phpunit --filter NAME FILE` (98-100) | none (103-105) | no | no | sc sn re ss cr ut ft pt se sx |
| pytest.rs | python (83) | `RUNNER FILE::NAME -q` (117-119) | files (124-130) | yes | yes (157) | sc rm sn ss cr pt se sx |
| rspec.rs | ruby (80) | `RUNNER FILE -E` (102-104) | files (110-112) | yes | no | sc sn re ss cr ut ft pt se sx |
| sbt.rs | scala (73) | `sbt "testOnly NAME"` (100-101) | none (104-106) | no | no | sc rm sn re ss cr ut ft pt se sx |
| swift_test.rs | swift (33) | `swift test --filter` (54-57) | none (61-63) | no | no | sc sn re ss cr ut ft pt se sx |
| unittest.rs | python (67) | `PREFIX NAME -v` (91-92) | name, else file path (95-102) | yes (98) | no | sc rm sn ss cr ft pt se sx |
| vitest.rs | javascript (52) | `RUNNER vitest run FILE -t` (93-97) | files (100-106) | yes | yes (132) | sc sn ss cr ut pt se sx |

Only `cargo_test` and `cargo_nextest` select by name, through `LibtestPaths` (cargo_test.rs:98-100, cargo_nextest.rs:114-116). `unittest` also accepts a name, falling back to the file path.

## 3. Recognition (recognize, located_invocations)

- `registry::recognize` (registry.rs:22-26) returns the first adapter whose `recognizes(argv)` matches an argv from `invocations`.
- `invocations` (recognize.rs:71) calls `located_invocations` (recognize.rs:78). It lexes the command, follows `cd`, and replaces a package-script call with its `scripts.test` text (recognize.rs:121-133).
- The script runners it expands are `npm`, `npm run`, `bun run`, `pnpm`, `yarn` (recognize.rs:28-35), up to depth 3 (recognize.rs:23-24).
- Wrapper prefixes are handled by `command_args` (recognize.rs:141) and `strip_prefixes` (recognize.rs:152).
- A Makefile target or a shell script stays as argv `make …` or `./x.sh`, and no adapter matches it, so `recognize` returns None. No `make` handling exists in recognize.rs or registry.rs (rg).
- Callers of `recognize` with None: `is_test_runner` returns false, so the criterion is not kept (child_kept.rs:332-340); `zero_tests` returns nothing (zero_tests.rs:57); `parsed` returns None (child_base.rs:235); `classify` yields no lint (validation_suite.rs:43-51); the denial check sees no rejection (environment.rs:146).
- Fallback: `unfinished_tests` tries every adapter on the output (registry.rs:34-40).
- The impact gate picks its adapter by runner name from the plan, not from the command (replay.rs:94, failure.rs:67).
- A contract's `test` string is run as-is when there is no adapter (run_dir.rs:108).

## 4. Methods beyond the basics

- `passed_tests`: only cargo_test (cargo_test.rs:208 → cargo_test/evidence.rs:40-52). It returns names from `ok` lines, or None when there is no `running` line.
- `selection_equivalent`: only cargo_test (cargo_test.rs:212 → evidence.rs:58-70). It is true only for `cargo test --lib` with allowlisted options.
- `selection_closed`: only cargo_test (cargo_test.rs:216 → cargo_test/closed.rs:25-45). It is true only when the manifest has no path dependency and no other workspace member.
- All other adapters keep the defaults (mod.rs:236-252).

## 5. Callers

- `select_command`: impact gate `run_selection` (impact_tests/runs.rs:74-77, message "cannot select tests by file"); split/`has_unscoped_part` (impact_tests/scoped.rs:26-41, 61-63); replay (impact_tests/replay.rs:75).
- `scoped_select_command`: impact_tests/scoped.rs:88.
- `single_test_command` / `scoped_test_command`: contract run command (verify/contracts/run_dir.rs:104-108).
- `failed_tests`: impact gate (impact_tests/runs.rs:155, 179, 187-193). The `testrun/failed_tests.rs` uses are unit tests (fixture list at failed_tests.rs:6-16).
- `passed_tests`: impact gate pass record (impact_tests/runs.rs:125); zero-test check (criteria/zero_tests.rs:23).
- `selection_equivalent` / `selection_closed`: `is_test_runner` (host_verify/child_kept.rs:336-338), called from child_kept.rs:307.
- `unfinished_tests`: registry.rs:38.

## Not established

- Which caller chooses the contract's adapter (run_dir.rs:76 takes an `Option`).
- The exact `name()` strings and the exact `language()` strings beyond the lines listed above.

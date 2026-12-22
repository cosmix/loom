Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

- Exit 0: `one-pass`, `no-match`. Uncertain until captured on an sbt host.
- Exit 1: `one-fail`, `suite`, `build-error`. Uncertain until captured on an sbt host.

The exit values follow the stage's sbt contract; the console text and codes are not host captures.

## Failed-test scenarios (`failed/`)

Type of every row: `documented`. Source: sbt documentation, "Testing" (<https://www.scala-sbt.org/1.x/docs/Testing.html>, read 2026-12-20: `testOnly <class>...`, framework arguments after `--`). That page holds no failed-run transcript. The ScalaTest lines (`<Suite>:` header, `- <text> *** FAILED ***`) are the shape of the existing sbt `one-fail` fixture; the `Failed tests:` block with one tab-indented class per line and the ScalaTest runner summary are written from the author's knowledge of sbt 1.x. The ScalaTest runner options `-t <exact test name>` used by the narrowing rule were NOT read in ScalaTest's documentation at plan time. The runner's own source and expected-output files were not read, and no file was fetched.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.scalatest | documented | two ScalaTest failures in one suite |
| failed/one-fail.two-suites | documented | one failure in each of two suites, the second in a package |

Unproven: written from the documented format, no captured run and no upstream expected-output file was fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None`): ScalaTest styles that print a subject or a scope above the test line (FlatSpec, FunSpec, WordSpec): any `[info]` line that is neither a `-` result nor indented, between the suite header and a failed test, refuses the run; JUnit (junit-interface), MUnit and specs2 output; `sbt -error`/`-warn` verbosity; a test name with a double quote, a backslash or a semicolon (named by `failed_tests`; `failed_only_argv` refuses it).

Uncovered forms also include an errored run (`[error] Error: Total` or `Error during tests:`), a compile failure in any project, and a class listed under `Failed tests:` with no recorded failed test: no test is named. The names must number the failures and errors of every project's total line together.

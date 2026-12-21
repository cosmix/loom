# sbt: provenance rows for the failed-test scenarios

Append these rows to `loom/src/testrun/fixtures/sbt/PROVENANCE.md` (extend the file; keep its existing text and rows). Scenarios live in `failed/` beside the existing ones: `failed/<scenario>.{stdout,stderr,meta}`, copied byte for byte from this directory.

Type of every row: `documented`. Source: sbt documentation, "Testing" (https://www.scala-sbt.org/1.x/docs/Testing.html, read 2026-12-20: `testOnly <class>...`, framework arguments after `--`). That page holds no failed-run transcript. The ScalaTest lines (`<Suite>:` header, `- <text> *** FAILED ***`) are the shape of the existing sbt `one-fail` fixture; the `Failed tests:` block with one tab-indented class per line and the ScalaTest runner summary are written from the author's knowledge of sbt 1.x. The ScalaTest runner options `-t <exact test name>` used by the narrowing rule were NOT read in ScalaTest's documentation at plan time.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.scalatest | documented | two ScalaTest failures in one suite |
| failed/one-fail.two-suites | documented | one failure in each of two suites, the second in a package |

Unproven: written from the documented format, no captured run and no upstream expected-output file was fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None`): nested ScalaTest scopes (FunSpec `describe`, FlatSpec subjects); JUnit (junit-interface), MUnit and specs2 output; `sbt -error`/`-warn` verbosity; a test name with a double quote or backslash.

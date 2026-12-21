# maven: provenance rows for the failed-test scenarios

Append these rows to `loom/src/testrun/fixtures/maven/PROVENANCE.md` (extend the file; keep its existing text and rows). Scenarios live in `failed/` beside the existing ones: `failed/<scenario>.{stdout,stderr,meta}`, copied byte for byte from this directory.

Type of every row: `documented`. Source: Maven Surefire plugin documentation (https://maven.apache.org/surefire/maven-surefire-plugin/examples/single-test.html, read 2026-12-20: `-Dtest` syntax) for narrowing. The failure-line shapes (`[ERROR] <class>.<method> -- Time elapsed: <t> s <<< FAILURE!`, `[ERROR] Failures: ` / `[ERROR] Errors: ` and `[ERROR]   Class.method:line message`) are written from the author's knowledge of Surefire 3.x console output: the Surefire source (`DefaultReporterFactory`, `WrappedReportEntry`) was NOT read at plan time. The worker has no network: the shapes are the least verified part of this adapter. The existing maven fixtures name the failing class only (`-- in example.AlphaTest`), no method.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.methods | documented | one assertion failure and one error in one class, per-method `<<< FAILURE!` / `<<< ERROR!` lines and the `Failures:` / `Errors:` summary |
| failed/one-fail.methods-quiet | documented | the same under `mvn -q` (ERROR lines only) |

Unproven: written from the documented format, no captured run and no upstream expected-output file was fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None`): JUnit 5 `@ParameterizedTest` and `@Nested` names; a failure in a class or setup (printed as `<<< ERROR!` on the class); TestNG; flaky-test lines (`Flakes:`); `-Dsurefire.useFile` and report-only output; `mvn -q` on a passing run (no count line, hence `None` by design).

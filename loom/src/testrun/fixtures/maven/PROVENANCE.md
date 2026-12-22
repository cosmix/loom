Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

Exit codes used:

- `0`: one-pass.
- `1`: one-fail, suite, no-match (Surefire's default `-Dtest` no-match failure), build-error (compilation failure).

Uncertain exit codes: none for these documented default behaviors. Output wording and placement should be checked against a captured Maven run.

## Failed-test scenarios

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.methods | documented | one assertion failure and one error in one class, per-method `<<< FAILURE!` / `<<< ERROR!` lines and the `Failures:` / `Errors:` summary |
| failed/one-fail.methods-quiet | documented | the same under `mvn -q` (ERROR lines only) |

Both scenarios use per-method failure lines written from the expected Surefire
3.x console format. The `-Dtest` selector follows the [Surefire single-test
documentation](https://maven.apache.org/surefire/maven-surefire-plugin/examples/single-test.html).
The skipped-module and forked-VM messages in the tests use documented Maven
output. The reactor behavior is described in the [Maven guide to multiple
modules](https://maven.apache.org/guides/mini/guide-multiple-modules.html).

These scenarios and messages are unproven. No captured run was available. No
Surefire reporter source or upstream expected-output file was read, and no
upstream file was fetched.

Uncovered forms include JUnit 5 parameterized and nested names, class and setup
errors, TestNG, flaky reruns, and report-only output. Quiet runs can hide the
aggregate count or build footer. A `skipAfterFailureCount` setting in `pom.xml`
can stop the run early without leaving a marker these rules check.

No test is named when the output holds a compile failure in any module, a class-level error line, or a failed method this rule cannot select (parameterised, or in an inner class). The names must number the failures and errors of every module's aggregate line together.

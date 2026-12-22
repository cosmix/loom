Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

Exit codes used: `one-pass` 0; `one-fail` 1; `no-match` 1; `suite` 1; `build-error` 1. None are marked uncertain; these values follow the stage brief's Gradle exit behavior.

## Failed-test scenarios

The Gradle manual describes LIFECYCLE failure logging and SHORT exceptions. The DSL reference describes `displayGranularity` 2. [Testing in Java and JVM projects](https://docs.gradle.org/current/userguide/java_testing.html), [TestLoggingContainer DSL](https://docs.gradle.org/current/dsl/org.gradle.api.tasks.testing.logging.TestLoggingContainer.html).

The brief identifies `AbstractTestLogger.getEventPath` as the event path builder. The count line follows the existing `one-fail` fixture.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.multi | documented | assertion failure, exception outside an assertion, a display name with spaces, three failures in one run |
| failed/one-fail.junit4 | documented | JUnit 4 name without parentheses |
| failed/one-fail.nested | documented | nested class `Outer$Inner` |

Unproven: written from the documented format. No captured run is available. The runner's source and upstream expected-output files were not read or fetched for this implementation.

Uncovered forms include `--info` and `--debug` output, interleaved streams from `testLogging { showStandardStreams }`, parameterised invocation paths, custom `displayGranularity` or `events`, and test class initialisation failures. The parser declines when its distinct event names disagree with the failure count. Narrowing also declines names it cannot express as plain class and method names.

Uncovered forms also include a run in which any project did not compile (`> Compilation failed`, `> Compilation error`, or a failed `compile` task): no test is named.

# gradle: provenance rows for the failed-test scenarios

Append these rows to `loom/src/testrun/fixtures/gradle/PROVENANCE.md` (extend the file; keep its existing text and rows). Scenarios live in `failed/` beside the existing ones: `failed/<scenario>.{stdout,stderr,meta}`, copied byte for byte from this directory.

Type of every row: `documented`. Source: Gradle user manual, "Testing in Java and JVM projects" (https://docs.gradle.org/current/userguide/java_testing.html: LIFECYCLE level logs test failures, SHORT exception format) and the TestLoggingContainer DSL page (https://docs.gradle.org/current/dsl/org.gradle.api.tasks.testing.logging.TestLoggingContainer.html: `displayGranularity` 2 prints "org.someClass > org.someMethod"); the event path is built by `AbstractTestLogger.getEventPath` in gradle/gradle (platforms/software/testing-base, master, read 2026-12-20: names joined with " > ", event name `FAILED` appended). The count line is the one of the existing `one-fail` fixture.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.multi | documented | assertion failure, exception outside an assertion, a display name with spaces, three failures in one run |
| failed/one-fail.junit4 | documented | JUnit 4 name without parentheses |
| failed/one-fail.nested | documented | nested class `Outer$Inner` |

Unproven: written from the documented format, no captured run and no upstream expected-output file was fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None`): `--info` and `--debug` output; `testLogging { showStandardStreams }` interleaved output; a parameterised test (the invocation is a child of a method-level descriptor and its printed path is not evidenced); a `testLogging` that sets `displayGranularity` or `events` away from the defaults; a failure of a test class itself (class initialisation).

# Gradle fixture tests

The documented-format project has `sample.AlphaTest.passes`, `sample.AlphaTest.fails`, and `sample.AlphaTest.alsoPasses`. `one-pass` and `one-fail` use `./gradlew test --tests '<method>'`; `no-match` selects a missing method. `suite` and `build-error` use `./gradlew test`.

## Failure forms (failed/)

- `one-fail.multi`, `./gradlew test`, reports `sample.AlphaTest > fails()`, `sample.AlphaTest > boom()`, and `sample.BetaTest > adds two numbers`.
- `one-fail.junit4`, `./gradlew test`, reports `sample.OldTest > fails`.
- `one-fail.nested`, `./gradlew :app:test`, reports `sample.OuterTest$InnerTest > inner()`.

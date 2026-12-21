# dotnet-test failed-test scenarios: provenance

Rows for `loom/src/testrun/fixtures/dotnet-test/PROVENANCE.md` (the file does not exist at 3d7d3271f; create it with this content). Every scenario is in `failed/`, `failed/<scenario>.{stdout,stderr,meta}`.

All rows: type `captured`, 2026-12-20, linux x64, .NET SDK 10.0.116, VSTest 18.0.2, Microsoft.NET.Test.Sdk 17.14.1, xunit 2.9.3, xunit.runner.visualstudio 3.1.4, project sources in TESTS.md (`FixtureDotnet.csproj`, `UnitTest1.cs`, `Forms.cs`). Env `DOTNET_NOLOGO=1 DOTNET_CLI_TELEMETRY_OPTOUT=1`. Restore ran offline from the local package cache. Scrubbed: the scratch project directory became `/home/user/project`, the home directory `/home/user`; nothing else was changed (checked with a search for the user name, host name and scratch root: no hit).

| Scenario | Type | Command | Form |
| --- | --- | --- | --- |
| failed/one-fail.multi | captured | `dotnet test` | default console logger (minimal) |
| failed/one-fail.multi-quiet | captured | `dotnet test -v q` | quiet |
| failed/one-fail.multi-minimal | captured | `dotnet test -v m` | minimal |
| failed/one-fail.multi-normal | captured | `dotnet test -v n` | normal: MSBuild log, no Failed! line |
| failed/one-fail.multi-tl-on | captured | `dotnet test --tl:on` | terminal logger on a pipe |
| failed/one-fail.exception | captured | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.ErrorTests.Throws"` | exception outside an assertion |
| failed/one-fail.theory | captured | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.TheoryTests.Adds"` | xUnit theory, two failing rows |
| failed/one-fail.nested | captured | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.Outer+Inner.NestedFails"` | nested class |
| failed/one-fail.pattern-name | captured | `dotnet test --filter 'DisplayName=adds \(1+1\) \| equals \= 2 \& more'` | display name with filter operators |
| failed/one-fail.spaces-name | captured | `dotnet test --filter "DisplayName=has some spaces"` | display name with spaces |
| failed/one-fail.narrowed | captured | `dotnet test --filter 'DisplayName=FixtureDotnet.ErrorTests.Throws\|DisplayName=FixtureDotnet.TheoryTests.Adds\(a: 3, b: 4\)'` | the narrowed form of failed_only_argv: two names joined with a vertical bar |

Scenarios of the directory root (`one-pass`, `one-fail`, `no-match`, `suite`, `build-error`, with `.nocolor` variants): captured earlier on SDK 10.0.112 (`fixtures/README.md`). This stage replaces the path of the capture directory by `/home/user/project` in nine of them (`build-error`, `no-match`, `one-fail`, `one-pass`, `suite`, with their `.nocolor` variants where one exists); nothing else in them changes.

Uncovered (no evidence on any rung, `failed_tests` returns `None`): MSTest and NUnit output; Microsoft.Testing.Platform runs (no `[xUnit.net` line); `-v d` (same failure lines as `-v n`, 500 KB, not shipped); a failure outside a test (class or collection fixture setup).

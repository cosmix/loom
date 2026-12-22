# dotnet-test fixture provenance

Each capture below has `.stdout`, `.stderr` and `.meta` files in `failed/`.

The captures ran on Linux x64 on 2026-12-20 with .NET SDK 10.0.116, VSTest 18.0.2, Microsoft.NET.Test.Sdk 17.14.1, xunit 2.9.3 and xunit.runner.visualstudio 3.1.4. The environment included `DOTNET_NOLOGO=1 DOTNET_CLI_TELEMETRY_OPTOUT=1`, and restore used the offline package cache. The captures use `/home/user/project` for the scratch project and `/home/user` for the home directory. The project sources are in [TESTS.md](TESTS.md).

| Scenario | Type | Command | Form |
| --- | --- | --- | --- |
| failed/one-fail.multi | captured | `dotnet test` | default console logger (minimal) |
| failed/one-fail.multi-quiet | captured | `dotnet test -v q` | quiet |
| failed/one-fail.multi-minimal | captured | `dotnet test -v m` | minimal |
| failed/one-fail.multi-normal | captured | `dotnet test -v n` | normal verbosity with MSBuild logging and no `Failed!` count |
| failed/one-fail.multi-tl-on | captured | `dotnet test --tl:on` | terminal logger on a pipe |
| failed/one-fail.exception | captured | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.ErrorTests.Throws"` | exception outside an assertion |
| failed/one-fail.theory | captured | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.TheoryTests.Adds"` | xUnit theory, two failing rows |
| failed/one-fail.nested | captured | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.Outer+Inner.NestedFails"` | nested class |
| failed/one-fail.pattern-name | captured | <code>dotnet test --filter 'DisplayName=adds &#92;(1+1&#92;) &#92;&#124; equals &#92;= 2 &#92;&amp; more'</code> | display name with filter operators |
| failed/one-fail.spaces-name | captured | `dotnet test --filter "DisplayName=has some spaces"` | display name with spaces |
| failed/one-fail.narrowed | captured | <code>dotnet test --filter 'DisplayName=FixtureDotnet.ErrorTests.Throws&#124;DisplayName=FixtureDotnet.TheoryTests.Adds&#92;(a: 3, b: 4&#92;)'</code> | two exact display-name selectors joined with OR |

The root scenarios were captured earlier with SDK 10.0.112. The only edit to the nine root stdout files was replacing the capture directory path with `/home/user/project`.

The captures leave MSTest, NUnit, Microsoft.Testing.Platform, diagnostic verbosity (`-v d`) and class or collection fixture setup failures uncovered. Normal verbosity and terminal logger captures fall back to a whole run because they lack a `Failed!` count.

The abort messages `The active test run was aborted. Reason: Test host process crashed` and `Test Run Aborted.` are VSTest console text reproduced from the author's knowledge. The abort regression test adds them to a captured run.

The adapter declines by-name reruns for listing commands, empty or invalid names, duplicate filters, filters with a missing or empty value, and command-line stop settings (`StopOnFail`, `StopOnError`, `--stop-on-fail`, `--maximum-failed-tests`). Settings enabled only in a `.runsettings` or `xunit.runner.json` file are invisible to the narrowing rule.

No test is named when the output holds a coded MSBuild or compiler error (`: error CS0103:`), since a project that did not build ran no test. Stop settings are refused on either side of `--`, and `--filter:X` is read as an existing filter like `--filter=X`. The compile-error lines the tests add to a captured run are written from the author's knowledge of MSBuild.

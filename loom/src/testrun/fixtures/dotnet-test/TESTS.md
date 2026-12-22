# dotnet-test fixture

Source project: scratch `runner-projects/dotnet-test/` — `dotnet new xunit -n FixtureDotnet`
(xUnit 3 via .NET SDK 10.0.112), namespace `FixtureDotnet`.

`UnitTest1.cs`, `class FixtureTests`:

- `AlphaPasses` (passes)
- `BetaFails` (fails: `Assert.Equal(5, Add(2, 2))`)
- `GammaPasses` (passes)

Filter command form:
`dotnet test --filter "FullyQualifiedName=<Namespace.Class.Method>"`, i.e.
`FullyQualifiedName=FixtureDotnet.FixtureTests.AlphaPasses`.

`.nocolor` variants add `DOTNET_NOLOGO=1 NO_COLOR=1`; output was
byte-for-byte equal (688 vs 687 bytes, a trailing-newline artifact) to the
default run — dotnet test already emits no ANSI color on a redirected pipe.

Notable: `no-match` (`FullyQualifiedName=...DeltaMissing`) exits **0** with
`No test matches the given testcase filter ...` printed to stdout (not
stderr) — another zero-exit-on-no-match runner.

## Failure forms (failed/)

These project sources produced the .NET SDK 10.0.116 captures.

### FixtureDotnet.csproj

```xml
<Project Sdk="Microsoft.NET.Sdk">

  <PropertyGroup>
    <TargetFramework>net10.0</TargetFramework>
    <ImplicitUsings>enable</ImplicitUsings>
    <Nullable>enable</Nullable>
    <IsPackable>false</IsPackable>
  </PropertyGroup>

  <ItemGroup>
    <PackageReference Include="Microsoft.NET.Test.Sdk" Version="17.14.1" />
    <PackageReference Include="xunit" Version="2.9.3" />
    <PackageReference Include="xunit.runner.visualstudio" Version="3.1.4" />
  </ItemGroup>

  <ItemGroup>
    <Using Include="Xunit" />
  </ItemGroup>

</Project>
```

### UnitTest1.cs

```csharp
namespace FixtureDotnet;

public class FixtureTests
{
    private static int Add(int a, int b) => a + b;

    [Fact]
    public void AlphaPasses()
    {
        Assert.Equal(4, Add(2, 2));
    }

    [Fact]
    public void BetaFails()
    {
        Assert.Equal(5, Add(2, 2));
    }

    [Fact]
    public void GammaPasses()
    {
        Assert.True(Add(1, 1) == 2);
    }
}
```

### Forms.cs

```csharp
namespace FixtureDotnet;

public class ErrorTests
{
    [Fact]
    public void Throws()
    {
        throw new InvalidOperationException("boom");
    }
}

public class TheoryTests
{
    [Theory]
    [InlineData(1, 2)]
    [InlineData(2, 2)]
    [InlineData(3, 4)]
    public void Adds(int a, int b)
    {
        Assert.Equal(a, b);
    }
}

public class Outer
{
    public class Inner
    {
        [Fact]
        public void NestedFails()
        {
            Assert.True(false);
        }
    }
}

public class NamedTests
{
    [Fact(DisplayName = "adds (1+1) | equals = 2 & more")]
    public void Pattern()
    {
        Assert.True(false);
    }

    [Fact(DisplayName = "has some spaces")]
    public void Spaces()
    {
        Assert.True(false);
    }
}
```

| Scenario | Command |
| --- | --- |
| failed/one-fail.multi | `dotnet test` |
| failed/one-fail.multi-quiet | `dotnet test -v q` |
| failed/one-fail.multi-minimal | `dotnet test -v m` |
| failed/one-fail.multi-normal | `dotnet test -v n` |
| failed/one-fail.multi-tl-on | `dotnet test --tl:on` |
| failed/one-fail.exception | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.ErrorTests.Throws"` |
| failed/one-fail.theory | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.TheoryTests.Adds"` |
| failed/one-fail.nested | `dotnet test --filter "FullyQualifiedName=FixtureDotnet.Outer+Inner.NestedFails"` |
| failed/one-fail.pattern-name | <code>dotnet test --filter 'DisplayName=adds &#92;(1+1&#92;) &#92;&#124; equals &#92;= 2 &#92;&amp; more'</code> |
| failed/one-fail.spaces-name | `dotnet test --filter "DisplayName=has some spaces"` |
| failed/one-fail.narrowed | <code>dotnet test --filter 'DisplayName=FixtureDotnet.ErrorTests.Throws&#124;DisplayName=FixtureDotnet.TheoryTests.Adds&#92;(a: 3, b: 4&#92;)'</code> |

# Stage Cache Tool Gaps

> Tools the stage cache cannot redirect, and what still fails for them

What [the stage cache](../architecture/stage-build-cache.md) and [the granted host paths](../architecture/execution-containment.md#package-manager-caches-are-granted-to-every-stage) leave uncovered. A session or host job that hits one of these sees `Read-only file system` or `Permission denied` below `HOME`.

## No Variable Moves the Path

- **Dart before 3.13** creates `~/.dart-tool` on every run, and only `--suppress-analytics` or a CI variable stops it. The directory is granted to every session and shared by them all; it holds telemetry files only. Revisit when no supported SDK is older: `DASH__SUPPRESS_ANALYTICS` then suffices for `dart`.
- **Flutter** writes `~/.config/flutter/tool_state` on every run; `XDG_CONFIG_HOME` would move it together with Git's and every other tool's configuration. A session can therefore change the revision `flutter downgrade` offers the operator, which must exist in the operator's own SDK clone. With a `~/.flutter_tool_state` on the host Flutter uses that file, which is not granted. The SDK stays read-only: `flutter upgrade`, `flutter config` and artifact downloads fail, so the host runs `flutter precache` first.
- **.NET 9 and earlier** keep named mutexes below `/tmp/.dotnet`, which a session cannot create. On a host where NuGet has never run, the first `dotnet` command takes one for NuGet's one-time migration and is expected to fail; running `dotnet nuget locals all --list` once on the host creates the marker (`~/.local/share/NuGet/Migrations/1`) that skips it. A project that opens a named mutex of its own fails too. Not measured: only .NET 10 was run, whose mutexes follow `XDG_RUNTIME_DIR`.
- **The sbt launcher script** prints `mkdir: Read-only file system` for `~/.sbt` and goes on.

## Tools With Operator State Stay on the Host's Directory

A tool in `managed_tools.rs::CONFIGURED` or `scripting_tools.rs::WHEN_ABSENT` whose directory exists on the host is not redirected, so the operator's configuration, keys and compilers stay in use. That directory is read-only to a session: an install into an existing `~/.cabal`, `~/.stack`, `~/.opam`, `~/.conan2`, `~/.dub`, `~/.android`, `~/.mix` or `~/.ansible` fails. The stage's `allow_write` is the way out, at the price of a host directory a session can poison.

**Hex with a `~/.hex/hex.config`** is one of these: `HEX_HOME` would move that file, which holds repositories and keys, so it stays unset and `mix deps.get` fails on writing `~/.hex`. The workaround is `allow_write: ["~/.hex"]` with `deny_write: ["~/.hex/hex.config"]`; a grant of `packages` and `cache.ets` alone is too narrow, because Hex writes the cache to a temporary file beside it and renames it (read in Hex's source, not run). A host job is not affected: it always takes the stage's `HEX_HOME`, without the private repositories.

**.NET with a credential provider** in `~/.nuget/plugins` keeps the operator's `~/.dotnet` and `~/.nuget` for the same reason: with `DOTNET_CLI_HOME` moved, NuGet does not start the provider and a private feed answers 401 (measured with .NET 10.0.116).

## User-Wide Installs Are Not Redirected

`go install`, `cargo install`, `npm install --global`, `bun add --global`, `uv tool install`, `pipx install`, `stack install` and `cs install` write a directory on the operator's `PATH` and fail in a session. Granting one would let a session replace a program the operator runs. A stage installs the tool in its project instead.

## Host Jobs

- **Installed executables are not on a host job's `PATH`.** A command the session installed (`gem install`, `cpanm`, `dart pub global activate`, `mix escript.install`, `dotnet tool install --global`, `cabal install`) is found by the session alone: on a host job's `PATH` a session could plant a program a gate runs. A criterion uses a tool the project declares, through its launcher (`dotnet tool run`, `npx`, `poetry run`).
- **Packages found only through a search path or a tool's home are missing in a host job**, because the session could plant code there that ends the criterion with success ([the rule](../architecture/stage-build-cache.md#a-host-job-takes-no-code-search-path-and-no-stored-result)):
  - Ruby gems and Perl modules the session installed outside the tree. Bundler works with `bundle config set --local path vendor/bundle`, Perl with `cpanm -L local` and `PERL5LIB` in the criterion.
  - The package index, store and switches of Cabal, Stack, opam, Conan and DUB, and Ansible collections installed for the user.
  - Hex and rebar3 as Mix archives, unless the host has them in `~/.mix`.
  - Julia packages of a global environment, the host's included; packages of the project's own manifest resolve.

  Where a tool needs its home, the plan names a directory of the tree in every command that uses it, the provision entry and the criterion alike: `CABAL_DIR="$PWD/.cabal-home" cabal test`. That trusts what the session writes there, as `node_modules` in the tree is trusted.
- **What a host job still takes from the session's root.** Dependencies the project names, virtual environments, downloaded toolchains and launchers (`mvnw`, `gradlew`, Bazelisk, sbt's boot directory, browsers), and compiler caches (`GOCACHE`, ccache, sccache, Clang modules). A session that forges an entry in one of them can still forge a pass, as it can in `node_modules` or `target` of the tree.
- **Gradle runs `init.d` scripts and reads `gradle.properties` of `GRADLE_USER_HOME`**, which a host job shares: a private one would lose the distributions `gradlew` downloaded, and no variable separates them.
- **Results stored in the tree or in Bazel's output base are replayed.** No variable turns these off, so the criterion does: `bazel test --nocache_test_results`, `gradle test --rerun-tasks` (up-to-date checks), `dune test --force`, `sbt testFull` in place of sbt 2's incremental `test` and of sbt 1's `testQuick`.
- **Flutter fails in a host job:** it can create nothing below `~/.config`, and an SDK below `HOME` is visible only as far as its `bin` directory (`stage_cache/install_roots.rs` knows no Flutter or Dart layout). `dart` from a system-wide package works.
- **Version managers:** the installed versions of rbenv, RVM and juliaup are readable, their launchers' own files are not. Whether a launcher works in a host job is not measured; the version's own `bin` directory on `PATH` does.

- **Julia packages installed system-wide** (`/usr/local/share/julia/environments`) are not found either: `JULIA_LOAD_PATH=@:@stdlib` leaves out every global environment, because one of them is the session's. Adding the system environment by path would restore them.
- **golangci-lint starts with an empty cache in every host job**, so a stored result is never replayed. A large project sets `--timeout` in the criterion.
- **Provisioned packages of Cabal, Stack, opam, Conan, DUB and Mix are discarded** when the provision command ends, unless the plan names a directory of the tree.

## Planning Sessions

A planning session's script (`plan_session/launch/script.rs`) has neither the stage cache nor `CLAUDE_ENV_FILE`: its commands see the host's caches and runtime directory read-only.

## A Leftover Empty File at the Docs Root Has to Be Deleted by Hand

A sandbox that was killed can leave an empty `doc` file on the host where a session was denied an absent docs root. Docs-root resolution then fails until someone deletes the file. `remove_sandbox_placeholder` (`git/worktree/checks.rs`) repairs `.worktrees` and the other directories loom creates before a deny; the docs root is resolved before that code runs. Fix: treat a zero-byte regular file at the docs root as absent in `fs/docs_root.rs`.

## Leftover Empty Home Files Are Not Repaired

A denied file that is absent (`~/.codex/hooks.json` and others in `home_surfaces`) can be left as an empty file in the same way. An empty `hooks.json` makes `loom install-assets` refuse. Removing it at each start would lift the deny for a moment in another running session, so loom leaves it. The effect of an empty file on the other tools is not measured.

## A Plan's Own deny_write on an Absent Path Can Leave a File

Loom cannot know whether an absent `deny_write` entry of a plan is a file or a directory, so it creates nothing and the sandbox may leave an empty file there. An entry spelled `X/` or `X/**` does say so and could be created like a grant.

## A Foreground loom run Passes a Refused CARGO_HOME to Confined Commands

The daemon drops a refused `CARGO_HOME` or `RUSTUP_HOME`. `loom run` in the foreground keeps the operator's whole environment, so its confined commands still receive the value, and a confined criterion may read below `RUSTUP_HOME`. The change belongs in `process/environment.rs`.

## A Glob Grant Inside the Worktree May Become a Mount Point

`is_inside_cwd` (`sandbox/grant_paths.rs`) keeps globs because "a glob is never mounted". The sandbox runtime's source strips a trailing `/**`, so `src/**` may be bound as `src`, and git then fails to replace it with `Device or resource busy`. Not checked against the installed Claude Code.

## macOS Is Not Covered

The path creation and tool redirects were compiled and run on Linux only. macOS worker boundaries get no stage cache at all, because `with_stage_cache` is Linux-only.

## Planning Chats Create Empty Brief Directories

Opening a planning chat creates one empty `briefs/<slug>` directory for each locked or archived plan that has no bundle, so that the deny on it leaves no file (`plan_session/sandbox/`).

## Tests Still Write the Real Cache Directory

The merge-landing, contract-freeze and host-verification tests create directories below `~/.cache/loom/stage-cache` and `stage-freeze` in the real home. Pin `HOME` through `crate::test_cache_env`. The rule that an empty knowledge directory counts as none is tested on `KnowledgeDir::exists()` and not through `loom knowledge check`.

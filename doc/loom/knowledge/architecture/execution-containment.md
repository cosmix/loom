# Execution Containment

## Read This First: What "Containment" Means In Loom

`CommandConfinement::Confined` prepares an OS boundary in `verify/criteria/confine_host.rs` as well as rebuilding the child environment. Fresh host verification commands use macOS Seatbelt or Linux bubblewrap, allow selected runtime/toolchain reads and worktree writes, and deny network access (on macOS a stage that sets `sandbox.network.allow_local_binding` also gets this host's loopback). Missing containment support is an error. Confined commands run only in a host job's child (`loom stage verify-host`, see [Host Verification Jobs](verification-v2-gates.md)). A session never runs one, so a session sandbox never nests a boundary and needs no nested user namespaces.

The writable tree and the working directory are separate inputs: a command starts in its acceptance or package directory but binds the whole stage worktree root, so monorepo siblings, root `node_modules` and editable path dependencies stay visible. Callers pass the root explicitly (`CriteriaConfig::with_tree_root`, `run_spec_in_optional_tree`), never inferred from a `.git` walk; a working directory outside the tree is refused. With no tree (provisioning, knowledge stages, `spawn_confined`) the working directory is the tree.

Approved plan provision entries use `run_provision_with_timeout`: the same filesystem and environment boundary, with host networking on Linux and outbound networking on macOS. Both modes bind the canonical target of a symlinked `/etc/resolv.conf` read-only before remounting the sandbox root, and bind nothing when that target is missing (a dangling link does not fail the wrap). Criteria never get network; the plan's `allowed_domains` reach only the session, so a tool a criterion needs is installed by a `provision` entry.

Linux criteria get a private `--tmpfs /tmp` and `--tmpfs /var/tmp`, mounted before every bind, with `TMPDIR`/`TMP`/`TEMP=/tmp`; writes there never reach the host. A fresh boundary sets `GIT_CONFIG_GLOBAL=/dev/null`.

In Confined mode only, a linked worktree's git metadata is bound read-only (`verify/criteria/confine_git.rs::git_dirs`): the worktree's admin dir and the common dir's `config`, `objects`, `refs`, `packed-refs`, `reftable`, `info`, `HEAD` and `shallow`, never `hooks`, other worktrees' admin dirs, the main index or `FETCH_HEAD`. The tree's `.git` file is agent-writable, so the anchor is loom's own layout: the tree's parent must be `.worktrees`, the repository is its grandparent, `<repository>/.git` must be a real directory, the admin dir must sit in `<common>/worktrees`, its `commondir` must resolve to the common dir and its `gitdir` back to `<tree>/.git`, all read through bounded, no-follow, non-blocking reads; a common entry is bound only when its canonical path is its own. Any mismatch binds nothing and git fails inside the sandbox. The pass-cache fingerprint keys on content: a manifest of (path, mode, git blob oid) for tracked and untracked non-ignored files, with every path `git status` lists read from disk (`verify/criteria/cache_manifest.rs`), plus the worktree's `HEAD` text, i.e. the branch name (`cache_git_state.rs`). Commit identity, refs and staging are deliberately not inputs, so committing exactly the tree `loom check` passed keeps every pass for `loom stage complete`; criteria that run git are never cached (`cache.rs`). An unreadable state, or an assume-unchanged, skip-worktree, unmerged, symlink or submodule entry, makes the run uncacheable. `loom check --no-cache` skips the lookup and still stores verified passes.

Private per-command scratch (`os_confine/scratch.rs`) stays outside the working tree so recursive linting does not traverse Cargo cache symlinks. A confined command of a stage runs with the stage's build cache ([Stage Build Cache](stage-build-cache.md)): its package-manager, Go, ccache, Maven and Gradle caches live in one root per stage, which is the only writable cache path, with the host's caches readable as seeds and toolchains under the operator's home readable. The per-command scratch caches apply only without a stage cache (plan dry-run, `spawn_confined`, `format_problems`, tests): Bun, uv and XDG caches go to the scratch (temporary files to the private `/tmp` on Linux, to the scratch elsewhere), granted writable as one exact path, with selected installed Bun/uv caches and uv Python runtimes read-only and the real home protected ([what still starts cold](../concerns/sandbox-and-confinement-gaps.md#per-command-package-manager-caches)). Owned process retirement releases scratch. See [the Biome traversal regression](../mistakes/sandbox-and-settings.md#verifier-scratch-participates-in-project-lint-traversal).

`CARGO_HOME` inside the boundary is the host's own path wherever the launcher allows it: Cargo fingerprints registry packages by their absolute `$CARGO_HOME/registry/src` path, so any other path rebuilds every dependency (`Dirty <crate>: the path to the source changed`), and a target directory the session's own builds share flips between two builds ([home per command](../mistakes/completion-runtime.md), [linked home on macOS](../mistakes/cargo-under-confinement.md#the-contract-freeze-rebuilt-every-dependency-on-macos-because-its-cargo-home-path-differed-from-the-sessions)).

- **Linux (`CargoHome::Mounted`):** Bubblewrap binds `<scratch>/cargo` writable at the host path, after every other read root, then the host `bin`, `registry` and `git` read-only over it (`confine_host.rs::bind_read_roots`). Sources keep the paths the session's own `cargo` builds against, so a target directory warmed outside the boundary stays warm inside it, and the host Cargo config and credentials files stay hidden.
- **macOS (`CargoHome::Host`):** Seatbelt cannot remap a path, so the command reads the host home in place, with nothing in it writable. `confine_seatbelt.rs::host_cargo_home_rules` allows reads of Cargo's four state files, so Cargo opens its locks and only warns `failed to save last-use data`. It also hides the home's Cargo config and credentials files (`HIDDEN_IN_CARGO_HOME`) by name, metadata included, at the path and the symlink target: Cargo fails on a config file it can see but cannot read. As on Linux, the host Cargo config does not apply inside the boundary.
- **Overlap (`CargoHome::Linked`):** a Cargo home that overlaps the tree, on either platform. A persistent per-tree `<temp root>/.loom-cargo-<sha256(tree)[..12]>` links the host `registry` and `git`, and Seatbelt grants it read and write. A same-user stage agent can create or edit it, so `os_confine/scratch/linked_home.rs::populate` reduces it before every command, through one directory descriptor opened without following links, to those links and Cargo's regular state files (`.package-cache`, `.package-cache-mutate`, `.global-cache`, `.global-cache-journal`). A symlinked or foreign-owned home is refused. Entries written after populate survive until the next command's populate.

The confined command preparer derives `LOOM_BIN` from the running executable, prepends its directory to `PATH`, and exposes only that binary as a read-only runtime path. Ambient `LOOM_BIN` cannot select another binary. The containment cache policy revision is `host-os-boundary-v10` (`verify/criteria/confine.rs::containment_policy_revision`); every spelling of the randomized scratch path (`os_confine::seatbelt::spellings`) is normalized for stable cache identity. `os_confine` owns roots, bwrap, seatbelt, environment, scratch, PID namespace and developer tools; permission rules and hook entries are built by `sandbox::settings::emit`.

No command inherits a boundary: a confined command never reuses a session's sandbox or capsule, on macOS or Linux, and an existing session's grants do not reach a criterion. Stage `NetworkConfig` controls the session capsule, not a per-command network override. `ConfinedChild` and the criterion executor retain resources until owned-process retirement.

## The Two Confinement Levels

`CommandConfinement` lives in `models/stage/sandbox_config.rs` and uses kebab-case YAML.

| Level      | YAML                 | Behavior                                                                                            |
| ---------- | -------------------- | --------------------------------------------------------------------------------------------------- |
| `Confined` | `confined` (default) | Rebuild the allowlisted environment and apply the host OS boundary (Seatbelt or bubblewrap).        |
| `Inherit`  | `inherit`            | Explicitly retain the invoking environment; no OS boundary is added (`verify/criteria/confine.rs`). |

The plan sets `command_confinement`; a stage may override it. `resolve_confinement` and `plan_confinement` centralize precedence. The macOS Seatbelt profile is described in [Seatbelt Completion Profile](stage-build-cache.md).

## What Goes Through `spawn_confined`

Plan-authored acceptance, setup, truth, wiring and dead-code commands use the shared command preparation and criterion executor in `verify/criteria`. `spawn_confined` exposes an owned `ConfinedChild`; executor paths retain `PreparedCommand` resources while managing process retirement and bounded output. Environment allowlisting prevents ambient credentials from becoming plan privileges.

## The Host Environment Allowlist

Three allow-only lists decide which host variables reach which process; anything absent is dropped.
The principle is **locations and login identity yes, live credentials no**. In `process/environment.rs`,
`STAGE_HOST_ENV_ALLOWLIST` serves `apply_stage_environment` (`spawn_confined`, the native spawner's
`spawn_in_terminal`, the tmux server commands) and `AGENT_SESSION_ENV_NAMES` serves the stage
wrapper's `exec env -i` list; `HOST_ENV_ALLOWLIST` in `daemon/server/environment.rs` serves the daemon
child ([Launching the Daemon](orchestrator-loop.md)).

`STAGE_HOST_ENV_ALLOWLIST` forwards `HOME`, `PATH`; `USER` and `LOGNAME` (they name the operator, and
on macOS the `claude` CLI finds its Keychain login by `$USER`, so a session without it reads "Not
logged in"); `CARGO_HOME`, `RUSTUP_HOME` (locations CI images relocate); `SCCACHE_DIR`,
`SCCACHE_CACHE_SIZE` (inert without a selected wrapper, whose policy is in
`orchestrator/terminal/launch/build_cache.rs`; `RUSTC_WRAPPER` is not forwarded); `LANG`, `LC_ALL`,
`LC_CTYPE`, `TERM`, `TERMINFO`, `TERMINFO_DIRS`, `COLORTERM`, `TERM_PROGRAM`, `SHELL`; `DISPLAY`,
`WAYLAND_DISPLAY`, `XAUTHORITY`, `DBUS_SESSION_BUS_ADDRESS`, `XDG_RUNTIME_DIR`; `TMUX_TMPDIR`, `TMUX`,
`TMUX_PANE`, `TMPDIR`; the proxy variables in both cases (`HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`,
`ALL_PROXY`); and the CA bundle locations `SSL_CERT_FILE`, `SSL_CERT_DIR`, `NIX_SSL_CERT_FILE`. A proxy variable whose URL carries userinfo is a credential: `verify/criteria/confine.rs::apply_confined_environment` calls `stage_cache::drop_credentialed_proxies`, which removes it from every confined command. It is dropped, never stripped, because a stripped URL fails with 407 and the policy matches the `GOPROXY` rule. Provision commands behind an authenticated proxy therefore lose the proxy unless the stage sets `command_confinement: inherit`.
`TERMINFO*` pair with `TERM`: without the capability database the name is unresolvable (kitty), and
a tmux probe on it exits non-zero like "the server is not accepting clients".

`AGENT_SESSION_ENV_NAMES` is the **single source for the wrapper**: `wrapper/script_text.rs` renders
its shell loop with `AGENT_SESSION_ENV_NAMES.join(" ")`, and the wrapper writes `HOME` and `PATH`
itself (`PATH` falls back to `/usr/bin:/bin`). It holds the locale, terminal, display, session and tmux
names, `TMPDIR`, `SCCACHE_DIR`, `SCCACHE_CACHE_SIZE`, `USER` and `LOGNAME`; the proxy, CA bundle,
`CARGO_HOME` and `RUSTUP_HOME` names are not forwarded to sessions
([Three Stage Environment Allowlists](../concerns/sandbox-and-confinement-gaps.md#three-stage-environment-allowlists)).
Tests require every session name in `STAGE_HOST_ENV_ALLOWLIST` (the half-fix that left `USER` unset
on the tmux and native spawn paths) and in the daemon list.

**Withheld from every stage list:** `SSH_AUTH_SOCK`, a live credential-agent socket, so a criterion
needing SSH auth fails by design. The list must still let a build toolchain find itself: a criterion
that cannot run `cargo` fails the stage as loudly as a real defect.

## Honest Limits

Fresh host containment is the only OS boundary a confined command gets. `Inherit` is an explicit opt-in to the caller environment, with no boundary added.

The policy is OS-specific and permits the runtime/toolchain paths needed to execute commands. It is not a CPU/memory quota or an immutable-input snapshot. Generated dependencies can remain ambient, and before/after verification snapshots do not detect transient mutate-and-restore behavior. Boundary tests must exercise actual launchers with readable/writable outside canaries and report platform skips; unit tests of environment construction alone do not prove confinement.

## Sandbox Settings Emission — `Edit(path)`, Never `Write(path)`

`sandbox/settings.rs` generates the per-stage Claude Code `settings.json` that
bounds the agent **session** (a different mechanism from `spawn_confined`, which
bounds plan-authored commands — do not conflate them).

**Claude Code's file permission check consults only `Edit(path)`.** A `Write(path)`
rule — allow or deny — is inert. `sandbox/settings.rs::generate_settings_json` carries an explicit
`IMPORTANT` comment recording this. Loom's generated stage settings are therefore
clean of the inert form.

Two things not to "fix" without reading the reasoning first:

- **Deny beats allow.** A blanket `Edit` deny paired with a narrower `Edit` allow
  blocks the directory the session needs. Scope carefully.
- **Pre-existing user deny rules are carried forward on purpose**
  (`sandbox/settings.rs::carry_forward_denies`, applied by `merge_existing_permissions`), then
  migrated out of the inert `Write(...)` spelling by
  `fs/permissions/write_rules.rs::migrate_inert_write_denies`: a user-authored
  `Write(~/.bashrc)` survives as `Edit(~/.bashrc)`, while blanket, parent-traversal and
  knowledge-channel `Write` rules are dropped
  (`fs/permissions/tests/write_rules_tests.rs::test_migrate_inert_write_denies_rewrites_drops_and_passes_through`).
  `allow` is never carried: it is rebuilt from config on every write. Stripping the
  developer's own deny rules would silently discard their configuration, so this is the
  opposite policy from loom's own emitted rules, and both are correct.

`allow_write` rules also have parent traversal filtered out at the emitter, which
is what actually closes the path-escape hole at the point of use.

The planning sessions' settings are the second producer: `loom::plan_session::sandbox` writes their `settings.json` per session kind and not through `generate_settings_json` ([Planning Session Sandbox](planning-session-sandbox.md)).

## Package-Manager Caches Are Granted To Every Stage

`sandbox::PACKAGE_MANAGER_CACHE_WRITE_PATHS` (`sandbox/package_caches.rs`) lists the
Cargo and rustup cache directories, in tilde form: `~/.cargo/registry`, `~/.cargo/git`,
the three Cargo lock and tracking files, and `~/.rustup/{downloads,tmp,update-hashes}`.
It is emitted into `sandbox.filesystem.allowWrite` of every session capsule through
`sandbox/settings/policy.rs::filesystem_settings` (order: plan `allow_write` entries, the
Cargo and rustup caches, then codex's own state paths when that lane is licensed). The
capsule is their only carrier: nothing merges them into the main checkout's
`.claude/settings.local.json`. Every other ecosystem (bun, npm, pnpm, yarn, deno, uv, pip,
go, ccache, sccache, gradle, maven) writes the stage's cache root, which
`stage_cache/session.rs::apply_session_grant` adds to the same list
([Stage Build Cache](stage-build-cache.md)); the host caches of those tools are not
session-writable.

**Cache-only policy.** Only cache directories are listed, never a
credential-bearing parent: `~/.cargo` as a whole is not granted
(`~/.cargo/credentials.toml` lives there), nor `~/.rustup/toolchains`, `~/.m2`,
`~/.gradle` or `~/.config`.

**Two limits, same as any `allowWrite` entry:** (1) a directory that does not exist on the
host at session start is skipped by the sandbox, not created, so a Cargo or rustup cache of
a machine that never ran them fails until it exists (the stage cache root is `ensure()`d
before the capsule names it); (2) a relocation by `CARGO_HOME` or `RUSTUP_HOME` is not
covered and needs an explicit plan `allow_write` entry.

**Detection rule:** `EROFS` / `Read-only file system` from Cargo or rustup inside a stage
means one of those two limits, not a code bug. From any other package manager it means the
command ran outside the stage cache environment (a stage without the wrapper exports) or a
cache variable was overridden to a path outside the root.

## The Test Pattern That Makes A Boundary Test Able To Fail

This is the most reusable thing the containment work produced, and it belongs on
every future boundary test in this repo.

`verify/criteria/tests/confine_tests.rs` ships a **matched positive and negative
control**: `confined_shell_command_does_not_see_ambient_secret` **and**
`inherited_shell_command_does_see_ambient_secret`. The pair distinguishes "the
scrub works" from "the canary was never set" — which a single negative assertion
cannot do. `process/environment.rs::ambient_secret_canary_is_excluded_but_terminal_basics_survive` does the same at unit level by actually
exec'ing `/usr/bin/env` and asserting the canary string is absent from real child
output, rather than inspecting a `Command` struct.

**Rule: a boundary test needs the inherit/allow case asserted alongside the deny
case, or it cannot fail when the boundary silently stops applying.** See
`mistakes/tests-that-cannot-fail.md` for the counter-example this plan also
produced.

## Containment Entry Points

| Path                                                           | Why                                                                                       |
| -------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| `loom/src/verify/criteria/confine.rs`                          | `spawn_confined`, `resolve_confinement`, `plan_confinement` — start here                  |
| `loom/src/process/environment.rs`                              | the allowlist and `apply_stage_environment`                                               |
| `loom/src/stage_cache/mod.rs`                                  | `StageCache`: the per-stage build-cache root every confined consumer shares ([Stage Build Cache](stage-build-cache.md)) |
| `loom/src/models/stage/sandbox_config.rs::CommandConfinement`  | `CommandConfinement`; `NetworkConfig`                                              |
| `loom/src/plan/schema/types.rs::SandboxConfig`                 | plan-level `command_confinement`                                                          |
| `loom/src/sandbox/settings.rs`                                 | per-stage session sandbox emission                                                        |
| `loom/src/orchestrator/terminal/launch/wrapper/script_text.rs` | renders the session `exec env -i` loop from `AGENT_SESSION_ENV_NAMES` (see `concerns.md`) |
| `loom/src/verify/criteria/tests/confine_tests.rs`              | the matched-control test pattern                                                          |

## Claude Code Grants a Linked Worktree Its Whole Git Common Directory

Measured against Claude Code 2.1.286 (its bundle, and live `claude -p` runs in a scratch
repository), these sandbox rules decide what loom's capsule can and cannot express on Linux:

- **The git-dir grant.** For a session whose cwd is a linked worktree, Claude Code adds the whole
  git common directory to `allowWrite` itself. Its detector reads the worktree's `.git` file,
  requires the `gitdir` to lie in `<common dir>/worktrees/` with a back-pointer naming the
  worktree, and adds the common directory; it then denies `hooks`, `config`, `config.lock`,
  `config.worktree`, `commondir`, `objects/info/alternates`, `objects/info/http-alternates` and
  each `worktrees/*/{config.worktree,commondir}`. No setting turns the grant off. A session whose
  `.git` is a directory gets `.git/hooks` and `.git/config` denied instead.
- **The `config.worktree` create and the deny order** (read from the 2.1.302 bundle, re-read on
  2.1.306 and 2.1.308, whose create loop and built-in deny list are identical; never observed
  live). Claude Code creates an empty `config.worktree` with an exclusive create in the common
  directory and in every `worktrees/<name>/` entry, then denies it and that entry's `commondir`.
  An absent `config.worktree.lock` goes to a scrub list, not a bind. These built-in denies are
  pushed before the settings sources' `denyWrite` entries, so the srt emulation in
  `tests_confinement_srt.rs` (`srt_settings`) lists its emulated Claude Code git denies first, in
  that order.
- **What 2.1.306 and later add.** A read-denied file is bound with `--ro-bind /dev/null <p>`; an
  existing deny path that lies under an already read-only denied directory is skipped; a
  read-deny placeholder that would need a mount point under a read-only deny draws a warning; the
  `config.worktree` create is deferred only in remote mode and also runs through symlinked
  registry entries; and an absent deny path gets a placeholder mounted on later commands. The
  no-nesting rule below stays, because these guards cover only the cases Claude Code predicts.
- **bubblewrap refuses a mount point beneath a read-only bind** (measured with 0.11.1):
  `bwrap --bind / / --dev /dev --ro-bind D D --ro-bind /dev/null D/absent true` exits 1 with
  `Can't create file at D/absent: Read-only file system`. The reverse order (absent file first,
  then `D`) runs and leaves a 0-byte file on the host; a bind over a file that already exists in
  `D` runs in either order, and `--tmpfs` on an absent path beneath a read-only bind aborts the
  same way. Loom therefore never emits a `denyWrite` entry beneath another `denyWrite` directory
  it emits: a sibling administrative directory is denied whole and carries no separate
  `config.worktree` deny, and the own directory carries only that one (see [Loom's `config.worktree`
  Deny and Check](security-and-isolation.md#looms-configworktree-deny-and-check)).
- **A `/dev/null` bind does not read empty.** bubblewrap mounts every non-dev bind `nodev`, so a
  file bound with `--ro-bind /dev/null <p>` fails to open with EACCES (`Permission denied`); it
  does not read as 0 bytes. Only `--dev-bind` reads empty, and that is not what Claude Code uses.
  Measured on 2026-10-21, also nested inside a host-job-style `bwrap --unshare-all ... --remount-ro /`.
- **Bind order.** Every `allowWrite` entry is bound first and every `denyWrite` entry after, so a
  deny always wins and an allow nested inside a deny never reopens it. `allowRead` reopens a path
  inside a `denyRead` directory; nothing reopens a write deny.
- **Globs.** `allowWrite` and `denyWrite` glob entries are skipped on Linux. `denyRead` globs are
  expanded into one mount per match, with a warning above 256.
- **Absent paths.** A `denyWrite` path that does not exist is bound from `/dev/null` (or an empty
  directory at its first missing ancestor). bwrap creates the mount point on the host filesystem
  when the parent is a host directory bound into the sandbox, so host processes see an empty
  regular file there while each sandboxed command runs; Claude Code removes it afterwards (a killed
  sandbox can leave it). A `denyRead` path that does not exist mounts nothing.
- **Reads.** A `denyRead` file is bound from `/dev/null`; a directory is covered by a private
  writable tmpfs for one command, with the `allowRead` and `allowWrite` paths inside it
  re-mounted. A write under it succeeds and never reaches the host, and no `denyWrite` can make it
  read-only (srt 0.0.78 `pushReadDenyDirMounts` skips a `denyWrite` outside `allowWrite` as
  already read-only).
- **Environment.** A top-level `env` in a `--settings` file reaches Bash commands; Claude Code
  sets `TMPDIR` per command to `<CLAUDE_CODE_TMPDIR or /tmp>/claude-<uid>`.
- **srt.** `@anthropic-ai/sandbox-runtime` 0.0.78 shares this bind logic but not the git-dir
  grant, so an srt test of a linked worktree must add the common directory to `allowWrite` itself.

What this exposes, and why no deny-list can narrow it, is in
[Agent Rule-Bending Hardening](../concerns/agent-rule-bending-hardening.md), G2.
Loom's own administrative-directory denies and `config.worktree` check: [Loom's `config.worktree` Deny and Check](security-and-isolation.md#looms-configworktree-deny-and-check).

## In-Tree `allow_write` Entries Are Not Emitted

`sandbox::build_settings` (`sandbox/settings.rs`) drops every non-glob `allow_write` entry whose resolved path is the session's working directory or inside it, so it reaches neither `sandbox.filesystem.allowWrite` nor an `Edit(...)` allow. The predicate is `sandbox/grant_paths.rs::is_inside_cwd`: `~/`, `/` and `//` entries resolve as absolute, a bare entry against the cwd, and both sides through symlinks, so an entry reaching through a link to a target outside the cwd (a worktree's `.loom/work/...`) is kept; globs (`*`, `?`, `[`, `{`) and entries that fail to resolve are kept too. `SettingsTarget::cwd` carries the working directory, and the session capsule (`orchestrator/terminal/launch/session_settings/contents.rs::capsule_settings`) always sets it. `loom plan verify` warns on a relative non-glob entry outside `.loom/` (`plan/schema/validation/v2_lints/sandbox_capability.rs::report_in_tree_grants`).

Why: the cwd is writable already, so the entry grants nothing, while Claude Code's Linux sandbox bind-mounts every listed non-glob path on its own and the kernel refuses to unlink or rename a mount point: git replacing the file, or `rm -rf` of a listed directory, fails with `Device or resource busy`. Deny rules still win, so effective permissions do not change. One side effect: under `permission_mode: default` a dropped exact-path entry yields no `Edit(...)` allow, so a file-tool edit there can prompt; a glob keeps its rule.

## Sandbox-List vs Permission-Rule Path Syntax, and Where Each Resolves From

Two settings surfaces read a leading `/` differently, confirmed against the Claude Code docs
(<https://code.claude.com/docs/en/settings-reference.md#sandbox-path-prefixes>, <https://code.claude.com/docs/en/permissions.md#read-and-edit>):

- **`sandbox.filesystem` lists** (`allowWrite`, `denyWrite`, `denyRead`, ...): `/p` and `//p` are
  both absolute, `~/p` is under home, and a bare path is relative to the project root (to
  `~/.claude` in user settings).
- **`Edit`/`Read`/`Write`/`NotebookEdit` permission rules**: `//p` is absolute, `~/p` is under home,
  a bare path is cwd-relative, and a single leading `/` is relative to the SETTINGS SOURCE — the
  directory of the `--settings <file>` that recorded it, which for a capsule is `W/capsules/`.

Claude Code does not prepend the project root to an absolute sandbox path (`sandbox/config.rs::expand_paths`): a bare (no-slash)
sandbox path is project-relative, but a `/`-prefixed one is already absolute, matching the docs
above. Older Claude Code versions read a single-slash sandbox path as
project-relative, which is why some loom code favors `./path` there.

Two more facts from the same pass:

- On Linux and WSL2, a `denyWrite` entry for a path that does not exist yet is still enforced: the
  sandbox mounts a 0-byte read-only placeholder for it while the sandboxed command runs.
- `--setting-sources` that excludes a settings source drops that source's `sandbox.filesystem`
  entries, `Edit` rules and `Read` denies from the sandbox — not just its `permissions.*` block.

Open: how a `/`-prefixed permission or sandbox path resolves in a `--settings` file OUTSIDE the
project is unconfirmed. Live checklist item.

Also unconfirmed: whether Claude Code resolves settings only from the session's start directory, so
a nested `x/.claude/` several levels below the worktree root would never be read (cited:
`anthropics/claude-code#74023`, `#37344`, `#12962` — not independently verified against the
installed bundle). Loom passes `--settings <file>` explicitly on every spawn, so root-level gating
does not depend on the answer either way.

## A Denied Missing Path Shows Up in the Session's `git status`

Inside a Claude Code Bash sandbox, a write-denied path that does not exist is held by a read-only
bind mount of `/dev/null`. Observed at `<cwd>/.mcp.json`, at the worktree root and in a subdirectory
a session's commands had run from: `stat` reports a character special file
(size 0, owner `nobody`, mtime of the device node), and `/proc/self/mountinfo` lists it as a
`devtmpfs udev` mount. On the host the mount point is an empty regular file that exists while a
sandboxed command runs and is removed afterwards
([Claude Code Grants a Linked Worktree Its Whole Git Common Directory](#claude-code-grants-a-linked-worktree-its-whole-git-common-directory)).

Consequences for a stage session, which runs git inside its sandbox:

- `git status` lists the mount point as untracked (`?? .mcp.json`), so an agent checking that the
  tree is clean before `loom stage complete` sees noise.
- `git add` of a character device fails, which is one more reason the git-add guard forbids `-A`
  and `.`.
- The daemon's own git runs outside the sandbox; between sandboxed commands it sees no entry, and
  during one it can see an empty file.

Do not commit or delete such an entry; confirm it with `stat -c %F <path>` first. The same
mechanism explains the 0-byte placeholders the Claude Code docs describe for missing `.claude`
settings files (sandboxing.md, Troubleshooting).

## Confinement E2E Lives Outside the Sandbox

It passes outside the sandbox; run it with
`LOOM_TEST_REQUIRE_SANDBOX_FREE=1` and a PATH shim for `srt` (`exec bunx @anthropic-ai/sandbox-runtime "$@"`).
The srt tests are `#[serial]`: when four ran in parallel, two srt CLI instances died with an uncaught
Node.js exception, and the exact error was never captured. Loom's parallel stages each run their own
Claude Code sandbox and have not shown this. Treat it as an srt CLI concurrency issue until proven
otherwise, and keep the probes' sentinel rule (`mistakes/verification-harness.md`, "A Must-Fail Probe
That Counts Any Non-Zero Exit Passes When the Harness Never Started").

`orchestrator/terminal/launch/tests_confinement_e2e.rs` and its `srt`-backed sibling
`tests_confinement_srt.rs` (loaded via `#[path]`, registered from `launch/prepare.rs`), plus
`tests/integration/confinement_status.rs`, exercise the OS-level sandbox denies end to end. Run with
`env -u LOOM_WORK_DIR LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test confinement` outside the Claude
Code Bash sandbox: `srt` (`@anthropic-ai/sandbox-runtime`, runnable via `bunx`) cannot run INSIDE
that sandbox because it binds a Unix socket (`srt-mux-*.sock`) and AF_UNIX is blocked there.

`srt` behavior worth knowing when reading a probe result: a denied path that does not exist yet
inside an otherwise-writable directory is mounted from `/dev/null`, so a write to it exits 0 and
lands nowhere — `bwrap` creates an empty host mount-point file for it and `srt` removes that file on
exit. A refusal against a fake-home path or `.git/hooks`/`.git/config` does not by itself prove a
capsule rule is doing the work; both are denied by `srt`'s own built-in defaults regardless of
loom's rules.

## Missing Grants Are Reported Before the Session Starts

A plan or stage `allow_write` path that does not exist on the host when a session starts is not
bound, and a `mkdir` inside the session cannot create it: the directory it would create is the one
the sandbox skipped, so the call fails with `Read-only file system`. `sandbox::missing_grant_paths`
(`sandbox/grant_paths.rs`) resolves each absolute or `~/` entry, skips globs and relative entries,
and returns the ones missing on the host. Both consumers read the merged plan and stage grants:

- `sandbox::warn_missing_grants` (`sandbox/grant_paths.rs`) warns once per missing path at
  spawn, called from `orchestrator/core/spawn_setup.rs::validate_knowledge_sandbox` for knowledge
  stages and `orchestrator/core/stage_preflight.rs::validate_stage_sandbox` for worktree stages.
- The stage signal lists them under "Missing on the host, so NOT writable this session" with a
  stop-and-report instruction, whether or not the stage has deny rules
  (`missing_allow_write_from_merged` in `orchestrator/signals/generate.rs`).

The remedy is always on the host: create the path, then restart the stage's session.
Package-manager cache paths are not checked here; their own signal note covers them.

## `loom status` Marks the Caller's Own Executing Stage "Orphaned" Inside Its Own Sandbox

Running `loom status` FROM INSIDE a stage's own sandboxed session reports that stage's session as orphaned/dead (`session_alive` false, `render/graph.rs::push_session_annotations`), even though it is the live session asking the question. **Why:** bubblewrap's PID namespace hides the host PID from the sandboxed process, so the liveness check (which compares against a host PID) cannot see its own process as alive. This is a sandbox artifact of the caller inspecting itself from inside its own namespace, not evidence the session actually died — treat a self-reported "orphaned" from inside a stage sandbox as uninformative, never as a signal to intervene.

**Boundary-aware tests:** Unix-socket availability depends on the emitted sandbox policy of the path under test, so tests must report the actual boundary they exercise. A live companion, local TCP listener or tmux server can still require host execution. Use focused transport/route fixtures where the caller sandbox prevents the real boundary, and do not count a skipped boundary test as successful execution.

## macOS: the stage sandbox refuses a nested Seatbelt, so the wrapper runs codex exec directly

**Symptom.** Five `loom-codex-forwarder` spawns in a stage session each reached gpt-6.1-terra and the
companion exited 0, but zero files were written: every shell command codex ran, even `pwd`, died with
`sandbox-exec: sandbox_apply: Operation not permitted`. The 67b97114 state-root redirect (previous
section) had worked; this failure sits one layer below it.

**Cause.** Stage Bash calls already run inside Claude Code's own Seatbelt sandbox on macOS. Codex's
`workspace-write` and `read-only` modes wrap each command it runs in `sandbox-exec` too, and macOS
refuses a second profile on an already-sandboxed process. Codex still exits 0 when the model's turn
ends, whatever its tools did.

```bash
sandbox-exec -p '(version 1)(allow default)' /bin/pwd                # sandbox_apply: Operation not permitted, rc 71
codex sandbox -- /bin/pwd                                            # same error
codex sandbox -c sandbox_mode="danger-full-access" -- /bin/pwd       # prints the cwd
```

**Why no config knob helps.** The companion hardcodes
`sandbox: request.write ? "workspace-write" : "read-only"` (`codex-companion.mjs:491`) into
`thread/start`, overriding `~/.codex/config.toml`'s `sandbox_mode` with no flag or env override, and
`read-only` seatbelts too. `dangerouslyDisableSandbox` is refused by the auto-mode classifier; there is
no macOS equivalent of Linux's `exclude_slash_tmp` — the nesting itself is refused.

**Fix.** `loom-hooks/codex-forward.sh` probes `sandbox-exec -p '(version 1)(allow default)' /usr/bin/true`
(PATH lookup, so tests can stub it) and, only when refused, bypasses the companion and runs `codex exec
--sandbox danger-full-access --skip-git-repo-check --model <model> -c
model_reasoning_effort="<effort>" -- "<preamble + task>" </dev/null`. The `</dev/null` is required;
see "Direct-lane runs" below. The outer stage sandbox — worktree plus granted write paths,
domain allowlist, credential read denies — remains the boundary, same as a sonnet subagent's Bash call.

The evidence trailer now always carries `exit:` and `mode:`. `mode: companion` lists the newest
`state/*/jobs/*.json` records, globbed from the state root the companion actually used (including the
redirected `~/.codex/plugin-data` — the earlier wrapper globbed the original root and printed `jobs:
none found` on redirected machines). `mode: direct` lists the `session:` rollout path
(`~/.codex/sessions/YYYY/MM/DD/rollout-<ts>-<uuid>.jsonl`) that `codex exec` writes.
`signals/format/codex.rs` accepts either.

| Platform | Where                  | Lane                | Inner sandbox                                 |
| -------- | ---------------------- | ------------------- | --------------------------------------------- |
| Linux    | inside a stage sandbox | companion           | bubblewrap, nested; needs `exclude_slash_tmp` |
| macOS    | inside a stage sandbox | direct `codex exec` | none                                          |
| macOS    | outside any sandbox    | companion           | codex's own Seatbelt applies                  |

**Given up, deliberately.** No companion job record, so `/codex:status`/`/codex:result` cannot see
direct runs. Codex's Seatbelt does not mask `.git` on macOS, so the preamble's no-git rule and the
orchestrator's post-run `git status --short` are the remaining guards. Codex's inner network cut-off is
gone, but the stage sandbox's domain allowlist still applies.

See [Codex Lane Rogue Wrapper](../mistakes/codex-lane-rogue-wrapper.md) for the verification gap that
let this ship.

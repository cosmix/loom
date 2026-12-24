# Sandbox And Settings

>

## Sandbox: Contradictory Path Rules

**Mistake:** `merge_config()` added `doc/loom/knowledge/**` to both `allow_write` and `deny_write`.
**Fix:** Removed auto-add. Knowledge writes go through `loom` CLI (outside sandbox). Same path must never appear in both.

## Permission Sync: Three Related Bugs

**Mistake:** (1) `copy_file_with_shared_lock` overwrote worktree permissions instead of merging. (2) Permissions with parent-relative or worktree paths filtered out. (3) Sync skipped when acceptance failed.
**Fix:** (1) Merge both sets before writing. (2) Transform to portable relative paths. (3) Sync unconditionally before checking acceptance.

## Knowledge Prose Staleness After Sandbox/Permission-Mode Changes (2026-05-14)

**What happened:** After changing `default_mode_for()` in `sandbox/config.rs` to return `AcceptEdits` for Standard and IntegrationVerify stages (previously `Auto`), three knowledge file locations still referenced the old `auto` default:

1. `architecture.md` — Security Model section said `Standard/IntegrationVerify → auto`
2. `entry-points.md` — Remote Control §1 table said `Standard / IntegrationVerify → Auto`
3. `patterns.md` — Sandbox permission_mode Resolution table showed `auto` for both types

These stale entries would have misled future agents into using `permission_mode: auto` when the default at the time was `accept-edits`. (Note: the default was later reverted back to `auto` for all four stage types on 2026-07-01 — see architecture.md / patterns.md — so this entry stands only as a staleness lesson, not a statement of the current default.)

**Why:** The implementation stage correctly updated Rust source + tests, but did not search knowledge files for old values. Knowledge files are not compiled, so no tool catches the mismatch.

**Prevention:** After changing any `default_mode_for()`-style constant or sandbox default:

1. `rg -l "auto\|Auto" doc/loom/knowledge/` — find knowledge files with the old value
2. Correct each stale entry in place with `loom knowledge replace-section <file> "<heading>"
"<body>"` — `loom knowledge update` only appends and would leave the old value above the new
   one. Who may write the directory is in
   [G8](../concerns/agent-rule-bending-hardening.md#g8--nothing-enforces-the-knowledge-write-channel). A
   non-knowledge stage records the find as a `stale-knowledge:` memory instead, for the
   knowledge-distill stage to apply (CLAUDE.md Rule 12)
3. Verify with `rg "permission.mode" doc/loom/knowledge/` that all entries agree

**Generalization:** Any plan that changes an enumerated default (permission modes, stage-type behavior, config field defaults) MUST include a step that searches `doc/loom/knowledge/` for old values and corrects them. This applies even when the code change is a single-line constant update.

## Sandbox excludedCommands: Bare Names Are Matched Exactly, Not as Prefixes (2026-05-26)

**What happened:** Every worktree stage failed at `loom stage complete` with `Read-only file system (os error 30)` writing to `.loom/work/sessions/`, `.loom/work/signals/`, and `.loom/work/stages/`. `.loom/work` is a symlink resolving to the main repo (outside the worktree), so the OS sandbox treats it as read-only. The loom CLI was supposed to be exempt because `default_excluded_commands()` returns `["loom", "git"]`, but the exemption never applied.

**Why:** Claude Code's sandbox matcher (`pK8`/`XR_` in the binary) classifies each `excludedCommands` entry:

- `"loom:*"` → **prefix** → matches `loom` AND `loom <anything>`
- `"loom *"` → **wildcard** → matches `loom <anything>` (NOT bare `loom`)
- `"loom"` → **exact** → matches ONLY the literal command line `loom` with zero args

`generate_settings_json` emitted bare `"loom"`, classified as **exact**, so `loom stage complete <id>` never matched and ran _inside_ the sandbox → EROFS. This regression surfaced on Linux once Claude Code (v2.1.150) enforced the native bubblewrap sandbox; the code's macOS-era comment misattributed it to "excludedCommands does NOT bypass OS-level filesystem restrictions."

**Prevention:** Never repair this by broadening an entry to `"<cmd>:*"`: prefix-wide exclusions move extensible CLI, VCS, interpreter, and build behavior outside the host sandbox. Treat every matcher assumption as a security boundary and verify it against the actual runtime.

**Current resolution (2026-08-08):** Plan-configurable `excluded_commands` are rejected and generated stage settings do not emit broad exemptions. Required orchestration operations need a narrow, structured control-plane boundary; they must not regain access by excluding the Loom CLI. `permissions.allow` entries control prompting only and do not provide an OS-sandbox escape.

## Worktree-Isolation Hooks Gated on LOOM_STAGE_ID, Which Leaks Into Plain Sessions (2026-05-28)

**What happened:** `worktree-isolation` (and `worktree-file-guard.sh`) decided "are we in a loom worktree?" solely via `if [[ -z "${LOOM_STAGE_ID:-}" ]]; then exit 0; fi`. `LOOM_STAGE_ID` is exported into the worktree session's shell (pid_tracking.rs) and persists in the user's interactive shell environment afterward. A normal Claude Code session in the **main** repo on `main` then had `LOOM_STAGE_ID` still set, so the hook activated and blocked ordinary commands — e.g. any Bash command line merely _containing_ the substring `.worktrees/` (like an `rg`/`ls` that references another stage's dir) was rejected as "cross-worktree access," even though the session was nowhere near a worktree.

**Misleading signal:** `LOOM_STAGE_ID` being set _looks_ like proof you're executing a stage. It isn't — env vars outlive the process that set them. The hook even had a comment acknowledging `LOOM_STAGE_ID` "can be stale" but still used it as the activation gate.

**Why:** Worktree membership is a property of **location** (`<repo>/.worktrees/<stage-id>/`), not of an env var. Gating on an env var that leaks conflates "a loom run happened in this shell once" with "this command is running inside a worktree right now."

**Prevention:** Decide worktree membership from the working directory (cwd inside `.worktrees/<stage>/`), or from `LOOM_WORKTREE_PATH` only when it points at an existing `.worktrees/` dir. Never gate isolation enforcement on `LOOM_STAGE_ID` alone. Derive the current stage from the worktree path (`basename`), not from the possibly-stale env var.

**Fix:** Added `loom_current_worktree()` to `loom-hooks/_common.sh` (returns the worktree root by cwd/`LOOM_WORKTREE_PATH`, else non-zero). Both `worktree-isolation` and `worktree-file-guard.sh` now gate on it and derive the stage from the path. `worktree-file-guard.sh` now also sources `_common.sh`. Remember to reinstall hooks (`install.sh`) after editing — the runtime copy lives at `~/.claude/hooks/loom/`, separate from the repo source (see "Source vs Installed: Editing Wrong File").

## Worktree-Relative Escape Deny Rules Leak Into Main-Repo settings.local.json (2026-06-02)

**What happened:** The default sandbox config (`default_deny_read`/`default_deny_write` in `plan/schema/types.rs`) bakes in worktree-escape rules — `../../**` and `../.worktrees/**`. The **worktree** settings generator, `sandbox::write_settings(config, target)`, was being pointed at the **main repo root** by two callers: `commands/repair.rs::fix_sandbox_settings` (`loom repair --fix`) and `orchestrator/core/spawn_setup.rs` (knowledge-stage spawns, which run in the main checkout). At a worktree (`.worktrees/<stage>/`) `../..` is the repo root — the intended isolation boundary — but at the repo root `../..` is the repo's **parent**, typically `$HOME`. So `Read(../../**)` denied all of `$HOME` (including `~/.gitconfig` → git lost its identity → commits failed) and `Write(../../**)` denied writes across the whole home dir.

**Misleading signal:** The bug is invisible inside worktrees, because there the exact same string is _correct_. It only bites when Claude runs at the repo root (interactive sessions, knowledge stages). A prior partial fix made `generate_settings_json` filter `Read(../…)` (because it also leaks into the macOS OS sandbox), which silenced the git-read symptom — but the **Write side was never filtered** (a comment called it "harmless," true only in a worktree), so `Write(../../**)` survived and kept denying `$HOME` writes. Three fossils prove an old file was written by an older binary: tilde-_expanded_ creds (`Read(/home/u/.ssh/**)`), the un-filtered `Read(../../**)`, and bare `excludedCommands: ["loom"]`.

**Why:** Path-traversal rules are _relative to wherever `settings.local.json` lives_. They are meaningful only in a worktree. Reusing the worktree-shaped generator for the main repo writes rules that resolve to a completely different (and dangerous) location. Worktree-ness is a property of **location**, not something the generator should assume — same root lesson as the `LOOM_STAGE_ID` hook bug above.

**Prevention:** Before writing path-traversal deny/allow rules, ask "relative to _which_ directory will Claude Code resolve these?" Never emit `../`-based rules into a settings file that can live at the repo root. A worktree never _depends_ on inheriting these from main — it regenerates them relative to itself at spawn (`write_settings(worktree.path)`), the create-time copy + refresh union only _adds_, and the worktree hooks enforce isolation independently. So stripping them from the main repo is safe.

**Fix:** `sandbox/settings.rs::write_settings` now computes `target_is_worktree(path)` (a `.worktrees` path component, or a symlinked `.loom/work`) and calls `strip_worktree_escape_denies(&mut config)` for non-worktree targets, so the rules are emitted _only_ where `../..` means the repo root. This guards every main-repo caller at once. `merge_existing_permissions(.., is_worktree)` also scrubs stale `Write(../…)`/`.worktrees` entries from an already-polluted main file (the Read-side filter was already unconditional). The fold-back path (`fs/permissions/sync.rs`) already drops `../`/`.worktrees` via `transform_worktree_path`, so it needed no change.

## settings.local.json `defaultMode: "auto"` is silently ignored — must pass `--permission-mode` on the CLI (2026-07-01)

**What happened:** Every loom stage was supposed to start in `auto` permission mode (the default for all four stage types), but sessions actually started in `default` mode and prompted for every action — defeating autonomous execution. Loom set the mode ONLY by writing `permissions.defaultMode: "auto"` into each worktree's `.claude/settings.local.json` (via `generate_settings_json` / `apply_default_mode`, and again via the hooks generator). Nothing passed `--permission-mode` on the `claude` command line.

**Misleading signal:** The value `"auto"` is correct — `claude --help` lists it among `--permission-mode` choices (`acceptEdits`, `auto`, `bypassPermissions`, `default`, `dontAsk`, `plan`), and `apply_default_mode` emitted the right camelCase string. Loom's own tests asserted `defaultMode: "auto"` was present in the generated JSON, so the settings file _looked_ correct. The bug was the DELIVERY MECHANISM, not the value.

**Why it broke:** Claude Code v2.1.142+ **deliberately ignores `permissions.defaultMode: "auto"` when it comes from project or local settings** (`.claude/settings.json` / `.claude/settings.local.json`) — a security measure so a checked-in repo cannot grant itself auto mode. Auto from those files is dropped silently (no error), and the session falls back to `default`. `auto` is honored ONLY from the `--permission-mode` CLI startup flag, `~/.claude/settings.json` (user settings), or managed settings. (This gating is specific to `auto`; `acceptEdits`/`plan`/`default` ARE honored from local settings, which is why the bug hid — only auto was affected.) Confirmed against the installed binary (v2.1.197) and the official docs (code.claude.com/docs/en/permission-modes).

**Prevention:** To make a loom-spawned session START in a given permission mode, pass `--permission-mode <mode>` on the `claude` CLI (done in `build_claude_command`, resolved in the unified `spawn()` from `merge_config(read_plan_sandbox, stage.sandbox, stage.stage_type)`). Do NOT rely on `settings.local.json` `defaultMode` for `auto`. When a Claude Code setting "isn't taking effect," check the docs for file-scope gating (project/local vs user/managed) before assuming loom emits it wrong — the value can be right while the _source file_ is ignored. Note `auto` also has account/model/provider requirements (Opus 4.6+/Sonnet 4.6+, enabled on the account); an unsupported account falls back regardless of how the mode is requested.

**Fix:** `build_claude_command` now emits `--permission-mode {mode}` (before the positional prompt) using the resolved mode; `settings.local.json` still carries `defaultMode` (harmless, honored for non-auto modes). Unit test `build_claude_command_passes_permission_mode_before_prompt`.

## Claude Code Applies the MAIN Repo's settings.local.json env to Worktree Sessions (2026-07-23)

**What happened:** After the 2026-07-22 identity-scrub fix shipped, worktree sessions on kairos still ran with `LOOM_STAGE_ID=knowledge-bootstrap`: all 1,476 tool events and every lifecycle hook event across the whole 5-stage run carried the FIRST stage's identity, and the only heartbeat file written was `knowledge-bootstrap.json`. Verified live on the `knowledge-distill` session: the claude process env (via `/proc/<pid>/environ`) had the CORRECT wrapper-exported IDs, and the worktree's own settings files were clean (env = `LOOM_WORK_DIR` only) — yet its SessionStart hook logged the stale pair, which existed in exactly one file on the machine: the MAIN repo's `.claude/settings.local.json`.

**Why (two compounding causes):**

1. Claude Code (observed on v2.1.217) applies the **main repository's** `.claude/settings.local.json` `env` block to sessions running in **linked worktrees**. Settings env overrides process env, so the wrapper's correct exports are shadowed by whatever the main-repo file carries. Scrubbing the worktree-side settings files (the whole thrust of the 2026-07-22 fix) is therefore necessary but NOT sufficient. The per-repo values prove the source: the loom repo's sessions get loom's stale pair, kairos sessions get kairos's — a user/managed file can't produce repo-specific values.
2. Nothing in the run path heals a previously polluted main file: `ensure_loom_hooks_local` self-heals only on `loom init`/`loom repair`, and the permission fold-back (`fs/permissions/sync.rs`) rewrites the main `.claude/settings.local.json` mid-run (observed mtime seconds before a spawn) while leaving the stale `env` block intact. Pre-fix pollution therefore persists indefinitely. The main repo's committed-scope `.claude/settings.json` can carry the same pollution from even older loom versions and is never scrubbed by any path.

**Misleading signals:** clean worktree settings + correct wrapper exports made all spawn-side code look exonerated. `rg` over `.claude/` silently skipped `settings.local.json` because it is gitignored — use `rg -uu` when searching ignored config files. Sandboxed diagnosis shells run in a PID namespace, so `ps -p <host-pid>` / `/proc/<pid>/...` false-negatives made live processes look dead.

**Prevention:** Treat the MAIN repo's `.claude/settings.json` and `.claude/settings.local.json` as env sources for ALL sessions, including worktree ones. Per-session identity must be scrubbed from the main-repo settings files in the RUN path — at daemon startup and in every code path that rewrites those files (the sync fold-back especially) — not only on `loom init`/`repair`.

**Fix:** three-site run-path healing. (1) `scrub_main_repo_settings_identity(repo_root)` (`fs/permissions/settings.rs`) scrubs BOTH main-repo settings files, called from `prepare_repo_for_run` (`commands/run/checks.rs`) so every `loom run` — background and foreground — heals before spawning; (2) `merge_permissions_with_lock` (`fs/permissions/sync.rs`) scrubs while holding the fold-back lock, so every stage completion re-heals mid-run; (3) `migrate_hooks_to_local` (`ensure_loom_permissions`) drops identity keys from `settings.json` on init/repair. `LOOM_WORK_DIR` is stable per-repo and deliberately survives.

## Worktree Settings Are a Whole-Object Rebuild — Unemitted Keys Vanish (2026-08-07)

**What happened:** `.claude/settings.local.json` is not merged, it is REBUILT.
`generate_settings_json` (`sandbox/settings.rs::generate_settings_json`) starts from `json!({})` and assigns exactly
three top-level keys — `sandbox`, `permissions` (always present via
`apply_default_mode`), and `worktree` — then `write_settings` overwrites the
whole file. Only two things survive from the previous contents: `permissions.deny`
(`merge_existing_permissions`) and the two-key allowlist
`PRESERVED_SETTINGS_KEYS = ["enabledPlugins", "extraKnownMarketplaces"]` (applied by `preserve_unowned_keys`).
Every other top-level key — `env`, user-authored `hooks`, `hasTrustDialogAccepted`, anything another
Claude Code feature wrote there — is silently dropped. This happens in worktrees AND in the main
repo root (the spawn paths in `orchestrator/core/spawn_setup.rs` and `stage_spawn.rs` at the time, and `commands/repair/sandbox_settings.rs::fix_sandbox_settings`).

**Why:** the rebuild is deliberate — loom owns the sandbox and permission blocks and must not
inherit drift from a previous run. But it makes the file hostile to every _other_ writer, and it
fails silently: no warning, no diff, the key is simply gone on the next stage spawn.

**Prevention (detection rule):** when a Claude Code feature configured through settings works in the
main repo but NOT inside a loom worktree, do not debug the feature — check whether
`generate_settings_json` emits that key at all:

```bash
rg -n '"<yourKey>"' loom/src/sandbox/settings.rs      # emitted anywhere?
rg -n "PRESERVED_SETTINGS_KEYS" loom/src/sandbox/settings.rs   # or carried forward?
```

Neither hit means the key is dropped every spawn, and no amount of re-configuring the feature will
survive.

**Fix:** either add the key to `PRESERVED_SETTINGS_KEYS` (a foreign key loom carries forward) or
emit it from `generate_settings_json` (a key loom owns). `preserve_unowned_keys` skips any key the
generated object already contains, so generated always wins — the allowlist can never be
used to smuggle privileges past loom's own sandbox/permission blocks. Negative-control tests at
the settings tests pin exactly that: `enabledPlugins` and `extraKnownMarketplaces` carry
forward, a seeded `env` key and an arbitrary unknown key are both dropped.

**Related trap:** `git/worktree/settings.rs::setup_claude_directory` copies the main repo's `.claude/settings.local.json`
wholesale into a new worktree _before_ the rebuild, so a main-repo local-scope key appears to
propagate — then loses everything outside the allowlist on the first stage spawn. The copy is not
evidence that the key survives.

## A Plan's `allow_write` Cannot Grant a Subprocess OS-Level Write Access (2026-08-08)

**What happened:** the tmux work needed `tmux` to `mkdir` its own socket directory, and reached for a
plan-level sandbox `filesystem.allow_write` entry to permit it. It has no effect on a subprocess, by
design — and the reason is not obvious from the plan schema.

**Why — it is inert on both layers:**

1. **OS layer.** `sandbox/settings/policy.rs` emits `sandbox.filesystem.allowWrite`, but only ever
   with loom's own fixed entries (`CODEX_SANDBOX_WRITE_PATHS`) — a plan's `allow_write` is never
   copied into it.
2. **Tool layer.** Per `concerns.md` ("Per-Stage Sandbox `Write(path)` Rules Are Inert"), Claude Code's
   file permission check consults **only** `Edit(path)`; a `Write(path)` rule parses, prints a startup
   warning, and is then ignored.

So `allow_write` is expressed in the one tool-permission form Claude Code ignores, and never reaches
the OS sandbox.

**Amended 2026-08-10 — the reason given here for withholding `allowWrite` was wrong.** This note
claimed emitting `allowWrite` makes macOS `sandbox-exec` over-restrictive about **reads**, blocking
`~/.gitconfig` and `~/.claude/shell-snapshots/`. That is the signature of the _deny-leak_ bug
documented above ("A Worktree-Only Escape Rule Applied at the Repo Root"), which was fixed
separately by filtering `Read(../…)`/`Write(../…)`; the blame was misattributed. The settings schema
is explicit that `allowWrite` means "additional paths to allow writing within the sandbox, merged
with paths from `Edit(...)` allow rules" — additive, and OS-enforced for child processes. It is the
documented, recommended lever for exactly this, preferred over `excludedCommands`.

**Prevention (corrected 2026-08-26 — the claim below was stale):** to give a **subprocess** (codex,
tmux, any non-Claude-tool binary) write access to a path outside the worktree,
`sandbox.filesystem.allowWrite` is the lever. Plan `allow_write` DOES now reach it: `filesystem_settings`
in `sandbox/settings/policy.rs` copies every plan `allow_write` entry straight into the OS-enforced
`allowWrite` grant (pinned by a test in `sandbox/settings/tests.rs`) — this note previously claimed
"nothing copies it there" and that wiring it through was a "live follow-up"; both were wrong by the
time this correction was written. The remaining reasons a subprocess write can still fail are: (1) the
path escapes the worktree with `../` — filtered out by both emitters; (2) the path did not exist at
session start — the sandbox skips a listed path that is not there; (3) a deny entry shadows it (deny
beats allow). Package-manager caches (bun, npm, cargo, uv, go, ...) no longer need a plan entry at
all — they are granted to every stage automatically; see `sandbox/package_caches.rs` and the
"Package-Manager Caches Are Granted To Every Stage" section of `architecture/execution-containment.md`.
Note the deny-leak asymmetry documented above still holds: `denyWrite` leaks into the OS sandbox from
`permissions.deny` as well.

## `excludedCommands` Does Not Reliably Bypass the OS Sandbox for Compound Commands (2026-08-08)

`excludedCommands` entries (`tmux:*`, `cargo:*`) in `.claude/settings.local.json` only take effect when
the command **literally starts with** the excluded token. A script beginning with a variable
assignment before `tmux ...` still runs sandboxed, and tmux's own `mkdir` for its socket dir then fails
with `Operation not permitted` outside the `allowOnly` paths. Full `cargo test ...` invocations do
bypass it reliably.

**Consequence for tmux work specifically:** you cannot smoke-test tmux from a Bash tool call inside a
loom worktree without `dangerouslyDisableSandbox`. The sandbox allows unix sockets only under
`/tmp/tmux-*/**` and writes only under `/tmp/claude`, `$TMPDIR` and the worktree — but `/tmp/tmux-<uid>`
does not exist and `mkdir` on `/tmp` is denied, so every socket dir you _can_ create is one tmux
_cannot_ bind in. Validate tmux behaviour through `cargo test` (the e2e suite works around it per-test
via `tests/e2e/tmux_backend.rs`'s `TmuxTmpDirGuard`), not raw shell tmux.

**Detection:** `couldn't create directory /private/tmp/tmux-<uid> (Operation not permitted)` means
sandbox, not a tmux bug.

## A `Read(...)` Deny Reshaped to Dodge One Check Froze the TUI and Missed the Other (2026-09-04)

**What happened:** auto mode kept prompting on `rg`/`grep` from the project root because the
daemon token `Read(...)` denies sat inside the project. The 2026-09-03 fix globbed the project
directory out (`Read(//home/you/src/*/.loom/work/admin.token)`) so the rule's wildcard-free prefix
left the project. The prompts continued on every `cd X && rg pattern relative/dir`, and Claude Code
began freezing for long stretches: the operator could not type.

**Why:** two separate defects in one reading of the binary. The prompt has a second branch that
fires on the mere existence of any `Read(` deny in any settings source whenever the compound
command contains a `cd` and the path is relative, so no shape avoids it. And on Linux every
`Read(...)` deny is fed to the OS sandbox, whose glob expander does a synchronous recursive
`readdirSync` of the wildcard-free prefix, here all of `~/src` (2.7 million inodes), per Bash
command. The 09-03 analysis knew about the expansion and only ruled out `**` at `/` or `~`, not a
`*` one level below the home directory.

**Prevention:** when a harness check is bypass-immune, read the WHOLE predicate before choosing a
rule shape, and search for every branch that returns the same `circuitBreaker`. Before emitting any
glob into a sandbox list, name the directory the expander will walk and reject it if that directory
is not small and owned by the project. A fix for an operator prompt is verified only by running the
exact command that prompted, with a `cd` in front of it, not by re-reading rule text.

**Fix:** no `Read(` deny is ever written; `denyRead` plus `loom-hooks/credential-guard.sh` keep the
boundary. See concerns.md § "No `Read(...)` Deny Rule May Exist in Any Settings File".

## `loom review` wrote through the `.loom/work` symlink into the main repo's doc/plans (2026-07-22)

**What happened:** From inside a worktree, `loom review` printed `✓ Review document written to doc/plans/REVIEW-....md` (exit 0) but the file never appeared in the worktree's `doc/plans/` — it had been written to the MAIN repo's copy, invisible from the worktree.
**Why:** The command resolved its output root via `WorkDir::main_project_root()`, which follows the worktree's `.loom/work` symlink back to the main repo. The success message then printed the path relative to that root, making it look local.
**Prevention:** Commands that WRITE user-visible files must anchor on the current checkout (worktree root when `cwd` is inside `.worktrees/`), not on `main_project_root()` — that helper is for reaching shared `.loom/work` state, not for output placement. Exit 0 + "written to <relative path>" is not proof the file is where the reader thinks; check which root the path was relativized against.
**Fix:** `commands/review/generate.rs::resolve_output_root()` — writes to `find_worktree_root_from_cwd(cwd)` when inside a worktree, else the main project root.

## An Absolute `allow_write` Entry Became a Project-Relative `Edit` Rule (2026-09-13)

**What happened:** `push_allow_write_rules` (`sandbox/settings.rs`) turned the plan `allow_write`
entry `/tmp/loom-pre-commit-plan` into `Edit(/tmp/loom-pre-commit-plan)`. In a permission rule a
single leading `/` is relative to the project root, so the rule granted
`<project>/tmp/loom-pre-commit-plan`; once the rule reached the main repo's
`.claude/settings.local.json`, the operator's own sandbox listed exactly that path.
`sandbox.filesystem.allowWrite` reads `/abs` as absolute, so the OS grant itself was right.

**Fix:** `sandbox/grant_paths.rs::edit_rule` rewrites a single leading `/` to `//`; `//abs`, `~/`
and relative entries pass through unchanged.

**Prevention:** the two settings surfaces read a leading `/` in opposite ways, so any code that
copies a path from one into the other must translate it, and a test must assert the emitted rule
literally.

## `install.sh` Left `~/.local/bin/loom` Group/World-Writable, Which the New `LOOM_BIN` Check Refuses (2026-09-13)

**What happened:** under umask 002, `install.sh` did `cp` then `chmod +x`, leaving
`~/.local/bin/loom` at mode 775. The state-confinement work's spawn preflight refuses a `LOOM_BIN`
that is group- or world-writable, so after a reinstall every spawn on this machine would be
refused.

**Why:** the check protects against another user on the host modifying the binary every hook and
spawn trusts. Mode bits guard against other UIDs, which is exactly what the umask left open,
independent of whether the local group actually has other members.

**Prevention:** never rely on the umask when installing a binary hooks or spawns will trust — set
the mode explicitly.

**Fix:** `install.sh` now installs with `0755`; the refusal names `chmod go-w <path>` as the
remedy. Relaxing the rule for a private single-member group was considered and rejected — the mode
bit is the boundary, not group membership.

## The Worktree-Isolation File Guard Blocks the Session Scratchpad Too (2026-09-14)

**What happened:** inside a stage worktree, `worktree-file-guard.sh` (`PreToolUse:Read/Write/Edit/Glob/Grep`) blocks Edit/Write/Read to any path outside the worktree: a knowledge-distill session's `$TMPDIR` (`/tmp/claude-<uid>/mem.txt`), the harness's per-session tool-result cache, and any other host path. A throwaway debug copy, a formatted dump written for easier reading, or a large tool-result payload saved there is unreachable by Read/Edit/Write even though a Bash write to it succeeds.

**Corrected 2026-09-19:** this section used to say the guard also blocks the session's own scratchpad. It does not any more: `allow_scratchpad` (`loom-hooks/worktree-file-guard.sh::allow_scratchpad`) lets every file tool use `/tmp/claude-<uid>/<project>/<session>/scratchpad/` when the directory exists, the path is already canonical (no symlink, `.` or `//` component) and each existing component from `claude-<uid>` is owned by the uid. Read-back of a file written there was re-verified in this stage. Only the scratchpad is exempt; `$TMPDIR` itself and the tool-result cache stay blocked.

**Prevention:** for an intermediate file a worktree/stage session must write and then read back (a reformatted dump of `loom memory show --all --json`, a debug reproduction, a large payload), use the session scratchpad, or write INSIDE the worktree and remove it before the final commit. In a distill stage name such files `.distill-body-*` or `.kb_tmp_*` so the main-agent edit advisory ignores them. Debug hooks specifically should reproduce inline under `/tmp/loom-loop-checks` with `LOOM_HOOK_DEBUG=1` rather than editing a scratch copy at all.

## A Tracked Symlink Named `<file>.tmp` Redirected a Locked Write (2026-09-22)

`fs/locking.rs`'s `atomic_write`/`atomic_write_locked` opened `<path>.tmp` without `O_NOFOLLOW`, so
a TRACKED symlink named exactly `<target>.tmp` in a cloned repo (e.g.
`doc/loom/knowledge/.bootstrap-receipt.json.tmp`) redirected every locked write through it, outside
the repo. Fixed by adding `O_NOFOLLOW` (fail closed when a symlink sits where a real file is
expected).

**Residual, not fixed here:** directory components of the target path are still followed
crate-wide — a tracked symlinked `doc/loom/knowledge` or `.loom` is written through by other
commands (e.g. `loom map`'s overlay). See `concerns/sandbox-and-confinement-gaps.md`.

## Home-expanded codex-forward allow written into committed settings.json

**What happened:** `merge_permissions` appended `Bash(<$HOME>/.claude/hooks/loom/codex-forward.sh:*)` to the project's `.claude/settings.json` beside the `~` spelling, leaking the user's home path into a checked-in file.
**Why:** the absolute spelling is needed because Bash allow rules do not expand `~` and codex-forward-guard.sh accepts both spellings; it was placed in the only file the fold already wrote.
**Prevention:** machine-specific absolute paths go only in the per-session capsule (`session_settings/contents.rs` `capsule_settings`), never in `.claude/settings.json`.
**Fix:** `capsule_settings` adds the entry when implementers include codex; `merge_permissions` strips it from `settings.json`.

## Host Seatbelt denied dyld root-directory discovery

**What happened:** Fresh confined commands on macOS27 aborted before application startup, causing many runtime test failures. Crash reports located dyld CacheFinder startup; authenticated inherited-sandbox execution still worked.

**Why:** The deny-default profile allowed runtime trees but omitted reading the root directory itself, which dyld needs for Cryptex discovery.

**Prevention:** Test the actual launcher on current host runtimes, retain narrow outside-file/network canaries, and distinguish directory metadata/discovery from descendant access.

**Fix:** Bounded probes showed that adding only `(allow file-read* (literal "/"))` permits startup; broad mach/sysctl/ipc/map grants did not. The worker added the literal root-directory grant (no descendants), bumped containment cache identity to v4 and is rerunning affected boundary checks.

## Host Cargo needs the selected macOS developer toolchain

**What happened:** After fixing dyld startup, the confined offline Cargo canary reached compilation but could not read the SDK selected by Xcode.

**Why:** Runtime read grants did not include the selected Developer directory, which toolchain discovery can place outside standard system roots.

**Prevention:** Exercise a real offline build in confinement and derive toolchain paths through bounded trusted system discovery, retaining read-only access and outside-file denial canaries.

**Fix:** The verifier added bounded xcode-select discovery and a read-only grant for the selected Developer directory. Sibling read/write/network and private-cache/credential canaries already pass; offline build verification is being rerun.

## Confined build fixtures need permitted inputs and private scratch

**What happened:** Focused verification passed 349 tests but failed 28 after the loader fix; remaining failures included Xcode shared-framework reads, xcrun temporary writes, and fixtures reading or writing outside their declared working directory.

**Why:** Toolchain dependencies extend outside the selected Developer subtree, while tests had assumed unrestricted ambient filesystem access.

**Prevention:** Grant trusted toolchain reads explicitly, keep generated scratch inside the owned private directory, and make fixtures obey the same confinement contract as production. External cache inputs do not themselves grant execution access.

**Fix:** The verifier uses read-only selected Xcode Contents and private TMPDIR, relocates fixture counters/captured output inside their working tree, preserves external-read denial checks, and restores the timeout diagnostic lost in extraction. Affected checks are rerun after these changes.

## Subdirectory execution must retain the assigned worktree boundary

**What happened:** A provisioning entry executed from web could not write ../order even though that path remained inside its assigned worktree.

**Why:** The execution directory also became the confinement root, unintentionally shrinking the authorized workspace to the subdirectory.

**Prevention:** Distinguish the validated command working directory from the assigned filesystem boundary; test a relative parent path that remains inside that boundary.

**Fix:** Prepare the sandbox at the assigned worktree root and change to the validated entry directory inside the shell before executing its command. Sibling worktrees remain outside the boundary.

## Verifier scratch participates in project lint traversal

**What happened:** A realistic Biome fixture reproduced the ignore crate path-under-root panic when a verifier-shaped .loom-cargo scratch directory contained an external registry symlink with an ignore file and JavaScript source. The same fixture without that scratch passed both direct and confined execution.

**Why:** The verifier introduced Cargo cache symlinks inside the project input tree; lint traversal followed those extra paths. External Git metadata and the work-state symlink alone did not reproduce the panic.

**Prevention:** Put command scratch outside the lint input tree and grant only that private directory writable. Exercise actual tools against the resulting filesystem view.

**Fix:** Relocate verifier scratch outside the project and provide scoped writable tool-cache paths while preserving read-only runtime inputs and acceptance network denial.

## Scratch relocation must support a temporary-root working directory

**What happened:** The full regression gate found sixteen confinement failures after moving scratch outside the command working directory. Existing callers execute simple checks with the OS temporary root itself as working directory.

**Why:** The fallback selected /tmp again when the working directory already contained the default temporary root, so the outside-worktree guard rejected ordinary commands.

**Prevention:** Test scratch selection when cwd equals the OS temporary root, not only an isolated child directory. Select another supported private temporary root without putting scratch in the input tree.

**Fix:** Add a valid alternate temporary-root fallback and preserve private scratch mounts and cleanup.

## Write denies must never cover a client's runtime state

**What happened:** while extending relocated-root write denies, a brief told the implementer to deny `skills/**` and `rules/**` under the Codex root. The user caught it: Claude Code and Codex update their own state, transcripts and caches.
**Why:** the codex lane runs `codex exec` inside the sandboxed Bash call, so Codex's own writes to its home pass through the session denies; Codex writes `skills/.system/` (bundled system skills) and `rules/default.rules` (exec-policy approvals). Claude Code's own process is not sandboxed, so `.claude` denies only bind the session's Bash and Edit tool.
**Prevention:** a control-surface deny names only files loom installs or that inject instructions (hooks, the Codex hooks file and config, the AGENTS/CLAUDE instruction files, `prompts/**`, `loom-skill-catalog/**`, and one entry per loom-installed skill dir from the asset table), never a whole client directory. Before adding a deny under a client root, check what the client writes there at runtime.
**Fix:** the `.codex` home surfaces deny per-skill dirs from `codex_skill_dir_names()` (`codex_skill_surfaces` in `loom/src/sandbox/control_surfaces.rs`); tests assert `skills/.system`, `rules`, `sessions`, `log`, `history.jsonl` and the auth file stay writable. Relocated roots no longer exist.

## A Metaplan Denied the Workflow Tool That Ultracode Stages Run On

**What happened:** metaplan section 7 specified `Workflow` among the tool names to deny in every capsule. The tree licenses it for `ultracode: true` stages: `launch.rs::initial_prompt` puts the keyword "ultracode" in the Stage session's prompt, and `orchestrator/signals/format/sections.rs` tells that session to use the tool. The stage brief caught the conflict before any code shipped.

**Why:** the gap list the metaplan drew on says only that `RemoteTrigger`, `CronCreate`, `Workflow` and `PushNotification` run outside the Bash sandbox, not which a shipped feature depends on.

**Prevention:** before denying a tool, `rg -n -w <Tool> loom/src` plus the agents and skills. A deny a feature needs takes a licence predicate the feature's own switch also reads: `launch.rs::workflow_licensed` feeds both the prompt keyword and `capsule_deny_rules`. Release checklist rows 11 and 12 check both sides live.

## A Deny Beneath a Denied Directory Aborts Bubblewrap, and a Probe Control Must Fit Every Row

**What happened:** the plan denied each sibling worktree administrative directory whole and kept the per-worktree `config.worktree` deny beneath it. With bubblewrap 0.11.1 a mount point beneath a read-only bind makes `bwrap` exit 1 (`Can't create file at D/absent: Read-only file system`), so every such spawn would have failed. The bubblewrap probe then asserted a worktree write succeeds for every row, but the checkout-rooted Knowledge capsule denies `.worktrees`, so the host run failed (`tree` rc=1).

**Why:** the old per-file loop never nested anything, and no test ran the emitted capsule under bubblewrap. The brief named the worktree control for Stage and Merge rows only; the worker applied it to all rows and could not run `bwrap` in its shell.

**Prevention:** never emit a `denyWrite` entry beneath another `denyWrite` directory it emits ([Execution Containment](../architecture/execution-containment.md#claude-code-grants-a-linked-worktree-its-whole-git-common-directory)); keep `tests_capsule_denies::bwrap` in CI when a capsule deny changes shape. Pick a probe's control from a path every row's capsule grants (the object store) and assert the row-specific expectation separately. **Fix:** `deny_worktree_admin_dirs` denies siblings whole and gives only the own directory a `config.worktree` deny; `sibling_admin_dirs_refuse_writes_and_the_own_dir_takes_them` uses `objects` as the shared control.

## Metaplan Reasons Went Stale Against the Tree

**What happened:** four metaplan statements were wrong when the stage ran: ref denies stay out "while stages commit in-session" (commits are daemon-owned), `MANDATORY_DENY_READ` can take a second const (it is a const alias over one array that cannot hold a conditional entry), the plan-writer and agent definitions contain LSP text to change (`rg -n -w LSP` finds none there), and Claude Code is 2.1.306 (installed: 2.1.308, with an identical create loop and built-in deny list).

**Why:** the metaplan is untracked prose written at an earlier commit; each claim was a reading of code that later changed.

**Prevention:** a stage keeps a "Deviations from the metaplan (the tree wins)" list and re-verifies each code-grounded claim at run time. The ref-denies reason that survives is "nobody measured a `refs/` deny under the current grant" ([Agent Rule-Bending Hardening](../concerns/agent-rule-bending-hardening.md), G2). **Fix:** `mandatory_deny_read(codex_licensed)` replaced the alias.

## A Denied Absent .worktrees Became a File and Blocked Every Worktree Stage

**What happened:** in a project running loom 2.0.3, a session in the main checkout (reported as knowledge-bootstrap) left an empty `.worktrees` file on the host. The first standard stage could not start, because loom needs a directory there.

**Why:** `session_denies` denies a checkout session `.worktrees` and `.claude` whether or not they exist, and the sandbox puts an empty file on the host for a denied path that is absent. The same trap was already handled for `.git/modules` and `.git/logs`, and for `loom knowledge bootstrap` in its own launcher, but the shared function was left as it was. A repository on its first plan has no `.worktrees` yet, which loom's own checkout always has.

**Prevention:** a deny on a directory loom needs later goes with creating it, in the function that emits the deny. When one launcher needs such a guard, check every other caller of the same deny list. Test capsules on a repository that has never run a plan.

**Fix:** `ensure_denied_dir` (`git/worktree/checks.rs`) creates the directory and replaces an empty file; `session_denies`, `create_worktree` and `get_or_create_worktree` call it, and `loom clean` and `loom init --clean` remove an empty file. A file with content or a link is still refused.

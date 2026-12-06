# Plan: Configurable Documentation Root

Implements: none

## Overview

Loom keeps its plans, product docs, knowledge base and summaries under a first-level `doc/`
directory, and spells that name in about 65 production sites in the crate, about 29 hook lines,
about 140 web lines and about 150 lines of agent guidance. Projects whose convention is `docs/`
find a second, loom-only `doc/` confusing. This plan makes the root a single validated
first-level directory name. Every Rust consumer gets it from one resolver, hooks and the web
client receive it, and `loom docs move <root>` moves an existing tree.

Sequencing. Loom runs one plan at a time (`loom init` refuses while `.loom/work` holds plan
state, `commands/init/execute.rs:149-157`). This plan sweeps every production `doc/` literal, so
it runs after the plans that add new ones: `planner-collaboration/IN_PROGRESS-PLAN-hosted-live-collaboration.md`
(in flight in `.worktrees/live-documents`; it adds `Path::new("doc")` under `plan_server/live/`),
`planner-collaboration/PLAN-hosted-rooms-and-reviews.md` (`collab/doc_key.rs`) and
`PLAN-planner-chat-guidance.md` (`planning/refs.rs`). The known-site lists in this plan and its
briefs are a starting point, not an inventory: every sweep worker re-runs its locate `rg` over
its whole territory before editing. Other unexecuted plans edit files this plan also edits:
`PLAN-loom-ui-mods.md`, `PLAN-model-router-hooks.md` and
`PLAN-web-host-graft-followthrough.md` (`cli/dispatch.rs`, CLI types, dashboard API, signal
cache), `PLAN-autonomous-recovery.md` and `PLAN-live-test-lane.md` (signal generation, merge
signal), `PLAN-vm-test-devices.md` (the `sandbox::merge_config` input contract) and
`PLAN-ignored-plan-inputs.md` (`plan/inputs.rs` brief-bundle discovery under `doc/plans/`, a
new literal in w3's territory). Whichever of these lands first, this plan's file:line anchors
drift: workers locate every site by symbol (`loom map --find-all`), never by line, and treat a
sibling's new `doc/` literal as part of the sweep. Commit this plan and its briefs before `loom run`;
`loom plan verify` reports them as uncommitted inputs, and `loom run` refuses until they are
committed.

## Goals

- One resolver (`loom/src/fs/docs_root.rs`) answers "which directory is the docs root" for a
  checkout, and every production consumer of a `doc/...` path asks it.
- `docs.root` is a three-tier setting like the `[models]` keys. The built-in default is `doc`,
  the user scope (`~/.loom/config.toml`, or `$LOOM_HOME/config.toml`) overrides it, and the
  project scope (`.loom/work/config.toml`) overrides both. The most specific tier wins. It can be
  set with `loom config docs.root <name> [--project]` and in the dashboard settings page. The
  project tier exists only while `.loom/work` exists (after `loom init`, until
  `loom init --clean`), so a fresh repo steers its first tree through the user tier or an
  existing `doc/` or `docs/` directory.
- An existing loom tree wins over the setting, because the tree is committed and the setting
  is not. When they disagree, loom warns and names `loom docs move`; it never moves files on
  its own.
- Non-goals:
  - Rewriting file contents that mention the old root. `loom docs move` lists them instead.
  - Multi-component roots such as `documentation/internal`.
  - Changing this repository's own `doc/` root.
  - Rewriting the static global text listed in Decisions; the remap line covers it.

## Decisions

- **The root is one path component.** `DocsRoot::parse` accepts a single component of 1-255
  bytes drawn only from ASCII `A-Z a-z 0-9 . _ -`, not starting with `-`, not `.` or `..`,
  and not one of `.git`, `.loom`, `.worktrees`, `.claude`, `.codex`, `plans`, `product`,
  `loom`. Reserved names compare ASCII case-insensitively (`.GIT` names `.git` on macOS and
  Windows filesystems). Error text contains `invalid docs root`. The name is spliced literally
  into sandbox globs, `.gitignore` patterns, git pathspecs, regexes and shell `case` patterns,
  so the charset excludes every glob, pathspec-magic and whitespace character instead of
  escaping per consumer; a leading `-` would read as a git option. `plans`, `product` and
  `loom` are the shelf names under the root: with root `plans`, the web's doc-relative path
  `plans/x.md` could not be told apart from a repo-relative one. The shell copy (b1) applies
  the same rule to `LOOM_DOCS_ROOT` and to the directory scan.
- **Resolution order** (`resolve_docs_root(repo_root, preference)`):
  1. **Tree.** Read the first-level entries of the repo root. Skip symlinks, names that fail
     `parse`, and non-UTF-8 names. Any real directory `D` whose `D/loom` and `D/loom/knowledge`
     are real directories (lstat each component, never follow) is a loom tree. Exactly one
     tree resolves to it, with source `Tree`. Two or more is the error
     `DocsRootError::Conflict`, whose text names every root (sorted) and contains
     `more than one loom docs root`.
  2. **Preference directory.** If there is no tree and the preference names an existing real
     directory, that directory wins, with source `Preference`.
  3. **Adopted.** Otherwise, when NO preference is set and exactly one of `doc` and `docs`
     exists as a real directory, it wins, with source `Adopted`. Callers that print show a
     one-line notice. An explicit preference is never overridden by an unrelated existing
     `doc/` or `docs/` (a Rust or Sphinx `doc/` is common).
  4. **Fallback.** Otherwise the preference wins (source `Preference`), or `doc` when no
     preference is set (source `Default`).

  `mismatch` is true only when the source is `Tree` and an explicit preference names a
  different root.

  **Unsafe destination.** Whatever step chose the root, if `<root>`, `<root>/loom` or
  `<root>/loom/knowledge` exists (lstat) and is not a real directory (a symlink, a regular
  file, anything else), resolution returns `DocsRootError::Unsafe { path }`, whose text names
  the path and contains `not a real directory`. Steps 2-4 otherwise could return a symlinked
  name the tree scan skipped, and `KnowledgeDir::initialize` (`create_dir_all`, path-based
  opens) would write through it outside the repository. Every writer gets its root from the
  resolver, so this one check guards them all; a local CLI accepts the remaining
  check-then-use window.
- **Preference tiers.** `docs_root_preference(repo_root)` reads the project tier first:
  `[docs] root` in `<repo_root>/.loom/work/config.toml`, through
  `fs::work_dir::config_sections::read_config(&repo_root.join(".loom/work"))`, which returns an
  empty document for an absent file. A file that does not parse as TOML counts as unset, with
  a `tracing::warn!`, as `RetrievalConfig::load` does: a broken config must not take down every
  `KnowledgeDir::new`. In a stage worktree, `.loom/work` is the symlink to the main state root.
  It then reads the user tier through `UserConfig::load` (which already returns defaults for an
  unreadable or unparseable file), so the lib test binary's per-thread redirect
  (`crate::user_config::redirect_user_config(path)`, re-exported at `user_config/mod.rs:100`;
  the `redirect` module itself is private) keeps every test away from the operator's own file.
  `DocsSection` stores the raw string (`parse::get_string`); `docs_root_preference` runs
  `DocsRoot::parse` on each tier's value, and an invalid value is an error. The key is
  `docs.root`: a new `docs` section in the `KEYS` registry, with project scope added in
  `user_config/workspace.rs::resolve` beside `models | plan`. Every write path rejects
  a value `DocsRoot::parse` rejects, through one name hook in `user_config/value.rs` (beside
  the `number_min` hook) reached from `ConfigValue::parse` (the CLI, via `KeySpec::parse`) and
  `ConfigValue::checked` (the dashboard and `set_scoped_all`). The project tier exists only
  while `.loom/work` exists (`Workspace::open` returns `None` without it).
- **Resolve per call, no process-wide cache.** One readdir of the repo root is cheap. A cache
  would go stale after `loom docs move`, and the daemon and planner server are long-lived.
  Pure helpers that have no repo root take a `&DocsRoot` (the SEAMS list in the stage 1 PUBLIC
  SURFACE pins each one and who lands it) or read it from a struct built with one
  (`LockedSet::scan` stores it). The Rust read-discipline guard runs on every Bash call and must
  not read config: it reads `LOOM_DOCS_ROOT` and otherwise matches the root-agnostic shape
  `<one component>/loom/knowledge/` (`names_knowledge_dir`). Sandbox and repair filters that
  only recognise knowledge-dir rules use the same shape matcher, so they also clean rules that
  name an old root.
- **`KnowledgeDir::new(project_root)` becomes fallible** (`-> anyhow::Result<Self>`) and
  resolves through `docs_root_for`. Every caller is updated in the foundation step, before
  the sweeps start. `KnowledgeDir::from_root` is unchanged.
- **Cross-worker seams land before the parallel wave.** w2-w6 share one tree, and each compiles
  the whole lib test binary. Every signature change whose callers sit in more than one worker's
  territory, and every symbol a frozen lib contract names, is landed with all its call sites by
  a foundation step (w1, then w1b) before w2-w6 start. w2-w6 never change a pinned signature.
  The `loom docs move` contracts drive the built binary from an integration target
  (`loom/tests/docs_root_cli_contracts.rs`), so no frozen lib contract names a symbol only w6
  writes; otherwise the lib test build would stay red for every worker until w6 returned.
- **Static global text keeps the literal `doc/`.** It is installed once per machine, byte
  pinned, or shared by every stage, so it cannot carry a per-project value:
  - `CLAUDE.md.template`: 20,499 bytes against its 20,500-byte ceiling
    (`orchestrator/signals/tests_size.rs:30`, "any addition fails here"), and its KNOWLEDGE-FIRST
    body is pinned byte for byte to `KNOWLEDGE_CONSUMPTION_CONTRACT`
    (`orchestrator/signals/tests_doctrine_prefixes.rs:106-121`). This plan does not edit it.
  - `AGENTS.md.template`, skills, agents, commands and the plan plugin.
  - The stable signal prefix: `KNOWLEDGE_CONSUMPTION_CONTRACT` (`signals/cache/blocks.rs:9`),
    the commit-timing `KNOWLEDGE` text (`signals/cache.rs:82,292`) and
    `commit_command_rule("doc/loom/knowledge/")` (`signals/helpers.rs:241`). The zero-argument
    prefix generators are shared across stages for prompt caching and called by about 45 test
    sites.
  - `native_worker/prompt.rs` `WORKER_PREAMBLE` (pinned by its SHA-256 in
    `native_worker/prompt_tests.rs`, `preamble_bytes_are_stable`), and `signals/format/codex.rs`
    and `format/codex_native.rs`, which describe it.
  - Hook-embedded agent text: `loom-hooks/_subagent-preamble.txt:1`, `spawn-guard.sh:76`
    (`PREAMBLE_LINE`, which must equal the preamble's first line).

  When the root is not `doc`, the per-project root reaches agents as the remap line, built by
  `fs::docs_root::docs_root_remap_line` in Rust and by an identical shell copy:
  `Docs root: this project keeps loom's docs under <root>/. Read every doc/ path in loom skills, agents and CLAUDE.md as <root>/.`
  The SessionStart hook (`knowledge-orient.sh`) emits it outside stages. Every signal header
  built under `orchestrator/signals/` carries it: the standard header (`format/mod.rs`), the
  recovery signal (`recovery_format.rs`), the merge signal and the knowledge signal. Other
  Rust-rendered text (non-prefix signal sections, guidance briefs, hook messages built in Rust,
  plan lints) uses the resolved root directly. `AGENTS.md.template` gains one sentence under
  `## Navigate before reading` (it has room: 9,042 of 12,288 bytes, `assets/mod.rs:22`).
- **Hooks learn the root from `LOOM_DOCS_ROOT`.** The session wrapper exports it for stage,
  merge, knowledge and adjudication sessions (`WrapperHostEnv`, rendered right after
  `LOOM_SCRATCH_DIR`). The planner session launcher pins it in
  `plan_session/launch/script.rs::claude_env`, whose env allowlist would otherwise drop it.
  Native codex workers run with a cleared env and get none; their briefs carry paths.
  Without the variable, hooks use a shell copy of steps 1 and 3 of the resolution order,
  without the preference tiers: a single tree wins; otherwise exactly one of `doc` and `docs`
  as a real directory; otherwise `doc`. The shell walk skips symlinks and every name the
  `DocsRoot::parse` rule rejects (`_loom_docs_root_safe`, also applied to `LOOM_DOCS_ROOT`,
  whose unsafe value is ignored). The shell resolver `_loom_docs_root`
  lives in `loom-hooks/_bounded.sh`, which `knowledge-orient.sh`, `user-prompt-context.sh` and
  `_read_discipline.sh` already source; `post-tool-use.sh` and `plans-path-guard.sh` source it
  too. Sourcing `_common.sh` costs about 22 ms, and the first two hooks must stay near free. A
  new hook library file is out of reach for stage 2: every hook file is registered in
  `fs/permissions/constants.rs` `LOOM_HOOKS` and counted by `assets/tests/hooks.rs:22`.
- **`loom docs move <root>`** stages the move and never commits. It refuses, before the first
  filesystem change, and each refusal names its cause:
  - the target fails `DocsRoot::parse`, equals the current root (text contains `already`), or
    differs from it only by ASCII case;
  - `<repo_root>/.git` is a file: a linked worktree, so run it in the main checkout;
  - the daemon runs: `crate::daemon::DaemonServer::is_running(&repo_root.join(".loom/work"))`
    (text contains `daemon`);
  - a planner server runs: when the lock file
    `crate::planning::runtime::server_runtime_paths(repo_root)?.0.lock` exists,
    `crate::plan_server::lock::acquire` on it returns `Acquired::Running` (a returned `Held`
    guard is dropped at once; a missing file means no server and is never created) (text
    contains `loom plan`);
  - a plan is in progress: `[plan] source_path` is set in
    `config_sections::read_config(&repo_root.join(".loom/work"))` (text contains
    `plan in progress`; run `loom clean` first);
  - `.worktrees/` holds any entry, a directory or a regular file, read with
    `std::fs::read_dir` (`NotFound` means none; any other read error refuses) (text
    contains `worktree`). `commands::clean::detached::worktree_stage_ids` is `pub(super)` in a
    private module and lists only directories, so it is not used;
  - `git status --porcelain -- <old> <target> .gitignore` is non-empty: the error lists each
    path and says to commit, stash or remove them (text contains `uncommitted`);
  - the target is a symlink or a non-directory file;
  - any top-level entry of the old root already exists in the target. The error contains
    `already exists in` and lists every colliding entry.

  Every input the move rewrites (`.gitignore`, `.loom/config.toml`, summary files,
  `target-guard.refs`) is read and parsed, and its new content computed, before the first
  rename, so a parse failure refuses cleanly. The move then:
  1. Renames. An absent target is moved with one `std::fs::rename`. Otherwise the entries are
     renamed one by one after the collision check; an error part-way renames the completed
     entries back in reverse order and returns the error.
  2. Rewrites root `.gitignore` lines whose pattern, after an optional `!`, is `<old>` or
     `/<old>`, or starts with `<old>/` or `/<old>/`. Other lines, comments and line endings are
     kept.
  3. Rewrites `prose_roots` entries equal to or under the old root in `.loom/config.toml`
     `[retrieval]` with `toml_edit`, when that file sets them.
  4. Rewrites summary front matter under `<target>/loom/summaries/**/*.md`, line by line:
     `of:` values and `cites:` keys that start with `<old>/`. `load_summary` rejects a product
     summary whose `of` names another path (`planning/summary/evaluate.rs:304-312`), so an
     unrewritten store would be rebuilt at LLM cost.
  5. Rewrites `.loom/work/target-guard.refs`, when present: the `allow <old>/loom/knowledge/`
     line becomes `allow <target>/loom/knowledge/`. The reference-transaction hook reads that
     line (`loom-hooks/git-reference-transaction-hook.sh:47-50`), and the file is otherwise
     rewritten only when a target entry changes.
  6. Strips stale knowledge-dir rules from `.claude/settings.local.json` files through
     `crate::commands::repair::fix_sandbox_settings(repo_root)` (made `pub(crate)` by w1b; w4
     makes its matcher root-agnostic).
  7. Stages with `git add -A -- <list>`. The list holds `<old>` only when
     `git ls-files -- <old>` is non-empty, `<target>`, and `.gitignore` only when it exists.
     `git add` exits 128 for a pathspec that matches nothing and 1 when the target is
     gitignored; either becomes `MoveReport::staging_warning`, printed with the exact
     `git add` command to run, after the rename is reported done. Every git command runs with
     `current_dir(repo_root)` and explicit args, never a shell string.
  8. Lists the tracked files under the new root, and `CLAUDE.md`, `AGENTS.md` and `README.md`,
     that still mention the old root:
     `git grep -lE '(^|[^[:alnum:]_.-])<old>/' -- <target> CLAUDE.md AGENTS.md README.md`, with
     `<old>` regex-escaped; exit 1 means none. It keeps at most 20 names plus the count.
  9. Prints the next steps: commit the move before `loom run` (stage worktrees are cut from
     HEAD), then run `loom knowledge sync`. When a `docs.root` preference names another root,
     it prints `loom config docs.root <target>` (with `--project` when the project tier set
     it). It notes that planning sessions holding a team scope recorded under the old root
     cannot resume.

  If any write in steps 2-6 fails, the move restores every file it already rewrote from the
  content read before the rename, renames the tree back (the single rename, or the entry list
  in reverse), and returns the error naming the failed step; the tree and metadata end as
  they started. A staging failure in step 7 is a warning, never a rollback. Concurrency is
  bounded by the daemon and planner-server refusals; a second `loom docs move` run at the same
  instant by the same operator is not guarded.
- **Where a mismatch shows:**
  - `loom docs show` prints `root: <r>`, `source: <tree|preference|adopted|default>`,
    `preference: <p|unset>`, and on a mismatch one yellow `!` line
    `run loom docs move <preference> to move it`. When `.loom/work` is absent it adds
    `project tier: no workspace`. A conflict exits non-zero with the conflict message.
  - `loom init` resolves BEFORE it creates the work dir: `create_or_adopt_work_dir` creates
    `<root>/loom/knowledge` through `KnowledgeDir::new`, after which the source is always
    `Tree`. On source `Adopted` it prints a one-line note naming the directory, on a mismatch
    the yellow `!` line, and on a conflict it fails. `loom run` prints the mismatch line once
    and fails on a conflict. Both call one function, `crate::commands::docs::docs_root_notice`.
  - The dashboard settings page shows a `note` on the `docs.root` entry (a new optional field
    on `ConfigEntry`) in both layouts: the desktop lanes table (`settings-lanes.tsx`) and the
    phone cards (`settings-cards.tsx`, chosen only below 700 px).
  - The planner web receives `docs_root` in `ServerInfo` (`GET /api/server` and the hello
    message's `server`).
- **Wire shape.** `ServerInfo` gains `pub docs_root: String`, always serialized; on a resolver
  error the server logs a warning and sends `doc`. `serverInfoSchema` (a `z.strictObject`)
  gains `docs_root: z.string().nullish()`, as `summaries_auto` does, so production
  `web/src/plan/help/sample.ts` (`serverInfoSchema.parse` at import) and the typed `ServerInfo`
  literals in tests and kits stay valid; web consumers read `?? "doc"`. Every fixture that a
  Rust test pins and that holds a `ServerInfo` gains `"docs_root": "doc"`:
  `web/src/plan/api/fixtures/server-info.json`, `server-info-hosted.json`
  (`plan_server/wire/server.rs:98,149`; `ServerInfo` is `deny_unknown_fields`) and
  `loom/src/plan_server/wire/fixtures/hello.json`. The web `hello.json` gets it too.
  `ConfigEntry` gains `#[serde(skip_serializing_if = "Option::is_none")] pub note:
  Option<String>`, and `configEntrySchema` (a non-strict `z.object`, which would silently drop
  an undeclared key) gains `note: z.string().optional()`.
- **Committed web bundle.** `web/dist` is tracked and embedded in the binary. The schemas are
  strict, so a stale bundle rejects new frames, and CI fails a bundle that does not match
  `web/src` (`.github/workflows/ci.yml`, "Verify the committed bundle is current"). Each stage
  that changes `web/src` rebuilds it with `cd web && bun run build` after its workers return
  and BEFORE its final review round, and commits it with the stage. A rebuild after the final
  review round makes the review stale.
- **No knowledge-bootstrap stage.** `doc/loom/knowledge/` already maps this codebase, and the
  seams below were traced while planning.

## Execution Diagram

```mermaid
graph LR
    docs-root-core --> docs-root-surfaces
    docs-root-surfaces --> integration-verify
    integration-verify --> knowledge-distill
```

## Stages

### 1. docs-root-core

The resolver, the three-tier key, every Rust consumer, `loom docs show|move`, the init and run
notices, and the wire fields with their pinned fixtures and zod schemas.

Grounding (read while planning; line numbers drift, so each anchor names its symbol):

- Constants and helpers that each hold their own copy of the path:
  - `fs/knowledge/dir.rs` (`KnowledgeDir::new`; 8 production and 11 test callers)
  - `planning/paths.rs` (`PLANS`, `KNOWLEDGE`, `classify_write`, `check_relpath_syntax`)
  - `planning/kinds.rs` (`plans_dir`, `product_dir`, `vision_path`, `doc_id`, whose
    `strip_prefix("doc")` compares whole components)
  - `planning/slug.rs` (`plan_home`)
  - `planning/discover.rs` (`SUMMARIES`, `doc_dir_state`, the walk in `walk_doc`,
    `read_doc_bytes`; each resolves once per call and passes the root down, because the
    check-then-use comments there depend on one root)
  - `planning/problems.rs` (`doc-missing`), `planning/summary/evaluate.rs` (`same_source`)
  - `sandbox/config.rs` (`KNOWLEDGE_WRITE_GLOB`; `merge_config` holds no root), and
    `git/target_guard/record.rs` (`knowledge_prefix`, with 7 callers in 6 files)
  - `plan_server/wire/paths.rs` (`to_doc_rel`, `to_repo_rel`)
  - `plan_server/run/commit.rs` and `run/changes.rs` (the `doc/` pathspec guard),
    `plan_server/review/compare.rs` (`-- doc/` pathspecs in `git diff` and `git ls-files`)
  - `context/config.rs` (`prose_roots` default; `load` has four fallback returns)
  - `fs/knowledge/catalog/prose.rs` (`project_root_of` requires a directory named `doc`) and
    `context/refresh/semantic.rs` (`derive_project_root`)
- Rendered text: `orchestrator/signals/{knowledge.rs, merge.rs (KNOWLEDGE_INDEX_STEP),
  generate.rs, format/mod.rs, format/section_boxes.rs, recovery_format.rs}`,
  `planning/guidance/*`, `commands/knowledge/bootstrap/{mod.rs, clusters.rs, prompt.rs}`. The
  stable prefix, `native_worker/prompt.rs` and `fs/permissions/constants.rs` (whose `doc/`
  mentions are doc comments on `include_str!` consts) are not swept (Decisions).
- Config registry: `user_config/keys.rs` (`KeySpec`, `BASE_KEYS`, `all_keys` sizes by `.len()`,
  `KeySpec::parse`), `user_config/value.rs` (`ConfigValue::parse`, `checked`,
  `from_toml_value`), `user_config/mod.rs` (`UserConfig` sections, the redirect re-export,
  `parse_document`, `load`), `render.rs` (`value_of`, `to_toml_string`), `workspace.rs`
  (`resolve`, `backs`), smallest section to copy `user_config/pressure.rs` (`PressureSection`, `pressure_value_of`, `pressure_toml`).
- CLI: `cli/types.rs` (`Commands`), `cli/mod.rs` (declares every `types_*` module),
  `cli/dispatch.rs::dispatch` (42 of 50 lines). Precedent `dispatch_knowledge`:
  `knowledge::update` is a single-level imported call the source graph resolves, while
  `target::accept::execute` is two-level and ambiguous and does not resolve.
- Wrapper env: `orchestrator/terminal/launch/wrapper/host_env.rs` (`WrapperHostEnv`: `Default`,
  every field `pub`; `render` emits `LOOM_SCRATCH_DIR`), `prepare/host.rs`
  (`LaunchHost::wrapper_env`; `LaunchHost` holds `repo_root`), `launch/tests_wrapper_env.rs`
  (the one full struct literal without `..`).
- Planner launcher: `plan_session/launch/script.rs::claude_env` (env allowlist).
- Wire: `plan_server/wire/server.rs` (`ServerInfo`, fixture tests for `server-info.json` and
  `server-info-hosted.json`), `plan_server/context.rs::server_info` (the only `ServerInfo`
  literal; `PlanContext` holds one `root`), `web/src/plan/api/schema.ts` (`serverInfoSchema`,
  strict zod), `commands/status/web/config_api/wire.rs` (`ConfigEntry`),
  `config_api/entries.rs` (`all` serves `payload`, `entry` serves `apply_update`), fixture test
  `the_config_fixture_matches_a_real_payload` (`REGEN_FIXTURE=<path>`, then `oxfmt`).

Baseline at HEAD: the two `plan_server::tests::drafts_` tests whose fixed November dates fell
outside the 30-day draft sweep were moved to `Utc::now()` offsets by commit `6b2704c67`, so the
stage starts green and no worker touches them.

Workers (one ownership table across both lanes). w1 and w1b are foundation steps that run
alone, in that order. w1 lands the resolver, the key, `KnowledgeDir` and every symbol a frozen
lib contract names. w1b lands every SEAMS signature change with all its call sites. w2-w6 then
run together against the pinned surface and never change a pinned signature. A file listed for
w1 or w1b and also for a later worker is handed over: the foundation edit lands first, and the
later worker edits on top of it. No two of w2-w6 own one file.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-foundation | resolver, docs.root key and value check, KnowledgeDir and its callers, the wrapper field | opus (loom-senior-software-engineer) | loom/src/fs/docs_root.rs, loom/src/fs/docs_root/tests.rs, loom/src/fs/mod.rs, loom/src/fs/knowledge/dir.rs, loom/src/fs/work_dir.rs, loom/src/user_config/docs.rs, loom/src/user_config/mod.rs, loom/src/user_config/render.rs, loom/src/user_config/keys.rs, loom/src/user_config/value.rs, loom/src/user_config/workspace.rs, loom/src/user_config/tests.rs, loom/src/commands/knowledge/bootstrap/mod.rs, loom/src/commands/knowledge/check.rs, loom/src/commands/knowledge/mod.rs, loom/src/context/retrieve.rs, loom/src/orchestrator/signals/retrieval.rs, loom/src/plan/schema/validation/knowledge_recommendations.rs, loom/src/plan/schema/validation/v2_lints/knowledge_check.rs, loom/src/orchestrator/terminal/launch/wrapper/host_env.rs, loom/src/orchestrator/terminal/launch/tests_wrapper_env.rs, the `docs_root: None` line in loom/src/orchestrator/terminal/launch/prepare/host.rs, and the `KnowledgeDir::new` test callers named in the INTEGRITY line | runs first, alone | doc/plans/briefs/docs-root/docs-root-core/w1-foundation.md |
| w1b-seams | every SEAMS signature change with all its call sites; repair visibility | sonnet (loom-software-engineer) | the defining file of each SEAMS item and every call site `rg` finds for it, production and test, in any territory; loom/src/commands/repair.rs and loom/src/commands/repair/sandbox_settings.rs (visibility only) | after w1, alone | doc/plans/briefs/docs-root/docs-root-core/w1b-seams.md |
| w2-planner | planning, planner server, config API, wire fixtures and schemas | sonnet (loom-software-engineer) | loom/src/planning/, loom/src/plan_server/, loom/src/commands/status/web/config_api.rs, loom/src/commands/status/web/config_api/, web/src/api/config.ts, web/src/api/fixtures/config.json, web/src/plan/api/schema.ts, web/src/plan/api/fixtures/server-info.json, web/src/plan/api/fixtures/server-info-hosted.json, web/src/plan/api/fixtures/hello.json, web/src/components/settings-model.test.ts | after w1b | doc/plans/briefs/docs-root/docs-root-core/w2-planner.md |
| w3-session | planning session, pressure, plan schema lints and inputs, completions, plan review and lifecycle | sonnet (loom-software-engineer) | loom/src/plan_session/, loom/src/pressure/, loom/src/plan/inputs.rs, loom/src/plan/schema/structural_checks.rs, loom/src/plan/schema/validation.rs, loom/src/plan/schema/validation/preflight_stage.rs, loom/src/plan/schema/validation/criterion_hazards.rs, loom/src/plan/schema/validation/sandbox_rules.rs, loom/src/plan/schema/tests/validation_tests.rs (call-site arguments only), loom/src/commands/init/plan_setup.rs, loom/src/plan_check/checks.rs, loom/src/completions/, loom/src/fs/plan_review/, loom/src/fs/plan_lifecycle/ | after w1b | doc/plans/briefs/docs-root/docs-root-core/w3-session.md |
| w4-runtime | sandbox filters and permissions, knowledge commands, context, verify, target guard, hook guards, repair matcher | sonnet (loom-software-engineer) | loom/src/sandbox/, loom/src/fs/permissions/write_rules.rs, loom/src/commands/repair/, loom/src/context/config.rs, loom/src/context/config/, loom/src/context/refresh/, loom/src/context/retrieve/, loom/src/fs/knowledge/catalog/, loom/src/verify/completion/knowledge.rs, loom/src/git/target_guard/, loom/src/hooks/guard/, loom/src/commands/hook/, loom/src/commands/usage/, loom/src/host_verify/, loom/src/commands/knowledge/bootstrap/mod.rs, loom/src/commands/knowledge/bootstrap/clusters.rs, loom/src/commands/knowledge/bootstrap/prompt.rs, loom/src/commands/knowledge/bootstrap/tests.rs, loom/src/commands/knowledge/bootstrap/tests_clusters.rs | after w1b | doc/plans/briefs/docs-root/docs-root-core/w4-runtime.md |
| w5-signals | signal text and remap line, wrapper env resolution, session settings | codex terra | loom/src/orchestrator/signals/knowledge.rs, loom/src/orchestrator/signals/merge.rs, loom/src/orchestrator/signals/merge/, loom/src/orchestrator/signals/generate.rs, loom/src/orchestrator/signals/types.rs, loom/src/orchestrator/signals/recovery_format.rs, loom/src/orchestrator/signals/format/, loom/src/orchestrator/terminal/launch/ | after w1b | doc/plans/briefs/docs-root/docs-root-core/w5-signals.md |
| w6-command | loom docs show and move, the CLI integration, init and run notices | opus (loom-senior-software-engineer) | loom/src/commands/docs.rs, loom/src/commands/docs/, loom/src/commands/mod.rs, loom/src/cli/mod.rs, loom/src/cli/types.rs, loom/src/cli/types_docs.rs, loom/src/cli/dispatch.rs, loom/src/commands/init/execute.rs, loom/src/commands/run/mod.rs | after w1b | doc/plans/briefs/docs-root/docs-root-core/w6-command.md |

The longest chain is w1, then w1b, then the slowest of w2-w6. w1 is expected to run 40-50
minutes (its caller edits are mechanical but span 21 files, test files included), and w1b
30-45 minutes. A literal one worker finds in another worker's territory is reported to the
orchestrator, never edited. `cli/dispatch.rs::dispatch` is 42 of 50 lines and
`signals/merge.rs` is 380 of 400: route the Docs arm through `dispatch_docs` as one line, and
split rather than grow a ledger row (`loom/tests/file_shape_contracts.rs` forbids production
rows).

Risk-checklist walk:

- **Untrusted input** (the setting's value and directory names read from disk):
  `docs-root-rejects-unsafe-names`, and `docs-root-key-is-project-scoped` for both write paths.
- **Filesystem paths and symlinks**: `symlinked-root-is-not-a-tree`,
  `symlinked-chosen-root-is-refused` and `move-refuses-colliding-target`.
- **Configuration propagation** (three tiers, most specific wins; per-repo setting):
  `project-preference-overrides-user`, `docs-root-key-is-project-scoped` and
  `preference-beats-unrelated-doc-dir`.
- **Lifecycle and concurrency** (moving while a run holds worktrees or state):
  `move-refuses-with-worktrees` and `move-refuses-dirty-root`; the planner-server and
  plan-in-progress refusals are w6 unit tests.
- **Check-then-use and rule scope** (the tree wins over the setting; `.gitignore` rules move
  with the tree): `existing-tree-wins-over-preference`, `two-trees-is-a-conflict` and
  `move-rewrites-gitignore`.
- **Compile ordering of parallel workers in one tree**: the w1 and w1b foundation steps, and
  binary-driven move contracts in an integration target.
- **Reachability and delivery**: `knowledge-dir-follows-docs-root` drives the knowledge entry
  point; `docs-cli-end-to-end` drives the built binary; `wrapper-exports-loom-docs-root`,
  `remap-line-only-for-non-default-root` and `config-note-on-mismatch` prove the delivered
  values; the `wiring` entries prove each composition root calls them; `reachable` proves
  `move_docs_root` is reached from `dispatch`.
- **The behaviour the user asked for**, adopting an existing `docs/` on a fresh repo:
  `fresh-repo-adopts-existing-docs-dir`.
- **Data loss** (`loom docs move` renames a committed tree): every refusal runs before the
  first rename, a partial entry-by-entry rename rolls back, a failed metadata write after the
  rename restores the files and the tree (a w6 unit test injects it), and nothing is committed;
  `move-stages-without-gitignore` covers the staging failure modes.
- **Process I/O volume and external data**: these do not apply. The tree scan reads one
  directory listing, and `git grep -lE` output is capped.

### 2. docs-root-surfaces

The shell hooks, `AGENTS.md.template` and the planner and dashboard web clients. Stage
necessity: **Q1**. The web code reads `docs_root` from the `ServerInfo` zod schema and the
`note` field of the config schema, which stage 1 adds together with their Rust-pinned
fixtures. The hooks read `LOOM_DOCS_ROOT`, which stage 1's wrapper and planner launcher export.
`CLAUDE.md.template` is not edited (Decisions).

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| b1-hooks | hook root detection, remap line, hook tests, AGENTS template line | codex terra | loom-hooks/_bounded.sh, loom-hooks/knowledge-orient.sh, loom-hooks/user-prompt-context.sh, loom-hooks/_read_discipline.sh, loom-hooks/post-tool-use.sh, loom-hooks/plans-path-guard.sh, loom-hooks/tests/run-all.sh, loom-hooks/tests/knowledge-orient-docs-root.sh, loom-hooks/tests/read-guard-docs-root-exempt.sh, AGENTS.md.template | none | doc/plans/briefs/docs-root/docs-root-surfaces/b1-hooks.md |
| b2-web | planner web docs root, one planner store, settings note on both layouts | sonnet (loom-software-engineer) | web/src/plan/main.tsx, web/src/plan/files/docs-root.ts, web/src/plan/files/address.ts, web/src/plan/chat/, web/src/plan/feature/source-href.ts, web/src/plan/feature/queue.tsx, web/src/plan/feature/spine-model.ts, web/src/plan/feature/use-active-team.ts, web/src/plan/feature/document-page.tsx, web/src/plan/concept/empty-states.tsx, web/src/plan/new/kickoff-landing.ts, web/src/plan/home/move-into-feature.tsx, web/src/plan/trace/findings-actions.ts, web/src/plan/files/api.ts, web/src/plan/run/, web/src/plan/home/home.tsx, web/src/plan/new/kind-control.tsx, web/src/plan/settings/reading-sections.tsx, web/src/components/settings-cards.tsx, web/src/components/settings-lanes.tsx | none | doc/plans/briefs/docs-root/docs-root-surfaces/b2-web.md |

After both return, the stage's main agent rebuilds `web/dist` (`cd web && bun run build`) and
commits it with the stage, before the final review round.

Risk-checklist walk:

- **Untrusted input and paths** (link resolution must stay inside the root):
  `links-stay-inside-docs-root`.
- **Configuration propagation** (the server's root reaches the client):
  `address-uses-server-docs-root`. The planner entry (`web/src/plan/main.tsx`) built its own
  store with `createStore()`, while `editor-mode.ts` and `docsRoot()` read the `@/state/store`
  singleton, which the socket's hello never touched; b2 makes `main.tsx` use the singleton, and
  a wiring entry plus an after-stage check pin it.
- **Reachability** (the note reaches the rendered settings page at both widths):
  `settings-shows-docs-root-note`.
- **Hook behaviour**: hook tests in the stage acceptance (`run-all.sh`) cover it, not contracts,
  because no test adapter reads shell test output. The wiring entries prove every edited hook
  calls `_loom_docs_root`.

### 3. Integration Verification

Runs, with zero tolerance:

- the full Rust suite, doctests, clippy, rustdoc and fmt;
- `tsc`, `oxlint`, `oxfmt` and `vitest` in `web/` (the parts of `bun run check`), and the
  production build with the bundle check, confirming the committed `web/dist` is current;
- the hook syntax check and the hook suite.

Parallel reviewers cover:

1. the resolver, the move command and the `.gitignore` rewrite (security and data loss);
2. sweep completeness: every remaining production `doc/` literal in `loom/src`, `loom-hooks`
   and `web/src` is either the default constant, a doc comment, test-only, or static global
   text listed in Decisions, and no production code passes `DocsRoot::default()` where a repo
   root is in reach;
3. test coverage.

Every finding is fixed or disputed. A smoke run in a temp repo drives `loom docs show`, then
`loom docs move docs`, then `loom docs show` with the built binary.

### 4. Knowledge Distillation

Curates the stage memories, adds a current-state architecture topic for the docs root
(resolution order, tiers, move), and rewrites knowledge that says the docs root is always
`doc/`.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read: ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains: ["crates.io", "index.crates.io", "static.crates.io", "registry.npmjs.org"]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: docs-root-core
      name: "Docs root resolver, setting, Rust consumers and loom docs"
      summary: "Adds one resolver for the documentation root (tree first, then the project, user and built-in docs.root setting), routes every Rust consumer of doc/ paths through it, and adds loom docs show and loom docs move."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Make the documentation root configurable in the crate. Read the plan's Overview,
        Decisions and stage 1 section (doc/plans/, by line range) before starting.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes against these; all crate-internal, lib crate
        `loom`):
        - loom/src/fs/docs_root.rs, declared `pub mod docs_root;` in loom/src/fs/mod.rs. The
          contract writer creates this flat file holding only `#[cfg(test)] mod
          contract_tests;`, plus that declaration; w1 extends the file and never creates
          fs/docs_root/mod.rs or a second declaration:
          pub const DEFAULT_DOCS_ROOT: &str = "doc";
          #[derive(Debug, Clone, PartialEq, Eq)] pub struct DocsRoot (private String);
          impl Default for DocsRoot (gives "doc");
          DocsRoot::parse(name: &str) -> Result<DocsRoot, DocsRootError>  (1-255 bytes of
            ASCII A-Z a-z 0-9 . _ -, no leading -, not . or .., not a reserved name compared
            ASCII case-insensitively: .git .loom .worktrees .claude .codex plans product loom;
            error Display contains "invalid docs root");
          DocsRoot::name(&self) -> &str; path(&self) -> &Path; plans(&self) -> PathBuf
            ("<r>/plans"); knowledge(&self) -> PathBuf ("<r>/loom/knowledge");
            summaries(&self) -> PathBuf ("<r>/loom/summaries"); product(&self) -> PathBuf
            ("<r>/product"); prefix(&self) -> String ("<r>/"); knowledge_prefix(&self) ->
            String ("<r>/loom/knowledge/").
          #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum DocsRootSource
            { Tree, Preference, Adopted, Default }
          #[derive(Debug, Clone, PartialEq, Eq)] pub struct DocsRootResolution
            { pub root: DocsRoot, pub source: DocsRootSource,
              pub preference: Option<DocsRoot>, pub mismatch: bool }
          #[derive(Debug, thiserror-or-manual)] pub enum DocsRootError
            { Invalid { value: String, reason: String }, Conflict { roots: Vec<String> },
              Unsafe { path: PathBuf }, Io(std::io::Error) }  (Unsafe Display names the
              path and contains "not a real directory"; Conflict Display contains "more than one loom docs
              root" and every root name, sorted)
          pub fn resolve_docs_root(repo_root: &Path, preference: Option<&DocsRoot>)
            -> Result<DocsRootResolution, DocsRootError>  (Adopted only with no preference;
            mismatch only with source Tree; Err(Unsafe) when the chosen <r>, <r>/loom or
            <r>/loom/knowledge exists and is not a real directory)
          pub fn docs_root_preference(repo_root: &Path) -> anyhow::Result<Option<DocsRoot>>
            (project tier [docs] root in <repo_root>/.loom/work/config.toml, an unparseable
            file counting as unset with a warning; then the user tier through
            UserConfig::load; in the lib test binary
            crate::user_config::redirect_user_config(path) points the user tier at a test
            file; the redirect module itself is private)
          pub fn docs_root_for(repo_root: &Path) -> anyhow::Result<DocsRoot>
            (docs_root_preference then resolve_docs_root)
          pub fn names_knowledge_dir(path: &str) -> bool  (true when `path`, after an optional
            leading "/" or "./", is one component DocsRoot::parse accepts followed by
            "/loom/knowledge" at the end or before "/"; root-agnostic)
          pub fn docs_root_remap_line(root: &DocsRoot) -> Option<String>  (None for "doc";
            otherwise exactly "Docs root: this project keeps loom's docs under <r>/. Read
            every doc/ path in loom skills, agents and CLAUDE.md as <r>/." on one line)
        - KnowledgeDir::new<P: AsRef<Path>>(project_root: P) -> anyhow::Result<KnowledgeDir>,
          root = project_root/<docs_root_for(project_root)>/loom/knowledge.
        - Config key "docs.root" (section "docs", field "root", ValueKind::String); KeySpec::parse
          and crate::user_config::ConfigValue::checked(self, &ValueKind::String, "docs.root")
          both reject a value DocsRoot::parse rejects; crate::user_config::workspace::backs(spec)
          is true for it.
        - WrapperHostEnv (orchestrator/terminal/launch/wrapper/host_env.rs) gains
          `pub docs_root: Option<String>` (w1); render() emits LOOM_DOCS_ROOT with the value
          right after LOOM_SCRATCH_DIR when Some, and nothing when None. w1 adds
          `docs_root: None` to the two full literals (tests_wrapper_env.rs full_host_env and
          prepare/host.rs LaunchHost::wrapper_env). w5 then fills it in
          LaunchHost::wrapper_env, which returns Result and resolves with docs_root_for.
        - ServerInfo.docs_root: String (w2). ConfigEntry.note: Option<String> (w2), set only on
          the docs.root entry: on a mismatch "this project keeps its docs in <root>/; run loom
          docs move <preference> to move them", on a conflict the conflict message, otherwise
          absent. Both config_api::entries::all and entries::entry compute it from the project
          root (both gain a base: &Path parameter).
        - SEAMS (w1b lands each with every call site, production and test; tests pass
          &DocsRoot::default() and keep every assertion; w2-w6 never change these signatures):
          * git::target_guard::knowledge_prefix() is deleted; each caller uses the resolved
            root's DocsRoot::knowledge_prefix(): handoff/completion/content.rs (repo_root),
            orchestrator/core/inbox_drain/commit.rs (site.repo_root),
            fs/plan_lifecycle/commit.rs (is_own's repo_root), git/target_guard/evaluate.rs,
            host_verify/digest.rs (resolve from git.work_tree(); knowledge_tree_digest_in
            keeps its signature), git/target_guard/record.rs (refs_text gains a &DocsRoot
            parameter; its writer resolves from the project root).
          * sandbox::config::KNOWLEDGE_WRITE_GLOB becomes pub fn knowledge_write_glob(root:
            &DocsRoot) -> String (re-exported from sandbox/mod.rs as the const was), and
            sandbox::config::merge_config gains a trailing `docs_root: &DocsRoot`.
            prepare/host.rs and merge_resolver.rs (stage_sandbox) pass the root resolved from
            the project root; the validation-only callers (sandbox/config/preflight.rs,
            preflight/unix_sockets.rs, plan_check/checks.rs) pass &DocsRoot::default().
          * A trailing `root: &DocsRoot` parameter on planning::paths::check_relpath_syntax,
            on each planning::kinds function that spells the root (plans_dir, product_dir,
            vision_path, section_path, plan_path, classify, feature_dir_name, doc_id),
            planning::slug::{plan_home, plan_state, plan_feature},
            plan_server::wire::paths::{to_doc_rel, to_repo_rel} and
            plan_session::scope::{kickoff_target, SessionScope::team, SessionScope::address,
            load}. Their bodies use it. Functions that already take a repo root
            (planning::discover, read_doc, LockedSet::scan) keep their signatures and resolve
            inside.
          * crate::commands::repair::fix_sandbox_settings(repo_root: &Path) -> anyhow::Result<()>
            becomes pub(crate), re-exported from commands/repair.rs.
          * Integration-test callers outside loom/src are call sites too, and w1b updates them
            with &DocsRoot::default() and unchanged assertions (the default root keeps every
            expected "doc/..." value): loom/tests/planning_documents_contracts.rs and
            planning_documents_contracts/{kinds,plans,features}.rs (check_relpath_syntax,
            plans_dir, product_dir, vision_path, classify, doc_id, feature_dir_name,
            plan_home, plan_state, plan_feature), loom/tests/follow_ups_contracts.rs
            (kinds::classify), loom/tests/sandbox_route_contracts.rs,
            loom/tests/daemon_completion_contracts.rs and loom/tests/integration/capsule.rs
            (merge_config). Re-run the rg over loom/tests before editing; same-named
            functions from other modules (context::rank_source::intent::classify,
            dry_run classify, a local section_path helper) are not seams.
        - loom docs (w6): commands/docs.rs (declared in commands/mod.rs) holds
          pub fn show() -> anyhow::Result<()> and pub fn move_to(target: &str) ->
          anyhow::Result<()> (both find the repo root with crate::git::revision::toplevel),
          pub fn docs_root_notice(repo_root: &Path, at_init: bool) -> anyhow::Result<()>, and
          pub fn move_docs_root(repo_root: &Path, target: &str) -> anyhow::Result<MoveReport>
          pub struct MoveReport { pub from: DocsRoot, pub to: DocsRoot,
            pub stale_mentions: Vec<PathBuf>, pub stale_mention_count: usize,
            pub staging_warning: Option<String> }
          CLI: `loom docs show` and `loom docs move <root>` (Commands::Docs { command:
          DocsCommands }, DocsCommands in cli/types_docs.rs, declared in cli/mod.rs).
          cli/dispatch.rs imports `crate::commands::docs` and adds `dispatch_docs`, which calls
          `docs::show()` and `docs::move_to(&root)`; `dispatch` gets one arm. move_to calls
          move_docs_root by that name.
          `loom docs show` stdout holds the lines `root: <r>`, `source: <tree|preference|
          adopted|default>` and `preference: <p|unset>`.
          Refusals exit non-zero with stderr containing: a .worktrees/ entry -> "worktree"; a
          collision -> "already exists in" and each colliding entry name; a running daemon ->
          "daemon"; dirty paths -> "uncommitted"; a running planner server -> "loom plan"; a
          plan in progress -> "plan in progress"; the current root as target -> "already".
          A successful move prints "loom knowledge sync" among its next steps.
        Contract fixtures: lib contracts use TempDir repos and no git. The integration contract
        file loom/tests/docs_root_cli_contracts.rs runs env!("CARGO_BIN_EXE_loom") with
        current_dir set to the repo, LOOM_HOME set to a TempDir (the user tier), and
        test_support::git_repo::isolate applied to each Command; it builds repos with
        test_support::git_repo::TestRepo (`#[path = "test_support/mod.rs"] mod test_support;`,
        then TestRepo::builder().no_seed().create(), commit_file, git). Never set up a git
        identity, GIT_CONFIG_NOSYSTEM or a local git runner in a contract file:
        loom/tests/test_git_guard_contracts.rs fails on all three in test code. Contract files
        hold only contract tests and write any other helper inside the contract file.

        WORKERS: the table in the plan's stage 1 section is authoritative. Spawn w1 alone first
        (loom-senior-software-engineer, opus at effort medium); when it returns, run
        `cargo test --manifest-path loom/Cargo.toml --lib --no-run` yourself. Then spawn w1b
        alone (loom-software-engineer); when it returns, run the same command again. Then in
        ONE message spawn w2, w3, w4 (loom-software-engineer), w6
        (loom-senior-software-engineer) and start w5 as a native codex worker (loom subagents
        start --provider codex --unit-id w5 --model gpt-6.1-terra --effort high
        --brief "<worktree>/doc/plans/briefs/docs-root/docs-root-core/w5-signals.md", waited with one
        background loom subagents watch --worker codex:w5). Each gets "Your brief: <absolute path>. Read it in full before anything
        else." Briefs are in
        doc/plans/briefs/docs-root/docs-root-core/. Use the absolute stage worktree path for
        <worktree>. Codex units run no git and touch no .loom/
        path: run git status --short after the unit and revert anything outside its files;
        then run cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::
        yourself. A codex unit that fails once moves to gpt-6.2-sol, then to
        loom-software-engineer. A worker reports literals it finds outside its territory;
        route each to the owning worker's follow-up or fix it yourself when it passes the
        small-change rule.

        WEB BUNDLE: after every worker returns and before the final review round, run
        `cd web && bun run build` and stage web/dist with the stage's commit. A schema change
        without the rebuild makes the embedded strict bundle reject the new frames.

        INVARIANTS (pass to the prober and every reviewer): a checkout whose only loom tree is
        doc/ behaves exactly as before for every consumer; resolution never follows a symlink
        and never returns a root that fails DocsRoot::parse; the tree always wins over the
        preference, and an explicit preference always wins over adoption; loom docs move never
        moves anything when any refusal applies, rolls back a partial entry-by-entry move,
        restores files and tree when a metadata write after the rename fails, and never
        commits; no resolved root is ever a symlink or a non-directory.

        INTEGRITY: expected TI-edit events only on test files whose sole change is one of:
        KnowledgeDir::new(..) gains ? / .unwrap() / .expect(..) (commands/knowledge/tests*.rs,
        commands/knowledge/bootstrap/tests.rs, fs/knowledge/tests*.rs, fs/knowledge/tests/
        index.rs, plan/schema/tests/knowledge_recommendations_tests.rs); a call gains a
        &DocsRoot (or None repo-root) argument because a function this plan names gained a
        parameter: the SEAMS items (with their loom/tests/ callers listed there), the w2 summary_brief and render_prompt, the w3
        check_sandbox_recommendations and extract_brief_paths, the w4 bootstrap functions (no
        assertion changes);
        the WrapperHostEnv literal in orchestrator/terminal/launch/tests_wrapper_env.rs gains
        docs_root;
        web/src/components/settings-model.test.ts's section list gains "docs" (and its test name
        says six sections); and the config,
        server-info, server-info-hosted and hello fixtures gain docs.root / docs_root. Paste
        this line into every reviewer prompt.

        GATE: run loom check docs-root-core once beside the final review round; fix failures
        and re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
        too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/**"
        - "loom/tests/docs_root_cli_contracts.rs"
        - "loom/tests/planning_documents_contracts.rs"
        - "loom/tests/planning_documents_contracts/**"
        - "loom/tests/follow_ups_contracts.rs"
        - "loom/tests/sandbox_route_contracts.rs"
        - "loom/tests/daemon_completion_contracts.rs"
        - "loom/tests/integration/capsule.rs"
        - "web/src/api/config.ts"
        - "web/src/api/fixtures/config.json"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/fixtures/server-info.json"
        - "web/src/plan/api/fixtures/server-info-hosted.json"
        - "web/src/plan/api/fixtures/hello.json"
        - "web/src/components/settings-model.test.ts"
        - "web/dist/**"
        - "loom/maintainability-baseline.txt"
      before_stage:
        - command: "rg -qF 'docs_root_for' loom/src/fs/knowledge/dir.rs"
          exit_code: 1
          description: "KnowledgeDir does not consult the docs root resolver before the stage"
      after_stage:
        - command: "rg -qF 'docs_root_for' loom/src/fs/knowledge/dir.rs"
          exit_code: 0
          description: "KnowledgeDir resolves its root through docs_root_for after the stage"
        - command: "rg -qF 'fn knowledge_prefix()' loom/src/git/target_guard/record.rs"
          exit_code: 1
          description: "the rootless knowledge prefix is gone after the stage"
      artifacts:
        - "loom/src/fs/docs_root.rs"
        - "loom/src/commands/docs.rs"
        - "loom/src/cli/types_docs.rs"
      reachable:
        - symbol: move_docs_root
          from: dispatch
          description: "loom docs move is dispatched from the CLI"
      wiring:
        - source: "web/src/api/fixtures/config.json"
          pattern: '"docs.root"'
          literal: true
          description: "the config payload carries the docs.root key"
        - source: "web/src/api/config.ts"
          pattern: "note: z.string()"
          literal: true
          description: "the config entry schema keeps the note instead of stripping it"
        - source: "web/src/plan/api/fixtures/server-info.json"
          pattern: '"docs_root"'
          literal: true
          description: "GET /api/server carries docs_root"
        - source: "web/src/plan/api/fixtures/server-info-hosted.json"
          pattern: '"docs_root"'
          literal: true
          description: "the hosted server-info fixture matches the new ServerInfo"
        - source: "web/src/plan/api/schema.ts"
          pattern: "docs_root: z.string().nullish()"
          literal: true
          description: "the strict server schema accepts docs_root"
        - source: "loom/src/plan_server/context.rs"
          pattern: "docs_root_for"
          literal: true
          description: "ServerInfo reports the resolved root"
        - source: "loom/src/orchestrator/terminal/launch/prepare/host.rs"
          pattern: "docs_root_for"
          literal: true
          description: "the session wrapper exports the resolved root"
        - source: "loom/src/plan_session/launch/script.rs"
          pattern: "LOOM_DOCS_ROOT"
          literal: true
          description: "planner sessions receive the docs root"
        - source: "loom/src/orchestrator/signals/format/mod.rs"
          pattern: "docs_root_remap_line"
          literal: true
          description: "the standard signal header carries the remap line"
        - source: "loom/src/orchestrator/signals/recovery_format.rs"
          pattern: "docs_root_remap_line"
          literal: true
          description: "recovery signals carry the remap line"
        - source: "loom/src/orchestrator/signals/merge.rs"
          pattern: "docs_root_remap_line"
          literal: true
          description: "merge signals carry the remap line"
        - source: "loom/src/orchestrator/signals/knowledge.rs"
          pattern: "docs_root_remap_line"
          literal: true
          description: "knowledge signals carry the remap line"
        - source: "loom/src/commands/init/execute.rs"
          pattern: "docs_root_notice"
          literal: true
          description: "loom init prints the adopted and mismatch notices"
        - source: "loom/src/commands/run/mod.rs"
          pattern: "docs_root_notice"
          literal: true
          description: "loom run prints the mismatch notice"
      contracts:
        - id: docs-root-rejects-unsafe-names
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "DocsRoot::parse on \"..\", \".\", \"\", \"a/b\", \"/abs\", \"a\\\\b\", \".loom\", \".git\", \".GIT\", \".worktrees\", \"plans\", \"doc\\u{7}\", \"a*b\", \"my docs\", \"-x\" and a 256-byte name; then on \"docs\", \"documentation\", \".docs\" and \"api_docs-2\""
          rejects: "a validator that only refuses \"..\" and the empty string, accepting \"a/b\", \".loom\", a case alias of a reserved name, or a glob character that consumers splice into patterns"
        - id: existing-tree-wins-over-preference
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "a TempDir repo holding doc/loom/knowledge/, then resolve_docs_root with preference Some(docs); checks root doc, source Tree, mismatch true"
          rejects: "a resolver that returns the preference whenever one is set"
        - id: two-trees-is-a-conflict
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "a TempDir repo holding both doc/loom/knowledge/ and docs/loom/knowledge/, then resolve_docs_root with no preference; checks Err(Conflict) whose text contains both names and \"more than one loom docs root\""
          rejects: "a resolver that picks the first tree in directory or alphabetical order"
        - id: symlinked-root-is-not-a-tree
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "a TempDir repo whose only entry docs is a symlink to a second TempDir holding loom/knowledge/, then resolve_docs_root with no preference; checks root doc and source Default"
          rejects: "a tree scan built on Path::is_dir, which follows the symlink and reports docs as a tree"
        - id: symlinked-chosen-root-is-refused
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "a TempDir repo whose docs is a symlink to an empty second TempDir, then resolve_docs_root with preference Some(docs); checks Err whose text contains \"not a real directory\"; then a TempDir repo with a real docs/ holding docs/README.md and a symlink docs/loom pointing at an empty second TempDir, resolve_docs_root with no preference; checks Err containing \"not a real directory\"; the second TempDir is still empty after both calls"
          rejects: "a fallback or adoption step that returns a symlinked name, so KnowledgeDir::initialize creates the knowledge tree outside the repository"
        - id: fresh-repo-adopts-existing-docs-dir
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "a TempDir repo holding only docs/README.md, then resolve_docs_root with no preference; checks root docs and source Adopted"
          rejects: "a resolver that falls back to doc whenever no loom tree exists"
        - id: preference-beats-unrelated-doc-dir
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "a TempDir repo holding only doc/README.md (no loom tree), then resolve_docs_root with preference Some(documentation); checks root documentation, source Preference and mismatch false"
          rejects: "a resolver that adopts an unrelated doc/ over an explicit preference, so loom init builds the tree where the operator said not to"
        - id: project-preference-overrides-user
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "the user tier redirected with crate::user_config::redirect_user_config to a file with [docs] root = \"documentation\", and a TempDir repo whose .loom/work/config.toml holds [docs] root = \"docs\"; docs_root_preference returns docs; after deleting the project file it returns documentation"
          rejects: "a preference reader that consults only the user tier, or reads the project tier but lets the user tier win"
        - id: remap-line-only-for-non-default-root
          file: loom/src/fs/docs_root/contract_tests.rs
          scenario: "docs_root_remap_line(&DocsRoot::default()) is None; for DocsRoot::parse(\"docs\") it is Some(\"Docs root: this project keeps loom's docs under docs/. Read every doc/ path in loom skills, agents and CLAUDE.md as docs/.\")"
          rejects: "a remap line emitted for the default root, which grows every signal past its size ceiling, or one worded differently from the hook's copy"
        - id: docs-root-key-is-project-scoped
          file: loom/src/user_config/docs_contract_tests.rs
          scenario: "looks up the docs.root KeySpec through crate::user_config::keys::spec and asks crate::user_config::workspace::backs; then spec.parse(\"docs\") is Ok, while spec.parse(\"../x\") and crate::user_config::ConfigValue::Text(\"../x\".into()).checked(&spec.kind, \"docs.root\") are both Err"
          rejects: "a docs.root key registered only in the user tier, so loom config --project refuses it, or a value check on the CLI path only, so the dashboard writes ../x into .loom/work/config.toml"
        - id: knowledge-dir-follows-docs-root
          file: loom/src/fs/knowledge/docs_root_contract_tests.rs
          scenario: "a TempDir repo holding only docs/README.md, then KnowledgeDir::new(repo)?.initialize(); checks docs/loom/knowledge/ exists and no doc/ directory was created"
          rejects: "a KnowledgeDir that still joins doc/loom/knowledge"
        - id: wrapper-exports-loom-docs-root
          file: loom/src/orchestrator/terminal/launch/wrapper/docs_root_contract_tests.rs
          scenario: "WrapperHostEnv { docs_root: Some(\"docs\".into()), ..Default::default() }.render() contains LOOM_DOCS_ROOT and docs; with docs_root None the rendered text has no LOOM_DOCS_ROOT"
          rejects: "a wrapper that never exports the root, so every hook falls back to guessing"
        - id: config-note-on-mismatch
          file: loom/src/commands/status/web/config_api/docs_root_contract_tests.rs
          scenario: "a TempDir repo holding doc/loom/knowledge/ and .loom/work/config.toml with [docs] root = \"docs\"; the docs.root entry in super::payload(repo) JSON has a note containing \"loom docs move docs\"; after the [docs] table is removed the entry has no note key"
          rejects: "a note that is never populated, or one shown without a mismatch"
        - id: move-refuses-with-worktrees
          file: loom/tests/docs_root_cli_contracts.rs
          scenario: "a TestRepo with a committed doc/loom/knowledge/INDEX.md and an empty .worktrees/s1/ directory; `loom docs move docs` exits non-zero with stderr containing \"worktree\", doc/ is still present and docs/ is absent"
          rejects: "a move that checks only the daemon and moves the tree under a live stage worktree"
        - id: move-refuses-dirty-root
          file: loom/tests/docs_root_cli_contracts.rs
          scenario: "a TestRepo with a committed doc/loom/knowledge/INDEX.md plus an uncommitted edit to it; `loom docs move docs` exits non-zero with stderr containing \"uncommitted\", the edit is still in doc/ and docs/ is absent"
          rejects: "a move that renames uncommitted work out from under git"
        - id: move-rewrites-gitignore
          file: loom/tests/docs_root_cli_contracts.rs
          scenario: "a TestRepo with a committed doc/loom/knowledge/INDEX.md and a committed .gitignore holding doc/plans/DONE-*, /doc/loom/summaries/, !doc/plans/keep.md, /doc/tmp and target/; `loom docs move docs` exits 0; docs/loom/knowledge/INDEX.md exists, doc/ is gone, .gitignore holds docs/plans/DONE-*, /docs/loom/summaries/, !docs/plans/keep.md, /docs/tmp and target/, and git rev-list --count HEAD is unchanged"
          rejects: "a move that renames the directory and leaves .gitignore naming doc/, so ignored plans become untracked and visible, or one that commits"
        - id: move-refuses-colliding-target
          file: loom/tests/docs_root_cli_contracts.rs
          scenario: "a TestRepo with committed doc/loom/knowledge/INDEX.md and doc/plans/PLAN-a.md, and a committed docs/plans/guide.md; `loom docs move docs` exits non-zero with stderr containing \"already exists in\" and \"plans\"; doc/loom/knowledge/INDEX.md is still in place and docs/loom does not exist"
          rejects: "an entry-by-entry move that renames entries until it reaches the collision and leaves a half-moved tree"
        - id: move-stages-without-gitignore
          file: loom/tests/docs_root_cli_contracts.rs
          scenario: "a TestRepo with a committed doc/loom/knowledge/INDEX.md and no .gitignore; `loom docs move docs` exits 0, git diff --cached --name-status lists a rename to docs/loom/knowledge/INDEX.md, and git rev-list --count HEAD is unchanged"
          rejects: "a move that passes git add a .gitignore pathspec that does not exist (git exits 128) and leaves the rename unstaged, or one that commits"
        - id: docs-cli-end-to-end
          file: loom/tests/docs_root_cli_contracts.rs
          scenario: "a TestRepo with a committed doc/loom/knowledge/INDEX.md: `loom docs show` stdout holds \"root: doc\" and \"source: tree\"; `loom docs move docs` exits 0 and its stdout contains \"loom knowledge sync\"; `loom docs show` then holds \"root: docs\"; a second `loom docs move docs` exits non-zero with stderr containing \"already\""
          rejects: "a command not wired into the CLI, or a show that reports the setting instead of the tree"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_check::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib sandbox::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib context::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib pressure::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib completions::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib cli::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib handoff::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib stage_cache::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test docs_root_cli_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test test_git_guard_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_documents_contracts --test follow_ups_contracts --test sandbox_route_contracts --test daemon_completion_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration capsule"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 600
        - command: "cd web && node_modules/.bin/vitest run src/api src/plan src/components"
          timeout_secs: 900
        - command: "cd web && node_modules/.bin/tsc -b && node_modules/.bin/vite build && node scripts/bundle-check.mjs && test -z \"$(git status --short --untracked-files=all dist)\""
          timeout_secs: 900

    - id: docs-root-surfaces
      name: "Docs root in hooks, templates and web"
      summary: "Teaches the shell hooks and both web clients the project's documentation root, and tells agents how to read doc/ paths in loom's global guidance when a project uses another root."
      stage_type: standard
      skills: ["loom-react", "loom-typescript"]
      implementers: ["codex", "claude"]
      working_dir: "."
      dependencies: ["docs-root-core"]
      description: |
        Carry the docs root to the hooks, AGENTS.md.template and the web clients. Read the
        plan's Decisions and stage 2 section (doc/plans/, by line range) before starting.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes against these):
        - web/src/plan/main.tsx uses `import { store } from "@/state/store"` in place of its
          own `createStore()`, so initClient, connectPlanSocket, the <Provider>, editor-mode.ts
          and docsRoot() all share one store instance (today the socket writes serverInfoAtom
          into a store that editor-mode.ts never reads).
        - web/src/plan/files/docs-root.ts: export function docsRoot(): string, returning
          `store.get(serverInfoAtom)?.docs_root ?? "doc"`, where serverInfoAtom comes from
          web/src/plan/state/atoms.ts and store from "@/state/store" (the store
          editor-mode.ts reads and main.tsx now hands to the socket). serverInfoAtom is set from the hello message's server
          (socket.ts applyHello) and by use-membership-events.ts. docsRoot() is for non-React
          code; components that render with the root read
          `useAtomValue(serverInfoAtom)?.docs_root ?? "doc"` so they re-render when hello
          arrives. No module-level constant may capture the root.
        - web/src/plan/files/address.ts keeps its exported names and signatures (docRel,
          repoRel, toAddress, parseAddress, resolveLink) and uses docsRoot() wherever it
          spelled "doc": repoRel("plans/x.md") gives "<root>/plans/x.md"; resolveLink returns
          kind "doc" only for a path whose first segment is the root and that has a second
          segment, else kind "outside". The fake URL host doc.invalid stays.
        - web/src/components/settings-lanes.tsx (desktop table) and
          web/src/components/settings-cards.tsx (phone cards, used below 700 px) both render a
          single entry's optional note (ConfigEntry.note from web/src/api/config.ts) in a
          <p className="settings-note"> beneath the entry's help text, coloured with
          var(--tone-warning). Neither imports anything from src/plan/**
          (web/scripts/bundle-rules.json forbids it in the dashboard bundle).
        Contract tests are vitest files that hold only contract tests:
        web/src/plan/files/docs-root.contract.test.ts (resets store.set(serverInfoAtom, null)
        after each test, because the store is shared) and
        web/src/components/settings-note.contract.test.tsx (renders SettingsDialog through
        renderAt("?settings=1", client) with fakeClient, snapshot() and entry() from
        "@/test/settings-kit", once at the default width, which shows the lanes table, and
        once with window.matchMedia mocked to match "(max-width: 699px)" as
        settings-cards.test.tsx does, which shows the cards).

        WORKERS: the table in the plan's stage 2 section is authoritative. In ONE message spawn
        b2 (loom-software-engineer) and start b1 as a native codex worker (loom subagents start
        --provider codex --unit-id b1 --model gpt-6.1-terra --effort high
        --brief "<worktree>/doc/plans/briefs/docs-root/docs-root-surfaces/b1-hooks.md", waited with one
        background loom subagents watch --worker codex:b1), each with "Your brief: <absolute path>. Read it in full before anything else."
        Briefs:
        doc/plans/briefs/docs-root/docs-root-surfaces/. Use the absolute stage worktree path
        for <worktree>. After b1, run git status --short and
        revert anything outside its files, then run bash loom-hooks/tests/run-all.sh and cargo
        test --manifest-path loom/Cargo.toml --lib fs::permissions:: yourself (the hooks are
        embedded with include_str!). A codex unit that fails once moves to gpt-6.2-sol, then
        to loom-software-engineer.

        WEB BUNDLE: after both workers return and before the final review round, run
        `cd web && bun run build` and stage web/dist with the stage's commit.

        GATE: run loom check docs-root-surfaces once beside the final review round; fix failures
        and re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
        too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom-hooks/**"
        - "AGENTS.md.template"
        - "web/src/**"
        - "web/dist/**"
        - "loom/maintainability-baseline.txt"
      before_stage:
        - command: "rg -qF '_loom_docs_root' loom-hooks/_bounded.sh"
          exit_code: 1
          description: "no shell docs-root resolver before the stage"
      after_stage:
        - command: "rg -qF '_loom_docs_root' loom-hooks/_bounded.sh"
          exit_code: 0
          description: "hooks share one docs-root resolver after the stage"
        - command: "rg -q '\\*doc/loom/knowledge' loom-hooks/_read_discipline.sh"
          exit_code: 1
          description: "the read-guard exemptions no longer hardcode doc/"
        - command: "rg -qF 'createStore()' web/src/plan/main.tsx"
          exit_code: 1
          description: "the planner entry no longer builds a store the address helpers cannot see"
      artifacts:
        - "web/src/plan/files/docs-root.ts"
        - "loom-hooks/tests/knowledge-orient-docs-root.sh"
        - "loom-hooks/tests/read-guard-docs-root-exempt.sh"
      wiring:
        - source: "loom-hooks/knowledge-orient.sh"
          pattern: "_loom_docs_root"
          literal: true
          description: "the SessionStart hook finds the knowledge base under the resolved root"
        - source: "loom-hooks/user-prompt-context.sh"
          pattern: "_loom_docs_root"
          literal: true
          description: "the prompt hook finds the knowledge base under the resolved root"
        - source: "loom-hooks/_read_discipline.sh"
          pattern: "_loom_docs_root"
          literal: true
          description: "the read-guard exemptions use the resolved root"
        - source: "loom-hooks/post-tool-use.sh"
          pattern: "_loom_docs_root"
          literal: true
          description: "the post-tool hook uses the resolved root"
        - source: "loom-hooks/plans-path-guard.sh"
          pattern: "_loom_docs_root"
          literal: true
          description: "the plans path guard names the resolved root"
        - source: "loom-hooks/tests/run-all.sh"
          pattern: "knowledge-orient-docs-root"
          literal: true
          description: "the SessionStart docs-root test is in the runner's list"
        - source: "loom-hooks/tests/run-all.sh"
          pattern: "read-guard-docs-root-exempt"
          literal: true
          description: "the read-guard docs-root test is in the runner's list"
        - source: "web/src/plan/main.tsx"
          pattern: 'from "@/state/store"'
          literal: true
          description: "the planner socket and Provider use the store docsRoot() reads"
        - source: "AGENTS.md.template"
          pattern: "read doc/ as that root"
          literal: true
          description: "the codex template tells agents how to read doc/ under another root"
        - source: "web/src/components/settings-lanes.tsx"
          pattern: "settings-note"
          literal: true
          description: "the desktop settings table renders the note"
        - source: "web/src/components/settings-cards.tsx"
          pattern: "settings-note"
          literal: true
          description: "the phone settings cards render the note"
      contracts:
        - id: address-uses-server-docs-root
          file: web/src/plan/files/docs-root.contract.test.ts
          scenario: "sets serverInfoAtom in the shared store to the server-info fixture with docs_root \"docs\", then repoRel(\"plans/x.md\") and docRel(\"docs/plans/x.md\")"
          rejects: "address helpers that still prefix and strip a literal doc/"
        - id: links-stay-inside-docs-root
          file: web/src/plan/files/docs-root.contract.test.ts
          scenario: "with docs_root \"docs\", resolveLink(\"docs/plans/x.md\", \"../product/a.md\") and resolveLink(\"docs/plans/x.md\", \"../../src/main.rs\")"
          rejects: "a boundary check left at segments[0] !== \"doc\", which marks every link inside docs/ as outside"
        - id: settings-shows-docs-root-note
          file: web/src/components/settings-note.contract.test.tsx
          scenario: "renders SettingsDialog via renderAt(\"?settings=1\", fakeClient(...)) from @/test/settings-kit for a snapshot whose docs.root entry (entry({ name: \"docs.root\", note: \"this project keeps its docs in doc/\" })) carries the note; checks the .settings-note text at the default width and again with matchMedia forced to (max-width: 699px)"
          rejects: "a note field the schema strips or that only one of the two settings layouts renders"
      acceptance:
        - command: "bash scripts/check-hook-syntax.sh"
          timeout_secs: 300
        - command: "bash loom-hooks/tests/run-all.sh"
          timeout_secs: 900
        - command: "LOOM_HOOK_TEST_BSD=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib assets::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_prefixes"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 600
        - command: "cd web && node_modules/.bin/oxlint --deny-warnings"
          timeout_secs: 600
        - command: "cd web && node_modules/.bin/oxfmt --check"
          timeout_secs: 600
        - command: "cd web && node_modules/.bin/vitest run src/plan src/components src/api"
          timeout_secs: 900
        - command: "cd web && node_modules/.bin/tsc -b && node_modules/.bin/vite build && node scripts/bundle-check.mjs && test -z \"$(git status --short --untracked-files=all dist)\""
          timeout_secs: 900

    - id: integration-verify
      name: "Integration Verification"
      summary: "Runs every suite on the merged tree, reviews the resolver and the move command, audits for leftover doc/ literals, and drives loom docs end to end."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-security-audit", "loom-typescript"]
      working_dir: "."
      dependencies: ["docs-root-surfaces"]
      description: |
        Final verification after all stages. Verify FUNCTIONAL INTEGRATION, not just tests
        passing. NEVER Claude Code auto-memory.
        CONTEXT: read the plan's Overview, Decisions and stage sections by line range
        (doc/plans/), loom memory show --all, doc/loom/knowledge/INDEX.md and only the relevant
        sections.
        LOGIC PROBE: before loom check and the reviewers, one logic prober over
        loom/src/fs/docs_root.rs and loom/src/commands/docs/ with the stage 1 INVARIANTS line;
        its ## Probe Report goes into reviewer (1)'s brief.
        BUILD & TEST (zero tolerance, fix ALL warnings and errors): run loom check
        integration-verify once.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: (1) security and data loss in
        the resolver and loom docs move: symlinks, every refusal before any rename, the
        partial-move rollback, the .gitignore, summary and target-guard.refs rewrites, staging
        failure modes, never committing; (2) sweep completeness: rg every remaining production
        doc/ literal in loom/src (excluding test files and inline #[cfg(test)] modules),
        loom-hooks (excluding tests) and web/src (excluding tests and fixtures) with a pattern
        that also finds regex literals (doc\/) and split joins (join("doc")); each must be
        DEFAULT_DOCS_ROOT, a doc comment, static global text listed in the plan's Decisions,
        or a finding; and every production DocsRoot::default() outside loom/src/fs/docs_root.rs
        and the validation-only merge_config callers is a finding; (3) test coverage. Fix every finding with an engineer agent; every
        finding is fixed or disputed, never deferred.
        WEB BUNDLE: a fix that touches web/src means `cd web && bun run build` and a staged
        web/dist before the final review round.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one
        implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL: in a git repo created under $LOOM_SCRATCH_DIR holding a committed
        doc/loom/knowledge/INDEX.md, with LOOM_HOME set to an empty directory under
        $LOOM_SCRATCH_DIR, run the stage's own build there with
        cargo run --manifest-path <worktree>/loom/Cargo.toml -q -- docs show (names doc, source
        tree), then -- docs move docs (succeeds; git diff --cached --name-status shows the
        renames; git rev-list --count HEAD is unchanged), then -- docs show (names docs).
        Never install the binary. Record the transcript in loom memory.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file
        the tree contradicts: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check && node_modules/.bin/vitest run"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b && node_modules/.bin/vite build && node scripts/bundle-check.mjs && test -z \"$(git status --short --untracked-files=all dist)\""
          timeout_secs: 900
        - command: "bash scripts/check-hook-syntax.sh"
          timeout_secs: 300
        - command: "bash loom-hooks/tests/run-all.sh"
          timeout_secs: 900
        - command: "LOOM_HOOK_TEST_BSD=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 900

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records how loom finds the documentation root, how the docs.root setting and loom docs move work, and what this plan learned, in the knowledge base."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code
        auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads
        narrow.
        START with loom memory pending --group; read the plan's Overview and Decisions by line
        range, and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge: memory in place with loom knowledge
        replace-section <file> "<heading>" "<body>", never with loom knowledge update.
        NEW TOPIC: architecture/docs-root (current truth: resolution order, the three tiers and
        when the project tier exists, hook and web delivery, the remap line and the static text
        it covers, loom docs move with its refusals and rewrites), with a blurb and a 2-4 line
        summary plus link in architecture.md. Rewrite sections that state the docs root is
        always doc/ (loom knowledge context --query "doc/ directory hardcoded docs root" finds
        them).
        Update README.md for the docs.root setting and loom docs (relevant section only).
        Then curate mistakes, patterns, decisions and conventions via loom knowledge update.
        TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger
        ones go to loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary and
        link.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic,
        then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome
        promoted|merged|discarded|deferred right after the write that used it; finish with
        loom memory pending --strict and resolve whatever it lists.
        LAST, if this stage removed structural issues, ratchet the baseline:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "test -f doc/loom/knowledge/architecture/docs-root.md"
        - "rg -qF 'architecture/docs-root' doc/loom/knowledge/architecture.md"
        - "rg -qF 'docs.root' README.md"
        - "rg -qF 'loom docs move' README.md"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-04: Claude opus, Codex gpt-6.2-astra; 1 round, review addressed

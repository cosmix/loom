# Brief: knowledge-emitters

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes` (Bug #5: the knowledge write ban). You are a Codex worker (astra, algorithmically hard). This is a permission decision: both settings emitters must stop erasing the knowledge-directory deny. Start after row `web-grammar` returned, together with the sibling row `knowledge-access` (it writes `sandbox/config.rs`, where `grants_knowledge_write` lives, plus `sandbox/mod.rs`, `sandbox/merge_resolver.rs` and `launch/prepare.rs`).

## Rules you must follow (you cannot open CLAUDE.md or any skill)

- Do not run `git` in any form, do not run `loom`, do not touch `.loom/`. Finish inside 1500 seconds.
- Touch only the files under "Files you own". Production files stay under 400 lines, every function under 50 lines. No placeholder, stub or `todo!()`. Every `pub` item gets a `///` doc comment, and no doc comment may hold a broken intra-doc link (docs build with `-D warnings`). Comment only non-obvious constraints. No emoji. Never mention an AI system in code or comments. Never write `doc/loom/knowledge` as a literal in production code: the docs root is configurable (`DocsRoot::knowledge()`, `knowledge_prefix()`).
- Run no test that builds git fixtures. Compile with the commands under "Check commands".

## Files you own (write)

- `loom/src/sandbox/settings.rs`
- `loom/src/sandbox/settings/policy.rs`

## Read-only

Everything else. `loom/src/sandbox/config.rs` and the rest of `loom/src/sandbox/` belong to row `knowledge-access`; frozen contract `loom/tests/knowledge_grant_contracts.rs` (never edit it); `loom/src/fs/docs_root.rs` (`names_knowledge_dir`), `loom/src/sandbox/settings/inheritance.rs` (inherited knowledge denies stay scrubbed), every test file (the pinned tests that now change belong to the `converge` row). Leave every package-cache line (`PACKAGE_MANAGER_CACHE_WRITE_PATHS`, `allow_write_settings`) as it is.

## The defect

`apply_knowledge_write_grant` (`sandbox/config.rs`, rewritten by row `knowledge-access` as `apply_knowledge_access`) strips every knowledge-directory `deny_write` entry and adds `<root>/loom/knowledge/**` to `allow_write` for every stage type and session kind. Both emitters then drop every knowledge deny (`names_knowledge_dir`). The plan-writer skill and a comment say `worktree-file-guard.sh` blocks knowledge writes; it does not. Standard and integration-verify stage signals already forbid `loom knowledge` writes, so the grant has no legitimate user there. A merge resolver does need it: `orchestrator/signals/merge/task.rs` tells it to run `loom knowledge sync --structural-only` and stage `INDEX.md`.

## Shared interface (pinned in both briefs; the two rows compile only together)

```text
// loom/src/sandbox/config.rs, written by row knowledge-access, called by you (row knowledge-emitters)
pub(crate) fn grants_knowledge_write(config: &MergedSandboxConfig) -> bool
```

`MergedSandboxConfig` is the struct at `loom/src/sandbox/config.rs` (line 40 at HEAD). The emitters call it as `super::config::grants_knowledge_write` / `crate::sandbox::config::grants_knowledge_write`. Both rows start together after `web-grammar`; a compile error that names only `grants_knowledge_write` (in the emitters) or only a missing caller of it is expected until both rows return: do not edit the sibling's files to silence it, list it in your report.

## Steps

1. `sandbox/settings.rs::edit_deny_rules` and `sandbox/settings/policy.rs::filesystem_settings` currently drop every knowledge-directory `deny_write` entry as defence in depth. Change both: drop such an entry only when `grants_knowledge_write(config)` is true (the contradiction guard: one merged config never carries the directory in both `allow_write` and `deny_write`); otherwise emit it. `denyWrite` carries the entry exactly as written. `permissions.deny` carries `Edit(<entry>)` for an entry that ends with a glob (`/**`), and `Edit(<entry>/**)` for the bare directory spelling; build it with the existing `super::grant_paths::edit_rule` on the final string. Rewrite both comments (they cite `apply_knowledge_write_grant` and say the knowledge CLI must never be blocked: it is blocked only for sessions that do not hold the grant).
   Acceptance: a hand-built config with the deny and no allow emits it in both lists; one with both an allow and the deny drops the deny from both.
2. Run the check commands.

## Traps

- Reads stay open: add no `deny_read` for the knowledge directory.
- `sandbox/settings.rs` and `policy.rs` stay under 400 lines, every function under 50.
- Do not edit any test. Expected failures until `converge` runs: the tests listed in the plan prose "Planned edits of pinned tests".

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --all-targets
rustfmt --edition 2021 loom/src/sandbox/settings.rs loom/src/sandbox/settings/policy.rs
```

An error that names only `grants_knowledge_write` (not yet written by the sibling) or `loom/tests/knowledge_grant_contracts.rs` is expected until both rows return. Format only your own files; never `cargo fmt --all`.

## Report

Files changed; check results; the existing tests you expect to fail because they pin the old behaviour (file and name); surprises; anything unresolved. Under 250 words.

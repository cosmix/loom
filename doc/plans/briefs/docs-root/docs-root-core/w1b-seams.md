# w1b-seams — cross-territory signature changes for the docs root

Stage `docs-root-core` of `doc/plans/PLAN-docs-root.md`. Read the plan's **Decisions** and the
stage YAML's **PUBLIC SURFACE**, especially its **SEAMS** list, by line range. w1 has landed
`crate::fs::docs_root` (`DocsRoot` with `knowledge_prefix()`, `plans()`, `product()`,
`summaries()`, `prefix()`, `path()`; `docs_root_for(repo_root) -> anyhow::Result<DocsRoot>`).

You run alone, after w1 and before five parallel workers (w2-w6) that share this tree. Each of
them compiles the whole lib test binary, so a signature one of them changed would break the
others mid-wave. You land every SEAMS change with ALL of its call sites, production and test,
in any directory. The later workers never change these signatures; they finish the
root-specific behaviour inside their own territories.

## Files you own

The file defining each item below and every file `rg` finds calling it, in any territory,
plus `loom/src/commands/repair.rs` and `loom/src/commands/repair/sandbox_settings.rs` (item 5,
visibility only). Change nothing else in those files.

## Items

1. **`git::target_guard::knowledge_prefix()` is deleted** (`git/target_guard/record.rs`).
   Each caller uses `DocsRoot::knowledge_prefix()` on a root resolved from the repo root it
   already holds:
   - `handoff/completion/content.rs` (`repo_root`);
   - `orchestrator/core/inbox_drain/commit.rs` (`site.repo_root`);
   - `fs/plan_lifecycle/commit.rs` (`is_own`'s `repo_root`);
   - `git/target_guard/evaluate.rs`;
   - `host_verify/digest.rs`: resolve from `git.work_tree()`; `knowledge_tree_digest_in`
     keeps its signature;
   - `git/target_guard/record.rs` itself: `refs_text` gains a `root: &DocsRoot` parameter,
     and the function that writes the refs file resolves the root from the project root.

   Find every caller with `rg -n 'knowledge_prefix\(\)' loom/src`.
2. **`sandbox::config::KNOWLEDGE_WRITE_GLOB`** becomes
   `pub fn knowledge_write_glob(root: &DocsRoot) -> String` (`"<root>/loom/knowledge/**"`, the
   same shape the const has for `doc`). Re-export it from `sandbox/mod.rs` as the const was.
   Callers: `sandbox/config.rs` (`apply_knowledge_write_grant` and its allow/deny invariant),
   `sandbox/settings.rs`, `sandbox/settings/policy.rs`, `sandbox/settings/inheritance.rs`,
   `fs/permissions/write_rules.rs`, and the rest of `rg -n KNOWLEDGE_WRITE_GLOB loom/src`.
3. **`sandbox::config::merge_config`** gains a trailing `docs_root: &DocsRoot` and passes it to
   `apply_knowledge_write_grant`.
   - `orchestrator/terminal/launch/prepare/host.rs` and `sandbox/merge_resolver.rs`
     (`stage_sandbox`) pass the root resolved from the project root they hold.
   - The validation-only callers pass `&DocsRoot::default()`: `sandbox/config/preflight.rs`,
     `sandbox/config/preflight/unix_sockets.rs` and `plan_check/checks.rs`.
   - Test callers (`sandbox/config/tests.rs`, `sandbox/settings/tests.rs`,
     `stage_cache/session_contract_tests.rs`, `orchestrator/terminal/launch/tests_capsule_contents.rs`,
     `orchestrator/terminal/launch/tests_session_settings.rs`, and the rest of
     `rg -n 'merge_config\(' loom/src`) pass `&DocsRoot::default()`.
4. **A trailing `root: &DocsRoot` parameter**, used by the body wherever it spelled `doc`:
   - `planning::paths::check_relpath_syntax`;
   - `planning::kinds::{plans_dir, product_dir, vision_path, section_path, plan_path,
     classify, feature_dir_name, doc_id}`. `doc_id` strips the root with whole-component
     `strip_prefix(root.path())`, as it strips `doc` today;
   - `planning::slug::{plan_home, plan_state, plan_feature}`;
   - `plan_server::wire::paths::{to_doc_rel, to_repo_rel}`
     (`to_doc_rel<'a>(repo_rel: &'a str, root: &DocsRoot) -> Option<&'a str>`);
   - `plan_session::scope::{kickoff_target, SessionScope::team, SessionScope::address, load}`.

   Functions that already take a repo root (`planning::discover`, `read_doc`,
   `LockedSet::scan`) keep their signatures; w2 resolves inside them.
5. **`commands::repair::sandbox_settings::fix_sandbox_settings(repo_root: &Path) ->
   anyhow::Result<()>`** becomes `pub(crate)`, with `pub(crate) use
   sandbox_settings::fix_sandbox_settings;` in `commands/repair.rs` (the module is private).
   Nothing else in it changes; w4 changes its matcher.

## How to pass the root at a call site

- Test code passes `&DocsRoot::default()` and changes nothing else: no assertion, no fixture.
  The stage declares these edits as expected integrity events.
- Production code passes the real root. Where the enclosing function holds a repo root,
  resolve with `docs_root_for(repo_root)?` once per call and pass it down; where a caller
  already holds a `DocsRoot`, pass that. Add a `&DocsRoot` parameter to a private helper on
  the path when that is the shortest route.
- Where no root is in reach without redesigning a component another worker owns, pass
  `&DocsRoot::default()` and list the site in your report with the owning territory (the
  plan's worker table). The orchestrator routes each one to that worker. Never leave a
  comment marker or a stub.

## Rules

- Behaviour for a checkout whose only tree is `doc/` must not change.
- Never touch this stage's frozen contract files: `loom/src/fs/docs_root/contract_tests.rs`,
  `loom/src/user_config/docs_contract_tests.rs`,
  `loom/src/fs/knowledge/docs_root_contract_tests.rs`,
  `loom/src/orchestrator/terminal/launch/wrapper/docs_root_contract_tests.rs`,
  `loom/src/commands/status/web/config_api/docs_root_contract_tests.rs` and
  `loom/tests/docs_root_cli_contracts.rs`. Older `*contract_tests.rs` files from earlier plans
  (such as `stage_cache/session_contract_tests.rs`) are ordinary test files here and take the
  mechanical edit.
- Integration tests under `loom/tests/` call several SEAMS functions and are call sites
  too: `planning_documents_contracts.rs` and `planning_documents_contracts/{kinds,plans,
  features}.rs`, `follow_ups_contracts.rs` (`planning::kinds::classify`),
  `sandbox_route_contracts.rs`, `daemon_completion_contracts.rs` and `integration/capsule.rs`
  (`merge_config`). Pass `&DocsRoot::default()` and keep every assertion. Re-run
  `rg -n '<fn>\(' loom/tests` per SEAMS function first; `context::rank_source::intent::classify`,
  the dry-run `classify` and `plan_concept_contracts/support.rs::section_path` are other
  functions and stay.
- Files stay under 400 lines and functions under 50; split rather than grow a ledger row.
- Verify:
  - `cargo test --manifest-path loom/Cargo.toml --lib --no-run`;
  - `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`;
  - `cargo test --manifest-path loom/Cargo.toml --lib` filtered to `planning::`,
    `plan_server::wire`, `plan_session::scope`, `sandbox::`, `git::target_guard`, `handoff::`,
    `host_verify::`, `stage_cache::`, `fs::plan_lifecycle` and `orchestrator::core`
    (one run per filter), then `cargo test --manifest-path loom/Cargo.toml --test
    planning_documents_contracts --test follow_ups_contracts --test sandbox_route_contracts
    --test daemon_completion_contracts`. Never the full suite.
- Report:
  - files changed;
  - every production site where you passed `DocsRoot::default()`, with its owner;
  - any `doc/` literal you saw.

  Record surprises with `loom memory note`.

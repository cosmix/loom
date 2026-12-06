# w4-runtime — sandbox, permissions, knowledge commands, context, guards

Stage `docs-root-core` of `doc/plans/PLAN-docs-root.md`. Read the plan's **Decisions** and the
stage YAML's **PUBLIC SURFACE** (including **SEAMS**) first, by line range. w1 has landed
`crate::fs::docs_root` (`DocsRoot`, `docs_root_for(repo_root)`, `names_knowledge_dir(path)`,
`DocsRoot::knowledge_prefix()`). w1b has landed `sandbox::knowledge_write_glob(root)`,
`merge_config(..., docs_root)`, the deletion of `target_guard::knowledge_prefix()` with all its
callers, and `pub(crate) commands::repair::fix_sandbox_settings`. Never change a SEAMS
signature; never re-derive the root.

## Files you own (write nothing else)

`loom/src/sandbox/**`, `loom/src/fs/permissions/write_rules.rs`, `loom/src/commands/repair/**`,
`loom/src/context/config.rs`, `loom/src/context/config/**`, `loom/src/context/refresh/**`,
`loom/src/context/retrieve/**`, `loom/src/fs/knowledge/catalog/**`,
`loom/src/verify/completion/knowledge.rs`, `loom/src/git/target_guard/**`,
`loom/src/hooks/guard/**`, `loom/src/commands/hook/**`, `loom/src/commands/usage/**`,
`loom/src/host_verify/**`, `loom/src/commands/knowledge/bootstrap/mod.rs`,
`loom/src/commands/knowledge/bootstrap/clusters.rs`,
`loom/src/commands/knowledge/bootstrap/prompt.rs`,
`loom/src/commands/knowledge/bootstrap/tests.rs`,
`loom/src/commands/knowledge/bootstrap/tests_clusters.rs` (call-site arguments only in the
two test files).

## Task

Replace every production spelling of the docs root in your territory with the resolved root.
Re-run the locate sweep first:
`rg -n '"doc[/"]|doc/(plans|loom|product)|join\("doc"\)|"doc"' <your dirs>`, skipping test
files, inline `#[cfg(test)]` modules and doc comments. Known sites (a starting point):

- **Sandbox.** Whatever still spells the root after w1b:
  `sandbox/config/preflight/local_settings.rs` (`Read(//repo_root/<docs>/plans/**)`), and
  any place that builds a knowledge rule. The stage settings are built for a stage
  worktree; resolve from the root the builder already holds.
- **Repair.** `commands/repair/sandbox_settings.rs::is_knowledge_dir_deny_entry` matches only
  `Edit(doc/loom/knowledge` and `Write(doc/loom/knowledge`. Make it root-agnostic: strip the
  `Edit(` or `Write(` prefix and test the rest with `names_knowledge_dir`, so it also strips
  rules naming an old root after `loom docs move`. Keep `fix_sandbox_settings(repo_root)`'s
  signature; w6 calls it after a move. Add a test that a `Write(doc/loom/knowledge/**)` rule
  is stripped in a `docs` repo.
- **Retrieval config.** `context/config.rs`: `RetrievalConfig::default()` keeps
  `prose_roots = ["doc"]`. `RetrievalConfig::load` (it has four early returns) sets
  `prose_roots` to `[<resolved root>]` of the project root it reads from, only when the file
  leaves `prose_roots` unset. Keep the `values::prose_roots` validation. Update the doc
  comment.
- **Project root derivation.** `fs/knowledge/catalog/prose.rs::project_root_of` requires
  `doc.file_name()? == "doc"` and `context/refresh/semantic.rs::derive_project_root` does the
  same. Both must check the tail `<x>/loom/knowledge` without requiring `x == "doc"`.
- **Read-discipline guard** (`hooks/guard/discipline/read_discipline/paths.rs`: `is_index`,
  `is_tier1`, `control_input`). It runs on every Bash call and must not read config or the
  filesystem for the root. Knowledge paths use `names_knowledge_dir` (root-agnostic). The
  plans exemption uses `<root>/plans/`, where `root` is `ctx.var("LOOM_DOCS_ROOT")` when it
  parses with `DocsRoot::parse`, else `doc`. Thread `ctx` into `is_index` and `is_tier1` if
  they need it. Add tests for `docs/loom/knowledge/INDEX.md` and, with
  `LOOM_DOCS_ROOT=docs`, `docs/plans/x.md`.
- **Usage attribution.** `commands/usage/sections/attribution/classify.rs::is_plan_or_signal`
  and `commands/usage/sections/reads.rs`: match `<one component>/plans/` and the knowledge
  shape without requiring `doc`.
- **Bootstrap.** `commands/knowledge/bootstrap/clusters.rs` `KNOWLEDGE_PREFIX` (a const used
  in `clusters.rs`, `prompt.rs` and `mod.rs`) becomes the resolved root's
  `knowledge_prefix()`: `render_brief`, `claude_args` and the cluster filter take a
  `&DocsRoot` (or the prefix string), resolved once in `mod.rs` from the project root. Test
  callers in `bootstrap/tests.rs` and `tests_clusters.rs` pass `&DocsRoot::default()` only.
  `commands/knowledge/bootstrap/prompt.rs` brief text names the resolved root.
- `verify/completion/knowledge.rs`, `commands/hook/worker_brief.rs`, and whatever is left in
  `git/target_guard/` after w1b.
- Not sites: `commands/hook/user_prompt_attachments.rs` (the `doc/` mention is a comment),
  `context/retrieve/request.rs` (test-only), `host_verify/digest.rs` (w1b handled its only
  use).

## Rules

- Behaviour for a checkout whose only tree is `doc/` must not change. Never edit an existing
  test's assertions.
- Add focused unit tests for:
  - the knowledge write grant under a `docs` root;
  - the read-discipline exemption for `docs/loom/knowledge/INDEX.md`;
  - the repair stripping `doc/loom/knowledge` rules in a `docs` repo;
  - `RetrievalConfig::load` defaulting `prose_roots` to `docs` in a `docs` repo and keeping
    an explicit value.
- Run `cargo test --manifest-path loom/Cargo.toml --lib sandbox::`, `--lib context::`,
  `--lib hooks::`, `--lib commands::repair`, `--lib commands::hook`, `--lib commands::usage`,
  `--lib commands::knowledge`, `--lib git::target_guard`, `--lib verify::`,
  `--lib fs::knowledge`. Never the full suite.
- Files stay under 400 lines and functions under 50; split rather than grow a ledger row.
- Report:
  - files changed;
  - sites left as `doc` and why;
  - literals found outside your territory.

  Record surprises with `loom memory note`.

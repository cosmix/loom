# Brief: web-grammar

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes`. You are a Codex worker (astra, algorithmically hard). This row runs first and alone; it lays the seam the other rows build on. It decides which `web_tools` entries a plan may carry and which hosts a capsule may open, so the grammar and the coverage rule below are security decisions: implement them exactly.

## Rules you must follow (you cannot open CLAUDE.md or any skill)

- Do not run `git` in any form, do not run `loom`, do not touch `.loom/`. Finish inside 1500 seconds.
- Touch only the files under "Files you own". Production files stay under 400 lines, every function under 50 lines. No placeholder, stub or `todo!()`. Every `pub` item gets a `///` doc comment, and no doc comment may hold a broken intra-doc link (docs build with `-D warnings`). Comment only non-obvious constraints. No emoji. Never mention an AI system in code or comments.
- Run no test that builds git fixtures. Compile with the commands under "Check commands".

## Files you own (write)

- `loom/src/models/stage/sandbox_config.rs`
- `loom/src/models/stage/web_tools.rs` (new)
- `loom/src/models/stage/mod.rs` (one line: `mod web_tools;` beside the other `mod` lines, alphabetical)
- `loom/src/sandbox/settings/tests.rs` (only the three `NetworkConfig { .. }` struct literals, see step 1)

## Read-only

Everything else, including the frozen contract files `loom/src/orchestrator/terminal/launch/outer_wall_contract_tests.rs` and `loom/src/plan/schema/validation/sandbox_rules/web_tools_contract_tests.rs` (they name `NetworkConfig::web_tools`; do not edit them) and `loom/tests/knowledge_grant_contracts.rs` (it names symbols a sibling row writes; an error naming only that file is expected).

## Interfaces pinned (sibling rows call these; spell them exactly)

On `NetworkConfig`, in `web_tools.rs`, as `impl NetworkConfig` (inherent, `pub`):

```text
pub fn web_search_enabled(&self) -> bool
pub fn web_fetch_hosts(&self) -> Vec<&str>
pub fn web_tool_errors(&self) -> Vec<String>
```

`NetworkConfig` gains the field `pub web_tools: Vec<String>` with `#[serde(default)]`.

## Steps

1. Field and literals first (so the lib test binary compiles again as soon as possible). In `sandbox_config.rs` add to `NetworkConfig`, after `allow_all_unix_sockets`, a documented `#[serde(default)] pub web_tools: Vec<String>`: opt-in entries for the tools that run in Claude Code's own process outside the Bash sandbox; each entry is `WebSearch` or `WebFetch(domain:<host>)`; both are denied by default. In `loom/src/sandbox/settings/tests.rs` the three literals `network: NetworkConfig { allowed_domains: .., additional_domains: .., allow_local_binding: .., allow_unix_sockets: .., allow_all_unix_sockets: .. }` (near lines 238, 402 and 622) each gain `web_tools: vec![],`. Other literal sites already end in `..Default::default()` or `..NetworkConfig::default()`. Acceptance: `cargo test --manifest-path loom/Cargo.toml --lib --no-run` compiles.
2. `web_tools.rs`: the three methods and their private helpers. Entry grammar, exact and case-sensitive, with no surrounding whitespace:
   - `WebSearch`.
   - `WebFetch(domain:<host>)` where `<host>` is at most 253 bytes; an optional single leading `*.`; then one or more labels joined by `.`; each label 1 to 63 bytes of `a-z0-9-`, not starting and not ending with `-`. Rejected: uppercase, a port, a scheme, a trailing dot, whitespace, an empty label, a bare `*`, `*.` alone, `*` anywhere but the single leading `*.`.
   - Coverage. Build the domain list from `allowed_domains` followed by `additional_domains`, each trimmed and lower-cased. A host `h` is covered when some domain `d` satisfies one of: `d == h`; `d == "*"`; `d` starts with `*.` and `base(h)` ends with `.` followed by `d` without its `*.`, where `base(h)` is `h` without its own leading `*.`. So `docs.rs` is covered by `*.rs` and by `docs.rs`; `rs` is not covered by `*.rs`; `*.docs.rs` is covered by `*.rs` and by `*.docs.rs` but not by `docs.rs`; `evil.example` is not covered by `docs.rs`.
   - `web_search_enabled`: true when some entry equals `WebSearch`.
   - `web_fetch_hosts`: the host of every entry that is valid under the grammar and covered, in list order, without duplicates.
   - `web_tool_errors`: one message per entry that is malformed or uncovered, in list order. Malformed: `web_tools entry '<entry>' is not valid; use WebSearch or WebFetch(domain:<host>) with a lower-case DNS name or *.<name>`. Uncovered (valid spelling, host not covered): `web_tools entry '<entry>' names a host outside sandbox.network.allowed_domains and additional_domains; Claude Code adds a WebFetch domain rule to the sandbox's allowed hosts, so it must not widen them`.
   Acceptance: compiles; the three methods are the only new `pub` items.
3. `sandbox_config.rs` comments and dead read defaults:
   - The comment in `default_deny_write` that cites `apply_knowledge_write_grant` and says `worktree-file-guard.sh` enforces the knowledge doctrine is false. Replace it: the knowledge directory is not in the static default; `sandbox::config::apply_knowledge_access` decides per session kind (a write grant for knowledge and knowledge-distill stage sessions and merge sessions, a directory deny for every other session); no file guard enforces this, the OS sandbox, the `Edit` deny and the completion check (`verify/completion/knowledge_scope.rs`) do. Keep the `vec!["../../**".to_string()]` value.
   - `default_deny_read` drops the `../../**` and `../.worktrees/**` entries and the `../.loom/work/` prefix (keep `.loom/work/`). Update its comment: `sandbox::settings::policy::deny_read_patterns` drops every entry containing `../`, so such defaults denied nothing; sibling worktrees are not covered by a read default. Update the `deny_read` field doc comment if it lists the dropped entries.
   Acceptance: `rg -n '\.\./' loom/src/models/stage/sandbox_config.rs` shows no `../` string left in `default_deny_read`.

## Patterns

- `loom/src/fs/docs_root.rs` `names_knowledge_dir`: a small pure matcher over `&str` with early returns. Do not copy its root-agnostic looseness: the host grammar here is strict and exact.
- Keep every helper a pure function over `&str`; no regex crate, no allocation beyond the returned values.

## Traps

- `NetworkConfig` derives `Serialize` and `Deserialize` with `deny_unknown_fields`; the new field name is exactly `web_tools`.
- A stage-level `network` section replaces the plan's whole; coverage always reads the lists of the same struct.
- Do not edit `default_deny_write` values or any package-cache line.
- Do not add the field anywhere but `NetworkConfig`.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib --no-run
rustfmt --edition 2021 loom/src/models/stage/sandbox_config.rs loom/src/models/stage/web_tools.rs loom/src/models/stage/mod.rs loom/src/sandbox/settings/tests.rs
```

Format only your own files; never `cargo fmt --all`.

## Report

Files changed; check results; any difference between this brief and what the tree showed; anything unresolved. Under 200 words.

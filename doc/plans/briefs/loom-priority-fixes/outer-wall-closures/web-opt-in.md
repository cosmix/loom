# Brief: web-opt-in

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes`. You are a Codex worker (astra, algorithmically hard). This is a trust decision over generated session settings: what a session's capsule lets it do outside the Bash sandbox. Start only after row `web-grammar` returned: its three `NetworkConfig` methods are in the tree.

## Rules you must follow (you cannot open CLAUDE.md or any skill)

- Do not run `git` in any form, do not run `loom`, do not touch `.loom/`. Finish inside 1500 seconds.
- Touch only the files under "Files you own". Production files stay under 400 lines, every function under 50 lines. No placeholder, stub or `todo!()`. Every `pub` item gets a `///` doc comment, and no doc comment may hold a broken intra-doc link (docs build with `-D warnings`). Comment only non-obvious constraints. No emoji. Never mention an AI system in code or comments.
- Run no test that builds git fixtures. Compile with the commands under "Check commands".

## Files you own (write)

- `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`
- `loom/src/orchestrator/terminal/launch/session_settings/contents/web_tools.rs` (new; add `mod web_tools;` in `contents.rs`)
- `loom/src/plan/schema/validation/sandbox_rules.rs`

## Read-only

Everything else. Frozen contracts (do not edit): `loom/src/orchestrator/terminal/launch/outer_wall_contract_tests.rs` and `loom/src/plan/schema/validation/sandbox_rules/web_tools_contract_tests.rs`; their `mod` lines in parent modules are scaffold a contract session added: keep them (in `sandbox_rules.rs` keep the existing `#[cfg(test)] mod web_tools_contract_tests;` line if present, and add none of your own for it). Do not change `loom/src/plan_session/sandbox/**` (planner sessions), `loom/src/models/stage/**` (`web-grammar` owns it) or any `loom/src/sandbox/**` file (`knowledge-access` and `knowledge-emitters` own them).

## Interfaces you call (from `web-grammar`)

`NetworkConfig::web_search_enabled(&self) -> bool`, `NetworkConfig::web_fetch_hosts(&self) -> Vec<&str>` (valid and covered hosts only), `NetworkConfig::web_tool_errors(&self) -> Vec<String>`. `MergedSandboxConfig.network` is a `NetworkConfig`.

## Why the design is what it is (Claude Code permissions documentation)

Rules are evaluated deny, then ask, then allow; an allow cannot carve an exception out of a deny. A bare `WebFetch` deny removes the tool. A `WebFetch(domain:<host>)` rule in settings also adds the host to the sandbox's allowed domain list. So the bare `WebFetch` deny must be absent when any host is opted in, and the host must lie inside the plan's own network grant (that is what `web-grammar`'s coverage rule checks).

## Steps

1. Bypass. In `contents.rs::capsule_settings`, after `build_settings`, set `settings["permissions"]["disableBypassPermissionsMode"] = "disable"` for every kind (create the `permissions` object if absent; the existing helper `entry` makes a missing object). Do not touch `sandbox/settings.rs::generate_settings_json`. Acceptance: compiles.
2. Web denies. Add `pub(crate) const SESSION_WEB_DENIES: [&str; 2] = ["WebFetch", "WebSearch"];` beside `SESSION_TOOL_DENIES`, with a doc comment. Do NOT add either tool to `SESSION_TOOL_DENIES`: `plan_session/sandbox/permissions.rs` `tool_denies` chains it into every planner session, `assert.rs` requires each entry in the planner deny list, and Authoring and Pressure sessions ask `WebFetch` and allow `WebSearch` (a deny outranks both). Rewrite the doc comment of `SESSION_TOOL_DENIES`: it currently says `WebFetch` and `WebSearch` stay allowed; say instead that the web tools are denied separately by `SESSION_WEB_DENIES` unless the plan opts in, and that `SendMessage` and `ListAgents` stay allowed (the launch wrapper exports `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` for every kind). Acceptance: compiles.
3. New `contents/web_tools.rs`: `pub(super) struct WebOptIns { pub fetch_rules: Vec<String>, pub search: bool }` and `pub(super) fn web_opt_ins(network: &NetworkConfig) -> WebOptIns`: `search` from `web_search_enabled()`; `fetch_rules` is `format!("WebFetch(domain:{host})")` for each host of `web_fetch_hosts()`. Doc comments state: the bare `WebFetch` deny is absent when `fetch_rules` is non-empty because a deny would shadow the allow; the residual is that an unlisted `WebFetch` host then has no allow rule and falls to the stage's permission mode (no hook guards `WebFetch`); an entry that is malformed or uncovered yields nothing here, `web_tool_errors` reports it at plan validation.
4. In `capsule_deny_rules(inputs)` call `web_opt_ins(&inputs.sandbox.network)` and append `WebSearch` unless `search`, `WebFetch` unless `fetch_rules` is non-empty (use `SESSION_WEB_DENIES` entries, not new literals). In `capsule_settings` extend `/permissions/allow` with `fetch_rules` and, when `search`, with `WebSearch`, using the existing `extend_strings`. `contents.rs` is 335 lines: keep new logic in `web_tools.rs`; if `capsule_settings` would pass 50 lines, move the allow step into a helper. Acceptance: compiles; `rg -n SESSION_WEB_DENIES loom/src` shows the definition and the use in `capsule_deny_rules` only.
5. Validation in `sandbox_rules.rs`: in `validate_network_config` push one `ValidationError { message, stage_id }` for each message of `network.web_tool_errors()` (it serves plan level with `stage_id: None` and stage level with the stage id, each section against its own lists).
6. Read-deny error in `sandbox_rules.rs::validate_filesystem_config`: a `deny_read` entry containing `../` is an error: ``deny_read entry `<entry>` contains ../; session settings drop such entries (sandbox/settings/policy.rs deny_read_patterns), so it would deny nothing``. (`deny_write` entries are not changed.)
7. Warning scope in `sandbox_rules.rs` (`warn_ignored_knowledge_denies`, `warn_knowledge_deny_write`): an authored knowledge `deny_write` entry is ignored only for sessions that hold the grant. Stage level: warn only when that stage's `stage_type` is `Knowledge` or `KnowledgeDistill`. Plan level: warn only when the plan has at least one such stage (look at `metadata.loom.stages`). New message, keeping the prefix `Warning:` and the substrings `is ignored` and the entry text (tests pin them): `Warning: <scope> deny_write entry '<entry>' is ignored for knowledge and knowledge-distill stages and for merge sessions: they write <dir>/** through loom knowledge. Every other session is already denied that directory, so the entry only matters there as a duplicate.` Rewrite the doc comments of both functions (they claim the grant is unconditional through `apply_knowledge_write_grant`; that function becomes `apply_knowledge_access`, owned by another row). `sandbox_rules.rs` is 243 lines; keep it under 400 and each function under 50.

## Patterns

- `contents.rs` `capsule_deny_rules` and the `WORKFLOW_TOOL` licence: a condition computed from `CapsuleInputs`. Do not copy the licence source.
- `sandbox_rules.rs` `warn_knowledge_deny_write` for the warning shape.

## Traps

- Other stages of the plan may also edit `contents.rs`: keep your edits inside the functions named above.
- An operator-approved `WebFetch` rule in `inputs.approved` is shadowed by the default deny unless the plan opts in; do not special-case it.
- Pinned tests that now change belong to the `converge` row (`tests_capsule_routes.rs`, `tests_capsule.rs`, `validation_tests.rs`, `docs_root_tests.rs`); do not touch them and do not weaken production code to keep them green.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --all-targets
rustfmt --edition 2021 loom/src/orchestrator/terminal/launch/session_settings/contents.rs loom/src/orchestrator/terminal/launch/session_settings/contents/web_tools.rs loom/src/plan/schema/validation/sandbox_rules.rs
```

An error from `--all-targets` that names only `loom/tests/knowledge_grant_contracts.rs` is expected until rows `knowledge-access` and `knowledge-emitters` land; ignore it. Format only your own files; never `cargo fmt --all`.

## Report

Files changed; check results; the tests you expect to fail because they pin the old behaviour (file and name); surprises; anything unresolved. Under 250 words.

# confinement / C2: one permission-rule builder and one hook-entry builder for the settings emitters

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal
Four emitters write permission rules by interpolating an absolute path into `Tool(/<path>/**)`: the stage settings (`src/sandbox/settings.rs`), the capsule settings (`src/orchestrator/terminal/launch/session_settings/contents.rs`), the worktree settings (`src/git/worktree/settings.rs::add_state_root_grants`) and the planning settings (`src/plan_session/sandbox/permissions.rs`). Only the last refuses a path holding rule syntax, so a parenthesis in a checkout path closes the rule early in the first three. After this change one function builds the rule and refuses such a path, and one pair of functions builds a hook entry. A checkout or state root holding one of `* ? [ ] { } ( ) \ !` then stops stage work with an error naming the path and the characters: worktree setup fails at `.claude/settings.json`, and a session spawn fails at its capsule settings, as the planning session already refuses such a project root. The local settings preflight (`local_settings.rs`) must strip exactly the rules the capsule emits, so it builds its rule the same way.

## Files owned
- Create `src/sandbox/settings/emit.rs`.
- Edit `src/sandbox/settings.rs`: add `pub(crate) mod emit;` next to `pub(crate) mod policy;`. The contract scaffold has already added `#[cfg(test)] mod emit_contract_tests;`; keep that line, and add it only if it is absent.
- Edit `src/sandbox/config/preflight/local_settings.rs`, `src/plan_session/sandbox/permissions.rs`, `src/plan_session/sandbox/mod.rs`, `src/orchestrator/terminal/launch/session_settings/contents.rs`, `src/git/worktree/settings.rs`.
- Edit `src/orchestrator/terminal/launch/tests_capsule_checkout.rs` (one new test, step 10).
- Edit tests under `src/sandbox/**` and `src/plan_session/sandbox/**` only where a changed signature forces it.

## Read only
`src/sandbox/settings/emit_contract_tests.rs` (frozen; it exists before you start; do not edit it). `src/sandbox/grant_paths.rs::edit_rule` and `src/sandbox/control_surfaces/session_denies.rs::edit_rule` stay unchanged: they convert plan-authored globs and `~/` forms, which keep their wildcards. `src/plan_session/sandbox/assert.rs` stays independent of the emitters. Earlier stages changed these files: the `.work` spellings are gone from the rule lists (an `allow_rules` entry that still names `.work` is a defect to report, not to fix), and line numbers below are today's; find items by name.

## Start from
`plan_session/sandbox/permissions.rs`: `RULE_SYNTAX`, `path_rule`, `rule_syntax_chars`, `hooks`, `locked_denies`, `rule_safe_entries`. `sandbox/settings.rs`: `add_resolved_state_root_rules`. `contents.rs`: `capsule_settings`, `add_scratch_grant`, `push_rule`. `local_settings.rs`: `plan_read_rules`. `git/worktree/settings.rs`: `create_worktree_settings`, `add_state_root_grants`.

## Steps
1. `emit.rs`, all `pub(crate)`:
   - `abs_rule(tool: &str, abs: &Path, suffix: &str) -> Result<String>` takes `abs.to_str()` (an error `<path> is not valid UTF-8` otherwise, as `contents.rs::utf8` words it; the capsule and stage emitters fail on such a path today) and returns `format!("{tool}(/{text}{suffix})")` (the `//` comes from `abs`'s own root, as `path_rule` does today). It fails when `rule_syntax_chars(text)` is non-empty, with the message `<path> holds permission-rule syntax characters <chars:?>` (the wording `plan_session/sandbox/mod.rs::check_paths` uses after its own prefix). The suffix is not checked: it is the caller's literal (`/**`, `/REVIEW-*.md`, empty).
   - `rule_syntax_chars(text: &str) -> String` and its `RULE_SYNTAX` array, moved verbatim from `permissions.rs` (the characters `* ? [ ] { } ( ) \ !`).
   - `command_hook(command: &str, timeout_secs: Option<u64>) -> Value`: `{"type": "command", "command": command}` plus `"timeout"` when given.
   - `hook_entry(matcher: Option<&str>, hook: Value) -> Value`: `{"hooks": [hook]}` plus `"matcher"` when given.
2. `permissions.rs`: delete `path_rule`, `RULE_SYNTAX` and `rule_syntax_chars`; import them from `crate::sandbox::settings::emit`. Replace every `path_rule(tool, &p, s)` with `abs_rule(tool, &p, s)?`. `runtime_rules` and `summary` become `Result`, and their callers propagate it. Keep the filters that skip a relative entry holding rule syntax (`rule_safe_entries`, the `.filter(|rel| rule_syntax_chars(..).is_empty())` lines in `locked_denies`): they skip, they do not fail.
3. In `locked_denies` the deliberate wildcard moves to the suffix: `path_rule("Edit", &plans.join("REVIEW-*.md"), "")` becomes `abs_rule("Edit", &plans, "/REVIEW-*.md")?`. Passing the joined path would be refused by the new check.
4. `permissions.rs::hooks`: build each hook with `command_hook(&hook_command(bin, spec.event, dir), spec.timeout_secs)` and each entry with `hook_entry(spec.matcher, hook)`. The output JSON must not change.
5. `plan_session/sandbox/mod.rs::check_paths`: call `emit::rule_syntax_chars` (it keeps its own error, which names the input: project root, runtime directory, session directory). `pressure` in `permissions.rs` likewise uses the shared function.
6. `sandbox/settings.rs::add_resolved_state_root_rules(settings, state_root: &str)` returns `Result<()>`: `Read(/{state_root}/config.toml)` is `abs_rule("Read", Path::new(state_root), "/config.toml")?` and each `Read(/{state_root}/{dir}/**)` is `abs_rule("Read", Path::new(state_root), &format!("/{dir}/**"))?`. `build_settings_for_backend` propagates with `?`. Leave `token_deny_paths(state_root)` and the relative `Read(.loom/work/...)` rules in `allow_rules` alone: they are not absolute.
7. `contents.rs`: `plans_read` becomes `abs_rule("Read", &plans, "/**")?` (the `utf8(&plans)?` call goes with it; `abs_rule` takes the `&Path`); in `add_scratch_grant` the `Edit(/{dir}/**)` string becomes `abs_rule("Edit", scratch_dir, "/**")?` (keep the `allowWrite` entry as the plain string). `push_rule` builds its entry with `command_hook(&escape(..), None)` and `hook_entry(Some(matcher), hook)`.
8. `local_settings.rs::plan_read_rules(repo_root)`: build each rule with `abs_rule("Read", &root.join("doc").join("plans"), "/**")` and drop the entry on `Err` (`filter_map(.. .ok())`): a path the capsule refused emitted no rule, so there is nothing to strip.
9. `git/worktree/settings.rs::add_state_root_grants(settings, worktree_path)` returns `Result<()>`: it builds its three rules as `abs_rule("Read", &resolved, suffix)` for the suffixes `/signals/**`, `/config.toml` and `/handoffs/**`, in that order, collected into a `Result<Vec<String>>` with `?` (drop the `resolved_str` binding). `create_worktree_settings` calls it with `?`; `setup_claude_directory` already propagates that error. The file is 400 lines today and must stay at 400 or fewer: the collected iterator replaces the five-line `vec![format!(..)]` block. Its tests in `git/worktree/tests_settings.rs` call `create_worktree_settings(..).unwrap()` and need no edit.
10. In `src/orchestrator/terminal/launch/tests_capsule_checkout.rs` add `a_checkout_path_holding_rule_syntax_refuses_the_capsule`: call `capsule_settings` (import it and `CapsuleInputs` from `super::contents`) with the field values `tests_contents::try_build` uses for a stage session rooted in a worktree, `sandbox(false)` and `denies(true, false)` from `super::tests_contents`, except `repo_root: Path::new("/repo (copy)")`. Assert the result is `Err` and its message contains `/repo (copy)` and `holds permission-rule syntax characters`.
11. `generate_settings_json` (in `sandbox/settings.rs`) stays. It has no production caller (`build_settings_for_backend` is the live entry), but the integration tests `tests/daemon_completion_contracts.rs`, `tests/integration/capsule.rs` and `tests/sandbox_route_contracts.rs`, `src/stage_cache/session_contract_tests.rs` and about 25 unit tests under `src/sandbox/settings/` call it, and the first four are outside this stage's files. Do not delete it; report it.

## Traps
- Output text for every path without rule syntax is byte-identical to today's; the tests in `plan_session::sandbox::`, `sandbox::` and the capsule tests pin it. Do not change an assertion.
- The stage settings sandbox switches differ from the planning ones (conditional on config versus a closed literal). Do not unify them, and leave `worktree.bgIsolation` literals where they are.
- `history_dir_denial` in `contents.rs` builds a `denyRead` path entry, not a rule; leave it. Its `terminal-history` spelling (`/abs` against `//abs`) differs on purpose.
- Do not catch an `abs_rule` error to fall back to an unchecked rule; the capsule and stage settings fail closed.
- Keep `contents.rs`, `permissions.rs` and `sandbox/settings.rs` under 400 lines (361, 355 and 359 today), and `git/worktree/settings.rs` at 400 or fewer.
- C1 runs in the same wave and its new modules carry `dead_code` warnings until wave 3; read the clippy output for your files only, and treat a `dead_code` warning under `src/os_confine/` as C1's. A build error in a file under `src/os_confine/` means C1 is mid-edit: build again later and never edit that file.

## Done when
- `rg 'format!\("(Read|Edit)\(/' src/sandbox/settings.rs src/orchestrator/terminal/launch/session_settings/contents.rs src/sandbox/config/preflight/local_settings.rs src/plan_session/sandbox/permissions.rs src/git/worktree/settings.rs` prints nothing; `rg 'fn path_rule|RULE_SYNTAX' src` finds only `emit.rs`.
- Contract `rule-path-with-rule-syntax-is-refused` passes: `abs_rule("Edit", path, "/**")` is `Ok` for a plain path, equal to `format!("Edit(/{}/**)", path.display())`, and `Err` for paths holding `(`, `)`, `*`, `\`, `!`, `[` or `{`.
- `a_checkout_path_holding_rule_syntax_refuses_the_capsule` passes.

## Proof
```bash
cd loom
cargo build --all-targets
cargo test --lib sandbox::
cargo test --lib plan_session::sandbox::
cargo test --lib orchestrator::terminal::launch::session_settings
cargo test --lib git::worktree::settings
cargo clippy --all-targets
```

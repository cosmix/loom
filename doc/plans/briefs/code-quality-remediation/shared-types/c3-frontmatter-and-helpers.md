# shared-types / C3: typed frontmatter error, the completion scanner, tail clamping

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`, no test that needs a git fixture, tmux, network or a confined child (the completion tests use a temp directory and are fine). Keep production files under 360 lines and functions under 45.

## Goal

Callers tell "no opening line" from "never closed" by type, not by comparing message text. The stage-id completion scanner reads frontmatter through the shared splitter, so a byte-order mark, an indented key, an unterminated block or a body `---` give the right answer. Four hand-written tail clamps at a character boundary become one function.

## Files owned

- `loom/src/parser/frontmatter.rs`
- `loom/src/completions/dynamic/stages.rs` and `loom/src/completions/dynamic/tests/tests_stage.rs`
- `loom/src/planning/summary/format.rs`, `loom/src/planning/guidance/plugin.rs`
- `loom/src/utils/text.rs` (the clamp lives here; `utils.rs` itself is not in your glob and needs no edit)
- `loom/src/orchestrator/spawner.rs`, `loom/src/host_verify/spawn.rs`, `loom/src/git/signing.rs`, `loom/src/verify/criteria/cache_contract.rs`
- Lines only, in a file no row owns and no other brief lists: `loom/src/daemon/server/launch.rs` (one import line and one call). Repeat this in your report.
- No edit in `loom/src/commands/status/ui/tui/ledger/**` or the rest of `loom/src/utils/**`: see Traps.

## Read only

`loom/src/parser/frontmatter_error_contract_tests.rs` (contract `unclosed-frontmatter-is-a-typed-error`, test `parser::frontmatter_error_contract_tests::unclosed_frontmatter_is_a_typed_error`; a new file the contract writer creates, with its `#[cfg(test)] mod frontmatter_error_contract_tests;` line in `parser/mod.rs`; frozen). `loom/src/parser/frontmatter_contract_tests.rs` and `frontmatter_bom_contract_tests.rs` belong to an earlier plan: do not edit them.

## Start from

`parser::frontmatter::split_frontmatter_raw`; `completions::dynamic::stages::status_matches`; `planning::summary::format::front_matter_and_offset`; `planning::guidance::plugin::rewrite_agent`; `orchestrator::spawner::clamp_from_front`; `host_verify::spawn::with_log_tail`; `git::signing::stderr_tail`; `verify::criteria::cache_contract::diagnostic_tail`.

## Steps

1. Do this step first: the frozen contract file `frontmatter_error_contract_tests.rs` names `FrontmatterError`, so the lib test target compiles only after it exists. `parser/frontmatter.rs` is 373 lines today and may reach 395 with this change; do not move its inline tests. Add `pub enum FrontmatterError { NoOpening, Unclosed }` deriving `Debug, Clone, Copy, PartialEq, Eq`, with `Display` and `std::error::Error`. The messages are the two current texts, byte for byte: `NoOpening` is `No frontmatter delimiter found at start of content`, `Unclosed` is `Frontmatter not properly closed with ---`. `split_frontmatter_raw` keeps `anyhow::Result<(&str, &str)>` and returns `Err(FrontmatterError::NoOpening.into())` for a missing opening line and `Err(FrontmatterError::Unclosed.into())` at both places it bails today (a lone `---` with no newline, and no closing line). Delete the `bail!` uses this leaves unused. Existing tests that match the text with `contains` must pass unchanged.
2. `planning/summary/format.rs::front_matter_and_offset` and `planning/guidance/plugin.rs::rewrite_agent`: replace the `match error.to_string().as_str()` with `matches!(error.downcast_ref::<FrontmatterError>(), Some(FrontmatterError::NoOpening))`. The user-facing strings stay the same.
3. `completions/dynamic/stages.rs::status_matches`: replace the line scanner with `matches!(extract_frontmatter_field(&content, "status"), Ok(Some(status)) if allowed_statuses.contains(&status.as_str()))`, reading the file with `fs::read_to_string` as today (`false` on a read error). Update its doc comment. Add these five tests to `tests/tests_stage.rs`, each writing one stage file under `.loom/work/stages/` and calling `complete_stage_ids_filtered(root, "", &["executing"])`; keep the names exactly (each starts with `stage_completion_reads_status_through_the_frontmatter_splitter`, the stage's acceptance filter):
   - `stage_completion_reads_status_through_the_frontmatter_splitter_after_a_byte_order_mark`: a file that starts with a byte-order mark then `---\nstatus: executing\n---\n` is listed;
   - `stage_completion_reads_status_through_the_frontmatter_splitter_ignores_an_indented_key`: a file whose only `status:` line is indented under another key is not listed;
   - `stage_completion_reads_status_through_the_frontmatter_splitter_ignores_an_unclosed_block`: `---\nstatus: executing\n` with no closing line is not listed;
   - `stage_completion_reads_status_through_the_frontmatter_splitter_ignores_a_body_rule`: a body with no frontmatter whose text contains `---\nstatus: executing\n---` is not listed;
   - `stage_completion_reads_status_through_the_frontmatter_splitter_accepts_a_quoted_value`: `status: "executing"` (quoted) is listed.
4. `utils/text.rs`: add `pub fn clamp_from_front(text: &str, max_bytes: usize) -> &str`, the body of `orchestrator::spawner::clamp_from_front` (return `text` when it fits; else start at `len - max_bytes` and move forward to a character boundary). Add inline tests in that file's `tests` module: a string that fits comes back whole; `clamp_from_front("a\u{e9}b", 2)` is `"b"`; `max_bytes` 0 gives `""`.
5. Delete `clamp_from_front` from `spawner.rs`; its own call in `read_log_tail` and the one in `daemon/server/launch.rs` (import list `use crate::orchestrator::spawner::{clamp_from_front, read_log_tail}` loses the first name) call `crate::utils::text::clamp_from_front`.
6. The three hand loops use it: `host_verify/spawn.rs::with_log_tail` (`clamp_from_front(&text, budget).trim()` replaces the `cut` loop and slice), `git/signing.rs::stderr_tail` (`clamp_from_front(&tail, TAIL_BYTES).to_string()`), `verify/criteria/cache_contract.rs::diagnostic_tail` (keep the `(String, bool)` result: `false` and the whole value when it fits, else `true` and the clamped tail).

## Traps

- Do not change `utils::truncate` or `truncate_for_display`. `truncate("hello", 2)` returns `...` (longer than the budget) and `test_truncate_very_short` in `utils/tests.rs` pins it; no caller passes a budget under 3. The plan does not list that fix.
- Do not merge the ledger `duration_text` into `utils::format_elapsed`: the zero-padded form (`1m00s`, `1h02m`) is pinned by `tokens_jobs_tests.rs` and mirrored by the web table in `web/src/lib/codex-jobs.test.ts`.
- RFC 3339 parsing: none of your files hand-parses a timestamp, so you add no timestamp parser. The one parser is `crate::utils::parse_rfc3339_utc` (`utils.rs`, unchanged by this stage). Leave `utils.rs` alone.
- A stage file whose frontmatter is not valid YAML now reads as no match (`extract_frontmatter_field` returns an error); the old line scanner still found a `status:` line in such a file. That is intended.
- `orchestrator/monitor/handoff_watch.rs` keeps its own `lines().next()` check (not your file).
- The shell twin `loom_stage_frontmatter_field` in `loom-hooks/_stage_lookup.sh` is not yours.
- `cache_contract.rs` and `spawner.rs` are touched by earlier stages of this plan; anchor by function name, not line.

## Done when

`unclosed-frontmatter-is-a-typed-error` passes once the wave is complete (`split_frontmatter_raw("---\na: 1\n")` and `("body")` downcast to `Unclosed` and `NoOpening`). `rg 'No frontmatter delimiter found' loom/src` finds the message only in `parser/frontmatter.rs` and in tests. `rg 'is_char_boundary' loom/src/orchestrator/spawner.rs loom/src/host_verify/spawn.rs loom/src/git/signing.rs loom/src/verify/criteria/cache_contract.rs` finds nothing.

## Proof

The three frozen contract files reference items that the wave-1 units create (`ClaudeUsage::resident`, `validation::lower_hex`, `FrontmatterError`), so the lib test target and `--all-targets` do not compile until all three units have landed theirs. Prove your code with:

```bash
cargo check --manifest-path loom/Cargo.toml --lib
```

The test filters below run once the main agent says the wave is complete; do not run them before:

```bash
cargo test --manifest-path loom/Cargo.toml --lib parser::
cargo test --manifest-path loom/Cargo.toml --lib completions::dynamic
cargo test --manifest-path loom/Cargo.toml --lib utils::
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance
cargo test --manifest-path loom/Cargo.toml --lib planning::summary::format
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::cache_contract
```

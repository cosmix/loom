# removals / C3a: version 1 handoff fallback and its signal consumers (codex unit)

Tier: codex gpt-6.2-sol, effort high. Wave 2. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

Run no git, never touch `.loom/`, run no test that needs a git fixture, tmux, network or a confined child. Leave 10% under the size limits (`cargo fmt` reflows). Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`; errors in files you do not own come from a wave-mate.

Rule for the unit: delete code whose only purpose is to read or tolerate state written by an older loom. The version 2 handoff format (`loom/src/handoff/schema/v2.rs`) is untouched.

## Goal

A handoff file that does not parse as version 2 YAML is no longer wrapped as a prose "version 1" handoff and embedded in the next session's signal. `ParsedHandoff` and `load_and_parse_handoff` are gone; one function, `parse_handoff_document`, returns `Option<HandoffV2>`.

## Files owned

- `loom/src/handoff/schema/parsing.rs`, `loom/src/handoff/schema/mod.rs`, `loom/src/handoff/mod.rs`
- `loom/src/handoff/generator/lookup.rs`, `loom/src/handoff/generator/tests.rs`, `loom/src/handoff/generator/merge_tests.rs`, `loom/src/handoff/generator/merge_snapshot_tests.rs`
- `loom/src/handoff/completion/unsigned_artifact_tests.rs`
- `loom/src/commands/handoff/create/merge_tests.rs`
- `loom/src/orchestrator/continuation/context.rs`, `loom/src/orchestrator/continuation/mod.rs`
- `loom/src/orchestrator/signals/generate/context.rs`, `loom/src/orchestrator/signals/format/sections.rs`, `loom/src/orchestrator/signals/tests.rs`
- `loom/src/orchestrator/adjudication/escalation_tests.rs` and `loom/src/orchestrator/core/event_handler/governor_retry_tests.rs`: call-site rewrites of `ParsedHandoff` only
- `loom/tests/e2e/manual_mode.rs`

## Read only

`loom/src/orchestrator/signals/recovery_format.rs:114` (keeps using `handoff_content` for a parsed handoff) and `loom/src/orchestrator/signals/types.rs:38` (the `handoff_content` and `parsed_handoff` fields stay). `loom/src/orchestrator/mod.rs:25` re-exports `load_handoff_content`, which stays. `loom/src/handoff/completion/content.rs` and `content_tests.rs` belong to another unit.

## Start from

`ParsedHandoff` in `handoff/schema/parsing.rs:1-50` (anchor by symbol; the enum, `parse`, `is_v2`, `as_v2`, `as_v1`) and its helper `extract_yaml_from_handoff`; `load_and_parse_handoff` and `load_handoff_v2` in `orchestrator/continuation/context.rs:54-90`; `signals/generate/context.rs:36-56`; `signals/format/sections.rs:410-430`.

## Steps

1. `parsing.rs`: delete the enum `ParsedHandoff` and its `impl`. Add `pub fn parse_handoff_document(content: &str) -> Option<HandoffV2>`: run `extract_yaml_from_handoff(content)?` then `HandoffV2::from_yaml(&yaml).ok()`. Rewrite the module doc and the function doc to say a document that is not version 2 YAML yields `None`. In its `mod tests`: delete `test_parsed_handoff_v1_fallback`; rewrite the other `ParsedHandoff::parse(x)` tests to call `parse_handoff_document(x)` (`parsed.is_v2()` becomes `.is_some()`, `parsed.as_v2().unwrap()` becomes `.unwrap()`); in `missing_closing_delimiter_and_malformed_frontmatter_fall_back` replace the assertion with `assert!(parse_handoff_document(content).is_none())`.
2. `handoff/schema/mod.rs:19` and `handoff/mod.rs:21`: export `parse_handoff_document` where `ParsedHandoff` was. Remove `load_and_parse_handoff` from the re-export lists at `handoff/mod.rs:29` and `orchestrator/continuation/mod.rs:19`.
3. `orchestrator/continuation/context.rs`: delete `load_and_parse_handoff` (and its doc). `load_handoff_v2` reads the content with `load_handoff_content` and returns `Ok(parse_handoff_document(&content))`; fix its doc to say it returns `None` when the file is not version 2. Replace the `ParsedHandoff` import. The doc comment near line 100 names a legacy `.work` hop count: reword it to say the hop count lives in `WorkDir::project_root` for the `.loom/work` state root, without mentioning `.work`.
4. Rewrite every other call site; the compiler lists them. `ParsedHandoff::parse(&x).as_v2().unwrap().clone()` becomes `parse_handoff_document(&x).unwrap()`; `crate::handoff::ParsedHandoff::parse(&c).is_v2()` becomes `parse_handoff_document(&c).is_some()`; the pair `let parsed = ParsedHandoff::parse(&content); let Some(handoff) = parsed.as_v2() else { continue };` becomes `let Some(handoff) = parse_handoff_document(&content) else { continue };`, and a later `handoff.clone()` becomes `handoff`. Sites: `handoff/generator/lookup.rs` (around lines 163 and 183), `generator/tests.rs` (53, 93, 346), `merge_tests.rs:88`, `merge_snapshot_tests.rs:29`, `handoff/completion/unsigned_artifact_tests.rs:79`, `commands/handoff/create/merge_tests.rs:67`, `orchestrator/adjudication/escalation_tests.rs:96`, `orchestrator/core/event_handler/governor_retry_tests.rs:123,183`. Fix the `use` lines.
5. `signals/generate/context.rs:36-56`: replace the `match ParsedHandoff::parse(&content)` with `if let Some(handoff) = parse_handoff_document(&content) { context.parsed_handoff = Some(handoff); context.handoff_content = Some(content); }`. A handoff that does not parse sets neither field, and the signal then falls through to its "Context Restoration" reference.
6. `signals/format/sections.rs:418-425`: delete the `else if let Some(handoff_content) = &embedded_context.handoff_content` prose branch (the `## Previous Session Handoff` heading with the READ THIS CAREFULLY line and the `wrap_untrusted("handoff", ...)` call). Remove an import or helper that this leaves unused. The file is ledgered: do not add lines.
7. `signals/tests.rs`, test `test_format_signal_content_with_embedded_context`: delete the four assertions at lines 245-248 (`## Previous Session Handoff`, `<handoff>`, the prose body, `</handoff>`) and the `handoff_content:` field of its `EmbeddedContext` literal (line 224). The file is ledgered: do not add lines.
8. `tests/e2e/manual_mode.rs`, test `test_signal_includes_embedded_handoff` (around lines 203-241): write a minimal version 2 handoff instead of the prose line. Use the YAML of the `parsing.rs` test `test_parsed_handoff_v2` (`version: 2`, `session_id`, `stage_id`, `context_tokens`) with `session_id: session-prev-handoff` and the stage id the test creates, and assert that the signal contains `## Previous Session Handoff` and `session-prev-handoff`. The signal heading for a parsed handoff is `## Previous Session Handoff (Structured)`; assert on the heading prefix `## Previous Session Handoff`.

## Traps

- `rg -n 'V1Fallback|ParsedHandoff|as_v1|load_and_parse_handoff' loom` must print nothing when you finish.
- `handoff_content` and `parsed_handoff` stay on `EmbeddedContext`; recovery signals read `handoff_content`. Only the prose-only branch dies.
- `HandoffV2::from_yaml` accepts frontmatter and pure YAML through `extract_yaml_from_handoff`; do not change that function.
- Deleting the `wrap_untrusted` call can leave its import unused in `sections.rs`; clippy runs with `-D warnings`.
- A handoff that fails validation is not a case to handle here: `parse_handoff_document` only parses.

## Done when

`rg -n 'V1Fallback|ParsedHandoff|as_v1|load_and_parse_handoff' loom` prints nothing, and the tests below pass.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib handoff::
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::continuation
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests::
```

The `e2e` target and the `escalation_tests` and `governor_retry_tests` modules need a git fixture or tmux: compile them with the first command and say in the report that you did not run them.

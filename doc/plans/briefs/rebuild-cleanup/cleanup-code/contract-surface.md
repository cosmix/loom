# Public surface for the unread-code contracts

Plan: doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md. Stage: `cleanup-code`. Reader: the contract session, before it writes a test.

All three contracts live in one new file, `loom/tests/unread_code_contracts.rs`. Cargo finds it as its own test target, so it needs no line in `loom/Cargo.toml` and no `mod` line anywhere; the test name is the bare function name. The file holds contract tests and their helpers only, every function is under 50 lines, and it is formatted with rustfmt. It must build at the stage base and after the stage: it calls nothing the stage deletes and fills no struct literal of `ReviewRound` or `ChangeFingerprint`.

The repository root is `Path::new(env!("CARGO_MANIFEST_DIR")).join("..")`, as `loom/tests/web_bundle_fresh.rs` finds `web/`. Source text is read at run time with `std::fs::read_to_string`.

## 1. unread-items-are-gone-from-the-source

- Test: `unread_items_are_gone_from_the_source`.
- Scenario: walk every `.rs` file under `loom/src` and `loom/tests` except this file, and collect each line that holds one of these names as a whole word: `queued_after`, `queued_line`, `UNIT_DEADLINE_MS`, `is_mixed`, `log_hook_event`, `read_session_events`, `behaviour_digest`; and in `loom/src/hooks/events.rs` each line that holds `fn with_payload`, `fn to_json_line` or `fn new`. Assert the list is empty; the message prints path, line and name. Assert as well that the walk read more than 500 files and that `loom/src/hooks/events.rs` still holds `fn read_stage_events`, so an empty walk or a deleted module cannot pass.
- A whole word is a match whose neighbours are neither alphanumeric nor an underscore: `no_review_is_queued_after_the_unscoped_one` is another name.
- Rejects: a deletion that removes the callers and leaves the uncalled `pub` function or its re-export, which the compiler does not report in a library.
- Red at the base because: each name has a hit at a70818d95 (`loom/src/commands/subagents/wait/native.rs`, `loom/src/codex/limits.rs`, `loom/src/models/stage/implementers.rs`, `loom/src/hooks/events.rs`, `loom/src/verify/review/prose.rs`).

## 2. review-records-carry-no-behaviour-map

- Test: `review_records_carry_no_behaviour_map`.
- Scenario: call `loom::verify::review::fingerprint::fingerprint_from("base", &[("a.rs".to_string(), Some(b"fn a() {}\n".to_vec()))])` and turn the result into a JSON value; parse a `loom::verify::review::store::ReviewRound` from a JSON object that has no key `behaviour` and turn it back into a value. The object holds `version` 1, `round` 1, `agent_id`, `harvested_at` as an RFC 3339 time, `fingerprint`, `base`, `files` with one entry, `malformed` null, and empty lists for `findings`, `resolved`, `unresolved` and `suggestion_memory_ids`. Assert neither value has the key `behaviour`, and that both still have `files` with the entry `a.rs`. Then add `"behaviour": {}` to the same JSON object and assert that parsing it as a `ReviewRound` is an error: the type refuses unknown keys, and a field kept without serialising it would accept the key.
- Rejects: a deletion of the digest function that keeps the field and writes an empty map into every round; a deletion that takes `files` with it.
- Red at the base because: both types serialise the field, the round as an empty map.

## 3. web-job-phases-are-the-phases-the-daemon-writes

- Test: `web_job_phases_are_the_phases_the_daemon_writes`.
- Scenario: read `web/src/api/token-schema.ts`, take the text between `export const CODEX_PHASES = [` and the next `]`, and collect its double-quoted strings. Assert each parses as `loom::native_worker::model::Phase` (`serde_json::from_value` of the string), and that the list equals `admitted`, `starting`, `running`, `finalizing`, `terminal`, each of which the test gets by serialising the five variants of `Phase`.
- Rejects: a schema that keeps a phase the daemon never writes; a schema that drops one it does write, after which the dashboard refuses the whole snapshot.
- Red at the base because: the list starts with `queued`, which is no variant of `Phase`.

## Traps

- Build each searched name with `concat!` split inside the word, so a later search of the tree for the name does not match this file.
- Assert with `assert!` or `assert_eq!` on collected values. A missing file is a failed assertion that names the path, never a skipped test.
- The word `behaviour` stands in prose, messages and test names on purpose: no contract searches for it.
- Four units edit the tree while you write. The freeze proves each contract red in a checkout of the stage base.

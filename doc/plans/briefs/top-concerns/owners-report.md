# owners-report: show the combined dispute command and its verdict

Read `common.md` beside this file first.

**Owns:** `loom/src/verify/completion/aggregated.rs`, `loom/src/verify/completion/complete_verification_v2.rs`, `loom/src/commands/stage/verdict_wait/report.rs`, `loom/src/commands/stage/verdict_wait/amended.rs` (new), and the file that declares `mod report;` under `loom/src/commands/stage/verdict_wait` if the new module needs its line there: `loom/src/commands/stage/verdict_wait.rs`.

1. `aggregated_wiring` (`aggregated.rs`): keep every per-stage line as it is, since tests pin them. When two or more owner stages have gaps, print one more line at the end: `One cause for several stages: loom stage dispute-criteria <iv> --field wiring --criterion <stage>:<n> --criterion <stage>:<n> --reason "<why>"`, with the real stage ids and indices filled in. The indices are those of the `[wiring n]` labels.
2. The same for the aggregated `reachable` check in `complete_verification_v2.rs`, with `--field reachable`.
3. `verdict_wait/report.rs` is exactly 400 lines. Move `amended_lines` and `current_lists` to `amended.rs`, then make them also read an accepted patch of the form `{"field":"wiring","stages":[{"stage":"a","patches":[...]}]}`: print one block per stage, headed by the stage id. The single-stage form prints as today.

**Tests.** Two owners with gaps print the combined line with both; one owner does not print it; a two-stage verdict prints both blocks.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib verify::completion::` and `... --lib commands::stage::` pass.

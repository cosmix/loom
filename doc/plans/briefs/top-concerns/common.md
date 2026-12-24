# Top concerns: rules every unit follows

Every path is relative to the repository root. Read at commit 7cea5b034; locate by symbol, since line numbers drift.

1. Write only the files your brief lists under **Owns**. If the change needs another file, stop and report it.
2. Never write a file named `*_contract_tests.rs` or `*_contracts.rs` that this plan declares as a contract (your brief names them), nor the `mod` line that declares one. The contract writer owns both.
3. Compile and test from the repository root with `--manifest-path loom/Cargo.toml`. A Claude worker runs tests as `loom test -- <command>`. Never run the whole suite.
4. Units of a stage share one checkout and one crate. A compile error in a file you do not own is a neighbour's half-made edit: wait a minute and run again; report it if it stays.
5. Limits: 400 lines per non-test file, 50 per function. `cargo fmt` can lengthen a file, so stay 10 lines under. Never add or raise a row in `loom/maintainability-baseline.txt`.
6. No compatibility shims, migrations or aliases, except where a brief says an old record must still parse.
7. No git command that writes, no path under `.loom/`, nothing under `doc/loom/knowledge/`. Doc comments state current behaviour, never history, and never link a private item with `[`name`]`.
8. New tests assert the wrong behaviour named in the brief. Run each once and see it pass; a test that cannot fail is not a test.
9. loom serves projects in any language: a message or an example never assumes Rust.
10. Finish with a short report: files changed, the check command and its result, anything surprising, anything unresolved.

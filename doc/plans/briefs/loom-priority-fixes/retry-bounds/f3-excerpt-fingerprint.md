# Brief: f3-excerpt-fingerprint

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 4. Wave A, codex sol. No dependency inside the stage.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test.
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines, functions under 50 lines. No stubs, no TODO. Reuse what exists. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## Files you own

- loom/src/host_verify/run_fingerprint.rs (new), loom/src/host_verify/run_fingerprint_tests.rs (new, `#[cfg(test)] #[path = "run_fingerprint_tests.rs"] mod tests;` in the file)
- loom/src/host_verify/excerpt.rs (new), loom/src/host_verify/excerpt_tests.rs (new, same `#[path]` pattern)
- loom/src/host_verify/mod.rs: add `mod run_fingerprint;` and `pub mod excerpt;` in the alphabetical module list; nothing else.

## Read-only

- `CriterionOutcome` in loom/src/host_verify/mod.rs (fields `label`, `passed`, `summary`, `log`, `duration_ms`, `origin`).
- Frozen contract file loom/tests/retry_bounds_contracts.rs (scenario `excerpt-keeps-head-and-tail`); never edit it.
- The `sha2` and `regex` crates are already dependencies; use `std::sync::LazyLock` for the compiled regex. Never edit Cargo.toml.

## Interfaces pinned

```rust
// host_verify/run_fingerprint.rs
pub fn failing_fingerprint(outcomes: &[CriterionOutcome], error: Option<&str>) -> Option<String>;

// host_verify/excerpt.rs
pub const EXCERPT_HEAD_BYTES: usize = 1024;
pub const EXCERPT_TAIL_BYTES: usize = 7168;
pub const REPORT_EXCERPT_BUDGET_BYTES: usize = 24576;
pub const REJECTION_FILE: &str = "rejection.txt";
pub fn head_and_tail(text: &str, head: usize, tail: usize) -> Cow<'_, str>;
pub fn read_head_and_tail(path: &Path, head: usize, tail: usize) -> io::Result<(String, u64)>;
```

## Rules (exact)

`failing_fingerprint`: take the outcomes with `passed == false`, sort by `label`; for each feed the hasher `label`, a NUL byte, the normalized `summary`, a NUL byte; then feed the normalized `error` (when `Some`). Return `None` when no outcome failed and `error` is `None`; otherwise the sha256 hex digest. Normalization replaces every match of the regex `\b\d+(?:\.\d+)?\s?(?:ns|µs|us|ms|s|secs?|seconds|m|mins?|minutes|h)\b` with `<t>` and changes nothing else. A passing outcome's text never enters. Only a failed check run's charge depends on equality (a completion run charges whatever its fingerprint); revisit when a runner prints a per-run value other than a duration (a timestamp or temp path makes check runs differ, which only delays a check loop's cap). Put that revisit condition in a comment.

`head_and_tail(text, head, tail)`: return `Cow::Borrowed(text)` when `text.len() <= head + tail`. Otherwise cut the head at the last `\n` at or before byte `head` (when the head part holds no newline, at the last char boundary at or before `head`), cut the tail at the first `\n` at or after byte `len - tail` (otherwise at the first char boundary at or after it), and return the head, then `\n[... <n> bytes omitted ...]\n` where `<n>` is the number of bytes dropped, then the tail. The result never splits a UTF-8 character and is at most `head + tail + 64` bytes.

`read_head_and_tail(path, head, tail)`: open the file, get its length; when the length is at most `head + tail` read it whole; otherwise read exactly `head` bytes from the start and `tail` bytes from `len - tail` (seek), never more than `head + tail` bytes in memory, decode each part lossily (`String::from_utf8_lossy`), join them with the same marker and line preference as `head_and_tail` (cut at a newline inside the part when one exists), and return the total file size as the second value.

Budget reason for the constants, in a comment: Claude Code's Bash output default is 30,000 characters; 24 KiB of excerpts plus headings stays under it, and 8 KiB per criterion holds a libtest failures section.

## Steps

1. Write both modules and the two declarations in mod.rs.
2. Pure tests: `finished in 0.52s` and `finished in 3.90s` give equal fingerprints; a different failing test name differs; outcome order does not matter; a passing outcome's text does not enter; no failure and no error is `None`; an error alone is `Some`; `head_and_tail` with `é` straddling both cut points does not panic and keeps first and last lines, a text without newlines, a 100-byte text returned unchanged and borrowed, the bytes-omitted number is the dropped byte count, output length bound; `read_head_and_tail` on a 1 MiB file written to a `tempfile` directory returns a string no longer than `head + tail + 64` and the total size, and on a small file returns it whole.

## Traps

- Byte slicing on a non-boundary panics: use `str::is_char_boundary` loops.
- The contract text is 40,000 bytes with `é` at offsets 1024 and `len - 7168`; test exactly that.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib -- host_verify::run_fingerprint host_verify::excerpt
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; signatures as written; tests added and result; anything unresolved.

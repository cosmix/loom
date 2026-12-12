# Brief: knowledge-hint

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes`. You are a Codex worker (terra). Every decision is settled below. A `standard` or `integration-verify` session now runs with the knowledge directory denied, so `loom knowledge update`, `replace-section` and `delete-section` fail with a bare OS error; you add a hint that names the memory alternative.

## Rules you must follow (you cannot open CLAUDE.md or any skill)

- Do not run `git` in any form, do not run `loom`, do not touch `.loom/`. Finish inside 1500 seconds.
- Touch only the files under "Files you own". Production files stay under 400 lines, every function under 50 lines. No placeholder or stub. Every `pub` item gets a `///` doc comment; no broken intra-doc link. No emoji. Never mention an AI system in code or comments.
- Run no test that builds git fixtures. Your unit tests are pure (no filesystem, no git); write them but run only the compile command below.

## Files you own (write)

- `loom/src/commands/knowledge/mod.rs`
- `loom/src/commands/knowledge/grant_hint.rs` (new)

## Read-only

Everything else, including `loom/src/sandbox/**` (the denial you explain comes from there).

## Steps

1. `grant_hint.rs`: `pub(super) fn explain_denied(error: anyhow::Error) -> anyhow::Error`. When any cause in the chain (`error.chain()`, downcast each to `std::io::Error`) has `kind() == std::io::ErrorKind::PermissionDenied` or `raw_os_error() == Some(30)` (read-only file system), return the error wrapped with `.context(...)` carrying exactly:

```text
the sandbox of this session does not allow writing the knowledge directory: only knowledge and knowledge-distill stages and merge sessions may write knowledge. Record the correction as a memory instead: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>"
```

   Otherwise return the error untouched. Add a `#[cfg(test)] mod tests` in the same file with three tests: an `io::Error` of kind `PermissionDenied` wrapped in an `anyhow` context gets the hint; `io::Error::from_raw_os_error(30)` gets the hint; an unrelated error (for example `ErrorKind::NotFound`) is returned with no hint (compare `to_string()` of the chain).
2. `mod.rs`: register `mod grant_hint;` beside the other `mod` lines. Apply `.map_err(grant_hint::explain_denied)` to the fallible write steps: in `update`, `open_knowledge_dir()?` (it initializes a missing directory) and `knowledge.append_target(&target, &content)?`; in `replace_section`, `open_knowledge_dir()?` and `knowledge.replace_section_target(..)?`; in `delete_section`, `open_knowledge_dir()?` and `knowledge.delete_section_target(..)?`. Write the three calls as `x.map_err(grant_hint::explain_denied)?`. Leave every other line of the file unchanged. `loom memory` needs nothing (it relays through the session scratch directory).

## Traps

- `open_knowledge_dir` is shared by the three commands; wrap its call sites, not its body.
- `loom knowledge sync`, `annotate` and `bootstrap` are out of scope.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --all-targets
rustfmt --edition 2021 loom/src/commands/knowledge/mod.rs loom/src/commands/knowledge/grant_hint.rs
```

An `--all-targets` error that names only `loom/tests/knowledge_grant_contracts.rs` is expected until rows `knowledge-access` and `knowledge-emitters` land; ignore it. Format only your own files.

## Report

Files changed; check results; surprises. Under 120 words.

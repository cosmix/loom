# w3-cli-stubs: the loom test and loom stats export entries, and the plan_stats stub files

Read `doc/plans/briefs/verification-core/common.md` in full first. Stage `verification-skeleton` of plan `verification-core`: it merges the shared types, registrations and stubs that four later stages touch, so they run side by side. A stub is `todo!("replaced by stage <id>")` behind an entry point nothing reaches before that stage merges. You settle no design question: where this brief is silent or the tree contradicts it, stop and report.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

Statements about the repository were read at commit 62beb743c; the files named here are identical at 3d7d3271f. Plan 1 rewrites `loom/src/host_verify/{mod,child,child_complete,store,history}.rs` and `loom/src/plan_stats/{record,gates}.rs` before this stage runs: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. A listed name that is missing at the stage base: stop and report the name you found.

Rules: production files at most 400 lines, functions at most 50 (`wc -l` each file you grow; over the limit, report instead of editing past it). Compile with `cargo check --manifest-path loom/Cargo.toml --lib --profile test`; format only your own files with `rustfmt --edition 2021 <files>`. Never run clippy, the whole suite or a formatter over the project. Never run git commit or loom stage commands. Edit only the files under "Files you own". No fetch, no install.

## Files you own

- `loom/src/cli/types.rs`
- `loom/src/cli/types_stats.rs`
- `loom/src/cli/mod.rs`
- `loom/src/cli/dispatch.rs`
- `loom/src/commands/test.rs`
- `loom/src/commands/mod.rs`
- `loom/src/plan_stats/mod.rs`
- `loom/src/plan_stats/waits.rs`
- `loom/src/plan_stats/export.rs`

## Task

Add two command entries and three stub files. Nothing reaches a stub before its stage merges: `worker-tests` writes `commands::test::run`; `check-settings` replaces `plan_stats/waits.rs`; `stats-export` replaces `plan_stats/export.rs`. A stub body is exactly `todo!("replaced by stage <id>")` and sits on no path an existing test drives.

### `loom test`

`loom/src/cli/types.rs`, in `enum Commands` beside `Usage` (types.rs is 326 lines: the variant is inline, no `types_test.rs` is needed; no `types_*.rs` file is required for it):

```rust
    /// Run one command as a confined test job in this stage's worktree and wait for its result
    Test {
        /// Seconds the command may run (default 300)
        #[arg(long)]
        timeout_secs: Option<u64>,

        /// The command, after `--`
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
```

`loom/src/commands/test.rs` (new; `pub mod test;` in `commands/mod.rs`, alphabetical, after `subagents`): `//!` doc line, then

```rust
/// Entry of `loom test`; the body arrives with stage `worker-tests`.
pub fn run(_timeout_secs: Option<u64>, _command: &[String]) -> anyhow::Result<()> {
    todo!("replaced by stage worker-tests")
}
```

`loom/src/cli/dispatch.rs`: add `test` to the `use crate::commands::{...}` list and the arm `Commands::Test { timeout_secs, command } => test::run(timeout_secs, &command),`.

### `loom stats export`

New `loom/src/cli/types_stats.rs` (pattern: `types_docs.rs`): `#[derive(Subcommand)] pub enum StatsCommands { /// Write the finished plans' statistics, with no names or paths, to a file \n Export { /// The file to write \n #[arg(long)] out: PathBuf } }`. Wire it as the other `types_*.rs` files are: `mod types_stats;` in `cli/mod.rs`, `pub use super::types_stats::StatsCommands;` in `types.rs`, and in `Commands`:

```rust
    /// Statistics of finished plans
    Stats {
        #[command(subcommand)]
        command: StatsCommands,
    },
```

`dispatch.rs`: `Commands::Stats { command } => dispatch_stats(command),` and `fn dispatch_stats(command: StatsCommands) -> Result<()> { match command { StatsCommands::Export { out } => crate::plan_stats::export_stats(&out) } }`; import `StatsCommands` from `super::types`. If `dispatch.rs` would pass 400 lines (337 now), put `dispatch_stats` in `dispatch_admin.rs` and report that file as an extra edit.

### `plan_stats` stubs

`loom/src/plan_stats/mod.rs` (module is private in `lib.rs`; read the file again, plan 1 changes the neighbouring lines): add `pub(crate) mod waits;`, `mod export;` and `pub use export::export_stats;` in the existing sorted groups.

`plan_stats/export.rs`:

```rust
//! `loom stats export`: the statistics of finished plans as one file. Body from stage `stats-export`.

use std::path::Path;

/// Write the export to `out`.
pub fn export_stats(_out: &Path) -> anyhow::Result<()> {
    todo!("replaced by stage stats-export")
}
```

`plan_stats/waits.rs` (`//!` line: the waiting figure of a configuration key; body from stage `check-settings`). The two functions have no caller until that stage, and `-D warnings` rejects dead code, so each carries `#[allow(dead_code)] // called by the three setting surfaces of stage check-settings, which removes this allow`:

```rust
pub(crate) fn figure_line(_key: &str, _home: &Path, _project: Option<&str>) -> Option<String> {
    todo!("replaced by stage check-settings")
}

pub(crate) fn figure_for(_key: &str, _workspace: Option<&crate::user_config::workspace::Workspace>) -> Option<String> {
    todo!("replaced by stage check-settings")
}
```

(`Workspace` is `pub(crate)` in `user_config/workspace.rs`; `mod workspace` is `pub(crate)`.) `export_stats` is called by the dispatch arm, so it needs no allow.

### Tests that enumerate commands

Shell completions and `--help` come from clap (`CommandFactory`); no hard-coded list of commands exists in `loom/src/completions`. `plan/schema/validation/v2_lints/loom_subcommands.rs` reads the same tree, so a plan's acceptance may now name `loom test`; no existing test lists commands. Expect nothing to go red; run the commands below and report any red test with its name.

Add tests in `types.rs`'s `mod tests`: `test_takes_its_command_after_a_double_dash` (`Cli::try_parse_from(["loom","test","--timeout-secs","60","--","cargo","test","--lib","x"])` is ok, command words kept in order, hyphen words intact), `test_requires_a_command` (`["loom","test"]` fails), `stats_export_requires_out` (fails without `--out`, ok with it).

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib cli::
cargo test --manifest-path loom/Cargo.toml --lib completions
cargo run --manifest-path loom/Cargo.toml -- test --help
cargo run --manifest-path loom/Cargo.toml -- stats export --help
rustfmt --edition 2021 --check <each file you edited>
```

(The two `cargo run` calls build and run this tree's binary; the help output must show `--timeout-secs` and `--out`. They need the whole crate to compile: if they do not, finish your edits, then report the first error and the commands still to run; the orchestrator runs them.)

## Report

Files changed; the commands you ran with their results; anything the tree contradicted; assumptions; any file outside your list that needed an edit (name it, do not edit it).

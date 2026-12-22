Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w6-verb: the command line of `loom stage units show` and `loom stage units amend`, and the relay kind detection

Stage `stage-start-claims`, worker `w6-verb`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you, wave 1 beside w1, w2, w4 and w5. Builds decision C3 (the verb) and the relay spelling D6. Estimated 25 minutes. Every line to add is written below; open each file, find the anchor phrase, add the lines. Settle nothing yourself; report a mismatch.

## Files you own

- `loom/src/cli/types_stage.rs`
- `loom/src/cli/types_stage_units.rs` (new; the main agent created it empty and declared `mod types_stage_units;` in `loom/src/cli/mod.rs`)
- `loom/src/cli/dispatch_stage.rs`
- `loom/src/commands/stage/units_amend.rs` (new; the main agent created a stub and declared `mod units_amend;` plus `pub use units_amend::units_amend;` in `loom/src/commands/stage/mod.rs`; you replace the stub)
- `loom/src/hooks/guard/relay/relay_guard/kind.rs`
- `loom/src/hooks/guard/relay/relay_guard/tests.rs`
- `loom-hooks/_relay_kinds.sh`
- `loom-hooks/tests/loom-relay-kinds.sh`

Read only: `loom/src/commands/stage/commit.rs` (`relay_commit`, the model of the relay call), `loom/src/relay/emit.rs` (`RelayContext::check`, `emit`, `RelayMode`), `loom/src/commands/stage/units.rs` (w1's `units_show`), `loom/src/relay/payload.rs` (`WorkerControlPayload::AmendUnit`).

## Code map (read at 62beb743c)

| File | Symbols | Today |
| --- | --- | --- |
| `cli/types_stage.rs` (389 lines) | `StageCommands`, its variant `Contracts { #[command(subcommand)] command: ContractsCommands }`, imports `clap_id_validator` | the stage subcommands. At most 10 lines may be added here: the file must stay under 400. |
| `cli/dispatch_stage.rs` | `dispatch_stage` (the match with `StageCommands::Contracts { command } => dispatch_stage_contracts(command),`), `dispatch_stage_contracts` | dispatch by variant. |
| `commands/stage/commit.rs` | `relay_commit` | `context.check(RequestKind::Commit, Some(stage_id), cwd, uid)`, `context.emit(kind, serde_json::to_value(&payload)?, "stage commit", false, sink)`, then `writeln!(sink.stderr(), "Wait for it in your NEXT Bash call: loom request status {} --wait 90", line.id)`. |
| `hooks/guard/relay/relay_guard/kind.rs` | `invocation`: `("stage", "contracts") if arg(2) == "freeze" => "freeze-contracts",` | maps the command spelling to the wire kind. A help call returns `None` before the match. |
| `loom-hooks/_relay_kinds.sh` | `relay_kind_at`: `stage:contracts) [[ "${LOOM_TOKENS[$((j + 3))]:-}" == freeze ]] && echo freeze-contracts ;;` | the shell twin of `invocation`. |

Read this map again at the stage base before the first edit, anchor by symbol and never by line number, and report any name that moved.

## Pinned signatures

```rust
// loom/src/cli/types_stage_units.rs
pub enum UnitsCommands { Show { stage_id: String }, Amend { stage_id: String, unit_id: String,
    #[arg(long)] owns: Vec<String>, #[arg(long)] creates: Vec<String>, #[arg(long)] changes: Vec<String> } }
// loom/src/commands/stage/units.rs (w1) and units_amend.rs (you)
pub fn units_show(stage_id: String) -> Result<()>;
pub fn units_amend(stage_id: String, unit_id: String, owns: Vec<String>, creates: Vec<String>, changes: Vec<String>) -> Result<()>;
// the payload (foundation)
WorkerControlPayload::AmendUnit { stage_id: String, unit_id: String, owns: Vec<String>, creates: Vec<String>, changes: Vec<String> }
```

## Steps

1. `types_stage_units.rs`: write the file.

```rust
//! `loom stage units` subcommands: the unit claims of a stage.

use crate::validation::clap_id_validator;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum UnitsCommands {
    /// Print the stage's unit claim record: each unit's state, its failures,
    /// and the amend command for a held unit
    Show {
        /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(value_parser = clap_id_validator)]
        stage_id: String,
    },

    /// Replace a unit's claims and check them again; a unit whose claims
    /// resolve is released. A stage session relays it to the daemon; the plan
    /// file is never rewritten. A flag you do not pass keeps the unit's
    /// current value for that claim; an empty value (`--changes ""`) clears it.
    Amend {
        /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(value_parser = clap_id_validator)]
        stage_id: String,

        /// Unit ID, as in the plan's `units` list
        #[arg(value_parser = clap_id_validator)]
        unit_id: String,

        /// A path the unit owns. Repeatable.
        #[arg(long, value_name = "PATH")]
        owns: Vec<String>,

        /// A symbol the unit creates. Repeatable.
        #[arg(long, value_name = "SYMBOL")]
        creates: Vec<String>,

        /// A symbol the unit changes. Repeatable.
        #[arg(long, value_name = "SYMBOL")]
        changes: Vec<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::types::{Cli, Commands, StageCommands};
    use clap::Parser;

    #[test]
    fn units_amend_collects_repeated_flags() {
        let argv = [
            "loom", "stage", "units", "amend", "s1", "u-py", "--owns", "src/a.py", "--owns",
            "src/b.py", "--creates", "load_args", "--changes", "parse_args",
        ];
        let cli = Cli::try_parse_from(argv).unwrap();
        let Commands::Stage {
            command: StageCommands::Units {
                command: UnitsCommands::Amend { stage_id, unit_id, owns, creates, changes },
            },
        } = cli.command
        else {
            panic!("units amend parsed as another command");
        };
        assert_eq!((stage_id.as_str(), unit_id.as_str()), ("s1", "u-py"));
        assert_eq!(owns, ["src/a.py", "src/b.py"]);
        assert_eq!(creates, ["load_args"]);
        assert_eq!(changes, ["parse_args"]);
    }
}
```

   Run `rustfmt` on it afterwards; if `Cli`, `Commands` or `StageCommands` are not reachable by those paths at your base, use the paths `types_stage_disputes_tests.rs` uses and report the difference.

2. `types_stage.rs`: directly after the `Contracts { .. }` variant (anchor: the doc comment `/// Freeze, show, or restore a stage's contract tests`), add:

```rust
    /// Show a stage's unit claim record, or amend a held unit's claims
    Units {
        #[command(subcommand)]
        command: super::types_stage_units::UnitsCommands,
    },

```

   Add nothing else to this file. Check `wc -l loom/src/cli/types_stage.rs` stays under 400.

3. `dispatch_stage.rs`: in the match of `dispatch_stage`, after the line `StageCommands::Contracts { command } => dispatch_stage_contracts(command),`, add `StageCommands::Units { command } => dispatch_stage_units(command),`. Add the import `use super::types_stage_units::UnitsCommands;` beside the other `use super::types_stage::{..}` import. After the function `dispatch_stage_contracts`, add:

```rust
/// `loom stage units <subcommand>` dispatch.
fn dispatch_stage_units(command: UnitsCommands) -> Result<()> {
    match command {
        UnitsCommands::Show { stage_id } => stage::units_show(stage_id),
        UnitsCommands::Amend {
            stage_id,
            unit_id,
            owns,
            creates,
            changes,
        } => stage::units_amend(stage_id, unit_id, owns, creates, changes),
    }
}
```

4. `units_amend.rs`: replace the stub with the file below. It is the model of `relay_commit`: it checks, emits one `WorkerControl` ticket and prints where to wait. An operator shell and a session without scratch are refused before anything is written.

```rust
//! `loom stage units amend`: relay one unit's amended claims to the daemon.

use std::io::Write;
use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::relay::emit::{mode, EnvSnapshot, RelayMode, RelaySink, StdSink};
use crate::relay::{RequestKind, WorkerControlPayload};

pub fn units_amend(
    stage_id: String,
    unit_id: String,
    owns: Vec<String>,
    creates: Vec<String>,
    changes: Vec<String>,
) -> Result<()> {
    let relay_mode = mode(&EnvSnapshot::from_process_env());
    let cwd = std::env::current_dir().context("Failed to get current directory")?;
    let payload = WorkerControlPayload::AmendUnit {
        stage_id,
        unit_id,
        owns,
        creates,
        changes,
    };
    relay_amend(payload, relay_mode, &cwd, &mut StdSink::default())
}

fn relay_amend(
    payload: WorkerControlPayload,
    relay_mode: RelayMode,
    cwd: &Path,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    let WorkerControlPayload::AmendUnit {
        stage_id,
        owns,
        creates,
        changes,
        ..
    } = &payload
    else {
        bail!("not an amend payload");
    };
    if owns.is_empty() && creates.is_empty() && changes.is_empty() {
        bail!("amend names no claim: pass --owns, --creates or --changes");
    }
    let context = match relay_mode {
        RelayMode::Relay(context) => context,
        RelayMode::NoScratch => bail!(
            "This session cannot relay an amend (no LOOM_SCRATCH_DIR). Run loom stage units amend from a shell that keeps the session's environment. Nothing was amended."
        ),
        RelayMode::Operator => bail!(
            "loom stage units amend runs only inside a stage session; the daemon amends the claims of the running stage. Nothing was amended."
        ),
    };
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    context.check(RequestKind::WorkerControl, Some(stage_id), cwd, uid)?;
    let line = context.emit(
        RequestKind::WorkerControl,
        serde_json::to_value(&payload)?,
        "stage units amend",
        false,
        sink,
    )?;
    writeln!(
        sink.stderr(),
        "Wait for it in your NEXT Bash call: loom request status {} --wait 90",
        line.id
    )
    .context("failed to write the amend confirmation")?;
    sink.stderr()
        .flush()
        .context("failed to flush the amend confirmation")
}
```

   Add a test module at the end (see Tests). Keep the file under 400 lines.

5. `kind.rs`: in `invocation`, directly after the line `("stage", "contracts") if arg(2) == "freeze" => "freeze-contracts",` add the line `("stage", "units") if arg(2) == "amend" => "subagents:control",`. `loom stage units show` matches no arm and relays nothing. Do not touch `guards_stdout`.

6. `_relay_kinds.sh`: in `relay_kind_at`, directly after the line `stage:contracts) [[ "${LOOM_TOKENS[$((j + 3))]:-}" == freeze ]] && echo freeze-contracts ;;` add the line `stage:units) [[ "${LOOM_TOKENS[$((j + 3))]:-}" == amend ]] && echo subagents:control ;;` (a tab indent like its neighbours). `relay_kind_is_control` already lists `subagents:control`: leave it.

## Tests

| File | Test | Asserts | Rejects |
| --- | --- | --- | --- |
| `cli/types_stage_units.rs` | `units_amend_collects_repeated_flags` (step 1) | the repeated `--owns` flags arrive in order, `--creates` and `--changes` once | a flag that keeps only its last value |
| `relay_guard/tests.rs` | `stage_units_amend_relays_as_worker_control` | with `marker_call` (the helper beside `control_calls_create_empty_private_markers`), `marker_call(scratch.path(), "loom stage units amend s u --owns src/a.py", "toolu_U")` is `Verdict::Allow` and creates `.pre-toolu_U` (a control kind creates its marker); the same with `--owns src/a.rs` for a second id | an amend the guard does not know as a relayed control call |
| `relay_guard/tests.rs` | `stage_units_show_relays_nothing` | `marker_call` on `loom stage units show s` and on `loom stage units amend s u --owns a -h` is `Verdict::Allow` and the scratch directory stays empty (`fs::read_dir(..).count() == 0`) | a read or a help call treated as a relay |
| `loom-relay-kinds.sh` | two `expect` lines | after the line `expect '' 'loom stage contracts show freeze'` add `expect subagents:control 'loom stage units amend s u --owns a'`, `expect '' 'loom stage units amend s u --owns a' general-purpose` and `expect '' 'loom stage units show s'` | a shell twin that disagrees with kind.rs; a subagent relaying a control kind |
| `commands/stage/units_amend.rs` | `an_amend_with_no_claim_is_refused`, `an_operator_shell_is_refused` | `relay_amend` with an `AmendUnit` payload of three empty lists and `RelayMode::NoScratch` returns `Err` whose text contains `names no claim`; with `owns: vec!["src/a.py".into()]` and `RelayMode::Operator` the `Err` contains `runs only inside a stage session`; `StdSink::default()`, `std::env::temp_dir()` as cwd | an empty amend relayed; an operator amend that writes a ticket |

The fixtures name a Rust path and a Python path (`src/a.rs`, `src/a.py`) because the verb and the guard read no project.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/cli/types_stage.rs loom/src/cli/types_stage_units.rs loom/src/cli/dispatch_stage.rs loom/src/commands/stage/units_amend.rs loom/src/hooks/guard/relay/relay_guard/kind.rs loom/src/hooks/guard/relay/relay_guard/tests.rs
cargo test --manifest-path loom/Cargo.toml --lib relay_guard
cargo test --manifest-path loom/Cargo.toml --lib types_stage_units
cargo test --manifest-path loom/Cargo.toml --lib units_amend
bash loom-hooks/tests/loom-relay-kinds.sh
test $(wc -l < loom/src/cli/types_stage.rs) -lt 400
```

## Traps

- The two spellings are a pair: `kind.rs` and `_relay_kinds.sh` must map the same commands to the same kind; a parity test pins the control list, which does not change here. Source: `_relay_kinds.sh` header comment.
- `types_stage.rs` is 389 lines: only the one variant goes there. Source: decision D6.
- A help call relays nothing: `loom stage units amend -h` must stay unrelayed. The help check runs before the match in `invocation`, so the new arm needs no test of its own for it beyond the one above. Source: `kind.rs` `is_help_request`.
- `loom stage units show` reads the record from the work directory in any shell; it is not a relay. Source: decision C3.
- Do not edit `control_subagents/grammar.rs`: its pin grammar applies only to `loom subagents` commands. Source: decision D6.
- Do not edit `commands/stage/mod.rs`, `cli/mod.rs` or `commands/stage/units.rs`: the main agent and w1 own them.
- If `mod types_stage_units;` is missing from `cli/mod.rs` at your base, report it and stop.

## Report back

Files changed; any name or anchor that moved; the compile and test tails; anything unresolved. Left for the doctrine stage: the relay commands table lists the new verb (`rg -F 'loom stage units amend'` returns nothing in skills/ and agents/). For plan 5: none.

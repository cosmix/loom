# file-shape / T9: CLI types, daemon server, user config

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md` (the rules for the three jobs). Both come before this file.

## Goal

Five single-caller fragments of the CLI types disappear into their parents, the ledger row of `dispatch` and the daemon's long argument list are retired, and the CLI types of `loom init`, `loom handoff` and `loom clean` take the args-struct form the other commands already use. The daemon's `run_server` row is retired. The command line (flags, help text, exit codes) is unchanged.

## Files owned

`src/cli/**`, `src/daemon/**`, `src/user_config/**`. Delete `src/cli/types_target.rs`, `src/cli/types_project.rs`, `src/cli/types_status_web.rs`, `src/cli/types_stage_review.rs`, `src/cli/types_stage_contracts.rs`. You edit no file outside these globs. `src/commands/knowledge/context.rs` (T7) changes `context` to the signature pinned below; `src/completions/**` and `src/relay/**` belong to T11.

## Read only

`tests/file_shape_contracts.rs` (frozen). `src/orchestrator/core/orchestrator.rs` (`OrchestratorConfig` and its `Default`).

## Pinned across units

T7 owns `src/commands/knowledge/context.rs` and changes it to `pub fn context(args: KnowledgeContextArgs) -> Result<()>`, with `use crate::cli::KnowledgeContextArgs;`. `KnowledgeContextArgs` is the existing struct in `src/cli/types_memory.rs` with public fields `stage: Option<String>`, `query: String`, `budget_tokens: usize`, `scope: String`, `require_id: Vec<String>`, `history: bool`, `require_compact: bool`, `explain: bool`, `json: bool`. You export it from `src/cli/mod.rs` and change its one caller. Until T7's edit is merged `cargo check` reports a mismatch at that one call; every other error is yours.

## Re-derive before starting

Earlier stages changed `src/cli/dispatch.rs` (cache policy, `loom hook run`, the skill index move), `src/daemon/server/**` and `OrchestratorConfig` (the daemon builder already ends in `..defaults`). From `loom/`:

```bash
rg -n '^(file|function) src/(cli|daemon|user_config)/' maintainability-baseline.txt
rg -n 'too_many_arguments' src/cli src/daemon src/user_config
fd 'types_(target|project|status_web|stage_review|stage_contracts)' src
wc -l src/cli/types.rs src/cli/types_stage.rs src/cli/types_runtime.rs src/cli/dispatch.rs src/daemon/server/lifecycle.rs src/daemon/server/orchestrator.rs
cargo test --test maintainability 2>&1 | rg 'src/(cli|daemon)'
```

A row your commands no longer show is done.

The help text of ten commands is the proof that the `Init`, `Handoff` and `Clean` variant change keeps the command line intact. The main agent saved it before the wave, from the untouched tree, into `$LOOM_SCRATCH_DIR/file-shape-help-before/` as `root.txt` (`--help`), `init.txt`, `clean.txt`, `handoff.txt`, `status.txt`, `stage.txt`, `stage-contracts.txt`, `stage-review.txt`, `project.txt` and `target.txt` (each `<command> --help`). Do not run `cargo run` for it: the tree does not compile while other units edit. Read the clap attributes you copy; the main agent runs `diff -r` between that directory and a fresh capture after the wave.

## Steps

1. `src/cli/types_runtime.rs`: define in it `StatusWebArgs` (with `resolved_host`) and `pub(in crate::cli) fn parse_web_host` copied from `types_status_web.rs` (it is `pub fn` there; `types.rs` re-exports it with `pub(super) use runtime::parse_web_host;`, which has the reach of `crate::cli`, so the function needs that reach too), above `StatusArgs`. The `//!` header of the fragment becomes the `///` doc it already has on the struct. Add `use std::net::{IpAddr, Ipv4Addr};` and delete `use super::status_web::StatusWebArgs;`. In `src/cli/types.rs` replace the `mod status_web;` block and `pub(super) use status_web::parse_web_host;` with `pub(super) use runtime::parse_web_host;` (`types_ops.rs` keeps `use super::types::parse_web_host;`). Delete `types_status_web.rs`.
2. `src/cli/types.rs`: define `ProjectCommands` and `TargetCommands` in it, in place of the `mod project;` and `mod target;` blocks and their `pub use` lines, with the derives and every doc comment copied; the fragment `//!` headers become `///` on the enum. Add `use std::path::PathBuf;`. Delete `types_project.rs` and `types_target.rs`.
3. `src/cli/types_stage.rs`: define `ContractsCommands` and `ReviewCommands` in it in place of `mod contracts;`, `mod review;` and their `pub use` lines (the `types_stage_contracts.rs` and `types_stage_review.rs` bodies copied verbatim; their `//!` headers become `///` on the enum). `clap_id_validator` is already imported. Paths `super::types_stage::ContractsCommands` and `ReviewCommands` stay valid for `dispatch_stage.rs`. The file ends near 371 lines; the moved text is already formatted, so `cargo fmt` does not grow it. If it passes 395 lines, stop this item, leave both fragments, and say so in the report. Delete the two fragment files.
4. Args structs. In `src/cli/types_runtime.rs` add `InitArgs { plan_path: String, clean: bool, no_repair: bool }`, `HandoffArgs { stage: Option<String>, session: Option<String>, trigger: String, message: Option<String> }` and `CleanArgs { all: bool, worktrees: bool, sessions: bool, state: bool }`, each `#[derive(Args)]` with public fields, with the field docs and `#[arg(...)]` attributes copied from today's `Commands::Init`, `Commands::Handoff` and `Commands::Clean` variants (`clap_id_validator` needs importing for `HandoffArgs::stage`). In `Commands` the variants become `Init(InitArgs)`, `Handoff(HandoffArgs)`, `Clean(CleanArgs)`, keeping the variant doc comments. Re-export the three beside `RunArgs` in `types.rs` (`pub use runtime::{CleanArgs, CompletionsArgs, HandoffArgs, InitArgs, RunArgs, StatusArgs};`). Update the `//!` of `types_runtime.rs` to name the new contents.
5. `src/cli/dispatch.rs` `dispatch`: the three arms become `Commands::Init(args) => dispatch_init(args)`, `Commands::Handoff(args) => dispatch_handoff(args)`, `Commands::Clean(args) => dispatch_clean(args)`. Add the three private functions beside `dispatch_project`: `dispatch_init(args: InitArgs)` calling `init::execute(Some(PathBuf::from(args.plan_path)), args.clean, args.no_repair)`, `dispatch_handoff(args: HandoffArgs)` calling `handoff::create::execute(args.stage, args.session, args.trigger, args.message)`, `dispatch_clean(args: CleanArgs)` calling `clean::execute(args.all, args.worktrees, args.sessions, args.state)`. Add the three types to the `use super::types::{..}` list. Skip step 4 and this step when `dispatch` has no ledger row and is 46 lines or fewer already.
6. Knowledge context: in `src/cli/mod.rs` make the export `pub(crate) use types_memory::{AnnotateArgs, BootstrapArgs, KnowledgeContextArgs};`. In `dispatch.rs` the arm becomes `KnowledgeCommands::Context(args) => knowledge::context::context(args)`; delete `dispatch_knowledge_context` and `use super::types_memory::KnowledgeContextArgs;`.
7. `src/daemon/server/lifecycle.rs` `run_server`: extract `bind_control_socket(&self) -> Result<UnixListener>` (socket-path length check, umask `0o077` around `bind`, `0o600` permissions; both `SAFETY` comments move with it) and `start_server_threads(&self, lock_identity: Option<LockIdentity>, ready: OwnedFd) -> Result<ServerThreads>` (token tracker, `spawn_orchestrator` with `stop_and_join` on error, the ready byte, the `ServerThreads` literal). `LockIdentity::of_file_or_warn(&lock_guard)` stays the first statement of `run_server`; then `let listener = self.bind_control_socket()?;`, then `self.was_running.store(true, Ordering::SeqCst)`, then `set_nonblocking`, then `start_server_threads`; the order of side effects is unchanged.
8. `src/daemon/server/orchestrator.rs` `orchestrator_config` (8 parameters, signature unchanged by earlier stages): add a private `struct PlanInputs { repo_root: PathBuf, base_branch: Option<String>, sandbox: SandboxConfig, plan_id: Option<String> }`, built in `initialize_orchestrator`. New signature: `orchestrator_config(daemon_config: &DaemonConfig, work_dir: &Path, plan: PlanInputs, shutdown_flag: Arc<AtomicBool>, lock_identity: Option<LockIdentity>) -> OrchestratorConfig`. Keep the body's `..defaults` form as the orchestrator-core stage left it; only the source of each field changes. Delete the allow and its imports that become unused.

## Traps

- Leave `src/daemon/server/client.rs`, `client_dispatch.rs`, `client_write.rs`, `src/cli/types_stage_complete.rs` and `src/user_config/plan_authoring.rs` alone: none is in the contract list and merging them passes 400 lines.
- A `#[derive(Args)]` tuple variant must render the same `--help` text and argument ids as the struct variant; the main agent diffs the ten help outputs against the saved capture after the wave and the diff is empty. A moved enum must keep its `#[command]` attributes and variant docs.
- The `Init`, `Handoff` and `Clean` variants are matched only in `dispatch.rs`; `rg 'Commands::(Init|Clean|Handoff)' src tests` confirms it.
- `src/cli/mod.rs` declares `types_memory` privately; the `pub(crate) use` line is the only path T7 and `src/commands/knowledge/annotate.rs` use.
- Knowledge mistake "Moving helpers changed module visibility": `parse_web_host` keeps reach of `crate::cli` (`pub(in crate::cli)`; a plain `pub(super)` inside `types_runtime.rs` reaches only `types` and the re-export in `types.rs` would not compile); `types_ops.rs` imports it through `types`. Rebuild with `cargo build --all-targets` once the tree compiles.
- Ledger: no row of `maintainability-baseline.txt` names a function that moves in this unit besides the rows this brief retires (checked for the CLI type files and `src/daemon/server/lifecycle.rs`). Re-run `rg -n '<path>' maintainability-baseline.txt` for each file you move or rename; a function with a row keeps under 50 lines at its new path.

## Done when

No production ledger row names a file under your globs; the five fragment files are gone; `rg too_many_arguments src/cli src/daemon src/user_config` is empty; the help diff the main agent runs after the wave is empty. Contracts `single-caller-fragments-are-merged`, `production-ledger-rows-are-retired` and `no-too-many-arguments-allow` can pass for these paths.

## Proof

```bash
cd loom
cargo build --all-targets
cargo test --lib -- cli:: user_config::
cargo test --lib daemon::server::
cargo test --test maintainability 2>&1 | rg 'src/(cli|daemon)'
```

`daemon::server::` tests bind Unix sockets: compile them, run what the sandbox allows, and report what was refused.

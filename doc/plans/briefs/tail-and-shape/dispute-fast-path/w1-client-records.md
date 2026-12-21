Read doc/plans/briefs/tail-and-shape/common.md first.

# w1-client-records: a contract dispute names its contracts itself (A1) and a relayed filing is recorded for the wait (A2, record side)

Lane: codex terra, effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. Make no git operation and write nothing under `.loom/`. Estimated about 30 minutes. One unit, two parts that need no design decision and share no file: Part A (steps 1 to 7) is the contract set of `loom stage dispute-contract`; Part B (its steps 1 to 4) is the record of relayed filings that the verdict wait and the Stop hook read. About 15 files and about 14 tests: if the unit times out, the partial tree and its report show where to cut, Part A first.

## Problem

Part A. `loom stage dispute-contract` refuses a filing whose `--replacement` file holds a contract the filing does not name ("changes contracts this filing does not dispute"). In the stage that motivated this plan the session hit that refusal twice and lost 40 minutes. The client already has the data to fix the filing: the freeze record's file map and the stage's `contracts`. After this change the client adds every current contract a replaced file holds, prints the set it files, and a refusal whose fix is a change of arguments ends with the complete corrected command.

Part B. In a stage session every `loom stage dispute-*` command travels as a relay ticket that the PostToolUse hook files after the command has exited (`relay/emit.rs::emit_ticket`, `commands/stage/dispute_transport.rs::send_via_relay`). `loom stage verdict --wait` refuses with "no open dispute" until the daemon has applied that filing, so a session must run `loom request status <id> --wait 90` in between, and one that skips it, or whose filing the daemon refused, is told to end its turn and is replaced. After this change the dispute command records its relayed filing in the verdict-wait round file (w2 adds the call), the verdict wait (w3) treats a recorded filing still in flight as something to wait for, and a refused filing is reported with the reason and the complete command to run again. You write what both read: the round file's record of filings, `record_filing`, `has_filing_in_flight`, `check_filings` and the two report texts.

## Files you own

Part A:

- `loom/src/verify/contracts/record_view.rs`
- `loom/src/verify/contracts/record_view_tests.rs`
- `loom/src/verify/contracts/store.rs` (one re-export line only)
- `loom/src/commands/stage/dispute_kinds.rs`
- `loom/src/commands/stage/dispute_replacement_tests.rs`
- `loom/src/cli/types_stage_disputes.rs` (the `--contract` attribute of `DisputeContractArgs` and its doc comment only)
- `loom/src/cli/types_stage_disputes_tests.rs`

Part B:

- `loom/src/commands/stage/verdict_wait/round.rs`
- `loom/src/commands/stage/verdict_wait/filings.rs` (new; the orchestrator created it holding one `//!` line and declared `mod filings;` in `verdict_wait.rs`)
- `loom/src/commands/stage/verdict_wait/refusals.rs` (new; same)
- `loom/src/commands/stage/verdict_wait/filings_tests.rs` (new; same, declared `#[cfg(test)] mod filings_tests;`)

The stage's frozen contract files `loom/src/verify/contracts/dispute_expand_contract_tests.rs` and `loom/src/commands/stage/verdict_filing_contract_tests.rs` are read-only for you. They call `crate::verify::contracts::store::expand_contract_ids` and `record_filing` with the signatures below. Never edit `verdict_wait.rs`, `verdict_wait/report.rs`, `verdict_wait/held.rs`, `verdict_wait/tests.rs` or `commands/stage/mod.rs` (w3 and w7 own them): w3 adds the re-exports of `record_filing` and `has_filing_in_flight` once your functions exist.

## Read-only context

Part A:

- `record_view.rs`: `contract_files(record, contracts) -> BTreeMap<String, String>` (contract id to the file that holds it, current contracts only), `pub(crate) fn contracts_held_by(record: Option<&FreezeRecord>, contracts: &[ContractSpec], files: &[&str]) -> Vec<String>`, `pub(crate) fn undisputed_refusal(...)`, `contract_flags`. Read the whole file first; it is 158 lines at e15c51f46.
- `store.rs`: the line `pub(crate) use super::record_view::{trial_filing_line, undisputed_refusal};`. `record_view` is a private module, so every outside caller reaches it through this re-export.
- `stage_service/dispute_admission.rs::check_disputes_every_contract_of` calls `undisputed_refusal`. Admission stays as it is: do not touch that file, and keep `undisputed_refusal` with its text.
- `dispute_kinds.rs`: `file_dispute`, `snapshot` (the `DisputeTarget::Contract` arm), `check_names_every_contract`, `parse_replacements`, `read_replacements`, `read_replacement`, `ensure_fits_ticket`.
- `cli/types_stage_disputes.rs::DisputeContractArgs`: `--contract` is `#[arg(long = "contract", required = true, num_args = 1..)]` at the stage base, so a filing without it never reaches `file_dispute`. Step 6 makes it optional when a `--replacement` is given (the doctrine teaches `loom stage dispute-contract <stage-id> --replacement <file>=<path> --reason ...` with no `--contract`). `cli/types_stage_disputes_tests.rs` shows how a test parses the CLI (`Cli::try_parse_from`); `cli/dispatch_stage.rs::each_replacement_flag_takes_exactly_one_value` parses this command and must keep passing unchanged.
- `shell_words` is a dependency of the crate (`plan/schema/host_paths/commands.rs` uses `shell_words::split`); use `shell_words::join` to quote a command line.

Part B:

- `verdict_wait/round.rs`: `Round`, `Record` (`deny_unknown_fields`), `ROUND_FILE`, `ROUND_VERSION`, `load_or_new`, `save` (temp file then rename), `remove`, `add`, `ids`, `is_empty`.
- `verdict_wait.rs` (373 lines at eb75f61ec): `WaitRequest` (`work_dir`, `scratch_dir`, `stage_id`, `session_id`, `timeout`), `WaitOutcome`. You only read them; w3 edits the file.
- `verdict_wait/refused_filing.rs::latest_refused` reads the session's inbox ledger for the latest refused `file-dispute` and returns `RefusedFiling { id, reason }`. It serves a filing nothing recorded and stays as it is; the type below is a different one for recorded filings.
- `fs/inbox/status.rs::request_status(work_dir, session_id, id) -> Result<RequestStatus>` with `RelayedAwaitingDaemon`, `Applying`, `Applied`, `Refused { reason }`, `UnknownAfterRestart`, `NotFound`. `commands/request/status.rs::resolve_status` shows how `loom request status` reads it and how a ticket the hook never took shows as `<scratch>/<id>.req`.
- `fs/inbox/paths.rs::validate_request_id`, `fs/inbox/write.rs::write_entry` and `InboxEntry`, `fs/inbox/ledger.rs::{append_ledger, LedgerRecord, LedgerOutcome}`: the test fixtures use these.
- `stage_service/receipts.rs::remember`: a filing stores `request_receipts[<key>] = <dispute id>` in the stage write that publishes the dispute. Read `orchestrator/core/inbox_drain/**` for the `FileDispute` and `Dispute` request kinds to learn whether the key is the relay request id.
- `models::dispute::{strip_control, truncate_to_byte_limit}`.
- `verdict_wait/tests.rs::Fixture` shows how a test builds a stage, a session and a scratch directory; read it and copy the few lines you need into `filings_tests.rs` (the file is w3's, and its helpers are private).

## What to build

Order: steps 1 and 2 first, then Part B step 1, and compile (`cargo check --manifest-path loom/Cargo.toml --lib`) after each: the frozen contract files call `expand_contract_ids` and `record_filing`, w2 calls `record_filing` and `has_filing_in_flight`, and no worker of this stage can build the test profile until they exist. Then steps 3 to 7, then Part B steps 2 to 4.

### Part A: the contract set

1. In `record_view.rs` add, after `contracts_held_by`:

   ```rust
   /// `named` in its order, then every other current contract any of `files`
   /// holds, in [`contract_files`] order; each id once.
   pub(crate) fn expand_contract_ids(
       record: Option<&FreezeRecord>,
       contracts: &[ContractSpec],
       named: &[String],
       files: &[&str],
   ) -> Vec<String>
   ```

   Build it on `contracts_held_by`. A named id the stage no longer lists stays in the result (admission refuses it with its own message). A duplicate in `named` stays as the agent wrote it (admission refuses "named twice"). `named` may be empty (step 6): the result is then the contracts the files hold.

   In the same file, the doc comment of `undisputed_refusal` ends "The daemon's admission and the client's precheck share this text."; step 3 deletes the precheck, so the sentence becomes "The daemon's admission refuses with this text."

   Write steps 1 and 2 first and compile (`cargo check --manifest-path loom/Cargo.toml --lib`): the stage's frozen contract file calls `expand_contract_ids`, and no worker of this stage can build the test profile until it exists.
2. In `store.rs` extend the existing re-export to `pub(crate) use super::record_view::{expand_contract_ids, trial_filing_line, undisputed_refusal};`. Change nothing else in `store.rs`.
3. In `dispute_kinds.rs`, replace `check_names_every_contract` with:

   ```rust
   /// The contract ids to file: `named` plus every current contract a replaced
   /// file holds. Without replacements, or without a freeze record (the daemon
   /// then decides alone), `named` unchanged. Prints the set and the files to
   /// stderr when there are replacements.
   fn expand_named_contracts(
       work_dir: &Path,
       stage_id: &str,
       named: Vec<String>,
       files: &[(String, PathBuf)],
   ) -> Result<Vec<String>>
   ```

   When the result is empty (no `--contract` was given and no replaced file holds a current contract, or no freeze record exists), return an error and send nothing. Its text, backticks included:

   ```text
   the filing names no contract, and no replaced file holds a current contract of stage <stage_id>: name each disputed contract with `--contract <id>`
   ```

   Delete `check_names_every_contract`; after the expansion it can no longer refuse anything. Remove the `undisputed_refusal` import from `dispute_kinds.rs` and import `expand_contract_ids` and `load_freeze` from `crate::verify::contracts::store`.
   The stderr line, written with `eprintln!`, reads exactly:
   `Disputing contracts <ids joined by ", "> with replacements for <files joined by ", ">.`
   followed, only when the expansion added ids, by a second line:
   `Added <added ids joined by ", ">: a replaced file holds them, and one filing disputes every contract of a replaced file.`
   Stdout gets nothing new: in relay mode the relay line must stay the last stdout line (`relay/emit.rs::emit_ticket`).
4. In `snapshot`, the `Contract` arm becomes: parse the replacements, call `expand_named_contracts`, then `read_replacements` as at the stage base.
5. Corrected command lines. Add

   ```rust
   /// `loom stage dispute-contract` with exactly these arguments, quoted for a
   /// POSIX shell.
   fn dispute_contract_command(stage_id: &str, contract_ids: &[String], replacements: &[String], reason: &str) -> String
   ```

   It returns `"loom " + shell_words::join([...])` over `stage dispute-contract <stage> --contract <id>... --replacement <value>... --reason <reason>`, each `--contract` and `--replacement` repeated per value. Use it in two refusals, each of which must end with the corrected command as its last line:
   - The ticket-size refusal in `ensure_fits_ticket`. Its signature becomes `ensure_fits_ticket(work_dir: &Path, stage_id: &str, kind: &DisputeKind, raw_replacements: &[String], reason: &str, evidence_commit: Option<&String>) -> Result<()>`. `file_dispute` moves `filing.target` into `snapshot`, so clone the raw values first: `let raw_replacements = match &filing.target { DisputeTarget::Contract { replacements, .. } => replacements.clone(), _ => Vec::new() };`, then pass `&work_dir`, `&filing.stage_id`, `&kind`, `&raw_replacements`, `&filing.reason` and `filing.evidence_commit.as_ref()` (`stage_id` and `reason` are not moved). The expanded contract ids are the `contract_ids` of the `DisputeKind::Contract` it receives. Load the freeze record and the stage only on the refusal path, to call `contracts_held_by` per file. After the stage base's text add `\nFile one dispute per replaced file:` and then one line per raw replacement value, each the command with that one `--replacement` and, as its `--contract` values, the ids `contracts_held_by` returns for that file (the expanded ids when the file holds none, as a harness file does).
   - A replacement path inside the stage worktree (`read_replacement` refuses it with "lies inside the stage worktree"). Do not change `read_replacement` or `read_replacements`: `commands/verify_relay.rs` (another stage's territory) imports `read_replacements`, which calls `read_replacement`. In `snapshot`, when `read_replacements` fails with that message and `LOOM_SCRATCH_DIR` is set and non-empty, add two lines: `Copy it out and file again:` then `cp <quoted path> <quoted $LOOM_SCRATCH_DIR/<file name>> && <corrected command>`, where the corrected command names the copy's path in that `--replacement` value. Without `LOOM_SCRATCH_DIR`, keep the stage base's text. Detect the case with a typed check, not by matching text: resolve each replacement path with `canonicalize` and compare with `stage_worktree_root` before calling `read_replacements`, the way `read_replacement` does.
   Every other refusal keeps its text: a malformed value, a file named twice, an unreadable or non-UTF-8 file has no correction the client can derive.
6. `--contract` optional with a replacement. In `cli/types_stage_disputes.rs`, the attribute of `DisputeContractArgs::contract` becomes `#[arg(long = "contract", required_unless_present = "replacement", num_args = 1..)]` (the same spelling `cli/types_stage_complete.rs` uses). Its doc comment becomes: "Id of a frozen contract, as `loom stage contracts show` lists it. Optional when a `--replacement` is given: loom adds every contract a replaced file holds." Change nothing else in that file; `From<DisputeContractArgs> for DisputeFiling` already passes an empty list through.
7. Keep `dispute_kinds.rs` under 400 lines and every function under 50 lines.

### Part B: recorded filings

1. Recorded filings.
   - `round.rs`: `Record` gains `#[serde(default)] filings: BTreeMap<String, String>` (relay request id to the command line that filed it). `ROUND_VERSION` becomes 2; a version-1 file then loads as an empty round, which `load_or_new` already does for a version mismatch. Add `pub(super) fn filings(&self) -> &BTreeMap<String, String>`, `pub(super) fn add_filing(&mut self, id: &str, command: &str) -> Result<()>` and `pub(super) fn settle_filing(&mut self, id: &str)`. `is_empty` keeps meaning "no dispute id".
   - `filings.rs`: `pub(crate) fn record_filing(scratch_dir: &Path, stage_id: &str, session_id: &str, request_id: &str, command_line: &str) -> anyhow::Result<()>`. It validates `request_id` with `validate_request_id`, loads the round with `Round::load_or_new`, adds the filing and saves. The command is stored as `truncate_to_byte_limit(&strip_control(command_line, &[]), 2048)`. A round holds at most `MAX_FILINGS = 16`; the 17th is an error. A request id already recorded is replaced, never duplicated.
   - `filings.rs`: `pub(crate) fn has_filing_in_flight(work_dir: &Path, scratch_dir: &Path, stage_id: &str, session_id: &str) -> bool`. It loads the round read-only (no save, no settling) and returns true when a recorded filing's `request_status` is `RelayedAwaitingDaemon` or `Applying`. A missing round file, a round of another stage or session, or any error returns false: the Stop hook fails open.
2. Reading recorded filings, in `filings.rs`:

   ```rust
   pub(super) struct RecordedRefusal { pub id: String, pub reason: String, pub command: String }
   pub(super) struct FilingCheck { pub in_flight: Vec<String>, pub refused: Vec<RecordedRefusal> }
   /// Classify every filing the round records and settle the finished ones:
   /// a filed one leaves the round and adds its dispute id when the stage's
   /// receipts name it; a refused one leaves the round and is returned.
   pub(super) fn check_filings(request: &WaitRequest<'_>, round: &mut Round, stage: &Stage) -> Result<FilingCheck>
   ```

   Per recorded id, from `request_status(request.work_dir, request.session_id, id)`:
   - `RelayedAwaitingDaemon` or `Applying`: in flight.
   - `Applied`: settled; when `stage.tally.request_receipts` maps the id to a dispute id, add that id to the round. If your reading of `orchestrator/core/inbox_drain/**` shows the drain keys receipts by something other than the relay request id, add nothing here (the open-dispute scan still finds a dispute without a verdict) and say so in your report.
   - `Refused { reason }`: settled and refused with that reason.
   - `UnknownAfterRestart`: settled and refused with "the daemon restarted while it applied this filing; if no dispute of it is open, file it again".
   - `NotFound` with `request.scratch_dir.join(format!("{id}.req"))` a file: settled and refused with "its relay line never reached the relay hook, so it was never filed; run the command alone, in the foreground, with stdout unfiltered".
   - `NotFound` otherwise: settled and refused with "loom has no record of this filing".
   - An `Err` from `request_status` (an unreadable ledger): in flight. The call's deadline still ends the wait, and the next call reads it again.

3. Texts, in `refusals.rs`. Strip control characters from every reason (`strip_control(.., &[])`); the command was stripped when recorded.

   - `pub(super) fn refused_filings(stage_id: &str, refused: &[RecordedRefusal]) -> String`:

     ```text
     refused: no open dispute: the daemon refused your dispute filing.
       filing <first 8 chars of id>: <reason>
     Fix what each refusal names, then file again with:
     <command of the first refused filing>
     <command of the second refused filing>
     ```

     The last line is always a complete command. Name `stage_id` nowhere else in it.

   - `pub(super) fn refusal_section(refused: &[RecordedRefusal]) -> String`: empty for none; else `the daemon refused filing <short id>: <reason>. Fix it and file again with:\n  <command>\n` per filing.

4. Keep every file under 400 lines and every function under 50 lines. Declare nothing in `verdict_wait.rs`.

## Tests to write

Part A:

The plan's integration-verify stage requires `a_filing_naming_one_contract_files_every_contract_of_the_replaced_file` by name (its acceptance checks `a_filing_naming_one_contract_files_every_contract_of_the_replaced_file ... ok`): the name is pinned there and must not change.

In `record_view_tests.rs` (the module is `verify::contracts::record_view::tests`):

- `expansion_adds_every_contract_the_replaced_file_holds`: a record and stage where `tests/a.rs` holds `a1` and `a2` and `tests/b.rs` holds `b1`; named `["a2"]`, files `["tests/a.rs"]` gives `["a2", "a1"]`; `b1` is absent.
- `expansion_without_files_is_the_named_list`: files empty gives `named` unchanged.
- `expansion_keeps_a_named_id_the_stage_no_longer_lists`.

In `dispute_replacement_tests.rs`: the tests `a_filing_leaving_a_replaced_files_contract_out_is_refused_before_sending` and `a_filing_naming_every_contract_of_the_replaced_file_passes_the_precheck` pin the client refusal this stage removes (commit 8da9396e8). The same file calls `ensure_fits_ticket` in its old three-argument form in six places at 3d7d3271f (in `a_replacement_within_the_byte_bound_can_still_exceed_the_ticket_bound`, `a_plain_30_kib_replacement_fits_the_ticket`, `a_dispute_without_a_replacement_is_never_measured`, `several_contracts_and_replacements_all_reach_the_ticket_payload` and `replacements_that_fit_alone_but_not_together_are_refused_and_split_by_file`): update every call to the six-argument signature of step 5 (the work directory, the stage id, the kind, the raw replacement values or an empty slice where the test has none, the reason and `None`), give a test that has no work directory one, and change no assertion on a text that exists today. Then replace the two precheck tests, keeping the helpers `freeze_two_contracts` and `filing`:

- `a_filing_naming_one_contract_files_every_contract_of_the_replaced_file`: name one of the two contracts the frozen file holds; the returned `DisputeKind::Contract` holds both ids, the named one first.
- `a_filing_without_a_freeze_record_keeps_the_named_contracts`.
- `a_ticket_size_refusal_ends_with_one_command_per_file`: extend `replacements_that_fit_alone_but_not_together_are_refused_and_split_by_file`'s scenario; the error text's last two lines start with `loom stage dispute-contract` and each names one `--replacement`.
- `dispute_contract_command_quotes_a_reason_with_spaces_and_quotes`: `shell_words::split` of the result gives back the arguments.
- `a_filing_without_contracts_files_every_contract_of_the_replaced_file`: no contract named, one replacement of the file that holds both contracts: the returned `DisputeKind::Contract` holds both ids in id order.
- `a_filing_naming_no_contract_whose_files_hold_none_is_refused`: no contract named, a replacement of a file that holds no contract: the error text of step 3.

In `cli/types_stage_disputes_tests.rs` (module `cli::types_stage_disputes::tests`):

- `dispute_contract_parses_a_replacement_without_a_contract`: `loom stage dispute-contract s1 --replacement x=1 --reason r` parses, with `contract` empty.
- `dispute_contract_without_a_contract_or_a_replacement_is_refused`: `loom stage dispute-contract s1 --reason r` is an error.

These two replacements change assertions in a test file that exists at the stage base: the stage's INTEGRITY line expects that event.

Part B, in `filings_tests.rs` (module `commands::stage::verdict_wait::filings_tests`):

- `record_filing_keeps_one_entry_per_id_and_at_most_sixteen`.
- `a_version_one_round_file_loads_empty`.
- `has_filing_in_flight_reads_without_settling`: a recorded filing with an inbox entry gives true and leaves the round file byte for byte unchanged; a refused one gives false; no round file gives false.
- `a_filed_recording_adds_its_dispute_to_the_round`: ledger `Applied` for the id, the stage's receipts map the id to dispute 1: the round holds 1 and the filing left it (write it only when the drain keys receipts by the relay request id).
- `a_refused_recording_leaves_the_round_with_its_reason`: ledger `Refused` with reason "frozen file changed": `check_filings` returns it with the recorded command and the round no longer holds the filing.
- `a_stranded_ticket_is_reported_as_never_filed`: `<id>.req` in the scratch directory and no inbox entry.
- `the_refusal_text_ends_with_the_first_commands_in_order`: `refused_filings` for two refusals ends with both commands, one per line, and holds the reason once per filing; `refusal_section` is empty for none and strips an escape character from a reason.

## Check before reporting

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 <each file you own>
```

You run no tests (a codex unit runs no fixture-backed tests). The orchestrator runs `cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::record_view`, `--lib commands::stage::dispute_kinds`, `--lib verify::contracts::dispute_expand`, `--lib commands::stage::verdict_wait::filings`, `--lib cli::types_stage_disputes`, `--lib cli::dispatch_stage` and `--test maintainability` after you return. The `--profile test` check fails in files of other workers until they have written their pinned items (w2 a `pub(crate)` `block_line`, w4 `slot_for`); an error only in a file you do not own is not yours: name it in your report.

## Traps

- `contract_files` returns a `BTreeMap` keyed by contract id: "in contract_files order" means sorted by id. Do not sort `named`.
- Never print to stdout before the relay line; a relayed filing whose relay line is not the last stdout line is never filed (knowledge: "`loom check` Run in the Background Strands Its Request").
- Do not touch `stage_service/dispute_admission.rs`, `host_verify/wait_report.rs` or any file under `cli/` other than `types_stage_disputes.rs` and `types_stage_disputes_tests.rs`.
- `cargo fmt` over the whole crate is the orchestrator's job; format only your files.
- `Round` writes go through `save` (temp file then rename) only; the file is in the session's scratch directory, which a crashed call may leave behind.
- A reader that acts on "nothing is open" must also count work not yet published: a filing in flight is such work (`mistakes/adjudication-autonomy-deadlock.md`, "Keeping a Waiting Session Opened Three Wrong Retire and Resume Paths").
- `format!` with literal braces needs them doubled; a backtick-quoted CLI placeholder in a doc comment stays in backticks.
- Do not edit `dispute_transport.rs` or `dispute_next_step.rs` (w2) or `verdict_wait.rs` (w3).

## Report

The files you changed, the exact stderr lines and refusal endings of Part A, whether the drain keys receipts by the relay request id (file:line), the exact texts of `refused_filings` and `refusal_section`, and anything you could not settle.

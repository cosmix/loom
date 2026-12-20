# w5-agy-surface: constants, model table, path lookup, lane verdict, registration

Tier: haiku (`loom-software-developer`). You are a leaf worker: spawn no subagents, run no git,
touch only the files you own. Every decision is settled below; if you meet one that is not, stop
and report it. Read doc/plans/briefs/agy-support/common.md section 4 (the names and values you
write) and the stage description's PUBLIC SURFACE first. The frozen contract files
loom/src/agy/contract_tests.rs, loom/src/native_worker/boundary/agy_contract_tests.rs and
loom/tests/agy_cli_contracts.rs are read-only.

## Files you own

- loom/src/lib.rs
- loom/src/agy/mod.rs, loom/src/agy/lane.rs, loom/src/agy/mod_tests.rs
- loom/src/commands/mod.rs
- loom/src/cli/mod.rs, loom/src/cli/types.rs, loom/src/cli/types_agy.rs, and the dispatch file
  that holds the main command match (loom/src/cli/dispatch*.rs; today dispatch.rs)

Read-only patterns: crate::codex::find_codex_path in loom/src/codex.rs, enum CodexLane and its
Default impl in loom/src/codex_backend.rs, loom/src/cli/types_docs.rs, the Commands::Docs
variant in cli/types.rs, fn dispatch_docs and the Commands::Docs arm in the dispatch file.
Locate each by symbol (rg -n 'fn find_codex_path|enum CodexLane|Commands::Docs|fn
dispatch_docs|Docs \{' loom/src); line numbers drift when sibling plans merge.

## Tasks

1. lib.rs: the contract session's scaffold may already have added a private `mod agy;` line
   (a #[cfg(test)] module link). Make it `pub mod agy;` and keep one declaration; if there
   is none, add pub mod agy; directly after the line pub mod agent_state; (rg -n
   '^pub mod agent_state;' loom/src/lib.rs), keeping the alphabetical order. A second
   declaration is E0428.
2. agy/mod.rs (the contract session may already have created it holding only
   #[cfg(test)] mod contract_tests;: keep that line):
   - //! doc line: "agy (Google Antigravity CLI): models, path lookup, lane verdict, loom-owned
     login and private run homes, launch descriptions and the confined one-shot runner."
   - The constants of common.md section 4 with those names and values, each pub with a one-line
     doc comment, plus AGY_CLI_MISSING and AGY_NOT_SIGNED_IN with the texts the stage
     description pins. AGY_SANDBOX_DOMAINS is [&str; 3] in the order
     daily-cloudcode-pa.googleapis.com, www.googleapis.com, oauth2.googleapis.com.
   - agy_efforts: AGY_MODEL_CARBON gives &["low", "medium", "high"]; AGY_MODEL_HELIUM and
     AGY_MODEL_NEON give AGY_EFFORTS; anything else gives &[].
   - resolve_agy_model: AGY_MODELS.iter().copied().find(|model| *model == id).
   - agy_model_id: Some(format!("{model}-{effort}")) when resolve_agy_model(model) is Some and
     agy_efforts(model) contains effort; else None.
   - find_agy_path: shaped like crate::codex::find_codex_path: which::which
     ("agy"), then dirs::home_dir()/.local/bin/agy, /usr/local/bin/agy,
     /opt/homebrew/bin/agy; the bail text names the four places checked.
   - Module lines: pub mod home; pub mod launch; pub mod print; pub(crate) mod lane;
     pub use lane::{agy_lane, AgyLane}; and #[cfg(test)] #[path = "mod_tests.rs"] mod tests;.
     home, launch and print are written by w3 and w4 at the same time; until their files exist
     a build fails on them, so build last.
3. agy/lane.rs: AgyLane with the derives pinned and impl Default giving Unavailable(String::new())
   (as impl Default for CodexLane in codex_backend.rs); lane_from as pinned; agy_lane():
   let cli_found = crate::agy::find_agy_path().is_ok(); if !cli_found return
   lane_from(false, Ok(()), false); let host =
   crate::native_worker::boundary::host_boundary_qualified(); if host is Err return
   lane_from(true, host, false); let signed = crate::agy::home::login_home()
   .is_ok_and(|home| crate::agy::home::signed_in(&home)); lane_from(true, Ok(()), signed).
   agy_lane starts no agy process and is called often (every signal, every lane probe): keep
   it to these three calls; host_boundary_qualified caches its own answer.
4. agy/mod_tests.rs: agy_efforts for each model and an unknown one; AGY_MODELS order;
   agy_model_id for every listed pair is Some and its text is "<model>-<effort>";
   lane_from for each branch (check the reason text, not only the variant). No contract
   covers the model table, so these cases are required here: agy_model_id is None for
   (gemini-4-carbon, xhigh) and for (gemini-4, high), Some("gemini-helium-xhigh") and
   Some("gemini-4-neon-low") for those pairs, and resolve_agy_model("gemini-4") is None (a
   shared effort list or a prefix match fails them).
5. CLI:
   - cli/types_agy.rs, written like cli/types_docs.rs:
     //! `loom agy` subcommands: sign agy in for loom and show its status.
     #[derive(Subcommand)] pub enum AgyCommands {
     /// Sign agy in for loom: a login of loom's own, apart from your agy login (opens agy login --no-browser)
     Login,
     /// Show the agy binary, whether loom's agy login is signed in, and the lane verdict
     Status { /// Also run one confined prompt (gemini-helium, effort low) and print its result
     #[arg(long)] live: bool } }
   - cli/mod.rs: mod types_agy; on the line after mod types_docs; (rg -n '^mod types_docs;'
     loom/src/cli/mod.rs).
   - cli/types.rs: pub use super::types_agy::AgyCommands; on the line after
     pub use super::types_docs::DocsCommands;, and, directly after the closing brace of the
     Docs { .. } variant of enum Commands (rg -n 'Docs \{' loom/src/cli/types.rs; the variant
     ends at its first following line that is exactly "    },"):
     /// Sign agy in for loom and show its status
     Agy { #[command(subcommand)] command: AgyCommands },
   - the dispatch file: locate the seam by symbol (rg 'fn dispatch_docs' and 'Commands::Docs'
     loom/src/cli); another plan may have moved the main match into
     loom/src/cli/dispatch_commands.rs, and the Commands::Agy arm goes wherever the match
     lives. Keep every line another plan added. Import AgyCommands with the others; add
     fn dispatch_agy(command: AgyCommands) -> Result<()> { match command {
     AgyCommands::Login => agy::run_agy_login(), AgyCommands::Status { live } =>
     agy::run_agy_status(live) } } after dispatch_docs, import commands::agy the way docs is
     imported, and the arm Commands::Agy { command } => dispatch_agy(command), after the
     Commands::Docs arm.
   - commands/mod.rs: pub mod agy; directly before the line pub mod ask; (rg -n '^pub mod ask;'
     loom/src/commands/mod.rs), keeping the alphabetical order.
   commands/agy/ is w3's; until it exists the dispatch line does not build.

## Checks

```bash
rustfmt --edition 2021 --check loom/src/lib.rs loom/src/agy/mod.rs loom/src/agy/lane.rs loom/src/agy/mod_tests.rs loom/src/commands/mod.rs loom/src/cli/mod.rs loom/src/cli/types.rs loom/src/cli/types_agy.rs loom/src/cli/dispatch.rs
cargo build --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib agy::tests
```

If the build fails only in files another worker owns, wait two minutes and build again; after
three tries report the error. Write logs to "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/w5-<step>.log".
Never run the full suite.

Record mistakes and surprises at once with loom memory note; never edit doc/loom/knowledge.
Report: files changed, each check with its result, anything unresolved.

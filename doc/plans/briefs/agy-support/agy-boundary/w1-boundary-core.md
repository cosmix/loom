# w1-boundary-core: provider launch description, Linux plan, host-only qualification

Tier: opus (`loom-senior-software-engineer`). You are a leaf worker: spawn no subagents, run no
git, touch only the files you own. Read doc/plans/briefs/agy-support/common.md first, then the
stage description's PUBLIC SURFACE and INVARIANTS (the signal), then this brief. The frozen
contract files loom/src/agy/contract_tests.rs,
loom/src/native_worker/boundary/agy_contract_tests.rs and loom/tests/agy_cli_contracts.rs are
read-only.

## Goal

BoundarySpec stops naming Codex. It carries a ProviderLaunch (program, args, package kind, home
kind, extra environment, protected worktree entries, writable worktree or not). There is no
extra writable directory: no consumer needs one. The Linux bubblewrap plan renders either home. The Codex launch keeps every argv
element, mount and environment variable it has today, in the same order. Host-only
qualification becomes callable without the Codex nesting probe.

## Files you own

- loom/src/native_worker/boundary/mod.rs
- loom/src/native_worker/boundary/launch_spec.rs (new)
- loom/src/native_worker/boundary/linux.rs
- loom/src/native_worker/boundary/linux_home.rs (new, required: the home binds, executable package, protected-name preparation and exposure checks live here)
- loom/src/native_worker/boundary/mounts.rs
- loom/src/native_worker/boundary/tmpdir.rs
- loom/src/native_worker/boundary/probe.rs
- loom/src/native_worker/boundary/probe_host.rs
- loom/src/native_worker/boundary/probe_tests.rs
- loom/src/native_worker/boundary/codex_home_tests.rs
- loom/src/native_worker/boundary/read_roots_contract_tests.rs
- loom/src/native_worker/boundary/agy_linux_tests.rs (new)
- loom/src/native_worker/supervisor/mod.rs
- loom/src/native_worker/supervisor/teardown.rs
- loom/src/native_worker/proxy/mod.rs

Read-only: native_worker/boundary/environment.rs (w2 owns it), native_worker/model.rs (the next
stage owns it), everything else. w2 owns macos.rs, macos_spec.rs, seatbelt_profile.rs,
private_root.rs and the new private_fs.rs; you declare private_fs in mod.rs, w2 writes it.

## Tasks, in this order

1. launch_spec.rs and BoundarySpec (other workers code against these from the start; do this
   first and build once):
   - Create launch_spec.rs with ProviderLaunch, PackageKind, HomeKind and
     ProviderLaunch::codex exactly as the stage description pins them, with doc comments. No
     cfg attribute on the module or its items. ProviderLaunch::codex takes its args from
     APP_SERVER_ARGS (mod.rs:195), which loses its cfg so launch_spec can use it on every host.
   - In mod.rs (:68-93) replace codex_home and codex_program with pub launch: ProviderLaunch and
     add BoundarySpec::codex(..) with the pinned signature (seven arguments; clippy allows
     seven). Move the codex_home doc text onto HomeKind::Codex.
   - mod.rs: declare mod launch_spec; with pub use launch_spec::{HomeKind, PackageKind,
     ProviderLaunch}; declare pub(crate) mod private_fs; (w2 creates the file; if it is not
     there yet when you build, wait for it rather than writing it); re-export
     host_boundary_qualified beside native_backend_qualified (mod.rs:49).
   - spawn (mod.rs:210): pass spec.launch.args on both platforms (macOS:
     macos::spawn_with_args(spec, &spec.launch.args); app_server_args() goes when nothing uses
     it).
   - Construction sites to change to BoundarySpec::codex: supervisor/mod.rs:283,
     codex_home_tests.rs:44, read_roots_contract_tests.rs:32. The macOS sites
     (seatbelt_profile_kernel_tests.rs:149, seatbelt_profile_kernel_cargo_tests.rs:53,
     probe_mac_fixture.rs:125) are w2's. rg 'codex_home|codex_program' in the boundary and
     supervisor trees for every other read of the removed fields and route each through
     spec.launch.
2. Linux plan (linux.rs Plan::real :62-96, command :172-219):
   - Keep these signatures and their behaviour: linux::Plan::payload(worktree, Option<&Path>,
    program, args), Plan::codex(..), spawn_payload and spawn_payload_with_codex_home. Their
    callers in tests.rs, tmp_tests.rs, probe_host_tests.rs, runtime_contract_tests.rs,
    scratch_tests.rs, supervisor/tests.rs and supervisor/teardown_tests.rs stay unedited.
  - Plan keeps one optional home and one package. Plan::real matches spec.launch.home:
     Codex keeps today's code path; Agy { run_dir } binds run_dir/.gemini read-write at
     <HOME>/.gemini, where HOME comes from the host environment (no HOME is an error), and
     leaves HOME unchanged in the boundary environment. The run dir's .gemini must be a real
     directory (mounts.rs entry() refuses a symlink).
   - Package: PackageKind::CodexRelease uses codex_package (mounts.rs:56) as today;
     PackageKind::Executable uses a new mounts::executable_package(program) that canonicalises,
     refuses a script with codex_launcher::is_script (message "agy workers need the native agy
     executable; <path> is a script"), and returns CodexPackage { program, root: program,
     helper_dir: None }, bound read-only at its own path. Keep the CodexPackage name.
   - argv after "--": the package program, then spec.launch.args (for Codex that is
     APP_SERVER_ARGS, so the argv does not change).
   - Worktree: mounts::worktree(command, w, claude) stays as it is as the Codex wrapper
     (claude selects the required .claude; .codex stays the one protected entry), so
     policy_tests.rs stays unedited. Add mounts::worktree_with(command, w, protected:
     &[String], require_claude: bool, writable: bool) for both providers and have the wrapper
     call it. Codex keeps its required .claude and binds each protected entry read-only when
     present (Codex passes [".codex"], so its order .loom, .git, .claude, .codex stays). For
     an agy launch .claude is not required; it is in the protected list. writable false binds
     the worktree with --ro-bind.
   - Protected names on a writable agy worktree: before mounts::worktree_with, a helper in
     linux_home.rs, prepare_protected(w: &Path, protected: &[String]) -> anyhow::Result<()>,
     opens w with O_DIRECTORY | O_NOFOLLOW and, for each protected name that is absent,
     mkdirat(w_fd, name, 0o755); an existing entry must be a real directory (a symlink or a
     file is refused with the existing require_dir message). worktree_with then binds every
     protected name read-only, so a worker cannot create .agents/hooks.json, .gemini/ or
     .codex/ content for the next run to load. It runs only for HomeKind::Agy with
     worktree_writable true (a read-only worktree needs no preparation); the Codex path does
     not call it, so the Codex argv does not change.
   - extra_env: appended after the environment() result (environment.rs:31 keeps its
     signature, so tests.rs:160 environment_is_an_allowlist stays as it is).
   - Exposure: an agy plan refuses any bind source (the worktree, read roots, stage cache
     root, package root) whose canonical path is the agy root (run_dir's grandparent,
     <loom user dir>/agy), contains it, or lies inside it; the one exception is the home bind
     run_dir/.gemini -> <HOME>/.gemini. Compare canonical paths (std::fs::canonicalize, falling
     back to the lexical absolute path for a missing one) with Path::starts_with in both
     directions, so a symlinked alias of the agy root is caught; the message is "agy boundary
     source <path> overlaps the agy root <root>". refuse_exposed_tmpdir (:313) adds ("the agy state directory",
     run_dir/.gemini) beside the Codex home entry; its message text stays. tmpdir.rs KNOWN needs
     no new option: the home bind is a plain --bind.
   - Put the home binds, the executable package, prepare_protected and the exposure checks in
     linux_home.rs (a #[path] child of linux, like linux_tests.rs at :348-350). No production
     function may pass 50 lines (FUNCTION_LINE_LIMIT in loom/tests/maintainability/scanner.rs;
     the stage's maintainability criterion enforces it): linux::command is at 48 lines and
     Plan::real at 35, so each provider branch is a helper in linux_home.rs
     (for example bind_provider_home, bind_extras) and neither function grows.
3. Qualification split (probe.rs):
   - Linux: split qualify_from (:115-128) into
     #[cfg(target_os = "linux")] pub(crate) fn qualify_host_from(probes: &impl HostProbes) ->
     Result<(), String> (bwrap --size gate, boundary, own pid namespace) and qualify_from =
     host then nesting_gate. HostProbes and Nesting become pub(crate) so the frozen contract
     can fake them. Keep every message and the SIZE_REQUIRED constant.
   - macOS: add qualify_macos_host_from (sandbox_exec, payload_boundary) and make
     qualify_macos_from call it, then codex_home_honoured.
   - pub fn host_boundary_qualified() -> Result<(), String> with its own OnceLock, the same
     test override branch as native_backend_qualified (:57-60), and on other hosts a new
     neutral constant UNSUPPORTED_HOST_NEUTRAL = "native workers need Linux or macOS" beside
     UNSUPPORTED_HOST (probe.rs:26). UNSUPPORTED_HOST keeps its Codex text for
     native_backend_qualified; the agy lane reason must not name Codex. Check that RealHost::boundary (probe_host.rs) needs no codex binary; if it does,
     give the host path a payload that does not.
   - Add Linux unit tests in probe_tests.rs: a fake whose nesting fails qualifies for the host
     and not for Codex.
4. Supervisor and proxy seams:
   - proxy/mod.rs: SOCKET_NAME (:166) and socket_dir (:172) become pub(crate).
   - teardown.rs: retire_recorded (:28) and stop_unrecorded (:92, the retirement of a
     boundary whose identity could not be recorded) become pub(crate); supervisor/mod.rs
     re-exports both with pub(crate) use teardown::{retire_recorded, stop_unrecorded}. The
     agy one-shot runner (w4) calls stop_unrecorded when identity_for fails, so both callers
     share one unrecorded retirement path; change nothing in its body. supervisor/mod.rs:283 uses
     BoundarySpec::codex and keeps crate::codex::CODEX_SANDBOX_DOMAINS. Nothing else in the
     supervisor changes: the next stage adds the provider dispatch there.
5. Tests you add (agy_linux_tests.rs, declared in mod.rs next to codex_home_tests with
   #[cfg(all(test, target_os = "linux"))]; fixture pattern RealFixture in
   codex_home_tests.rs:17-75 and the helpers of tests.rs:16-75):
   - an agy plan binds run_dir/.gemini at <home>/.gemini and binds nothing else from HOME or
     from the agy root (walk bind_sources; the frozen contract pins the same rule without
     needing bubblewrap);
   - the agy executable is bound read-only at its own path and a script is refused;
   - an existing W/.agents and W/.gemini are bound read-only; W/.claude is optional for agy;
   - worktree_writable false gives --ro-bind for the worktree;
   - the environment holds both AGY_ENV variables and HOME equals the host HOME;
   - agy_plan_refuses_agy_root_overlap: a read root or worktree that is the agy root, contains
     it (<tmp>/loom), lies inside it (<agy root>/home, <agy root>/runs/<other id>,
     <agy root>/leases), or reaches it through a symlinked alias, is refused with the overlap
     message; a disjoint read root and the run_dir/.gemini home bind are accepted;
   - agy_writable_launch_protects_absent_names: a writable agy launch over a worktree where
     .agents, .gemini, .codex and .claude are absent renders a --ro-bind for each and the four
     directories exist afterwards; a symlinked .agents is refused; a read-only agy launch
     creates none of them; the Codex plan over the same worktree creates nothing.
   Gate each on no_bwrap(..) like the existing argv tests.

## Traps (doc/loom/knowledge)

- The contract session's scaffold adds the out-of-line mod declaration of each frozen Rust
  contract file (boundary/mod.rs holds `#[cfg(test)] mod agy_contract_tests;`). Keep that
  line; add it only if it is absent, because a second declaration is E0428.
- The Linux agy bind is frozen by the contract agy-linux-plan-binds-only-the-run-home (a pure
  argv render over linux::Plan and linux::command). Your agy_linux_tests.rs boundary tests
  skip where bubblewrap cannot nest, so write the plan code to satisfy that contract.
- Outside your new files, probe_tests.rs gets added tests only; every other edit is the
  constructor change above.
- mistakes/plan-authoring.md, "A Native-Worker Plan Mounted the Operator's Whole ~/.codex
  Read-Write and Called It Parity": list every mount the agy plan makes and say for each what
  a worker can read or write through it. The loom boundary is the only enforcement for agy.
- mistakes/native-macos-delivery.md, "A Pinned Struct Gained a Field and a Construction Site
  Outside Every Owner Broke the Build": the BoundarySpec sites are listed above; read each
  edited file back before you report it changed.
- mistakes/visibility-and-reachability.md, "A Re-Export Whose Only Users Are macOS-Gated Breaks
  the Linux Build": host_boundary_qualified has users on every host; a helper used only by
  macOS code carries the macOS cfg.
- mistakes/native-macos-delivery.md, "A Subagent Ran Clippy Over the Whole Crate": compile and
  test your modules only.
- Byte identity: tests.rs (argv_has_no_network_and_orders_mounts, argv_exposes_no_secrets_or_state_root,
  environment_is_an_allowlist), codex_home_tests.rs, tmp_tests.rs, policy_tests.rs and
  scratch_tests.rs pin the Codex plan. They pass with no edit beyond the constructor change.

## Checks

```bash
rustfmt --edition 2021 --check <each file you changed>
cargo build --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary
cargo test --manifest-path loom/Cargo.toml --lib native_worker::supervisor
cargo test --manifest-path loom/Cargo.toml --lib native_worker::proxy
```

Write logs to "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/w1-<step>.log". A failure in a file you
do not own: stop and report it with the test name. Never run the full suite.

Record mistakes, decisions and surprises at once with loom memory note or loom memory decision;
never edit doc/loom/knowledge. Report: files changed (each read back), each check with its
result, every mount an agy launch makes on Linux with what it exposes, anything unresolved.

# w2-boundary-macos: macOS launch for both providers, Seatbelt agy home, agy root reclaim

Tier: opus (`loom-senior-software-engineer`). You are a leaf worker: spawn no subagents, run no
git, touch only the files you own. Read doc/plans/briefs/agy-support/common.md first, then the
stage description's PUBLIC SURFACE and INVARIANTS (the signal), then this brief. The frozen
contract files loom/src/agy/contract_tests.rs,
loom/src/native_worker/boundary/agy_contract_tests.rs and loom/tests/agy_cli_contracts.rs are
read-only.

## Goal

The macOS boundary runs an agy launch as well as a Codex one. For agy, HOME is the run
directory, the Seatbelt profile allows reads and writes below it and denies the real
~/.gemini, ~/.config/antigravity and <loom user dir>/agy apart from this run's directory, and no
stage cache is needed. Reclaim after a proven release removes an agy run root and moves no
rollout from it. The Codex profile text, environment and private root stay as they are.

## Files you own

- loom/src/native_worker/boundary/macos.rs
- loom/src/native_worker/boundary/macos_agy.rs (new, required: macos.rs is 316 lines, so the agy launch lives in this #[path] child)
- loom/src/native_worker/boundary/macos_spec.rs
- loom/src/native_worker/boundary/environment.rs
- loom/src/native_worker/boundary/seatbelt_profile.rs
- loom/src/native_worker/boundary/seatbelt_validate.rs (new)
- loom/src/native_worker/boundary/private_root.rs
- loom/src/native_worker/boundary/private_fs.rs (new)
- loom/src/native_worker/boundary/probe_mac.rs
- loom/src/native_worker/boundary/probe_mac_fixture.rs (struct literal only)
- loom/src/native_worker/boundary/seatbelt_profile_tests.rs
- loom/src/native_worker/boundary/seatbelt_profile_contract_tests.rs (struct literal and reader visibility, no assertion)
- loom/src/native_worker/boundary/seatbelt_profile_kernel_tests.rs
- loom/src/native_worker/boundary/seatbelt_profile_kernel_cargo_tests.rs
- loom/src/native_worker/boundary/seatbelt_agy_tests.rs (new)
- loom/src/native_worker/boundary/private_root_agy_tests.rs (new)
- loom/src/process/sandbox_probe/needs.rs (one doc comment: it names private_root::trusted_directory, which moves to private_fs)

Read-only: launch_spec.rs and mod.rs (w1 writes them; code against the names pinned in the
stage description), native_worker/model.rs (MacIdentity, owned by the next stage), linux.rs.

## Tasks, in this order

1. private_fs.rs (w3 needs it early): move walk (private_root.rs:193-219), trusted_directory
   (:224-245), owned_dir (:251-269) and copy_private (:274-299) into private_fs.rs as
   pub(crate) items with the pinned signatures, compiled on every unix host (drop the
   macos/test gates on owned_dir and copy_private). private_root.rs uses them from there. w1
   declares pub(crate) mod private_fs; in mod.rs. Add two helpers:
   - pub(crate) fn copy_private_at(source: BorrowedFd<'_>, name: &str, target: BorrowedFd<'_>)
     -> anyhow::Result<()>: copy_private with the source opened by openat(source, name,
     O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC) relative to a directory the caller reached
     through walk, so no component of the source path is followed. copy_private(source_dir,
     ..) stays as it is for the macOS Codex caller (the Codex launch does not change in this
     stage).
   - pub(crate) fn walk_or_create(path: &Path) -> anyhow::Result<OwnedFd>: walk(path); on
     NotFound walk(parent), mkdirat(parent, name, 0700) with EEXIST tolerated, then walk(path)
     again. An existing directory is never chmodded (the operator's ~/.loom or LOOM_HOME keeps
     its mode). w3 uses it for a first login and a first run.
   Build once this is done.
2. Seatbelt profile (pure, renders on every host):
   - seatbelt_profile.rs: add SeatbeltHome as pinned; SeatbeltBoundarySpec takes home and
     worktree_writable in place of codex_home (:29-53). There is no extra_writable: no
     consumer grants an extra writable directory. For
     SeatbeltHome::Codex(path) every rule is today's text in today's order: the existing
     contract file must pass with only its literal changed.
   - Agy rules: readable roots are worktree, tmp, run_dir and the read roots; writable roots
     are run_dir and the worktree when worktree_writable (tmp lies below run_dir and needs no
     rule of its own); literal write denies on the run_dir and worktree
     nodes; after the map-store re-allows (:156-157) a deny of file-read* and file-write* on
     every denied path (with_targets, all spellings), then an allow of file-read* and
     file-write* below run_dir, then the literal write deny of the run_dir node again.
   - worktree_writable false (both homes): the worktree stays readable and no write rule
     covers it.
   - Move validate and its helpers (:222-316) into seatbelt_validate.rs, declared from
     seatbelt_profile.rs with #[path = "seatbelt_validate.rs"] mod validate;, so
     seatbelt_profile.rs stays well under 400 lines. Agy validation: run_dir and
     run_dir/.gemini canonical directories; tmp below run_dir; worktree and run_dir do not
     overlap; the worktree neither contains nor lies inside any denied path; no read root lies
     inside a denied path unless it is run_dir or below it (a read root that CONTAINS the agy
     root is allowed, because the denies render after the read allows: the contract
     agy-profile-hides-login-home relies on that); denied paths absolute; protected and hidden paths may not cover a writable root (as today); the proxy
     socket lies below no writable root.
   - Add pub(crate) fn agy_seatbelt_home(run_dir: &Path, host_home: Option<&Path>, agy_root:
     &Path) -> SeatbeltHome, compiled on every host. It builds the agy home with its denied
     list ($HOME/.gemini, $HOME/.config/antigravity and the agy root) and is the only builder
     macos_spec.rs uses; the frozen contract agy-profile-hides-login-home builds its home
     through it.
   - Literal sites: macos_spec.rs:65, seatbelt_profile_tests.rs:43-53,
     seatbelt_profile_contract_tests.rs:286-295 take home: SeatbeltHome::Codex(..) and
     worktree_writable: true. In the two test files bind the
     Codex home to a local (let codex_home = ...) where spec.codex_home was read
     (seatbelt_profile_tests.rs:113, seatbelt_profile_contract_tests.rs:325, :329, :364-372)
     and change no assertion.
3. macOS plan (macos.rs :102-141, macos_spec.rs :39-119, environment.rs :59-87). No
   production function may pass 50 lines (FUNCTION_LINE_LIMIT in
   loom/tests/maintainability/scanner.rs): macos_spec::plan is at 47 lines and macos::started
   at 47, so each takes its provider branch as a helper (the agy ones in macos_agy.rs) and
   neither grows.
   - HomeKind::Codex: today's path (stage cache required, private_root::create, plan with
     PrivateRoot). HomeKind::Agy { run_dir }: no stage cache; no PrivateRoot; the canonical
     run_dir is the scratch root (MacIdentity.scratch_root) and run_dir/tmp the temp dir; a
     prepare or spawn failure before the bridge exists leaves the run directory to its owner
     (RunHome) and removes nothing.
   - Package: PackageKind::Executable is the canonical executable, refused when a script
     (codex_launcher::is_script), read root = the file itself.
   - Protected: [".git", ".loom", ".claude"] then launch.protected, skipping an entry already
     listed; for Codex this is today's PROTECTED order (macos_spec.rs:20).
   - Hidden for agy: worktree/.loom/work, SYSTEM_CODEX_CONFIG and $HOME/.codex (the real Codex
     home is never readable by an agy worker). The agy denied list: $HOME/.gemini,
     $HOME/.config/antigravity and the agy root (run_dir's grandparent).
   - Environment for agy: a new function beside seatbelt_environment (whose signature and
     macOS test at :209-248 stay): PATH as for Codex without a helper dir, HOME = run_dir,
     the fixed variables with TMPDIR at run_dir/tmp, LOOM_BIN, the boundary marker
     (quiescence_scan::BOUNDARY_MARKER_VAR = the run id), CARGO_HOME = host_cargo_home(host)
     and RUSTUP_HOME = RUSTUP_HOME or $HOME/.rustup of the host, then launch.extra_env; no
     CODEX_HOME.
   - Codex: launch.extra_env is empty, so the Codex environment is unchanged.
   - Literal sites of BoundarySpec (macOS only): seatbelt_profile_kernel_tests.rs:149,
     seatbelt_profile_kernel_cargo_tests.rs:53, probe_mac_fixture.rs:125 become
     BoundarySpec::codex(..).
4. Reclaim (private_root.rs :104-186):
   - invocation_parent (:125) becomes a root-kind check: an absolute root named <invocation>
     whose parent is native is a Codex root; one whose parent is runs and grandparent agy is
     an agy root; anything else is refused as today.
   - remove accepts both kinds. reclaim_into moves rollouts only for a Codex root; an agy
     root is removed without reading anything in it.
   - Update the MacIdentity.scratch_root wording only in your files; model.rs is not yours
     (report the doc comment at model.rs:223 for the next stage).
5. Tests you add:
   - seatbelt_agy_tests.rs (declared from seatbelt_profile.rs with #[cfg(test)] #[path]):
     with the SBPL reader of seatbelt_profile_contract_tests.rs:25-271 made pub(super) where
     you need it, or a small copy: agy writes reach run_dir/.gemini/x, run_dir/tmp/x and the
     worktree (writable), never the run_dir node, the worktree node, another run dir or the
     login home; worktree_writable false denies worktree writes and keeps reads; validation
     refuses tmp outside run_dir and a missing .gemini;
     agy_protected_names_deny_writes_when_absent (a writable worktree where .agents, .gemini
     and .codex do not exist: file-write* is denied on W/.agents/hooks.json, W/.gemini/x and
     W/.codex/config.toml, and allowed on W/src/x; protected rules are rendered for every
     listed name whether or not it exists, and this test pins that);
     agy_profile_denies_leases_and_sibling_runs (reads and writes denied on
     <agy root>/leases/<id>/owner and <agy root>/runs/<other id>/.gemini/x, allowed on
     run_dir/.gemini/x); agy_validation_overlap (refused: a worktree inside the agy root, a
     worktree containing it, a read root at <agy root>/home or <agy root>/runs/<other id>, the
     same through a symlinked alias of the agy root; accepted: a read root that contains the
     agy root, a disjoint read root, run_dir itself).
   - private_root_agy_tests.rs (declared from private_root.rs with #[cfg(test)] #[path]):
     remove on an agy root, refusal of <x>/runs/<id> whose grandparent is not agy, and
     reclaim of an unreleased agy root keeps it. Fixture pattern
     private_root_rollouts_tests.rs:20-40.

## Traps (doc/loom/knowledge)

- concerns/native-codex-qualification.md, "macOS Support": the macOS paths do not run on this
  Linux host. Read every macOS function you touch against its Linux twin line by line, keep
  cfg attributes exact, and compile them with the stub-toolchain clippy under Checks. The
  stage gate runs the same command; macOS runtime behaviour is run by no gate and is the
  operator's checklist.
- The contract session's scaffold adds the mod declaration of each frozen contract file.
  Keep it; add it only if it is absent.
- mistakes/plan-authoring.md, "A Native-Worker Plan Mounted the Operator's Whole ~/.codex
  Read-Write and Called It Parity": for every rule you add, say what a worker can read or write
  through it.
- mistakes/visibility-and-reachability.md, "A Re-Export Whose Only Users Are macOS-Gated Breaks
  the Linux Build" and "`pub(crate)` Does Not Make an Item Nameable": private_fs items are used
  on Linux by crate::agy::home; anything used only by macOS code keeps the macOS cfg.
- mistakes/native-macos-delivery.md, "A Pinned Struct Gained a Field and a Construction Site
  Outside Every Owner Broke the Build": the literal sites are listed above; read each edited
  file back before you report it.

## Checks

```bash
rustfmt --edition 2021 --check <each file you changed>
cargo build --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::seatbelt
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::private_root
cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary
d="${TMPDIR:-/tmp}/loom-mac-stubs" && mkdir -p "$d" &&
  printf '#!/bin/sh\nwhile [ $# -gt 0 ]; do [ "$1" = -o ] && : > "$2"; shift; done\n' > "$d/cc" &&
  printf '#!/bin/sh\nfor a; do case $a in *.a) : > "$a";; esac; done\n' > "$d/ar" &&
  chmod +x "$d/cc" "$d/ar" &&
  CC_aarch64_apple_darwin="$d/cc" AR_aarch64_apple_darwin="$d/ar" CARGO_TARGET_DIR="$d/target" \
  cargo clippy --manifest-path loom/Cargo.toml --target aarch64-apple-darwin --all-targets -- -D warnings
```

The last command is the macOS compile check (needs `rustup target add aarch64-apple-darwin`,
installed on the authoring host). It is the only compiler pass over the macOS files, and the one crate-wide clippy this brief permits.

Write logs to "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/w2-<step>.log". A failure in a file you
do not own: stop and report it. Never run the full suite.

Record mistakes, decisions and surprises at once with loom memory note or loom memory decision;
never edit doc/loom/knowledge. Report: files changed (each read back), each check with its
result, the macOS cross-check outcome, every rule an agy profile gets and what it allows,
anything unresolved.

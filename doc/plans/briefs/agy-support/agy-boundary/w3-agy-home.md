# w3-agy-home: login home, run home and sweep, launch descriptions, loom agy login and status

Tier: opus (`loom-senior-software-engineer`). You are a leaf worker: spawn no subagents, run no
git, touch only the files you own. Read doc/plans/briefs/agy-support/common.md first (D3 and D4
are your design), then the stage description's PUBLIC SURFACE and INVARIANTS (the signal), then
this brief. The frozen contract files loom/src/agy/contract_tests.rs,
loom/src/native_worker/boundary/agy_contract_tests.rs and loom/tests/agy_cli_contracts.rs are
read-only; your code makes the agy contract tests on home, launch, status and login pass.

## Files you own

- loom/src/agy/home.rs, loom/src/agy/home_sweep.rs (new: the lease reader and the sweep, a
  #[path] child of home.rs, so home.rs stays under 400 lines), loom/src/agy/home_tests.rs
- loom/src/agy/launch.rs, loom/src/agy/launch_tests.rs
- loom/src/commands/agy/mod.rs, loom/src/commands/agy/login.rs,
  loom/src/commands/agy/status.rs, loom/src/commands/agy/tests.rs

Read-only: loom/src/agy/mod.rs and lane.rs (w5 declares pub mod home; pub mod launch; and the
constants), loom/src/agy/print*.rs (w4: PrintRequest, run_print), the boundary's
launch_spec.rs (w1) and private_fs.rs (w2). Declare your own test modules inside your files
with #[cfg(test)] #[path = "..."] mod tests;. commands/agy/mod.rs declares login and status.

## home.rs

- Constants and signatures exactly as pinned in common.md section 4. login_home() is
  agy_root_of(crate::user_config::loom_user_dir()?).join("home"); it creates nothing.
- Layout under the agy root (<loom user dir>/agy): home/ (the login home), runs/<id>/ (run
  directories) and leases/<id>/ (one lease per run: owner, spawn, boundary.json). No boundary
  binds or allows anything under leases/ or home/ (w1 and w2 refuse it), so a model-driven
  process can neither read the login nor edit a lease.
- signed_in(login_home): private_fs::walk(login_home/.gemini/antigravity-cli) (every
  component checked without following a link), then nix::sys::stat::fstatat(dir, TOKEN_FILE,
  AtFlags::AT_SYMLINK_NOFOLLOW): a regular file with a length above zero. Any error is false.
  Nothing else, no process.
- ensure_agy_roots(home, loom_user_dir): for each of home/.loom and loom_user_dir that is an
  existing directory, std::fs::DirBuilder with mode 0o700 creates <dir>/agy; AlreadyExists is
  Ok and an existing directory is not chmodded. It creates no parent. w6 calls it from the two
  session-settings writers so the OS deny has a directory to cover before any session spawns.
- RunHome::create(login_home, run_id, rules):
  1. login_home absolute and named home; run_id passes
     crate::native_worker::ids::validate_invocation_id; rules at most 24,000 bytes (agy reads no
     more of a rules file).
  2. agy root = login_home's parent; sweep_runs_in(agy root) (log and continue on its error).
  3. Through crate::native_worker::boundary::private_fs: root fd = walk_or_create(agy root's
     parent), then owned_dir(.., "agy", false); owned_dir(agy, "leases", false);
     owned_dir(leases, run_id, true); write the lease's owner file at once (O_CREAT, O_EXCL,
     O_NOFOLLOW, 0600, "<pid> <start> <pidns> <boot id>": crate::process::process_start_time
     of std::process::id(), "-" when None; pidns the link target of /proc/self/ns/pid on Linux,
     "-" elsewhere or when unreadable; boot id crate::process::boot_id::os_boot_id(), "-" on
     error). Only then owned_dir(agy, "runs", false), owned_dir(runs, run_id, true),
     owned_dir(run, ".gemini", true), owned_dir(.gemini, "antigravity-cli", true),
     owned_dir(run, "tmp", true).
  4. The token source: walk(login_home/.gemini/antigravity-cli) (no link at any component; a
     missing directory is AGY_NOT_SIGNED_IN), then private_fs::copy_private_at(source fd,
     TOKEN_FILE, target fd) and the same for SESSION_FILE. copy_private_at skips an absent
     file, so check TOKEN_FILE was copied and fail with AGY_NOT_SIGNED_IN otherwise. Rules go to
     .gemini/GEMINI.md (O_CREAT, O_EXCL, O_NOFOLLOW, 0600) at the .gemini descriptor.
  5. Any failure after the lease exists removes the run directory (if made) with
     crate::native_worker::boundary::private_root::remove(root, run_id), then the lease, before
     returning the error.
  Nothing else of the login home is opened; no path of the run directory is ever written back
  into it.
- mark_spawn_begun(&self): create leases/<id>/spawn (O_CREAT, O_EXCL, O_NOFOLLOW, 0600, empty)
  through walk(leases/<id>). record_boundary(&self, identity): leases/<id>/boundary.json the
  same way, serde_json of the BoundaryIdentity.
- finish(self, quiescence): Released removes the run directory (private_root::remove, w2 makes
  it accept an agy run root; already gone is Ok, as after macOS reclaim) and then the lease
  (remove_lease: unlink owner, spawn and boundary.json at the lease fd, then rmdir it at the
  leases fd; ENOENT is Ok), Ok(true); Unverified keeps both, logs the reason and returns
  Ok(false). remove(self): Err holding "spawn began" when leases/<id>/spawn exists; otherwise
  the run directory and then the lease. Nothing removes a lease before its run directory.
- sweep_runs_in(agy_root): a missing agy root or leases directory is Ok(0) and creates nothing.
  For each entry of leases that is a valid invocation id (skip every other name), decide:
  1. owner parses, pidns not "-" and different from this process's own: keep;
  2. owner parses, the pid runs and process_start_time matches the recorded start: keep;
  3. owner missing or unparseable and the lease directory's mtime is under 600 s old: keep
     (a create in progress);
  4. otherwise the owner is gone: no spawn marker: reclaim; the recorded boot id is not "-"
     and differs from os_boot_id(): reclaim; boundary.json parses:
     crate::native_worker::boundary::verify_quiescent(&identity) is Released: reclaim,
     Unverified: keep and log the reason; spawn marker without a readable boundary.json:
     keep and log "boundary identity was not recorded; kept until the next boot".
  Reclaim = private_root::remove(<agy root>/runs/<id>, id), then remove_lease; a removal error is
  logged and the entry kept. Then each runs/<id> (a valid invocation id) with no lease is
  removed once its mtime is 600 s old (an interrupted removal: create writes the lease first,
  finish removes it last) and kept while younger. Nothing inside a run directory is read.
  Return the number of run directories reclaimed.
- sweep_run_homes(): sweep_runs_in(login_home()?.parent()).

## launch.rs

- AGY_ENV, AGY_PROTECTED, worker_launch, print_launch and usage_launch exactly as pinned.
  print_launch resolves the model id with crate::agy::agy_model_id and refuses an unknown
  pair with "unknown agy model or effort: <model> <effort>". Build every launch through one
  private helper so the four shared fields cannot drift.

## commands/agy

- mod.rs: pub fn run_agy_login() and pub fn run_agy_status(live: bool), each a thin call into
  login.rs and status.rs.
- login.rs, in order: refuse when LOOM_STAGE_ID or LOOM_SESSION_ID is set and non-blank
  (pattern: commands/stage/amend.rs:48-58; your text: "loom agy login is an operator command and
  cannot run inside a loom session (LOOM_STAGE_ID or LOOM_SESSION_ID is set)"); find_agy_path;
  create <loom user dir>/agy and agy/home with private_fs (walk_or_create(loom user dir):
  a missing loom user directory is created 0700 under its existing parent, an existing one is
  opened and left as it is; then owned_dir(.., "agy", false) and owned_dir(agy, "home",
  false), each 0700); run agy login --no-browser with HOME set to the login home,
  AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1 and AGY_CLI_DISABLE_AUTO_UPDATE=1, stdin, stdout and
  stderr inherited, the rest of the environment unchanged; afterwards report signed in when
  signed_in(login_home) holds, else an error naming the login home. No logout command.
- status.rs: sweep_run_homes (log a failure, go on); then the pinned lines: the agy path
  or "agy: not found"; the login home and whether it is signed in; the lane verdict
  (crate::agy::agy_lane); with live, run_print over PrintRequest { prompt: "Reply with the
  single word OK", model: AGY_MODEL_HELIUM, effort: "low", cwd: a fresh empty temporary
  directory, writable: false, extra_env: [], timeout: 120 s } and print
  "live: <SUCCESS|ERROR> \"<response>\" in <secs> s; tokens input <n>, output <n>, thinking
  <n>, cache read <n>, total <n>" or "live: failed: <error>". Status starts no agy process
  outside the boundary: no --version, no login --status. The live step runs only when the lane
  is native; otherwise it prints "live: skipped: <reason>".

## Traps (doc/loom/knowledge)

- mistakes/live-state-pollution.md, "Credential-Lookup Tests Read the Host Keychain and Print
  the Real Token" and "`cargo test` Rewrote the Real HOME and Broke a Live Daemon": every
  test points HOME and LOOM_HOME at a temporary directory (pattern
  plan_server/commands/contract_tests.rs:19-30, under #[serial_test::serial]), token fixtures
  hold fake text, and no assertion prints a token.
- mistakes/live-state-pollution.md, "A CLI Probe With Valid Input Started a Real Provider Run":
  never run loom agy status --live or loom agy login against the host's agy.
- mistakes/tests-that-cannot-fail.md, "A Negative Test Asserting Only `is_err()` Can Pass For the
  Wrong Reason": every refusal test checks the error text.
- mistakes/detached-spawn-in-tests.md, "Never Spawn a Surviving Process From a Test": the sweep
  test uses this process and a start time that cannot match, never a spawned sleeper.
- mistakes/plan-authoring.md, "A Native-Worker Plan Mounted the Operator's Whole ~/.codex
  Read-Write and Called It Parity": the run directory receives two files and a rules file,
  nothing more.
- The macOS Seatbelt profile allows writes below the run directory, so nothing the sweep
  decides may come from a file inside it: the lease lives in agy/leases, which no boundary
  reaches.

## Tests you add

home_tests.rs (each test with HOME and LOOM_HOME in a temporary directory, fake token text):
signed_in on missing, empty, symlinked and real token; signed_in_refuses_a_linked_ancestor and
create_refuses_a_linked_ancestor: for each of .gemini and .gemini/antigravity-cli replaced by a
symlink to a directory holding a regular token file, signed_in is false and create returns Err
naming the link and leaves no run directory and no lease (the regular leaf alone would pass a
final-component O_NOFOLLOW); create with and without SESSION_FILE; rules over 24,000 bytes
refused; an existing run id refused; failure after mkdir leaves no run directory and no lease;
remove twice is Ok; remove after mark_spawn_begun is refused with "spawn began"; finish with
Released removes the run directory and then the lease; finish with Unverified keeps both;
ensure_agy_roots creates <home>/.loom/agy and <loom user dir>/agy 0700 only under existing
parents and leaves an existing 0755 agy directory at 0755.
home_sweep tests (in home_tests.rs): sweep_keeps_a_live_owner (this process, its real start
time, its pidns); sweep_reclaims_a_reused_pid (start time plus one, no spawn marker);
sweep_keeps_another_namespace (dead pid, pidns "pid:[1]"); sweep_ignores_a_tampered_run_dir
(a run directory holding a forged owner file naming a dead pid, with a live lease: kept);
sweep_handles_marker_loss (a run directory with no lease: kept at 60 s old, removed at 601 s,
mtime set with std::fs::File::set_modified); sweep_keeps_a_partial_spawn (dead owner, spawn
marker, no boundary.json, current boot id: kept); sweep_reclaims_after_a_reboot (the same with
boot id "other-boot": reclaimed); sweep_keeps_an_unreleased_boundary (Linux only: dead owner,
spawn marker and a boundary.json whose boot id is the current one and whose pid_namespace is
this test process's own pid namespace inode, so verify_quiescent finds live members: kept);
sweep_reclaims_a_released_boundary (the same identity with boot id "other-boot": reclaimed);
sweep_of_a_missing_agy_root_creates_nothing. The sweep tests use this process and start
times that cannot match; none spawns a process.
launch_tests.rs: a request variable named AGY_CLI_FORCE_FILE_TOKEN_STORAGE is refused;
unknown model or effort refused. commands/agy/tests.rs: the login refusal text in a stage
session; login_creates_a_missing_loom_user_dir (#[serial_test::serial], LOOM_HOME at a
not-yet-existing directory under a temporary HOME, PATH starting with a directory holding an
executable agy script that writes a fake token file to $HOME/.gemini/antigravity-cli/
antigravity-oauth-token and exits 0: run_agy_login returns Ok, the loom user directory and
agy/home exist with mode 0700, and the token sits under agy/home; the script exits, so no
process survives); the status lines for a missing binary and a missing login (capture through
a writer parameter on a private render function); a status run (no --live) removes a seeded
$LOOM_HOME/agy/runs/<valid invocation id>/ that has no lease and a modification time 700 s in
the past (std::fs::File::set_modified on the opened directory).

## Checks

```bash
rustfmt --edition 2021 --check <each file you changed>
cargo build --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib agy::home
cargo test --manifest-path loom/Cargo.toml --lib agy::launch
cargo test --manifest-path loom/Cargo.toml --lib commands::agy
cargo test --manifest-path loom/Cargo.toml --test agy_cli_contracts
```

Write logs to "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/w3-<step>.log". A failure in a file you
do not own: stop and report it. Never run the full suite.

Record mistakes, decisions and surprises at once with loom memory note or loom memory decision;
never edit doc/loom/knowledge. Report: files changed, each check with its result, anything
unresolved.

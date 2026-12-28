# Agy Boundary

> agy login, run homes, boundary launch

## Login Home and Never Copy Back

`loom agy login` (`commands/agy/login.rs`, refused inside a loom session) runs `agy login --no-browser` with `AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1` and `HOME` set to a loom-owned login home, `<loom user dir>/agy/home` (`crate::agy::home::login_home`; the loom user dir is normally `~/.loom`). Loom never touches the operator's own agy login or desktop keyring. By default agy keeps its login in the keyring, so the file-token mode is what makes a copyable login. `signed_in(login_home)` is a static check: the token file `.gemini/antigravity-cli/antigravity-oauth-token`, reached without following a link at any component, is a regular non-empty file. `loom agy status` prints the binary, the login and the lane verdict; `--live` runs one trivial confined prompt on `gemini-helium-low` and is the operator's proof of the file-token copy ([qualification](../concerns/native-agy-qualification.md)).

Nothing is copied back from a run home into the login home: a file a model-driven process can write must not steer a later run or replace the operator's login.

## Run Homes and Leases

`RunHome::create(login_home, run_id, rules)` (`agy/home.rs`; `run_id` is an invocation id) builds a private run directory `<loom user dir>/agy/runs/<run id>/` (0700) whose `.gemini` is agy's state directory. It copies in only the two token files (no-follow, regular files, 0600; the `-unified-session` marker is skipped when absent) and writes the rules file `.gemini/GEMINI.md` (over 24,000 bytes is refused). It opens the login token directory (`walk`) before writing the lease, so a missing or linked login fails before anything exists and only the token copy itself can fail after `mkdir`.

Each run also has a lease `<loom user dir>/agy/leases/<run id>/` (0700) outside every writable tree; no boundary on either platform binds or allows anything under `agy/leases`. It holds `owner` (`<pid> <start> <pidns> <boot id>`), `spawn` (an empty marker written by `mark_spawn_begun` right before `boundary::spawn`) and `boundary.json` (the `BoundaryIdentity`, written by `record_boundary` once `identity_for` succeeds). The lease is written before the run directory exists and removed after it is gone.

The run directory is removed only on proof: `finish` with a `Released` quiescence, or a sweep. `home_sweep.rs` decides from the leases alone and never reads anything inside a run directory, which is model-writable. A lease whose owner is alive stays, as does a lease whose pidns differs from the caller's (a bubblewrap PID namespace hides the owner's host pid). For a dead owner it reclaims a run that never reached spawn, a run recorded under another boot id and a run whose recorded identity `verify_quiescent` proves Released; it keeps a run whose identity is Unverified and a run that began spawning but recorded no identity (kept until a reboot changes the boot id). A missing leases directory means no leases and the sweep still removes an unleased `runs/<id>`; only a missing agy root returns `Ok(0)`. `RunHome::create` and `loom agy status` run the sweep (`sweep_run_homes`).

Sessions are kept out of the agy root: every Claude session loom configures denies reads of `<home>/.loom/agy` and the effective `<loom user dir>/agy`, in the OS sandbox and through the native-tool guards (`sandbox/settings/policy.rs::agy_root_denies`, `plan_session/sandbox/reads.rs`, `commands/ask/payload.rs`; all resolve the root through `agy::home::resolve_agy_root`, the longest existing ancestor). `ensure_agy_roots` creates both roots (0700, only when the parent exists) before any session's settings are written, so the OS deny has a directory to cover.

## Launches

`crate::agy::launch` builds a `ProviderLaunch` ([codex concurrency](codex-concurrency.md#boundary-and-proxy)): `worker_launch` (`agy acp --dangerously-skip-permissions`, worktree writable), `print_launch` and `usage_launch` (worktree read-only). Every launch uses `PackageKind::Executable` (the agy file alone, bound read-only at its own path; a script is refused), `HomeKind::Agy { run_dir }`, protected names `AGY_PROTECTED` (`.claude`, `.codex`, `.agents`, `.gemini`) and `extra_env` beginning with `AGY_ENV` (`AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1`, `AGY_CLI_DISABLE_AUTO_UPDATE=1`). agy always runs with `--dangerously-skip-permissions` inside the boundary, because loom's boundary is the one enforced boundary on both platforms (a nested Seatbelt profile cannot start, and agy's own sandbox can be bypassed by the model); no nesting qualification is needed. A launch refuses any host bind source or Seatbelt root (worktree, read roots, stage cache, package) that is, contains or lies inside the agy root; the only path under it a boundary reaches is the current run's directory.

The project's sensitive files are masked in every launch, read-only ones included ([Sensitive Files](sensitive-files.md)).

The proxy allowlist is `AGY_SANDBOX_DOMAINS`: `daily-cloudcode-pa.googleapis.com`, `www.googleapis.com`, `oauth2.googleapis.com`. Telemetry, avatar and updater hosts are refused without effect.

## Linux

The run's `.gemini` is bound read-write at `<host home>/.gemini` and `HOME` stays the host's; nothing else exists under the home path inside the boundary (`boundary/linux_home.rs`). The Linux boundary's `CargoScratch::prepare_private` would bind a scratch at `$HOME/.cargo` when `CARGO_HOME` is unset, which would put a second mount under HOME, so an agy launch mounts its private Cargo scratch at `/loom-cargo` (`AGY_CARGO_HOME`, host registry and git read-only over it, `CARGO_HOME=/loom-cargo`; the probe override in `linux_home::scratch_probe` keeps cargo working offline). On a writable worktree every protected name is read-only whether or not it existed: Linux creates an absent one as an empty directory first, so an absent `.git` or `.loom` stays writable there while macOS write-denies them by path. `mounts::executable_package` is compiled on Linux and macOS.

## macOS

A Seatbelt profile cannot remap a path, so `HOME` is the run directory `<agy root>/runs/<run id>`, `CARGO_HOME` and `RUSTUP_HOME` are set to their host values, writes are allowed below the run directory, and reads of the real `~/.gemini`, `~/.config/antigravity` and the agy root are denied after every allow, then the run directory is re-allowed (`boundary/macos_agy.rs`, `macos_spec.rs`). No stage cache is used. The run directory must be an `agy/runs/<invocation>` root (`root_kind`). The Codex Seatbelt render is pinned by `codex-launch-unchanged`: it hashes a normalized profile (rules naming paths outside the fixture root dropped), because the raw profile embeds the temp root's ancestors and depends on the host `TMPDIR`. macOS agy is unmeasured ([qualification](../concerns/native-agy-qualification.md)).

## Qualification Facts and Exposure

The host qualification (`host_boundary_qualified`) judges the boundary only and runs no Codex or agy. A failure reports `agy needs loom's own sandbox and cannot start inside another one` with the measured reason; nothing tells "inside another sandbox" from "this host lacks bubblewrap or sandbox-exec". The token copy and its refreshes are readable by every process in an agy boundary and can leave over the three allowlisted hosts; the proxy inspects no TLS; agy's own sandbox is off, so a command an agy worker runs can reach those hosts. A refresh inside a run lands in the run's copy and is discarded. See [exposure facts](../concerns/native-agy-qualification.md#exposure-facts).

`private_fs::walk` refuses a path whose owner is another user; `/` and `/tmp` are owned by uid 65534 in the Claude bash sandbox, so the agy home, sweep and frozen contract tests fail there. The tests guard with `require_directory_owners!` (`process::sandbox_probe::skip_without_directory_owners`) and build fixtures with `test_private_dirs::{private_tempdir, create_dirs}`; a `tempfile::tempdir` tree is 0775 under umask 002 and `trusted_directory` refuses it ([mistake](../mistakes/dispute-guards-delivery.md)).

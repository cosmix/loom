# agy support: shared facts for every worker of this plan

Read this once before your own brief. It holds what agy is, what was measured about it, the
decisions that span stages and the names stages share. Your own brief gives your task; where
the two disagree, your brief wins for your files and this file wins for a name another
stage owns. Where the tree contradicts either, the tree wins: report it.

## 1. What is being built

agy is Google's Antigravity CLI (version 1.6.0 was probed). Loom gains agy as a third provider
beside Claude and Codex, with the same reach the Codex integration has:
- a native worker lane: a stage listing agy in implementers lets its main agent start agy
  workers with loom subagents start --provider agy, inside loom's own OS boundary;
- an agy reviewer in the plan pressure pipeline (terminal and plan server);
- an agy backend for loom ask;
- subscription quota (poller, Model Budget routing line, TUI and web meters);
- token accounting (live flow, loom usage, plan and global statistics, jobs views).
Out of scope, never add: agy as a stage driver or orchestrator, an agy code reviewer or
stage-gate reviewer, an agy plugin for Claude Code, API-key or ADC authentication, model
fallback chains for agy, any backward-compatibility or migration code (project rule).
Recorded limit, not built: agy as a plan summary backend (no plan.summary_backend value agy,
no plan.summary_agy_* keys). Sealing a summary takes the lock file <runtime>/summaries.lock
and writes the repository summaries directory, and a confined run can only be granted whole
writable directories, so a summary run would need the whole planning runtime directory
writable. Revisit when the boundary can grant a single file.

Defaults: implementation units run gemini-helium at effort high; a substantial
well-specified unit, or a helium unit that failed once, runs gemini-4-neon at effort medium;
gemini-4-carbon is used for implementation only on request. Worker model and effort are given
per start with --model and --effort. Plan pressure defaults to gemini-4-carbon at effort high
(configurable as pressure.agy_model and pressure.agy_effort); loom ask defaults to
gemini-helium at effort low.

## 2. Facts about agy (measured on Linux x86-64, agy 1.6.0; macOS is untested)

agy 1.6.1 is installed on the authoring host and adds a shared-server mode (`--server`,
`--no-server`, `agy server`, AGY_ENABLE_SHARED_SERVER). It is not measured; every other fact
below was measured on 1.6.0.

Binary and state
- One dynamically linked ELF of about 367 MB, installed at ~/.local/bin/agy by its installer;
  not a script and no sibling files. It unpacks a builtin/ tree into its state directory on
  first start.
- State lives under $HOME/.gemini (antigravity-cli/, config/, skills/, GEMINI.md). User-level
  hooks (config/hooks.json), MCP servers (config/mcp_config.json), skills and the user rules
  file GEMINI.md are all loaded from there and no flag turns them off. A workspace's own
  .agents/ directory (hooks.json, AGENTS.md), the git root AGENTS.md and a GEMINI.md in the
  working directory are loaded too. Rules files are capped at 24,000 bytes each.
- Login: by default the login lives in the desktop keyring (Secret Service over the D-Bus
  session bus), not in a file. With the environment variable
  AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1 agy ignores the keyring and uses a token file inside
  its state directory; with an empty HOME and that variable, agy login --status prints
  "Error: not signed in; run 'agy login' to sign in" and exits 1. agy login --no-browser
  prints a sign-in URL and reads the authorization code from the terminal.
  AGY_CLI_DISABLE_AUTO_UPDATE=1 stops the self-updater.
- Network: honours HTTPS_PROXY. A model call needs daily-cloudcode-pa.googleapis.com and
  www.googleapis.com; a token refresh needs oauth2.googleapis.com. Other hosts it tries
  (telemetry, avatar, updater) can be refused without harm.
- Its own command sandbox (namespaces plus seccomp on Linux, sandbox-exec on macOS) is not an
  enforced boundary: the model can rerun a command with a bypass flag without a prompt.
  --dangerously-skip-permissions switches that sandbox and all permission requests off.

Models: agy models lists family-plus-effort ids. Loom uses three families:
  gemini-helium   efforts low, medium, high, xhigh
  gemini-4-neon   efforts low, medium, high, xhigh
  gemini-4-carbon efforts low, medium, high
The id agy takes is "<family>-<effort>", for example gemini-helium-high. In print mode
--model takes that id (passing --effort as well as an id with an effort suffix is an error).

Print mode (one-shot), the form loom uses, with the prompt on stdin:
  agy --input-format stream-json --output-format stream-json --model <family>-<effort>
      --dangerously-skip-permissions -p ''
Loom writes ONE line to stdin, {"event":"user","message":{"content":"<prompt>"}}, then
closes stdin. (--input-format stream-json is refused with --output-format json; -p with an
empty prompt and no stdin is "error: empty prompt".) stdout is JSON lines: an "init" event,
"step_update" events, and LAST a line
  {"event":"result","result":{ "conversation_id", "status": "SUCCESS" | "ERROR",
    "response", "duration_seconds", "num_turns", "usage": { "input_tokens",
    "output_tokens", "thinking_tokens", "cache_read_tokens", "total_tokens" },
    "finished_reason"?, "error"? }}
The process prints the result and then exits only when stdin reaches EOF. Exit code 0 on
success, 1 on error. In single-turn runs total_tokens = input_tokens + output_tokens,
thinking is part of output and cache_read is part of input. A 300,000 byte prompt was
accepted but agy cut about 108,000 bytes out of it, so loom refuses a prompt over 180,000
bytes for agy. Without a usable login, print mode prints a sign-in URL and waits 60 s before
it fails with status ERROR, so loom checks the login statically before it starts a run and
bounds every run with its own timer (it kills the boundary; it does not pass
--print-timeout). A trivial prompt takes about 3.5 s inside the boundary.

ACP mode (worker transport): agy acp speaks the Agent Client Protocol, JSON-RPC 2.0, one
JSON object per line on stdio.
- initialize {protocolVersion: 1, clientCapabilities: {}} -> agentInfo, capabilities.
- session/new {cwd, mcpServers: []} -> {sessionId, ...}.
- session/set_model {sessionId, modelId: "<family>-<effort>"} -> ok; an unknown id is error
  -32602 "Unknown model ID: ...".
- session/prompt {sessionId, prompt: [{type: "text", text}]} -> the response arrives when
  the turn ends: {stopReason: "end_turn" | "cancelled" | ..., usage: {inputTokens,
  outputTokens, cachedReadTokens, cachedWriteTokens, thoughtTokens, totalTokens}}. The usage
  is PER PROMPT (a second prompt in the same session reported inputTokens 2,223 after a
  first of 13,085), inputTokens excludes cachedReadTokens (totalTokens = inputTokens +
  outputTokens + cachedReadTokens), thoughtTokens is part of outputTokens.
- While a turn runs agy sends session/update notifications; update kinds seen:
  agent_message_chunk, agent_thought_chunk, tool_call, tool_call_update, usage_update,
  available_commands_update, config_option_update, session_info_update.
- session/cancel {sessionId} (a notification): the running prompt returns stopReason
  "cancelled" within tens of milliseconds, the running tool is killed, and the session
  accepts another session/prompt that remembers the earlier turns.
- A second session/prompt sent while one is running pre-empts it: the first returns
  stopReason "end_turn" (indistinguishable from a natural end except by its request id) and
  the second runs. A tool already running is not killed.
- agy may send the client a session/request_permission request (options with kinds
  allow_once and reject_once); an unanswered request blocks the turn forever. With
  --dangerously-skip-permissions none was seen. Client fs and terminal capabilities are
  ignored: agy does its own file and process I/O.
- stdin EOF or SIGTERM ends agy acp in about 0.3 s with exit 0 and no orphans.
- A trivial first prompt costs about 13,000 input tokens before any work.

Quota: agy usage --json prints one JSON object whose "command" member is {"name":
"usage", "data": {"groups": [{"buckets": [{"id", "window", "remaining_fraction",
"reset_time"}]}]}} (other top-level keys: conversation_id, status, response, usage). Bucket
ids and windows: gemini-5h ("5h"), gemini-weekly ("weekly"), 3p-5h, 3p-weekly. Loom reads
gemini-5h and gemini-weekly only. remaining_fraction is 0..1 remaining and is a JSON float
or the integer 1 for a full bucket; reset_time is an RFC 3339 string and is ABSENT on a full
bucket. The call takes about 2.7 s and needs the same two hosts as a model call.

Files and paths (strace, with an empty HOME): the token file is
$HOME/.gemini/antigravity-cli/antigravity-oauth-token and the account marker beside it is
antigravity-oauth-token-unified-session; agy also reads settings.json there and
$HOME/.gemini/config/config.json. On a run it fills $HOME/.gemini/antigravity-cli (builtin/
of about 1 MB, a conversation database, logs, caches) and $HOME/.gemini/config. Outside
$HOME/.gemini it only reads ($HOME/.config/antigravity/credential-user-scope,
/etc/antigravity/admin_settings.json, /etc/ssl/certs, resolver files) or fails harmlessly
(a write test beside its own executable, $HOME/.links2 when it tries to open a browser).
The environment variables ANTIGRAVITY_GEMINI_DIR and ANTIGRAVITY_APP_DATA_DIR move nothing;
only agy acp --gemini-dir <absolute> relocates state, and only in ACP mode.

Proven inside a sandbox built like loom's Linux boundary (bwrap --unshare-all, tmpfs root
remounted read-only, read-only /usr and /etc, the agy executable bound read-only at its own
path, cleared environment, HOME left at the host home path where ONLY $HOME/.gemini exists
as a read-write bind of a private directory, no network but a loopback bridge to an
allowlist CONNECT proxy): agy --version and agy login --status run in 0.12 s; with no token
the status is a clean "not signed in", exit 1, with no read-only or missing-path error; with
a login, print mode answered in 3.6 s; an ACP session started with
--dangerously-skip-permissions created a file in the bound work directory and ran a shell
command, sent no permission request, and exited 0.03 s after stdin closed. The proxy
allowed daily-cloudcode-pa.googleapis.com and www.googleapis.com and refused
aicode.googleapis.com, lh3.googleusercontent.com and play.googleapis.com without effect.
NOT yet proven anywhere: that a token file copied from a file-token login authenticates a
fresh state directory, and anything on macOS. loom agy status --live is the operator's
proof of both; the plan tells the operator to run it after stage one merges.

## 3. Decisions that span stages

D1 Provider id. The provider is spelled agy everywhere: Implementer::Agy (YAML "agy"),
   loom subagents start --provider agy, worker selector agy:<unit-id>, quota provider "agy",
   token agent kind "agy", plan-stats lane "agy", config keys *.agy_model / *.agy_effort,
   display name "Agy".
D2 One boundary. Every agy process loom starts for model work (a worker, and the one-shot
   uses: pressure review, loom ask, quota read, live status probe) runs inside the native worker
   boundary loom already builds for Codex workers (bubblewrap on Linux, Seatbelt on macOS,
   cleared environment, allowlist CONNECT proxy). agy always gets
   --dangerously-skip-permissions inside it: loom's boundary is the only enforced boundary
   on both platforms, a nested Seatbelt sandbox cannot start at all, and agy's own sandbox
   can be bypassed by the model. No nesting qualification is needed for agy. The only agy
   process outside the boundary is the operator's interactive loom agy login.
D3 Loom-owned login. Loom never touches the operator's own agy login or keyring. The
   operator signs in once with loom agy login, which runs agy login --no-browser with
   AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1 against a loom-owned login home, <loom user
   dir>/agy/home (loom user dir = crate::user_config::loom_user_dir(), normally ~/.loom).
D4 Private run state, copy in, never copy back. Each boundary run gets a fresh private
   run directory <loom user dir>/agy/runs/<run id>/ (0700) whose .gemini subdirectory is
   agy's state directory. Loom copies into it only the two token files of the login home,
   .gemini/antigravity-cli/antigravity-oauth-token and
   .gemini/antigravity-cli/antigravity-oauth-token-unified-session (no-follow, regular
   files only, 0600; the second is skipped when absent), and writes the rules file
   .gemini/GEMINI.md. On Linux the boundary binds <run dir>/.gemini read-write at
   <host home>/.gemini and leaves HOME alone (nothing else exists under the home path
   inside the boundary). On macOS, where a Seatbelt profile cannot remap a path, the
   boundary sets HOME to the run directory, sets CARGO_HOME and RUSTUP_HOME to their host
   values explicitly, allows writes below the run directory, and denies reads of the real
   ~/.gemini, ~/.config/antigravity and <loom user dir>/agy apart from this run's
   directory. Both platforms set AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1 and
   AGY_CLI_DISABLE_AUTO_UPDATE=1. The login home itself is never visible inside a boundary. Nothing
   is copied back: a file a model-driven process can write must not steer a later run or
   replace the operator's login. Each run also has a lease, <loom user dir>/agy/leases/<run id>/
   (0700), outside every writable tree: no boundary binds or allows anything under
   agy/leases on either platform, so a model-driven process cannot edit or remove it. The
   lease holds owner ("<pid> <start> <pidns> <boot id>": start from
   crate::process::process_start_time or "-", pidns the link target of /proc/self/ns/pid on
   Linux and "-" elsewhere or when unreadable, boot id from
   crate::process::boot_id::os_boot_id or "-"), then spawn (an empty marker written before
   boundary::spawn) and boundary.json (the serde JSON of the BoundaryIdentity, written once
   identity_for succeeds). The lease is written before the run directory exists and removed
   after it is gone. The run directory is removed only on proof: a retire that returns
   Released, or a sweep that proves release. The sweep keeps a lease whose pidns is not "-"
   and differs from the caller's (a bubblewrap PID namespace hides the owner's host pid) and
   a lease whose owner is alive; for a gone owner it reclaims a run that never reached
   spawn, a run whose recorded boot id differs from the current one, and a run whose
   recorded identity verify_quiescent proves Released; it keeps a run whose identity is
   Unverified and a run that began spawning but recorded no identity (kept until a reboot
   changes the boot id). Nothing written inside the run directory is ever read by the sweep.
   Every Claude session loom configures (stage sessions and planning sessions) denies reads
   of the default agy root <home>/.loom/agy and of the effective <loom user dir>/agy, in the
   OS sandbox and through the native-tool guards.
D5 Rules for agy workers come from loom, not from the operator's files: the embedded
   AGENTS.md template text (crate::assets::AGENTS_MD_TEMPLATE, about 9 KB, provider
   neutral) is written as the user-level rules file of the private state directory, and the
   worker preamble plus brief are sent as the prompt. No file is installed into the
   operator's ~/.gemini.
D6 Proxy allowlist for agy: exactly daily-cloudcode-pa.googleapis.com, www.googleapis.com,
   oauth2.googleapis.com.
D7 Native worker rules are shared: agy units count against the same 6 active and 32 queued
   per stage as Codex units, have the same 1500 s deadline, the same 262,144 byte brief
   limit, the same write-first-implementations-only rule (a failing test, failed criterion
   or review finding in code agy wrote goes to a Claude fix worker), and are started,
   messaged and cancelled only by the stage's main agent. A unit id belongs to one provider
   per stage. --after accepts codex:<unit> and agy:<unit> and may cross providers.
D8 Usage is recorded by loom. agy leaves no transcript loom parses; the worker supervisor
   appends one journal event per completed prompt with that prompt's usage, and one-shot
   runs return usage in their result.
D9 No lane is first, default or preferred. Every surface says the lane is chosen per piece
   by its nature and by quota, and that list order means nothing (recorded mistake:
   doc/loom/knowledge/mistakes/plan-authoring.md, "Doctrine Surfaces Wrote Codex as the
   Default Lane").
D10 Byte ceilings are raised by this plan, as an operator decision the plan states: the
   stage that edits a capped doctrine surface names the new ceiling in its description.
   No unrelated guidance is cut to make room.
D11 The web bundle. web/dist is committed and loom/tests/web_bundle_fresh.rs fails when it
   is stale. Every stage that edits anything under web/ (fixtures included; only *.test.*
   and *.md files are not inputs) lists web/dist/** in files, runs cd web && bun run build
   and commits web/dist before the gate, and carries
   cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh in acceptance. The
   gate never writes the bundle: its bundle criterion builds into a temporary directory and
   diffs it against web/dist. Stages that touch web/ run one after another, never in parallel.
D12 Claude-only implementation. Every stage lists implementers: ["claude"]: the work is
   security-sensitive boundary code, fixture-backed test convergence, UI, and doctrine under
   byte ceilings, and no fresh Codex quota reading exists on the planning host.

## 4. Interfaces between stages (names are binding)

Each name below is the producer's. A consumer brief that disagrees is wrong: report it.

S1 agy-boundary gives (all `pub`, every host, unless said otherwise):
- crate::agy constants: AGY_MODEL_HELIUM: &str = "gemini-helium"; AGY_MODEL_NEON =
  "gemini-4-neon"; AGY_MODEL_CARBON = "gemini-4-carbon"; AGY_MODELS: &[&str] (those three,
  that order); AGY_EFFORTS: &[&str] = ["low", "medium", "high", "xhigh"];
  AGY_IMPLEMENTER_EFFORT = "high"; AGY_SUBSTANTIAL_EFFORT = "medium";
  DEFAULT_PRESSURE_AGY_MODEL = AGY_MODEL_CARBON; DEFAULT_PRESSURE_AGY_EFFORT = "high";
  AGY_SANDBOX_DOMAINS: [&str; 3] = [daily-cloudcode-pa.googleapis.com, www.googleapis.com,
  oauth2.googleapis.com]; AGY_CLI_MISSING: &str = "agy CLI not found in PATH or common install
  locations"; AGY_NOT_SIGNED_IN: &str = "agy is not signed in for loom; run loom agy login".
- fn agy_efforts(model: &str) -> &'static [&'static str] (carbon: low, medium, high; the
  other two: all four; unknown model: empty).
- fn resolve_agy_model(id: &str) -> Option<&'static str> (exact family match).
- fn agy_model_id(model: &str, effort: &str) -> Option<String> ("<model>-<effort>" when the
  model is listed and the effort is one of agy_efforts(model)).
- fn find_agy_path() -> anyhow::Result<PathBuf> (PATH, then ~/.local/bin, then
  /usr/local/bin and /opt/homebrew/bin; shaped like crate::codex::find_codex_path).
- crate::agy::{agy_lane, AgyLane}: #[derive(Debug, Clone, PartialEq, Eq)] enum AgyLane {
  Unavailable(String), Native } with impl Default giving Unavailable(String::new()) (as
  CodexLane does); fn agy_lane() -> AgyLane. Native when the binary is found, the host
  boundary qualifies and the login home is signed in; the reason strings are AGY_CLI_MISSING,
  the host qualification's own reason, or AGY_NOT_SIGNED_IN. agy_lane() starts no agy process
  and is cheap to call repeatedly: the binary lookup is a path search, the host qualification
  (native_worker::boundary::host_boundary_qualified) is computed once per process and cached,
  and the sign-in check is a static file check.
- crate::agy::home: const TOKEN_FILE = "antigravity-oauth-token"; const SESSION_FILE =
  "antigravity-oauth-token-unified-session"; fn login_home() -> anyhow::Result<PathBuf>
  (<loom user dir>/agy/home; creates nothing); fn agy_root_of(loom_user_dir: &Path) ->
  PathBuf (loom_user_dir/agy); fn ensure_agy_roots(home: Option<&Path>, loom_user_dir:
  Option<&Path>) -> anyhow::Result<()> (creates <home>/.loom/agy and <loom_user_dir>/agy,
  0700, each only when its parent directory exists; an existing one is left as it is);
  fn signed_in(login_home: &Path) -> bool (the token file, reached without following a link
  at any component, is a regular non-empty file; no process started); struct RunHome with
  RunHome::create(login_home: &Path, run_id: &str, rules: Option<&str>) ->
  anyhow::Result<RunHome> (run_id must be an invocation id; rules over 24,000 bytes refused;
  sweeps first; writes the lease and its owner before the run directory), fn root(&self) ->
  &Path (<loom user dir>/agy/runs/<run_id>), fn state_dir(&self) -> &Path (root()/.gemini),
  fn run_id(&self) -> &str, fn mark_spawn_begun(&self) -> anyhow::Result<()> (writes the
  lease's spawn marker; call it immediately before boundary::spawn), fn record_boundary(&self,
  identity: &BoundaryIdentity) -> anyhow::Result<()> (writes the lease's boundary.json; call it
  as soon as boundary::identity_for succeeds), fn finish(self, quiescence: &Quiescence) ->
  anyhow::Result<bool> (Released: removes the run directory, then the lease, Ok(true);
  Unverified: keeps both for the sweep, Ok(false)), fn remove(self) -> anyhow::Result<()> (for
  a run that never reached spawn: removes the run directory, then the lease; already gone is
  Ok; refused with an error holding "spawn began" once mark_spawn_begun ran); fn
  sweep_run_homes() -> anyhow::Result<usize> (the D4 rules; count reclaimed).
  BoundaryIdentity is crate::native_worker::model::BoundaryIdentity, Quiescence is
  crate::native_worker::boundary::Quiescence.
- crate::agy::launch: const AGY_ENV: [(&str, &str); 2] (AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1,
  AGY_CLI_DISABLE_AUTO_UPDATE=1); const AGY_PROTECTED: [&str; 4] = [".claude", ".codex",
  ".agents", ".gemini"]; fn worker_launch(program: PathBuf, run: &RunHome) -> ProviderLaunch
  (args acp and --dangerously-skip-permissions, worktree writable); fn print_launch(program:
  PathBuf, run: &RunHome, request: &PrintRequest) -> anyhow::Result<ProviderLaunch>; fn
  usage_launch(program: PathBuf, run: &RunHome) -> ProviderLaunch (worktree read-only). Every
  launch has package PackageKind::Executable, home HomeKind::Agy { run_dir: run.root() },
  protected AGY_PROTECTED and extra_env starting with AGY_ENV. On a writable worktree every
  protected name is read-only inside the boundary whether or not it existed before the run
  (Linux creates an absent one as an empty directory first; macOS denies writes at the path).
- crate::agy::print, all fields pub: #[derive(Debug, Clone)] struct PrintRequest { prompt:
  String, model: String, effort: String, cwd: PathBuf, writable: bool, extra_env:
  Vec<(String, String)>, timeout: Duration }; #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  enum PrintStatus { Success, Error }; #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
  struct AgyUsage { input_tokens, output_tokens, thinking_tokens, cache_read_tokens,
  total_tokens: u64 } (cache_read is part of input, thinking is part of output);
  #[derive(Debug, Clone, PartialEq)] struct PrintOutcome { status: PrintStatus, response:
  String, usage: AgyUsage, finished_reason: Option<String>, error: Option<String>,
  duration_secs: f64 }; const AGY_PROMPT_MAX_BYTES: usize = 180_000; const
  AGY_RESULT_LINE_MAX: usize = 8 * 1024 * 1024; const AGY_SANDBOX_REFUSAL: &str = "agy needs
  loom's own sandbox and cannot start inside another one"; fn prompt_line(prompt: &str) ->
  String; fn parse_print_outcome(stdout: &[u8]) -> anyhow::Result<PrintOutcome> (pure; the
  last "result" event; none is an Err holding "no result event"); fn
  collect_result_lines(reader: impl std::io::BufRead) -> std::io::Result<Vec<u8>> (reads with
  crate::process::lines::read_bounded_line, so no line retains more than
  AGY_RESULT_LINE_MAX + 1 bytes; an overlong or unterminated line is dropped; returns the
  last line that parses as a result event, or empty).
  Stop handle: #[derive(Debug, Clone, Default)] struct PrintStop (Send + Sync; clones share
  one state) with fn new() -> PrintStop, fn from_flag(flag: Arc<AtomicBool>) -> PrintStop
  (shares an existing shutdown flag: a stop sets it, and setting it stops the run), fn
  stop(&self) (idempotent; a no-op once the run has ended), fn is_stopped(&self) -> bool, fn
  stop_and_wait(&self, limit: Duration) -> bool (stop, then block until the run's owner
  thread has finished its teardown or limit passes; true when teardown finished; true at once
  when no run was ever started with this handle or the run already ended).
  End of a run: #[derive(Debug)] enum AgyRunEnd<T> { Exited(anyhow::Result<T>), TimedOut {
  after: Duration }, Stopped } with fn into_result(self) -> anyhow::Result<T> (TimedOut gives
  Err "agy did not finish within <n> s", Stopped gives Err "agy run stopped"); type PrintEnd
  = AgyRunEnd<PrintOutcome>.
  fn spawn_print(request: &PrintRequest, stop: &PrintStop) -> anyhow::Result<PrintRun>;
  struct PrintRun (Send) with fn is_finished(&self) -> bool (the owner thread has ended; never
  blocks), fn stopper(&self) -> PrintStop (a clone of the handle given to spawn_print), fn
  wait(self) -> PrintEnd; fn run_print(request: &PrintRequest) -> anyhow::Result<PrintOutcome>
  (spawn_print with a fresh PrintStop, then wait().into_result()); fn usage_json(timeout:
  Duration, stop: &PrintStop) -> anyhow::Result<AgyRunEnd<String>> (agy usage --json in the
  boundary; Exited holds stdout, at most 1 MiB).
  Run rules: the prompt reaches agy on stdin, never in argv. A prompt over
  AGY_PROMPT_MAX_BYTES is refused (error text holds "180000") before anything starts. A login
  home that is not signed in fails at once with AGY_NOT_SIGNED_IN, without starting agy. A
  host whose boundary does not qualify fails with an error that starts with
  AGY_SANDBOX_REFUSAL and names the reason. These refusals are the Err of spawn_print and
  usage_json, returned on the calling thread before any thread or directory exists.
  Owner rule: spawn_print starts one owner thread per run. That thread creates the run home,
  starts the proxy, spawns the boundary (bubblewrap's --die-with-parent follows it), writes
  the prompt through a writer thread, watches the deadline (now + request.timeout) and the
  stop handle every 50 ms, tears down and is the only code that signals or reaps the
  boundary. The deadline and a stop act whether or not any caller is polling or waiting.
  spawn_print returns once the owner reports the boundary spawned, or the owner's start
  error, or a run that was stopped before it spawned (its wait gives Stopped). A PrintRun may
  move to any thread and may be dropped: dropping it detaches the owner, which still ends
  the run at its deadline. There is no pid() and no cancel(): no other thread signals a
  process group; a signal handler, a planner Stop or a shutdown calls stop() or
  stop_and_wait() on the run's PrintStop and the owner retires the boundary, including the
  macOS session cleanup. A consumer registers its PrintStop where its handler can reach it
  BEFORE it calls spawn_print, so a signal that arrives during the spawn is seen by the owner
  before or right after the boundary exists; it never needs to clear the registration,
  because a stop after the end is a no-op.
  Teardown: with a recorded identity, crate::native_worker::supervisor::retire_recorded; when
  identity_for failed, crate::native_worker::supervisor::stop_unrecorded; on a stop or a
  deadline the Linux owner first sends SIGKILL to the boundary's process group
  (crate::process::signal_group_id with the pid stored at spawn; the leader is never reaped
  before this, so the group id cannot be reused). Then RunHome::finish with the verdict: the
  run directory and the lease go only on Released, otherwise both stay for the sweep. A
  stop or deadline returns Stopped or TimedOut, never an Exited error, so a caller can tell
  a shutdown from a provider failure.
- native_worker::boundary: pub use launch_spec::{HomeKind, PackageKind, ProviderLaunch};
  #[derive(Debug, Clone, PartialEq, Eq)] struct ProviderLaunch { program: PathBuf, args:
  Vec<OsString>, package: PackageKind, home: HomeKind, extra_env: Vec<(String, String)>,
  protected: Vec<String>, worktree_writable: bool };
  PackageKind { CodexRelease, Executable }; HomeKind { Codex { codex_home: PathBuf }, Agy {
  run_dir: PathBuf } }; ProviderLaunch::codex(codex_home, codex_program). struct BoundarySpec
  { worktree: PathBuf, launch: ProviderLaunch, proxy_socket: PathBuf, loom_program: PathBuf,
  stage_cache: Option<StageCache>, invocation: String } (codex_home and codex_program are
  gone); BoundarySpec::codex(worktree, codex_home, codex_program, proxy_socket, loom_program,
  stage_cache, invocation) keeps the Codex launch byte-identical. fn host_boundary_qualified()
  -> Result<(), String> (host-only, never runs Codex, cached); native_backend_qualified keeps
  its signature. pub(crate): proxy::SOCKET_NAME, proxy::socket_dir,
  supervisor::retire_recorded, supervisor::stop_unrecorded(boundary: SpawnedBoundary) ->
  Quiescence (the existing teardown.rs function, made pub(crate) and re-exported). An agy
  launch refuses any host bind source or Seatbelt root (worktree, read roots, stage cache,
  package) that is, contains or lies inside the agy root; the only path under the agy root a
  boundary reaches is the current run's own directory (Linux: run_dir/.gemini bound at
  <HOME>/.gemini). Unchanged by S1: supervisor preflight::preflight(manifest) ->
  Result<(PathBuf, PathBuf, PathBuf), String> returning (codex_home, codex_program,
  loom_program) after native_backend_qualified; SpawnedBoundary::activate(&mut self) ->
  anyhow::Result<SandboxMode>.
- CLI: loom agy login (refused inside a loom session), loom agy status [--live] (--live runs
  one trivial confined prompt on gemini-helium-low and prints the result).

S2 agy-worker-lane gives:
- crate::native_worker::model: #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash,
  Serialize, Deserialize)] pub enum Provider { Codex, Agy } (serde lowercase "codex" / "agy",
  Default = Codex), with pub fn as_str(self), pub fn parse_selector(value: &str) ->
  Option<(Provider, &str)>, pub fn selector(self, unit: &str) -> String, Display = as_str,
  FromStr with Err = String. NativeManifest gains #[serde(default)] pub provider: Provider
  (last field); Predecessor gains #[serde(default)] pub provider: Provider; admission's
  StartRequest and relay's WorkerControlPayload::Start gain provider, and their after lists
  hold full selectors ("codex:a", "agy:b"). testkit::agy_invocation() (pub(crate)).
- NativeEvent::ThreadStarted { thread_id } is emitted for agy with the ACP session id;
  native_worker::index::threads_in and index::stage_threads (which calls it) return Codex units
  only; index_jobs::NativeJob gains pub provider: Provider.
- NativeEvent::Usage { turn_id: String, model: String, effort: String, input: u64,
  cache_read: u64, cache_write: u64, output: u64, thought: u64 } (serde kind "usage"),
  appended once per answered session/prompt, holding that prompt's usage: input =
  inputTokens, cache_read = cachedReadTokens, cache_write = cachedWriteTokens, output =
  outputTokens (thought included), thought = thoughtTokens; model is the family and effort
  the effort of the manifest.
- Implementer::Agy (YAML "agy"), Implementers::includes_agy().
- CLI grammar: loom subagents start --provider agy --unit-id <id> --brief <absolute path>
  --model <gemini-helium|gemini-4-neon|gemini-4-carbon> --effort <low|medium|high|xhigh>
  [--after codex:<unit>|agy:<unit>]...; loom subagents watch|result|status|message|cancel
  --worker agy:<unit-id>; WorkerKind::Agy. The fix-lane refusal, the watch's stall outcome
  (exit 6) and the stage's unit index treat agy units as they treat Codex units.
- BusyOp::AgyLaneProbe (wire "agy-lane-probe"); SchedulingReport.agy_lane_unavailable.
  User-visible texts, quoted exactly or not at all by every other surface: the dashboard alert
  "Agy lane unavailable: <reason> — stages listing agy run on Claude" and the loom run
  advisory "agy lane licensed for stage(s) <ids> but unavailable (<reason>) - agy-routed work
  will fall back to Claude subagents."

S3 agy-lane-guidance gives: the signal section "## Agy Implementers" (rendered when the stage
lists agy), the doctrine text, and the raised ceilings.

S4 agy-reviewer-backends gives: config keys pressure.agy_model (default gemini-4-carbon) and
pressure.agy_effort (default high); CLI flags loom pressure --agy-model and --agy-effort; loom
ask --backend agy (default model gemini-helium, --model overridable, effort fixed at low, no
configuration key); pressure wire:
PressureStepKind::Agy (wire "agy"), an agy status on the step view, agy slots in
PressureSlots, agy_missing / agy_models / agy_efforts in PressureOptions, agy: bool on the run
view. Every agy run of this stage is read-only (writable false, extra_env empty) and keeps its
PrintStop where Stop, Ctrl-C and server shutdown reach it. A plan that resolves outside the
repository gets no agy review (crate::pressure::agy_review::agy_plan_visible).
Review report location: crate::pressure::paths::agy_report_path(plan) is built like
codex_report_path (loom/src/pressure/paths.rs): the plan file's own directory joined with the
prefixed file name. For doc/plans/PLAN-foo.md the reviews are doc/plans/codex-PLAN-foo.md and
doc/plans/agy-PLAN-foo.md. Loom writes the agy report from a Success answer with text; agy
writes no file. Both reports are deleted at the start of every round, at the end of the run,
on Stop, on an error and by the plan server's recovery of an interrupted run. /address
(commands/address.md) reads whichever of the two exists and stops only when neither does.

S5 agy-quota gives: QuotaSnapshot.agy: Option<ProviderQuota> (#[serde(default,
skip_serializing_if = "Option::is_none")]), cache file quota/agy.json, history file
quota/history/agy.jsonl, crate::quota::read_history(work_root, "agy", since, until) serving
the agy history, tokens::QuotaProvider::Agy (wire "agy"), the "Agy:" line and routing strings
of the Model Budget section.

S6 agy-accounting gives: tokens::AgentKind::Agy (wire "agy"), flow agent key and id prefix
"agy-" over the ACP session id, plan-stats lane "agy" (AGY_LANE), the agy working column, loom
usage --provider agy, a provider field on the dashboard job wire. Versions: the token
checkpoint goes from 7 to 8, the plan-statistics record from 1 to 2 with no migration (older
records and checkpoints are refused as today), and the global-statistics wire stays at 1.

## 5. Working rules for every worker

- Line numbers and line ranges in a brief are hints. Locate every seam by its symbol with rg
  and keep lines another plan or an earlier stage added.
- Run no git command that writes, and no loom stage command; only the stage's main agent
  commits, checks and completes.
- Record a mistake, a surprise or a decision your brief left to you at once with
  loom memory note or loom memory decision. Never edit doc/loom/knowledge; never use
  auto-memory.
- Format only the files you own or edit: rustfmt --edition 2021 <file>... for Rust. Never run
  a project-wide formatter or a crate-wide clippy; the stage gate runs those.
- Run only module-filtered tests (cargo test --lib <module>, cargo test --test <file>, a named
  web test file); never the full suite.
- Contract files are frozen and read-only, unless your brief names one-field edits to one.
- When a decision your brief does not settle blocks you, stop and report it with the options
  you see; do not guess.

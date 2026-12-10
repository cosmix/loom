#!/usr/bin/env bash
# Drive the planner's user journeys (J1-J8 and `two chats on one feature`) in a headless browser
# against a real `loom plan` server.
#
# Usage: scripts/plan-journeys.sh [--strict] <loom-binary> <out-dir>
#   e.g. scripts/plan-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/journeys"
#
# Run from the worktree root after `cd web && bun run build` and `cargo build` (the binary embeds
# web/dist). Prints one line per journey: PASS, FAIL <why> or PENDING <what is missing>, with a
# screenshot per step under <out-dir>. --strict turns PENDING into a failure. Exits non-zero on a
# FAIL, a console or page error, or (strict) a PENDING.
#
# The server runs on a scratch clone of HEAD with the worktree's doc/ copied over it, with HOME in
# the scratch directory and a fake `claude` first on PATH, so nothing touches the operator's
# ~/.claude.json. The browser and this script keep the real HOME: playwright finds its browser
# cache through it. J8 (sessions end with the server) runs here, after the browser closes.
#
# `two chats on one feature` runs after J8 on a planner of its own, over a second clone, with the
# hosted kit's scripted responder (web/scripts/hosted/fake-claude/) as `claude`: it is stopped by
# SIGTERM and started again between the journey's two phases.
#
# tmux keeps its sockets in a directory of this run's own (TMUX_TMPDIR), so every `loom-plan-*`
# socket there is ours: cleanup never reaches a chat the operator started in another repository.
set -euo pipefail

strict=0
if [[ "${1:-}" == "--strict" ]]; then
  strict=1
  shift
fi
if [[ $# -ne 2 ]]; then
  cat >&2 <<'USAGE'
usage: scripts/plan-journeys.sh [--strict] <loom-binary> <out-dir>
USAGE
  exit 2
fi
binary=$(realpath "$1")
out_dir=$2

repo=$(git rev-parse --show-toplevel)
script_dir=$(cd "$(dirname "$0")" && pwd)
mjs="$script_dir/../web/scripts/plan-journeys.mjs"
probe="loom-journeys-probe-$$"
# Empty until created: the trap below is installed before the first mktemp, so a failed one still
# cleans up whatever the run made so far.
scratch=""
tmux_dir=""
socket_dir=""
server_pid=""
journey_pid=""

# `loom plan` names its tmux sockets loom-plan-<id>; the directory holds only this run's.
run_sockets() {
  local socket name
  for socket in "$socket_dir"/loom-plan-*; do
    [[ -S "$socket" ]] || continue
    name=$(basename "$socket")
    # A socket file can outlive its server; only a live one counts.
    if tmux -f /dev/null -L "$name" list-sessions >/dev/null 2>&1; then
      echo "$name"
    fi
  done
  return 0
}

kill_run_sockets() {
  local name
  for name in $(run_sockets); do
    tmux -f /dev/null -L "$name" kill-server 2>/dev/null || true
  done
}

cleanup() {
  local pid
  for pid in "$server_pid" "$journey_pid"; do
    [[ -n "$pid" ]] || continue
    kill -TERM "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
  if [[ -n "$socket_dir" ]]; then
    kill_run_sockets
  fi
  tmux -f /dev/null -L "$probe" kill-server 2>/dev/null || true
  if [[ -n "$scratch" ]]; then
    rm -rf "$scratch"
  fi
  if [[ -n "$tmux_dir" ]]; then
    rm -rf "$tmux_dir"
  fi
}
trap cleanup EXIT

scratch=$(mktemp -d "${TMPDIR:-/tmp}/plan-journeys.XXXXXX")
# Not under $scratch: a socket path is limited to 108 bytes (sun_path), and a long TMPDIR passes it.
tmux_dir=$(mktemp -d /tmp/lpj.XXXXXX 2>/dev/null || mktemp -d "${TMPDIR:-/tmp}/lpj.XXXXXX")
export TMUX_TMPDIR=$tmux_dir
socket_dir="$tmux_dir/tmux-$(id -u)"

# Shallow clone, sparse to doc/. Detached HEAD: `loom plan` refuses a loom/<stage> branch.
clone_project() {
  git clone --quiet --depth 1 --no-checkout "file://$repo" "$1"
  git -C "$1" sparse-checkout set doc
  git -C "$1" checkout --quiet --detach
  rm -rf "$1/doc"
  cp -R "$repo/doc" "$1/doc"
}
clone="$scratch/clone"
clone_project "$clone"

# The fake claude: only a launch carrying --session-id sleeps; everything else exits at once.
mkdir -p "$scratch/bin" "$scratch/home" "$scratch/loomhome"
cat >"$scratch/bin/claude" <<'FAKE'
#!/bin/sh
case "$*" in
  *--session-id*) exec sleep 98765 ;;
  *auth*status*) printf '{"loggedIn":true,"authMethod":"claude.ai"}\n' ;;
  *--version*) printf '9.9.9 (Claude Code)\n' ;;
  *) exit 0 ;;
esac
FAKE
chmod +x "$scratch/bin/claude"

# One probe decides whether a session start can succeed here: some sandboxes forbid the socket.
# -f /dev/null keeps the operator's ~/.tmux.conf out of it.
tmux_ok=0
if command -v tmux >/dev/null 2>&1 && tmux -f /dev/null -L "$probe" new-session -d sleep 30 2>/dev/null; then
  tmux_ok=1
fi
tmux -f /dev/null -L "$probe" kill-server 2>/dev/null || true

# Start `loom plan` on a clone with its own HOME, LOOM_HOME and `claude`. Sets planner_pid and
# planner_url (the token URL, printed within the first lines of the log).
planner_pid=""
planner_url=""
start_planner() {
  local project=$1 home=$2 loom_home=$3 bin=$4 log=$5
  (
    cd "$project"
    export HOME="$home" LOOM_HOME="$loom_home" PATH="$bin:$PATH"
    exec "$binary" plan --port 0 --no-open
  ) >"$log" 2>&1 &
  planner_pid=$!
  planner_url=""
  for _ in $(seq 1 100); do
    planner_url=$(grep -o -m1 -E 'http://[^ ]+/\?token=[^ ]+' "$log" || true)
    [[ -n "$planner_url" ]] && return 0
    if ! kill -0 "$planner_pid" 2>/dev/null; then
      echo "loom plan exited before printing a token URL:" >&2
      cat "$log" >&2
      planner_pid=""
      return 1
    fi
    sleep 0.1
  done
  echo "no token URL after 10s; server log:" >&2
  cat "$log" >&2
  return 1
}

loopback_ok() {
  node -e 'require("node:net").createServer().on("error", () => process.exit(1))
    .listen(0, "127.0.0.1", () => process.exit(0))'
}

if ! start_planner "$clone" "$scratch/home" "$scratch/loomhome" "$scratch/bin" "$scratch/server.log"; then
  server_pid=$planner_pid
  loopback_ok || echo "PENDING two chats on one feature no loopback port can be bound here"
  exit 1
fi
server_pid=$planner_pid
url=$planner_url

mjs_args=()
[[ $strict -eq 1 ]] && mjs_args+=(--strict)
[[ $tmux_ok -eq 0 ]] && mjs_args+=(--no-tmux)
status=0
node "$mjs" ${mjs_args[@]+"${mjs_args[@]}"} "$url" "$out_dir" "$clone" || status=$?

# J8: sessions end with the server. Sessions that J4 or J5 left running must go when the server
# is stopped by SIGTERM: no fake claude, and no tmux server of ours, ten seconds later.
fake_claudes() { pgrep -f '^sleep 98765$' || true; }

j8() {
  if [[ $tmux_ok -eq 0 ]]; then
    echo "PENDING J8 tmux cannot create a socket here"
    return 2
  fi
  if [[ -z "$(fake_claudes)" ]]; then
    echo "PENDING J8 no session was running to end (J4 and J5 started none)"
    return 2
  fi
  local sockets
  sockets=$(run_sockets)
  kill -TERM "$server_pid" 2>/dev/null || true
  for _ in $(seq 1 100); do
    kill -0 "$server_pid" 2>/dev/null || break
    sleep 0.1
  done
  if kill -0 "$server_pid" 2>/dev/null; then
    echo "FAIL J8 the server still runs 10 s after SIGTERM"
    return 1
  fi
  wait "$server_pid" 2>/dev/null || true
  server_pid=""
  for _ in $(seq 1 100); do
    [[ -z "$(fake_claudes)" && -z "$(run_sockets)" ]] && break
    sleep 0.1
  done
  local left
  left=$(fake_claudes | wc -l)
  if [[ $left -gt 0 ]]; then
    echo "FAIL J8 $left fake claude process(es) outlived the server by 10 s"
    return 1
  fi
  if [[ -n "$(run_sockets)" ]]; then
    echo "FAIL J8 tmux server(s) outlived the server by 10 s: $(run_sockets | tr '\n' ' ')"
    return 1
  fi
  echo "PASS J8 the server stopped on SIGTERM and took ${sockets:+its tmux sockets and }the session with it"
}

j8_status=0
j8 || j8_status=$?
if [[ $j8_status -eq 1 || ( $j8_status -eq 2 && $strict -eq 1 ) ]]; then
  status=1
fi

# two chats on one feature -----------------------------------------------------------------------

journey="$scratch/journey"
chat_mjs="$script_dir/../web/scripts/plan-journeys-chat.mjs"
fake_dir="$script_dir/../web/scripts/hosted/fake-claude"

# The responder claims one scripted reply per turn, counted by the files in turns/.
install_script() {
  rm -rf "$journey/bin/turns"
  mkdir -p "$journey/bin/turns"
  node "$chat_mjs" "$1" >"$journey/bin/script.json"
}

start_journey_planner() {
  local started=0
  start_planner "$journey/clone" "$journey/home" "$journey/loomhome" "$journey/bin" \
    "$journey/server-$1.log" || started=1
  journey_pid=$planner_pid
  return "$started"
}

# SIGTERM and wait: the same project and runtime directory are then free for the next start.
stop_journey_planner() {
  kill -TERM "$journey_pid" 2>/dev/null || true
  for _ in $(seq 1 600); do
    kill -0 "$journey_pid" 2>/dev/null || break
    sleep 0.1
  done
  if kill -0 "$journey_pid" 2>/dev/null; then
    return 1
  fi
  wait "$journey_pid" 2>/dev/null || true
  journey_pid=""
}

# One phase of the driver. Sets phase_line to what it printed; returns its exit status.
phase_line=""
run_phase() {
  local code=0
  phase_line=$(node "$mjs" ${mjs_args[@]+"${mjs_args[@]}"} --journey=two-chats "$1" \
    "$planner_url" "$out_dir" "$journey/clone") || code=$?
  [[ -n $phase_line ]] ||
    phase_line="FAIL two chats on one feature the driver printed no result with $1"
  return "$code"
}

two_chats() {
  local name="two chats on one feature" code=0
  if [[ $tmux_ok -eq 0 ]]; then
    echo "PENDING $name tmux cannot create a socket here"
    return $strict
  fi
  mkdir -p "$journey/bin" "$journey/home" "$journey/loomhome"
  clone_project "$journey/clone"
  cp "$fake_dir/claude" "$fake_dir/claude.mjs" "$journey/bin/"
  chmod +x "$journey/bin/claude"
  install_script before
  if ! start_journey_planner before; then
    echo "FAIL $name loom plan did not start"
    return 1
  fi
  run_phase --phase=before || code=1
  # Only a passed first phase has chats for the second to find.
  if [[ $phase_line != "PASS "* ]]; then
    echo "$phase_line"
    return "$code"
  fi
  if ! stop_journey_planner; then
    echo "FAIL $name loom plan still runs 60 s after SIGTERM"
    return 1
  fi
  install_script after
  if ! start_journey_planner after; then
    echo "FAIL $name loom plan did not start again"
    return 1
  fi
  run_phase --phase=after || code=1
  echo "$phase_line"
  return "$code"
}

two_chats || status=1
exit "$status"

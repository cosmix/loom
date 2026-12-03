#!/usr/bin/env bash
# Run hosted planner journeys with an isolated home, repository and tmux socket directory.
set -euo pipefail

usage() {
  echo "Usage: scripts/hosted-journeys.sh [--only <name>]... <loom-binary> <out-dir>" >&2
  exit 2
}

only=()
while [[ ${1:-} == --only ]]; do
  [[ $# -ge 2 && -n "$2" && "$2" != --* ]] || usage
  only+=("$1" "$2")
  shift 2
done
[[ $# -eq 2 ]] || usage
HOSTED_BINARY=$(realpath "$1")
[[ -f "$HOSTED_BINARY" && -x "$HOSTED_BINARY" ]] || {
  echo "Loom binary is not executable: $HOSTED_BINARY" >&2
  exit 2
}
mkdir -p "$2"
HOSTED_OUT=$(realpath "$2")
script_dir=$(cd "$(dirname "$0")" && pwd)

HOSTED_SCRATCH=""
tmux_dir=""
runner_pid=""
cleanup() {
  if [[ -n "$runner_pid" ]]; then
    kill -TERM "$runner_pid" 2>/dev/null || true
    wait "$runner_pid" 2>/dev/null || true
  fi
  if [[ -n "$tmux_dir" ]]; then
    for socket in "$tmux_dir/tmux-$(id -u)"/*; do
      [[ -S "$socket" ]] || continue
      tmux -S "$socket" -f /dev/null kill-server 2>/dev/null || true
    done
    rm -rf "$tmux_dir"
  fi
  if [[ -n "$HOSTED_SCRATCH" ]]; then
    rm -rf "$HOSTED_SCRATCH"
  fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

HOSTED_SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/hosted-journeys.XXXXXX")
# Keep the Unix socket path below the platform limit even when TMPDIR is long.
tmux_dir=$(mktemp -d /tmp/lhj.XXXXXX 2>/dev/null || mktemp -d "${TMPDIR:-/tmp}/lhj.XXXXXX")
export HOSTED_BINARY HOSTED_SCRATCH HOSTED_OUT
export TMUX_TMPDIR=$tmux_dir
bun "$script_dir/../web/scripts/hosted/run-journeys.mjs" "${only[@]}" &
runner_pid=$!
status=0
wait "$runner_pid" || status=$?
runner_pid=""
exit "$status"

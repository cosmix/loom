#!/usr/bin/env bash
set -euo pipefail

# Build and install loom locally for development
# This compiles an optimized development binary and runs install.sh

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Usage text comes from install.sh; build nothing and signal nothing.
for arg in "$@"; do
    case "$arg" in
        -h|--help) exec bash "$SCRIPT_DIR/install.sh" "$@" ;;
    esac
done

cleanup_backups() {
    local backups=()
    local depth=()
    local root file name pattern response

    # Of ~/.gemini only the top level: loom backs up nothing but GEMINI.md there,
    # and the tree below holds agy's conversations and artifacts.
    for root in "$HOME/.claude" "$HOME/.codex" "$HOME/.gemini"; do
        [[ -d "$root" ]] || continue
        depth=()
        pattern='*.bak.*'
        if [[ "$root" == "$HOME/.gemini" ]]; then
            depth=(-maxdepth 1)
            pattern='GEMINI.md.bak.*'
        fi
        while IFS= read -r -d '' file; do
            name="${file##*/}"
            if [[ "$name" =~ \.bak\.[0-9]{8}-[0-9]{6}$ ]]; then
                backups+=("$file")
            fi
        done < <(find "$root" ${depth[@]+"${depth[@]}"} -type f -name "$pattern" -print0 2>/dev/null)
    done

    [[ ${#backups[@]} -gt 0 ]] || return 0

    echo ""
    echo "Loom backup files:"
    for file in ${backups[@]+"${backups[@]}"}; do
        echo "  $file"
    done

    if ! exec 3<>/dev/tty 2>/dev/null; then
        echo "Backups kept (no interactive terminal)."
        return 0
    fi

    echo -n "Delete these backup files? [y/N] "
    if ! IFS= read -r response <&3; then
        response=""
    fi
    exec 3>&-

    if [[ "$response" =~ ^[Yy]$ ]]; then
        for file in ${backups[@]+"${backups[@]}"}; do
            rm -f "$file"
        done
        echo "Backups deleted."
    else
        echo "Backups kept."
    fi
}

# Override the repository's four-job cap for local installs, while allowing
# callers to limit concurrency on machines with less memory.
build_jobs="${CARGO_BUILD_JOBS:-$(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)}"
echo "Building development binary (jobs: $build_jobs, LTO off)..."
cd "$SCRIPT_DIR/loom"
# Keep release optimization and the installer's target/release path, but avoid
# whole-program LTO and single-unit codegen on every development rebuild.
CARGO_BUILD_JOBS="$build_jobs" \
CARGO_PROFILE_RELEASE_LTO=off \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
CARGO_PROFILE_RELEASE_INCREMENTAL=true \
cargo build --release

echo ""
echo "Running install.sh..."
cd "$SCRIPT_DIR"
bash ./install.sh "$@"

# A declined install exits non-zero, and `set -e` stops the script here, before
# the kill below.
# Stop the daemon only after the binary and hooks are both installed: a daemon
# started while the build or install is still running keeps the old binary and
# refuses every spawn because its embedded hooks differ from the installed ones.
# This deliberately stops every loom process of this user, in every repository:
# any daemon left running would refuse spawns for the same reason.
if pgrep -x loom &>/dev/null; then
    echo "Killing loom daemon..."
    pkill -x loom 2>/dev/null || true
    sleep 1
fi

cleanup_backups

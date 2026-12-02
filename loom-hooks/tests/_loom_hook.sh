#!/usr/bin/env bash
# Runs one built-in guard of the loom binary for the shell hook corpus.
#
# Source this file, then call `run_guard <name>` with the payload on stdin. The
# default binary path is resolved from this file because tests cd into temporary
# directories. Hook-only jobs have no build, so a missing binary skips the test;
# a job that builds first sets LOOM_HOOK_TEST_REQUIRE_BINARY=1, where a skip is a
# defect.

LOOM_HOOK_TEST_BIN="${LOOM_HOOK_TEST_BIN:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/loom/target/debug/loom}"

if [[ ! -x "$LOOM_HOOK_TEST_BIN" ]]; then
	if [[ "${LOOM_HOOK_TEST_REQUIRE_BINARY:-}" == 1 ]]; then
		echo "FAIL: $LOOM_HOOK_TEST_BIN is missing"
		exit 1
	fi
	echo "skip: $LOOM_HOOK_TEST_BIN is missing"
	exit 0
fi

run_guard() {
	"$LOOM_HOOK_TEST_BIN" hook run "$1"
}

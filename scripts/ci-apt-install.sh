#!/usr/bin/env bash
# Installs apt packages on a GitHub-hosted runner: ci-apt-install.sh <package>...
#
# The runner image carries third-party package sources this repository installs
# nothing from, and `apt-get update` exits non-zero when any one of them is
# unreachable or unsigned, even though every Ubuntu source was fetched. So the
# exit code of update is not the gate: a failure becomes a warning annotation and
# the install runs from the package lists that were fetched. `apt-get install`
# stays the gate, and a package it cannot install still fails the step.
set -euo pipefail

sudo apt-get update || echo "::warning::apt-get update reported an error; installing from the package lists it fetched"
sudo apt-get install -y "$@"

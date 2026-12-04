#!/usr/bin/env bash
# Seed hidden history in a scratch checkout and print the new tip.
set -euo pipefail

usage() {
  echo "Usage: scripts/live-history-fixture.sh <scratch repo> <positive version count>" >&2
  exit 2
}

[[ "$#" -eq 2 ]] || usage
[[ "$2" =~ ^[1-9][0-9]*$ && "${#2}" -le 16 && "$2" -le 9007199254740991 ]] || usage
repo="$1"
versions="$2"
feature=live-history-fixture
path="product/$feature/index.md"
ref="refs/loom/versions/features/$feature"

repo_git() {
  env -i "PATH=$PATH" GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 \
    git -C "$repo" -c core.hooksPath=/dev/null -c commit.gpgsign=false "$@"
}

validate_repo() {
  if [[ ! -d "$repo/.git" && ! -f "$repo/.git" ]]; then
    echo "Expected the root of a scratch Git checkout: $repo" >&2
    exit 2
  fi
  if [[ "$(repo_git rev-parse --show-object-format)" != sha1 ]]; then
    echo "The history store requires a SHA-1 Git repository: $repo" >&2
    exit 2
  fi
  local dir
  for dir in "$repo/doc" "$repo/doc/product"; do
    if [[ -L "$dir" || ( -e "$dir" && ! -d "$dir" ) ]]; then
      echo "Expected a real directory at $dir" >&2
      exit 2
    fi
  done
  if [[ -L "$repo/doc/product/$feature" || -e "$repo/doc/product/$feature" ]] ||
    repo_git show-ref --verify --quiet "$ref" ||
    repo_git symbolic-ref --quiet "$ref" >/dev/null; then
    echo "The history fixture feature or ref already exists in $repo" >&2
    exit 2
  fi
}

fixture_data() {
  LC_ALL=C awk -v mode="$1" -v versions="$versions" -v path="$path" -v ref="$ref" '
    function document(version, suffix) {
      suffix = sprintf("\nSaved version %016.0f.\n", version)
      return heading substr(body, 1, bytes - length(heading) - length(suffix)) suffix
    }

    BEGIN {
      # 1 MB in ASCII, below the planner limit of 1 MiB.
      bytes = 1000000
      heading = "# Live history fixture\n\n"
      paragraph = "This paragraph supplies stable text for the planner history fixture. "
      while (length(paragraph) < 512) paragraph = paragraph paragraph
      body = paragraph "\n\n"
      while (length(body) < bytes) body = body body

      if (mode == "working") {
        # A one-version run can still compare two full documents.
        printf "%s", document(versions == 1 ? 2 : versions)
        exit
      }

      # Meta paths are relative to doc/, while the tree paths include doc/.
      for (version = 1; version <= versions; version++) {
        # A pause closes each burst so every commit has its own timeline row.
        meta = "{\"path\":\"%s\",\"kind\":{\"Edit\":{\"cause\":\"Pause\"}}," \
          "\"author\":{\"Person\":\"history-reader\"},\"made_at\":%.0f}"
        message = sprintf("loom document version 1\n\n" meta, path, 1700000000000 + version)
        printf "commit %s\n", ref
        print "author loom planner <planner@loom.invalid> 1700000000 +0000"
        print "committer loom planner <planner@loom.invalid> 1700000000 +0000"
        printf "data %d\n%s\n", length(message), message
        printf "M 100644 inline doc/%s\ndata %d\n%s\n\n", path, bytes, document(version)
      }
      print "done"
    }
  '
}

validate_repo
fixture_data import | repo_git fast-import --quiet --done
mkdir -p -- "$repo/doc/product"
mkdir -- "$repo/doc/product/$feature"
(set -o noclobber; fixture_data working > "$repo/doc/$path")
repo_git rev-parse --verify "$ref"

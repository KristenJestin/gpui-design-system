#!/usr/bin/env bash
# Whether what is drawn changed between two commits: `drawn=true` or `drawn=false`.
#
#   tools/drawn.sh <base> <head>
set -euo pipefail

[ $# -eq 2 ] || { echo "usage: drawn.sh <base> <head>" >&2; exit 2; }

# A base that is not there (a branch's first push) says nothing: the pictures are made.
if ! git cat-file -e "$1^{commit}" 2>/dev/null; then echo drawn=true; exit 0; fi

changed=$(git diff --name-only --no-renames "$1" "$2")
if grep -qE '^(src/|examples/|assets/|Cargo\.(toml|lock)$|tools/(drawn|gallery-pictures)\.sh$|\.github/workflows/ci\.yml$)' <<<"$changed"; then
  echo drawn=true
else
  echo drawn=false
fi

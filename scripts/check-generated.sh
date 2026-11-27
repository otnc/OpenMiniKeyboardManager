#!/usr/bin/env bash
# Generates THIRD_PARTY_NOTICES.md and the localized documents again and fails if they differ from what is committed. Needs cargo-about 0.9 and the npm packages (npm ci).
#
#   bash scripts/check-generated.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
bash scripts/gen-notices.sh
npx kiritan build
if [[ -n $(git status --porcelain) ]]; then
  git status --short
  git --no-pager diff --stat
  echo 'Generated files are out of date; run bash scripts/check-generated.sh and commit the changes.' >&2
  exit 1
fi
echo 'Generated files are up to date.'

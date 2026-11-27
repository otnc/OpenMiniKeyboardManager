#!/usr/bin/env bash
# Writes THIRD_PARTY_NOTICES.md from the licenses of the crates in the Windows build. Needs cargo-about 0.9 (cargo install --locked cargo-about --features cli).
#
#   bash scripts/gen-notices.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
notices=$(cargo about generate --fail about.hbs)
# Some license texts come with CRLF line endings; the repository keeps LF.
printf '%s\n' "$notices" | tr -d '\r' > THIRD_PARTY_NOTICES.md

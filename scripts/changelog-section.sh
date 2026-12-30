#!/usr/bin/env bash
# Prints the section of one version from CHANGELOG.md, without its heading: the text of the GitHub
# release. Fails when the version has no section or an empty one.
#   changelog-section.sh <version>      for example 0.1.5
set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 <version>" >&2; exit 2; }
changelog="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/CHANGELOG.md"

section="$(awk -v version="$1" '
  /^## / { inside = ($2 == version); next }
  inside { print }' "$changelog" | sed '/./,$!d')"
[ -n "$section" ] || { echo "✗ CHANGELOG.md has no text for version $1" >&2; exit 1; }
printf '%s\n' "$section"

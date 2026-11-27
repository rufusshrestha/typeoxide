#!/usr/bin/env bash
# Print the CHANGELOG.md section for a version (without its "## [x.y.z]" heading).
# Usage: changelog-section.sh 1.0.0 [CHANGELOG.md]
# Exits non-zero if the version has no section, so a release can't go out without notes.
set -euo pipefail
version="${1:?usage: changelog-section.sh VERSION [CHANGELOG.md]}"
file="${2:-CHANGELOG.md}"
section="$(awk -v head="## [${version}]" '
  index($0, "## [") == 1 { printing = (index($0, head) == 1); next }
  printing { print }
' "$file")"
# Trim leading/trailing blank lines.
section="$(printf '%s\n' "$section" | sed -e '/./,$!d' | tac | sed -e '/./,$!d' | tac)"
if [ -z "$section" ]; then
  echo "error: no '## [${version}]' section in ${file}" >&2
  exit 1
fi
printf '%s\n' "$section"

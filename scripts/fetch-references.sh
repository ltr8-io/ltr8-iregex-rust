#!/usr/bin/env bash
#
# Fetches what the tests read besides the conformance suite, into the gitignored .references/:
#
#   ltr8-iregex/conformance/tools/stable-categories.json   the code points on which every host the
#       ports run on gives one category, at the hub commit SUITE_PIN names. A test holds this
#       library's table to it.
#   ltr8-unicode-identifier/ucd/                           the Unicode data the table is made from,
#       and the licence it carries, at the commit pinned below. scripts/generate-categories.py reads
#       the first, and a test the second.
#
# Each is pinned to a commit by its full SHA, never a branch or a tag: what the tests read changes
# with a deliberate commit here and with nothing else. A directory already at its commit is left.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REFS="$ROOT/.references"

IREGEX_PIN="$(cat "$ROOT/SUITE_PIN")"
UCD_PIN="48c15a94dca955e98743474583aa9031e7c24c25"

fail() {
  echo "fetch-references: $*" >&2
  exit 1
}

[[ "$IREGEX_PIN" =~ ^[0-9a-f]{40}$ ]] || fail "SUITE_PIN does not hold one commit: '$IREGEX_PIN'"

# fetch <directory> <repository> <commit> <path>...
# Puts the paths given, as the commit holds them, under .references/<directory>, with the commit in
# .references/<directory>/COMMIT.
fetch() {
  local name="$1" repository="$2" pin="$3"
  shift 3
  local target="$REFS/$name"
  if [ -f "$target/COMMIT" ] && [ "$(cat "$target/COMMIT")" = "$pin" ]; then
    echo "fetch-references: $name is already at $pin"
    return
  fi
  mkdir -p "$REFS"
  local stage
  stage="$(mktemp -d "$REFS/.stage.XXXXXX")"
  local paths=()
  for path in "$@"; do paths+=("$repository-$pin/$path"); done
  # The archive is written to a file and unpacked from it, as in fetch-suite.sh.
  local archive="$stage/archive"
  echo "fetch-references: taking $name at $pin"
  curl --fail --silent --show-error --location --retry 3 --output "$archive" \
    "https://codeload.github.com/ltr8-io/$repository/tar.gz/$pin" \
    || { rm -rf "$stage"; fail "could not fetch $name at $pin"; }
  gzip -t "$archive" && tar -xzf "$archive" -C "$stage" --strip-components=1 "${paths[@]}" \
    || { rm -rf "$stage"; fail "the archive of $name at $pin is cut short, or lacks a file"; }
  rm "$archive"
  printf '%s\n' "$pin" > "$stage/COMMIT"
  rm -rf "$target"
  mv "$stage" "$target"
}

fetch ltr8-iregex ltr8-iregex "$IREGEX_PIN" conformance/tools/stable-categories.json
fetch ltr8-unicode-identifier ltr8-unicode-identifier "$UCD_PIN" \
  ucd/18.0.0/DerivedGeneralCategory.txt ucd/license.txt

echo "fetch-references: ready in .references/"

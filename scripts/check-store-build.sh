#!/bin/bash
# Stops a store build that names one of Apple's private functions.
#
# App Review rejects a binary that references a non-public API, used or not
# (a Mac app was turned down for `_CGSSetWindowBackgroundBlurRadius`, which
# the windowing library winit names for blurred window backgrounds). The
# store library is built without winit; this check keeps it that way.
#
#   scripts/check-store-build.sh <file or folder> …
#
# Takes static libraries (.a), programs, app bundles, .xcarchive and
# .xcframework folders; a folder is searched for libraries and programs.
# Exit code 1 when a name is found, 2 when there was nothing to check.
set -euo pipefail

# The names App Review has rejected, without the leading underscore (found as
# text, so a symbol table entry and a string both count).
PRIVATE=(
  CGSSetWindowBackgroundBlurRadius   # winit: blurred window background
  CGSMainConnectionID                # winit: the same code
)

if [ $# -eq 0 ]; then
  echo "usage: $0 <library, program, .app, .xcarchive or .xcframework> …" >&2
  exit 2
fi

# what to read under a path: static libraries and Mach-O files
files_of() {
  if [ -f "$1" ]; then
    echo "$1"
  elif [ -d "$1" ]; then
    find "$1" -type f \( -name '*.a' -o -name '*.dylib' -o -perm +111 \) -print0 |
      while IFS= read -r -d '' f; do
        case "$f" in
          *.a | *.dylib) echo "$f" ;;
          *) if file -b "$f" | grep -q 'Mach-O'; then echo "$f"; fi ;;
        esac
      done
  else
    echo "✗ not found: $1" >&2
    exit 2
  fi
}

checked=0
found=0
for path in "$@"; do
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    checked=$((checked + 1))
    for name in "${PRIVATE[@]}"; do
      if LC_ALL=C grep -a -q -F "$name" "$f"; then
        echo "✗ $name in $f"
        found=$((found + 1))
      fi
    done
  done < <(files_of "$path")
done

if [ "$checked" -eq 0 ]; then
  echo "✗ nothing to check in: $*" >&2
  exit 2
fi
if [ "$found" -gt 0 ]; then
  echo "✗ $found private function reference(s): App Review would reject this build."
  echo "  (cargo tree -i winit --target <target> shows what brings the windowing library in)"
  exit 1
fi
echo "✓ no private function names in $checked file(s)"

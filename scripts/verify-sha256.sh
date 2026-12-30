#!/usr/bin/env sh
# Sado artifact SHA-256 verification for Linux/macOS.
# Usage:
#   sh scripts/verify-sha256.sh dist/Sado-0.1.0-android-arm64-v8a.apk [expected-hex]
set -eu
FILE="$1"
EXPECTED="${2:-}"
if [ ! -f "$FILE" ]; then
  echo "File not found: $FILE" >&2
  exit 1
fi
if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL=$(sha256sum "$FILE" | awk '{print $1}')
else
  ACTUAL=$(shasum -a 256 "$FILE" | awk '{print $1}')
fi
ACTUAL=$(printf '%s' "$ACTUAL" | tr 'A-F' 'a-f')
if [ -z "$EXPECTED" ]; then
  DIR=$(dirname "$FILE")
  NAME=$(basename "$FILE")
  SUMFILE="$DIR/SHA256SUMS.txt"
  if [ -f "$SUMFILE" ]; then
    EXPECTED=$(grep -E "[[:space:]]${NAME}$" "$SUMFILE" | head -n 1 | awk '{print $1}' || true)
  fi
  if [ -z "$EXPECTED" ] && [ -f "${FILE}.sha256" ]; then
    EXPECTED=$(awk '{print $1}' "${FILE}.sha256")
  fi
  if [ -z "$EXPECTED" ]; then
    echo "SHA256($NAME) = $ACTUAL"
    echo "No expected hash found; compare manually."
    exit 0
  fi
fi
EXPECTED=$(printf '%s' "$EXPECTED" | tr 'A-F' 'a-f')
if [ "$ACTUAL" = "$EXPECTED" ]; then
  echo "OK  $FILE"
  echo "SHA-256 matches: $ACTUAL"
else
  echo "MISMATCH  $FILE"
  echo "expected: $EXPECTED"
  echo "actual  : $ACTUAL"
  exit 1
fi

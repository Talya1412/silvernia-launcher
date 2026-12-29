#!/bin/bash
# synchelpers.sh — copy the freshly built GNU debug sp-helper.exe into every
# consumer the differential harness uses, so both sides always invoke the SAME
# helper build. Stale copies once caused false vi-* DIFFs (old build failed
# vi-config-set where the current one succeeds).
set -e
cd "$(dirname "$0")/../.."
TRIPLE=x86_64-pc-windows-gnu
SRC="target/$TRIPLE/debug/sp-helper.exe"
HJ=tools/contract/harness.local.json
RES=$(node -e "console.log(JSON.parse(require('fs').readFileSync('$HJ','utf8')).resourcesDir)" 2>/dev/null)
EEXE=$(node -e "console.log(JSON.parse(require('fs').readFileSync('$HJ','utf8')).electronExe)" 2>/dev/null)
if [ ! -f "$SRC" ]; then echo "synchelpers: missing $SRC — build first" >&2; exit 2; fi
n=0
if [ -n "$RES" ] && [ -d "$RES/silver/bin" ]; then
  if ! cmp -s "$SRC" "$RES/silver/bin/sp-helper.exe"; then cp "$SRC" "$RES/silver/bin/sp-helper.exe"; echo "synchelpers: refreshed $RES/silver/bin/sp-helper.exe"; n=1; fi
fi
if [ -n "$EEXE" ]; then
  EDIR=$(dirname "$EEXE")/resources/silver/bin
  if [ -d "$EDIR" ]; then
    if ! cmp -s "$SRC" "$EDIR/sp-helper.exe"; then cp "$SRC" "$EDIR/sp-helper.exe" && echo "synchelpers: refreshed electron test copy sp-helper.exe"; n=1; fi
  fi
fi
[ "$n" = "0" ] && echo "synchelpers: all up to date"
exit 0

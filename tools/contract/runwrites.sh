#!/usr/bin/bash
# run every scenario in tools/contract/scenarios/*.json (or a filtered subset)
# usage: runwrites.sh [substring-filter]
cd "$(dirname "$0")/../.."
pass=0; diffc=0; errc=0
declare -a rows
for f in tools/contract/scenarios/*.json; do
  base=$(basename "$f" .json)
  if [ -n "$1" ] && [[ "$base" != *"$1"* ]]; then continue; fi
  out=$(node tools/contract/write.cjs "$f" 2>/dev/null | grep -E '^WRITE-HARNESS (MATCH|DIFF|ALLOWED)')
  verdict=$(echo "$out" | grep -oE '^(WRITE-HARNESS) (MATCH|DIFF|ALLOWED)' | awk '{print $2}')
  if [ "$verdict" = "MATCH" ]; then pass=$((pass+1)); v=MATCH
  elif [ "$verdict" = "ALLOWED" ]; then pass=$((pass+1)); v=ALLOWED
  elif [ "$verdict" = "DIFF" ]; then diffc=$((diffc+1)); v=DIFF
  else errc=$((errc+1)); v=ERR
  fi
  rows+=("$base: $v")
  echo "$base: $v"
done
echo "TOTALS match=$pass diff=$diffc err=$errc"

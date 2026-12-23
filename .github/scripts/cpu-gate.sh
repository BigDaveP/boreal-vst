#!/usr/bin/env bash
# Reads `boreal-render bench` output on stdin and fails unless the average
# cpu_ratio of the line for block size $1 is below 1.0 (spec §7).
# Usage: cpu-gate.sh <block> < bench-output
set -euo pipefail
block="$1"
input=$(tr -d '\r')
ratio=$(printf '%s\n' "$input" \
  | sed -n "s/^block=${block} rate=[0-9][0-9]* cpu_ratio=\([0-9][0-9]*\.[0-9][0-9]*\)\$/\1/p" \
  | head -n 1)
if [ -z "$ratio" ]; then
  echo "::error::no 'block=${block} rate=... cpu_ratio=...' line in the bench output"
  exit 1
fi
if awk -v r="$ratio" 'BEGIN { exit !(r + 0 < 1.0) }'; then
  echo "cpu_ratio=${ratio} < 1.0 at block ${block}: OK"
else
  echo "::error::cpu_ratio=${ratio} >= 1.0 at block ${block}: the chain does not run in real time"
  exit 1
fi

#!/usr/bin/env bash
# Documentation checks: every ADR has a Status line and a Date line; ADR numbers are unique.
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0
shopt -s nullglob
for f in docs/adr/[0-9][0-9][0-9][0-9]-*.md; do
  grep -q '^Status:' "$f" || { echo "missing 'Status:' in $f"; fail=1; }
  grep -q '^Date:' "$f" || { echo "missing 'Date:' in $f"; fail=1; }
done
dups=$(ls docs/adr | grep -E '^[0-9]{4}-' | cut -c1-4 | sort | uniq -d || true)
if [ -n "$dups" ]; then echo "duplicate ADR numbers: $dups"; fail=1; fi
exit $fail

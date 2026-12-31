#!/usr/bin/env bash
# Checks Blood file sizes: lines per tracked .blood file, test files (*_tests.blood, tests/) apart.
#   warn  > 800 lines                 error > 1500 lines unless listed in
#   warn  > 1000 lines in a test file       scripts/file-size-exceptions.txt ("<path> <ceiling>")
# The release notes text.blood embeds grow with every release and are not counted.
# Usage: scripts/file-size.sh [--warn-only] [--update-exceptions [--allow-raise]]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

SOFT=800 HARD=1500 TESTCAP=1000
EXC=scripts/file-size-exceptions.txt
warn_only=0 update=0 raise=0
for a in "$@"; do
  case "$a" in
    --warn-only) warn_only=1 ;;
    --update-exceptions) update=1 ;;
    --allow-raise) raise=1 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

# "<path> <lines> <test lines>"; one of the two is 0.
measure() {
  git ls-files -z '*.blood' ':!agent/src/fork_release_notes/text.blood' | xargs -0 awk '
    function flush() { if (name != "") print name, (test ? 0 : lines), (test ? lines : 0) }
    FNR == 1 { flush(); name = FILENAME; test = (name ~ /(^|\/)tests?\.blood$|_tests\.blood$|(^|\/)tests\//) }
    { lines = FNR }
    END { flush() }'
}

rows=$(measure)
ceil_of() { [ -f "$EXC" ] && awk -v p="$1" '$1 == p { print $2; exit }' "$EXC" || true; }

errors=0 warns=0 oversoft=0 overhard=0
out=$(mktemp); trap 'rm -f "$out"' EXIT
ann() { [ "${GITHUB_ACTIONS:-}" = true ] && echo "::$1 file=$2::$3" || true; }

while read -r p prod test; do
  if [ "$test" -gt "$TESTCAP" ]; then
    warns=$((warns + 1))
    printf '%6d  %-6s %s\n' "$test" "tests" "$p" >> "$out"
    ann warning "$p" "test file has $test lines (limit $TESTCAP)"
  fi
  [ "$prod" -gt "$SOFT" ] || continue
  oversoft=$((oversoft + 1))
  if [ "$prod" -gt "$HARD" ]; then
    overhard=$((overhard + 1))
    limit=$(ceil_of "$p"); limit=${limit:-$HARD}
    if [ "$prod" -gt "$limit" ]; then
      errors=$((errors + 1))
      printf '%6d  %-6s %s (limit %d)\n' "$prod" "ERROR" "$p" "$limit" >> "$out"
      ann error "$p" "$prod lines, limit $limit; split a module out before adding more"
    else
      warns=$((warns + 1))
      printf '%6d  %-6s %s (exception, ceiling %d)\n' "$prod" "warn" "$p" "$limit" >> "$out"
      ann warning "$p" "$prod lines (exception ceiling $limit, soft limit $SOFT)"
    fi
  else
    warns=$((warns + 1))
    printf '%6d  %-6s %s\n' "$prod" "warn" "$p" >> "$out"
    ann warning "$p" "$prod lines (soft limit $SOFT)"
  fi
done <<< "$rows"

sort -rn "$out"
echo "over $SOFT: $oversoft, over $HARD: $overhard, errors: $errors, warnings: $warns"

if [ "$update" -eq 1 ]; then
  tmp=$(mktemp)
  {
    echo "# <path> <ceiling>: non-test line ceilings for files above $HARD. Ceilings only go down."
    echo "# Refresh with scripts/file-size.sh --update-exceptions."
    while read -r p prod _; do
      [ "$prod" -gt "$HARD" ] || continue
      old=$(ceil_of "$p")
      if [ -z "$old" ]; then
        if [ "$raise" -eq 1 ]; then echo "$p $prod"; else echo "not listing new oversized file $p ($prod); use --allow-raise" >&2; fi
      elif [ "$prod" -gt "$old" ] && [ "$raise" -eq 0 ]; then
        echo "$p $old"
      else
        echo "$p $prod"
      fi
    done <<< "$rows" | sort
  } > "$tmp"
  mv "$tmp" "$EXC"
  echo "wrote $EXC ($(grep -vc '^#' "$EXC") entries)"
  exit 0
fi

[ "$warn_only" -eq 1 ] && exit 0
[ "$errors" -eq 0 ]

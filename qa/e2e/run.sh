#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The editor's end-to-end suite on one machine, the same on Linux, macOS
# and Windows (under bash).
#
#   qa/e2e/run.sh [out dir]          default: runs/editor/<os>-<arch>
#
# 1. The suite: every scenario in a headless window, a screenshot at the
#    end of each under <out>/shots where a renderer starts.
# 2. The logged bugs: the ignored scenarios alone. A bug that no longer
#    shows is reported, so its entry in docs/qa/ui-bugs.md can close.
#    This step never fails the run.
# 3. With EDITOR_E2E_WINDOW=1: every scenario again in an ordinary
#    window, one process each. Needs a desktop session (on Linux, a
#    display such as a virtual one). EDITOR_E2E_PACE is the wait between
#    inputs in milliseconds (default 20), EDITOR_E2E_LIMIT the seconds a
#    scenario may take (default 120), and EDITOR_E2E_ONLY the names of
#    the scenarios to play there, separated by spaces (default all).
#
# Writes <out>/status.md and one log per step. Exits non-zero when step 1
# or step 3 fails.
set -uo pipefail

case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  MINGW* | MSYS* | CYGWIN*) os=windows ;;
  *) os=$(uname -s | tr '[:upper:]' '[:lower:]') ;;
esac
root=$(cd "$(dirname "$0")/../.." && pwd)
out=${1:-$root/runs/editor/$os-$(uname -m)}
mkdir -p "$out/shots"
out=$(cd "$out" && pwd)
cd "$root"

# Keep each suite's screenshots and output together on a manual run.
if [ -z "${EDITOR_DIRECTION_FEATURES:-}" ]; then
  result=0
  for features in e2e e2e,bidi-direction; do
    echo "== $os: $features"
    EDITOR_DIRECTION_FEATURES="$features" bash "$0" "$out/$features" || result=1
    grep -E '^test |^running ' "$out/$features/suite.log" || result=1
  done
  exit "$result"
fi
suite=(--locked -p editor-gpui --features "$EDITOR_DIRECTION_FEATURES" --test e2e)
status=0
rows=()
step() { # name, log file, command...
  local name=$1 log=$2
  shift 2
  local start=$SECONDS
  echo "== $name"
  "$@" > "$out/$log" 2>&1
  local rc=$?
  local took=$((SECONDS - start))
  if [ "$rc" -eq 0 ]; then
    rows+=("| $name | pass | ${took}s |")
  else
    rows+=("| $name | **fail** (exit $rc) | ${took}s |")
    # The first failures in the job's own output, for a runner whose
    # saved logs cannot be fetched.
    echo "-- $name: first failures"
    grep -m 3 -A 12 -E 'panicked at|^error' "$out/$log" || tail -n 40 "$out/$log"
  fi
  return "$rc"
}

# 1. The suite.
export EDITOR_E2E_SHOTS="$out/shots"
step "suite: every scenario, headless" suite.log cargo test "${suite[@]}" || status=1
unset EDITOR_E2E_SHOTS
summary=$(grep -E '^test result:' "$out/suite.log" | tail -1)
rows+=("| suite totals | ${summary#test result: } | |")
shots=$(find "$out/shots" -name '*.png' | wc -l | tr -d ' ')
rows+=("| screenshots saved | $shots | |")

# 2. The logged bugs, each by its number.
echo "== logged bugs: the ignored scenarios"
cargo test "${suite[@]}" -- --ignored > "$out/bugs.log" 2>&1
summary=$(grep -E '^test result:' "$out/bugs.log" | tail -1)
rows+=("| logged bugs: the ignored scenarios | ${summary#test result: } | |")
bugs=()
known=" "
while read -r bug name; do
  known="$known$name "
  if grep -q "^test $name \.\.\. ok" "$out/bugs.log"; then
    bugs+=("| $bug | \`$name\` | **passes now**: close the entry |")
  else
    bugs+=("| $bug | \`$name\` | still shows |")
  fi
done < <(awk '/#\[ignore = "UI-/ { split($0, a, "\""); bug = a[2]; next }
              bug != "" { gsub(/[ ,]/, ""); print bug, $0; bug = "" }' \
           crates/editor-gpui/tests/e2e.rs)

# 3. The same scenarios in an ordinary window.
if [ -n "${EDITOR_E2E_WINDOW:-}" ]; then
  example=(--locked -p editor-gpui --features "$EDITOR_DIRECTION_FEATURES" --example e2e_window)
  if step "window: build the player" window-build.log cargo build "${example[@]}"; then
    export EDITOR_E2E_START_MS=${EDITOR_E2E_START_MS:-800} EDITOR_E2E_HOLD_MS=${EDITOR_E2E_HOLD_MS:-100}
    target=$(cargo metadata --format-version 1 --no-deps 2> /dev/null |
      sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' | sed 's|\\\\|/|g')
    player="$target/debug/examples/e2e_window"
    [ -x "$player" ] || player="$player.exe"
    : > "$out/window.log"
    passed=0 failed=0
    names=${EDITOR_E2E_ONLY:-$("$player" --list | tr -d '\r')}
    for name in $names; do
      # A scenario that does not end in its time is a failure, so one
      # window that never closes cannot hold up the run.
      perl -e 'alarm shift; exec @ARGV' "${EDITOR_E2E_LIMIT:-120}" \
        "$player" "$name" "${EDITOR_E2E_PACE:-20}" > "$out/window-one.log" 2>&1
      rc=$?
      cat "$out/window-one.log" >> "$out/window.log"
      if [ "$rc" -eq 0 ]; then
        passed=$((passed + 1))
        echo "window: $name passed"
      else
        failed=$((failed + 1))
        grep -q "^FAIL $name" "$out/window-one.log" ||
          echo "FAIL $name: no result (exit $rc)" >> "$out/window.log"
        echo "window: $name FAILED (exit $rc)"
        tail -n 15 "$out/window-one.log"
      fi
    done
    rows+=("| window: every scenario | $passed passed, $failed failed (logged bugs included) | |")
    # Only a scenario of a logged bug may fail.
    for name in $(sed -n 's/^FAIL \([a-z0-9_]*\).*/\1/p' "$out/window.log" | sort -u); do
      case "$known" in
        *" $name "*) ;;
        *) rows+=("| window: unexpected failure | \`$name\` | |"); status=1 ;;
      esac
    done
  else
    status=1
  fi
fi

{
  echo "# Editor end-to-end run: $os $(uname -m)"
  echo
  echo "| Step | Result | Time |"
  echo "| --- | --- | --- |"
  printf '%s\n' "${rows[@]}"
  echo
  echo "| Bug | Scenario | Now |"
  echo "| --- | --- | --- |"
  # The older bash of macOS calls an empty array unbound under set -u.
  printf '%s\n' ${bugs[@]+"${bugs[@]}"}
} > "$out/status.md"
cat "$out/status.md"
exit "$status"

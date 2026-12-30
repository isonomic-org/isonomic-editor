#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
# Compare the test runner's verdicts with the player's planned frame counts.
set -euo pipefail
cd "$1"
mkdir -p videos
awk '
  { sub(/\r$/, "") }
  /^running [0-9]+ tests$/ { total = $2; runs++ }
  /^recording / {
    if (NF != 3 || $2 !~ /^[a-z0-9_]+$/ || $3 !~ /^[1-9][0-9]*$/ || $2 in frames) exit 1
    frames[$2] = $3
    plans++
  }
  /^test .* \.\.\. / {
    if (seen[$2]++) exit 1
    results++
    if ($4 ~ /^ignored/ || $2 == "every_scenario_has_a_test_and_every_feature_is_listed") next
    if (($4 != "ok" && $4 != "FAILED") || !($2 in frames)) exit 1
    print $2, frames[$2]
    cases++
  }
  END { if (runs != 1 || total != results || !cases || cases != plans) exit 1 }
' suite.log > recordings.txt || { echo "Missing or inconsistent recording plan" >&2; exit 1; }

while read -r name count; do
  video="videos/$name.mp4"
  ffmpeg -nostdin -loglevel error -xerror -n -framerate 4 -start_number 0 -start_number_range 1 \
    -i "shots/$name-frame-%05d.png" -c:v libx264 -pix_fmt yuv420p "$video"
  decoded=$(ffmpeg -nostdin -loglevel error -xerror -i "$video" -map 0:v:0 \
    -f framemd5 - | awk '/^0,/ {n++} END {print n+0}')
  if [[ "$decoded" != "$count" ]]; then
    echo "$name: decoded $decoded of $count frames" >&2
    exit 1
  fi
  echo "$name: $decoded frames"
done < recordings.txt

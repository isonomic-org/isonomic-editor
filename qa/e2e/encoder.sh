#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
# Supply a job-local FFmpeg only when the runner has none.
set -euo pipefail
cd "$1"
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64)
    target=linux-x64 version=4.1.0
    digest='Y5BWhGLU/WpQjOArNIgXD3z5mxxdV8c41C+U15nsE5yF8tVcdCGet5zPs5Zy3Ta6bU7haGpIzryutqCGQA/W8A==' ;;
  Darwin-arm64)
    target=darwin-arm64 version=4.1.5
    digest='hYqTiP63mXz7wSQfuqfFwfLOfwwFChUedeCVKkBtl/cliaTM7/ePI9bVzfZ2c+dWu3TqCwLDRWNSJ5pqZl8otA==' ;;
  Darwin-x86_64)
    target=darwin-x64 version=4.1.0
    digest='Z4EyG3cIFjdhlY8wI9aLUXuH8nVt7E9SlMVZtWvSPnm2sm37/yC2CwjUzyCQbJbySnef1tQwGG2Sx+uWhd9IAw==' ;;
  *) echo "Recording requires ffmpeg on PATH" >&2; exit 1 ;;
esac
curl -fsSL --retry 3 -o encoder.tgz \
  "https://registry.npmjs.org/@ffmpeg-installer/$target/-/$target-$version.tgz"
test "$(openssl dgst -sha512 -binary encoder.tgz | openssl base64 -A)" = "$digest"
tar -xzf encoder.tgz --strip-components=1 package/ffmpeg
chmod +x ffmpeg

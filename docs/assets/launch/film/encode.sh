#!/usr/bin/env bash
# Encodes rendered frames and the score into the delivered MP4.
#   ./encode.sh <frames-dir> <score.wav> <out.mp4>
# H.264 High, 1920x1080, 30 fps, yuv420p, BT.709; AAC 192 kb/s; moov atom first for web playback.
set -euo pipefail
frames="${1:?frames dir}"; score="${2:?score.wav}"; out="${3:?out.mp4}"
ffmpeg -v error -y -framerate 30 -i "$frames/f_%05d.png" -i "$score" \
  -c:v libx264 -preset slow -crf 16 -profile:v high -pix_fmt yuv420p \
  -color_primaries bt709 -color_trc bt709 -colorspace bt709 \
  -c:a aac -b:a 192k -movflags +faststart -shortest "$out"

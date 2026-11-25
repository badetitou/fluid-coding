#!/usr/bin/env bash
# Turn the committed app screenshots into short demo reels. No network, no AI service.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

FONT="${FONT:-/System/Library/Fonts/Supplemental/Arial.ttf}"
if [[ ! -f "$FONT" ]]; then
  FONT="$(fc-match -f '%{file}\n' Arial | head -n 1)"
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

titled() {
  local source="$1" title="$2" subtitle="$3" target="$4"
  magick "$source" \
    -gravity northwest -font "$FONT" -pointsize 34 \
    -undercolor 'rgba(7,17,31,0.78)' -fill '#2dd4bf' -annotate +48+46 "$title" \
    -pointsize 21 -undercolor 'rgba(7,17,31,0.70)' -fill white -annotate +48+104 "$subtitle" \
    "$target"
}

clip() {
  local first="$1" second="$2" title="$3" subtitle="$4" output="$5"
  local a="$TMP/a.png" b="$TMP/b.png"
  titled "$first" "$title" "$subtitle" "$a"
  titled "$second" "$title" "$subtitle" "$b"
  ffmpeg -y -loglevel error \
    -loop 1 -framerate 30 -t 4 -i "$a" \
    -loop 1 -framerate 30 -t 4 -i "$b" \
    -filter_complex "
      [0:v]scale=1600:900:force_original_aspect_ratio=increase,crop=1600:900,
      zoompan=z='min(zoom+0.0007,1.07)':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=1:s=1280x720:fps=30,
      format=yuv420p[a];
      [1:v]scale=1600:900:force_original_aspect_ratio=increase,crop=1600:900,
      zoompan=z='min(1.07-zoom*0.0004,1.07)':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=1:s=1280x720:fps=30,
      format=yuv420p[b];
      [a][b]xfade=transition=fade:duration=1:offset=3[v]
    " \
    -map '[v]' -c:v libx264 -preset veryfast -crf 23 -pix_fmt yuv420p \
    -movflags +faststart -an "$output"
}

clip demo/screenshots/01-home.png demo/screenshots/02-tasks.png \
  'MAP + TASKS' 'Facts first, then the diff' demo/01-map-and-tasks.mp4
clip demo/screenshots/04-agents.png demo/screenshots/04-agents.png \
  'AGENT PATCH + CHECKPOINT' 'Propose, review, apply, restore' demo/02-agent-patch-checkpoint.mp4
clip demo/screenshots/03-code.png demo/screenshots/03-code.png \
  'MONACO + PROVIDERS' 'Local editing, Open in VS Code' demo/03-editor-providers-narrative.mp4

echo "demo videos: $(ls -1 demo/*.mp4 | wc -l | tr -d ' ') clips in demo/"

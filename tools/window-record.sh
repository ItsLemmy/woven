#!/bin/sh
set -e
[ $# -eq 3 ] || { echo "usage: $0 <pid> <seconds> <output.mp4>" >&2; exit 2; }
if [ "$(uname)" = Linux ]; then
  [ "${BROWSER_HEADLESS:-}" = xvfb ] ||
    { echo "Records only check.sh's Xvfb (BROWSER_XVFB)." >&2; exit 1; }
  kill -0 "$1" 2>/dev/null || { echo "process $1 isn't running" >&2; exit 1; }
  progress=$(mktemp)
  ffmpeg -nostdin -loglevel error -y -f x11grab -draw_mouse 0 -framerate 60 -i "$DISPLAY" \
    -t "$2" -c:v libx264 -preset ultrafast -pix_fmt yuv420p -progress "$progress" "$3" &
  recorder=$!
  trap 'kill "$recorder" 2>/dev/null; rm -f "$progress"; exit 143' TERM INT
  until grep -q '^frame=[1-9]' "$progress"; do
    kill -0 "$recorder" 2>/dev/null || break
    sleep 0.05
  done
  status=0
  grep -q '^frame=[1-9]' "$progress" && echo recording
  wait "$recorder" || status=$?
  rm -f "$progress"
  exit "$status"
fi
. "$(dirname "$0")/swift-cached.sh"
swift_tool "$(dirname "$0")/window-record.swift"
PID="$1" SECONDS_LONG="$2" OUT="$3" exec "$swift_tool_path"

#!/usr/bin/env bash
# quit-run.sh OUT_DIR [MAX_ESCAPES]: start the release game muted on the real
# display, wait for its window, press Escape ESC_COUNT times (cua-driver),
# and record the exit status and the log.
set -u
out="$1"; n="${2:-8}"
repo="$(cd "$(dirname "$0")/../../../../.." && pwd)"
bin="$repo/target/release/open-rebellion"
mkdir -p "$out"
cd "$repo"
sha256sum "$bin" > "$out/binary.sha256"
git rev-parse --short HEAD > "$out/source.txt"
env OPEN_REBELLION_MUTE=1 "$bin" data/base >"$out/game.log" 2>&1 &
pid=$!
win=""
for _ in $(seq 1 120); do
  win="$(cua-driver call list_windows '{}' 2>/dev/null | python3 -c '
import json, sys
pid = int(sys.argv[1])
own = [w for w in json.load(sys.stdin).get("windows", []) if w.get("pid") == pid]
area = lambda w: w["bounds"]["width"] * w["bounds"]["height"]
if own and area(max(own, key=area)) > 100 * 100: print(max(own, key=area)["window_id"])
' "$pid" || true)"
  [ -n "$win" ] && break
  sleep 0.25
done
echo "pid=$pid window=$win" > "$out/run.txt"
sleep 6
# Escape skips each intro film, then quits from the main menu.
for _ in $(seq 1 "$n"); do
  kill -0 "$pid" 2>/dev/null || break
  echo "{\"pid\":$pid,\"window_id\":$win,\"key\":\"escape\",\"session\":\"nvx\"}" | cua-driver call press_key >> "$out/keys.txt" 2>&1
  sleep 3
done
for _ in $(seq 1 30); do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
if kill -0 "$pid" 2>/dev/null; then echo "still running" >> "$out/run.txt"; kill "$pid"; fi
wait "$pid"; echo "exit=$?" >> "$out/run.txt"
cat "$out/run.txt"; tail -3 "$out/game.log"

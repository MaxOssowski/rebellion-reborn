#!/usr/bin/env bash
# The full gate batch: the only end-to-end proof that the browser build
# works. It needs the original game (the owner's machine), so CI does not
# run it (.github/workflows/ci.yml runs the checks that need no game files).
#
# Usage, from anywhere:
#   bash tools/interface-parity/batch/batch.sh b327 > target/claude-tmp/b327-all.out 2>&1
# Then read the "gate <name> <exit>" lines; ALLDONE, BATTLEDONE and
# PRUNEDONE mark its three parts. Run it alone: other heavy work on the
# machine fails timing gates. A wait that timed out is not a finished run:
# check with `ps aux | grep "[b]atch.sh"` before starting another.
#
# Needs:
# - Chromium at /usr/bin/chromium whose version is batch/browser-linux.json's
#   (the gates refuse another; update the manifest after a system update);
#   Firefox at /usr/bin/firefox for the -ff gates.
# - The original install at $REBELLION_GAME_DIR (default
#   ~/Games/Heroic/Star Wars - Rebellion) and data/base staged from it.
# - A0 captures under .artifacts/a0-vm (local only, never committed).
# - tools/interface-parity/node_modules (npm ci).
#
# Mutants run in place on `git diff -- crates/rebellion-render`, taken at
# the start. At the end, gate runs older than 3 days that no document cites
# are removed (batch/prune-artifacts.py).
set -u
B=${1:?batch name, e.g. b327}
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$ROOT" || exit 1
export PATH=/usr/bin:/bin:$HOME/.cargo/bin:$PATH
export REBELLION_GAME_DIR=${REBELLION_GAME_DIR:-$HOME/Games/Heroic/Star Wars - Rebellion}
T=target/claude-tmp
mkdir -p $T
MANIFEST=tools/interface-parity/batch/browser-linux.json
WANT=$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['version'])" $MANIFEST)
if ! /usr/bin/chromium --version | grep -qF "$WANT"; then
  echo "ERROR: $(/usr/bin/chromium --version) is not $WANT ($MANIFEST)"; exit 1
fi
# Each gate that reads browser.json runs from a copy that reads the Linux
# manifest instead.
linux() {
  sed 's#path.join(here, "browser.json")#path.join(here, "batch/browser-linux.json")#' $1.mjs > .gate-$1-linux.mjs
}

git diff -- crates/rebellion-render > $T/$B.diff
cargo check -q --workspace 2>&1 | grep -E '^error' ; echo check $?
cargo test -q --workspace --no-fail-fast 2>&1 | awk '/test result/{split($0,a," ");p+=a[4];f+=a[6]} /FAILED|panicked|^error/{print} END{print "workspace passed",p,"failed",f}'
cargo test -q -p rebellion-app --features interface-test-fixtures 2>&1 | awk '/test result/{split($0,a," ");p+=a[4];f+=a[6]} /FAILED|panicked|^error/{print} END{print "fixture passed",p,"failed",f}'
cargo run -q -p provenance-scan -- check 2>&1 | tail -1
mkdir -p $HOME/.cache/mtmp; TMPDIR=$HOME/.cache/mtmp cargo mutants --in-place --in-diff $T/$B.diff -p rebellion-render -o $T/mut-$B -- --lib -- --skip status_window::tests::the_marks_are_painted_under_the_picture_at_its_origin 2>&1 | grep -E 'MISSED|TIMEOUT|mutants tested'
git diff --stat crates/rebellion-render | tail -1; git status --short | grep -c mutants; echo mutants-restored $?
bash scripts/build-interface-test-wasm.sh > $T/itw-$B.log 2>&1; echo itw $?
cd tools/interface-parity
for f in fleet-move fleet-window sector-quadrants personnel-orders status-window build-selection mission-dialog fleet-finder system-finder personnel-states fleet-registry message-index-shell encyclopedia-index-shell advanced-bases run; do
  linux $f
  args="--no-build"; [ $f = run ] && args="--all --no-build"
  timeout 5400 node .gate-$f-linux.mjs $args > ../../$T/g-$f-$B.log 2>&1; echo "gate $f $?"
  rm -f .gate-$f-linux.mjs
done
linux encyclopedia-art
timeout 3000 node .gate-encyclopedia-art-linux.mjs > ../../$T/g-encyclopedia-art-$B.log 2>&1; echo "gate encyclopedia-art $?"
rm -f .gate-encyclopedia-art-linux.mjs
timeout 1200 node encyclopedia-placement.mjs --window=finders > ../../$T/g-placement-finders-$B.log 2>&1; echo "gate placement-finders $?"
timeout 1200 node sector-windows.mjs --a0=../../.artifacts/a0-vm/sector-windows > ../../$T/g-sector-windows-$B.log 2>&1; echo "gate sector-windows $?"
linux advisor-events; timeout 1200 node .gate-advisor-events-linux.mjs --no-build > ../../$T/g-advisor-events-$B.log 2>&1; echo "gate advisor-events $?"; rm -f .gate-advisor-events-linux.mjs
timeout 1200 node agent-objectives.mjs > ../../$T/g-agent-objectives-$B.log 2>&1; echo "gate agent-objectives $?"
timeout 1200 node message-display.mjs > ../../$T/g-message-display-$B.log 2>&1; echo "gate message-display $?"
timeout 1800 node tooltip.mjs > ../../$T/g-tooltip-$B.log 2>&1; echo "gate tooltip $?"
node prepare-site.mjs > /dev/null 2>&1; timeout 900 node story-movie.mjs > ../../$T/g-story-movie-$B.log 2>&1; echo "gate story-movie $?"
timeout 900 node ending.mjs > ../../$T/g-ending-$B.log 2>&1; echo "gate ending $?"
timeout 900 node fog-a0.mjs > ../../$T/g-fog-a0-$B.log 2>&1; echo "gate fog-a0 $?"
timeout 900 node film-geometry.mjs --a0-vm=../../.artifacts/a0-vm > ../../$T/g-film-geometry-$B.log 2>&1; echo "gate film-geometry $?"
for spec in "cutscenes:" "main-menu-states:--a0=../../.artifacts/a0-vm/main-menu-states" "main-menu-rest:--a0=../../.artifacts/a0-vm/tooltip" "game-options:--a0=../../.artifacts/a0-vm/tooltip" "encyclopedia-placement:" "gid-a0:"; do
  g=${spec%%:*}; a=${spec#*:}
  linux $g
  timeout 2400 node .gate-$g-linux.mjs --no-build $a > ../../$T/g-$g-$B.log 2>&1; echo "gate $g $?"
  rm -f .gate-$g-linux.mjs
done
# The session check in the browser (F-011), in Chromium and Firefox.
timeout 1500 node session-check.mjs > ../../$T/g-session-check-$B.log 2>&1; echo "gate session-check $?"
GATE_BROWSER=firefox timeout 1500 node session-check.mjs > ../../$T/g-session-check-ff-$B.log 2>&1; echo "gate session-check-ff $?"
cd ../..
# The smoke drives the production build in web/ on port 8769.
python3 -m http.server 8769 -d web > $T/srv8769-$B.log 2>&1 & SRV=$!; sleep 2
CHROMIUM_PATH=/usr/bin/chromium OPTIONS_TEST_OUTPUT=$PWD/$T/options-smoke-$B timeout 1800 node tools/interface-parity/game-options-smoke.mjs > $T/g-game-options-smoke-$B.log 2>&1; echo "gate game-options-smoke $?"
kill $SRV
# The own-data mode, served without a pack or movies.
OD=$T/own-data-site-$B; rm -rf $OD; mkdir -p $OD; cp web/index.html web/gl.js web/open-rebellion.wasm $OD/
python3 -m http.server 8792 -d $OD > $T/srv8792-$B.log 2>&1 & SRV=$!; sleep 2
OWN_DATA_URL=http://127.0.0.1:8792 CHROMIUM_PATH=/usr/bin/chromium OWN_DATA_OUTPUT=$PWD/$T/own-data-$B timeout 1200 node tools/interface-parity/own-data.mjs > $T/g-own-data-$B.log 2>&1; echo "gate own-data $?"
GATE_BROWSER=firefox OWN_DATA_URL=http://127.0.0.1:8792 OWN_DATA_OUTPUT=$PWD/$T/own-data-ff-$B timeout 1200 node tools/interface-parity/own-data.mjs > $T/g-own-data-ff-$B.log 2>&1; echo "gate own-data-ff $?"
kill $SRV; rm -rf $OD
# Startup failures: a host page as the pack, a broken pack (crash screen),
# a failed kept pack, the storage request (release review W1-W3, W5).
CHROMIUM_PATH=/usr/bin/chromium STARTUP_OUTPUT=$PWD/$T/startup-failures-$B timeout 900 node tools/interface-parity/startup-failures.mjs > $T/g-startup-failures-$B.log 2>&1; echo "gate startup-failures $?"
GATE_BROWSER=firefox STARTUP_OUTPUT=$PWD/$T/startup-failures-ff-$B timeout 900 node tools/interface-parity/startup-failures.mjs > $T/g-startup-failures-ff-$B.log 2>&1; echo "gate startup-failures-ff $?"
# The native/WASM replay sweep in Firefox (F-011).
timeout 3000 python3 scripts/check-replay-equivalence.py --sweep --browser firefox --skip-build --port 18083 > $T/g-replay-sweep-ff-$B.log 2>&1; echo "gate replay-sweep-ff $?"
echo ALLDONE
cd tools/interface-parity
linux run
mv .gate-run-linux.mjs .gate-run-battle-linux.mjs
timeout 5400 node .gate-run-battle-linux.mjs --battle --all --no-build > ../../$T/g-run-battle-$B.log 2>&1; echo "gate run-battle $?"
rm -f .gate-run-battle-linux.mjs; cd ../..
echo BATTLEDONE
python3 tools/interface-parity/batch/prune-artifacts.py --days 3
rm -rf $T/mut-$B $HOME/.cache/mtmp/*
echo PRUNEDONE

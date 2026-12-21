#!/usr/bin/env bash
# Prepares the self-hosted runner's checkout for batch.sh (.github/workflows/
# gates.yml). The checkout is the runner's own copy of the repository; the
# owner's working tree is only read. The inputs that are not in Git (the
# original data and the A0 captures; never committed) are linked from it
# read-only, and web/data is copied so that build-wasm.sh writes its pack
# into the checkout, not into the owner's tree.
#
# Usage, from the checkout: bash tools/interface-parity/batch/runner-prep.sh
# GATES_SOURCE_ROOT names the owner's tree (default ~/Games/open-rebellion).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
SRC=${GATES_SOURCE_ROOT:-$HOME/Games/open-rebellion}
cd "$ROOT"
if [ "$(cd "$SRC" && pwd)" = "$ROOT" ]; then
  echo "ERROR: run this in the runner's checkout, not in $SRC"; exit 1
fi
export PATH=/usr/bin:/bin:$HOME/.cargo/bin:$PATH
export REBELLION_GAME_DIR=${REBELLION_GAME_DIR:-$HOME/Games/Heroic/Star Wars - Rebellion}
[ -f "$REBELLION_GAME_DIR/REBEXE.EXE" ] || { echo "ERROR: no REBEXE.EXE in $REBELLION_GAME_DIR"; exit 1; }

# Read-only inputs, linked.
for input in data/base data/sounds .artifacts/a0-vm .artifacts/interface-parity/a0; do
  [ -e "$SRC/$input" ] || { echo "ERROR: $SRC/$input is missing"; exit 1; }
  mkdir -p "$(dirname "$input")"
  if [ -L "$input" ]; then rm "$input"; elif [ -e "$input" ]; then
    echo "ERROR: $ROOT/$input exists and is not a link"; exit 1
  fi
  ln -s "$SRC/$input" "$input"
done

# web/data (movies, sounds, UI art) is copied once; build-wasm.sh rebuilds
# the pack in it from data/base on every run.
if [ ! -d web/data ]; then
  cp -a --reflink=auto "$SRC/web/data" web/data
fi
bash scripts/build-wasm.sh

(cd tools/interface-parity && npm ci --ignore-scripts --no-audit --no-fund)
echo PREPDONE

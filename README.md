# Rebellion Reborn

Rebellion Reborn is a reimplementation of Star Wars Rebellion (Coolhand /
LucasArts, 1998) in Rust, using macroquad and egui. It aims to play exactly
like the original. It runs in the browser (WebAssembly and WebGL) and
natively on Linux.

**Play it in the browser: <https://rebellion-reborn.pages.dev>** (version
1.0, published 21 December 2026). The page asks for the folder of your copy
of the game on first start; see [Playing in the browser](#playing-in-the-browser).

The engine contains no game files. You need your own copy of the original
game, for example the [GOG release](https://www.gog.com/en/game/star_wars_rebellion);
the engine reads its data, pictures, sounds and movies from your installation.

This is a fan project. It is not affiliated with or endorsed by Lucasfilm,
Disney or LucasArts. Star Wars and related names are trademarks of their
owners.

## Current state

The game is playable but not finished. The
[September 2026 audit](docs/qa/2026-09-08-full-functionality-audit/) is the
source of truth for what works; nothing below claims more than it does.

- **Interface.** All 43 window families of the original pass the
  [interface audit](docs/qa/2026-09-10-interface-parity-audit/): 616 state
  cells, each compared with the original game running in a Windows VM and
  checked in the browser build on Linux. 48 cells are excluded as states the
  original does not have or cannot show.
- **Simulation and AI.** Rules are ported from the original executable, and
  each cites its source: a function in `REBEXE.EXE`, a game parameter or a
  data file. The audit still has open findings, among them AI fleet
  behaviour in long campaigns and the Empire's Death Star production.
- **Release.** Version 1.0, the engine without any game files, is
  published at <https://rebellion-reborn.pages.dev> on Cloudflare Pages. A
  version tag publishes a new release
  ([docs/release/cloudflare-pages.md](docs/release/cloudflare-pages.md)).
  The first full campaign was won on the public browser build on
  22 December 2026: the Empire, beginner difficulty, a small galaxy,
  victory by destroying the Rebel base and capturing the Rebel leaders,
  after about 880 game days.
- **Checks.** GitHub Actions runs the tests, the data fixtures, the
  source-citation scan, the WebAssembly build and a boot of the clean
  package on every push. The browser gate batch needs the original game
  files and runs on the maintainer's machine.

### Known issues

- In AI-against-AI test campaigns the Empire orders the Death Star in only a
  few games and wins more slowly than in the original games measured so far;
  how often the original builds it is still open. The Alliance AI rarely
  wins.
- Tested on Linux in Chromium and Firefox only. Windows, macOS and Safari are
  untested. Only the GOG release of the game is tested as a data source.
- The Game Options screen shows the version (`1.0.0 Rebellion Reborn`).
  The browser console's line `Rebellion Reborn build <commit>` and the crash
  screen name the exact build.
- Browser saves live in the browser's storage (IndexedDB); clearing site data
  deletes them. The **Report a problem** link downloads them all as one file.
- Multiplayer and chat stay visible but disabled; the goal is single-player.
- Mods and the optional HD pictures work only in the native build. The HD
  pictures are made locally from your own game files and are never
  published; see [HD pictures](#hd-pictures-native-only).

Report problems through the
[issue forms](https://github.com/MaxOssowski/rebellion-reborn/issues/new/choose).
A save from just before the problem helps most.

## Playing in the browser

Open <https://rebellion-reborn.pages.dev> in Chromium, Chrome or Firefox.
On first start the page asks for the folder of your game, the one that holds
`REBEXE.EXE`. The browser reads the files locally, builds the game data from
them and keeps it in its storage for the next visit; nothing is uploaded.
[docs/players/game-folder.md](docs/players/game-folder.md) says which folder
to choose for each edition.

## Building it yourself

You need the [Rust](https://rustup.rs) stable toolchain and your copy of the
game. On Linux the native build also needs the ALSA, X11 and GL development
headers (Debian/Ubuntu: `libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev`).

```bash
git clone https://github.com/MaxOssowski/rebellion-reborn.git
cd rebellion-reborn

# Native: copy the original GData files, then run with the game folder
cp -r /path/to/star-wars-rebellion/GData/* data/base/
REBELLION_GAME_DIR=/path/to/star-wars-rebellion \
  cargo run -p rebellion-app -- data/base
```

`REBELLION_GAME_DIR` points at the installed game, the folder that holds
`REBEXE.EXE`. The native build reads the encyclopedia pictures (`EData`)
and the sounds in the game's DLLs from it. Without it the build looks in
`../star-wars-rebellion`, and the encyclopedia stays empty when that folder
is missing.

### HD pictures (native only)

`scripts/faithful_hd_pipeline.py` makes 4x pictures for the encyclopedia
from your own `EData` into `data/hd/`, which Git ignores. Each picture is
used only after you approve it in `data/hd/manifest.json`. In the game,
F12 on the galaxy map switches the encyclopedia between the original and
the HD pictures; `OPEN_REBELLION_ASSET_PROFILE=faithful-hd` starts with HD.
The pipeline's steps are in
[docs/plans/2026-09-10-faithful-hd-pipeline/](docs/plans/2026-09-10-faithful-hd-pipeline/).

### In the browser, with your own game folder

```bash
./scripts/package-web.sh --own-data
```

This builds the same package as the published site, the engine only (the
page, its loader, the WebAssembly file and the license notices), in
`dist/`. It needs `wasm-opt` from binaryen version 133. Serve the package
with any static web server; it asks for your game folder as the published
site does.

A Docker Compose stack (`docker compose up`, configured through `.env`)
builds and serves the browser version without installing the toolchain.

## How it is built

| Crate | Purpose |
|-------|---------|
| `rebellion-core` | Game types and simulation; no rendering, no I/O. |
| `rebellion-data` | Reads the original `.DAT` files and resources; saves and loads games. |
| `rebellion-render` | macroquad and egui drawing and the game's windows. |
| `rebellion-app` | Entry point for the native and browser builds. |
| `rebellion-playtest` | Headless campaign runner with JSONL telemetry. |
| `dat-dumper` | Exports the original `.DAT` tables to JSON. |

All 51 original data files have parsers that reproduce the original bytes.
Behaviour is recovered from `REBEXE.EXE` with Ghidra; the notes are in
`ghidra/notes/`, but the decompiled code itself is not distributed.

More detail:

- [agent_docs/architecture.md](agent_docs/architecture.md): crates and data flow
- [agent_docs/simulation.md](agent_docs/simulation.md): tick order and game systems
- [agent_docs/roadmap.md](agent_docs/roadmap.md): milestones and the v1.0 plan
- [README_MOD.md](README_MOD.md): writing mods (native build)

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). The most useful help now is to play
with your own copy and report where the game differs from the original,
with a save and, if you can, a screenshot of the original.

## Thanks

- [Metasharp's Star Wars Rebellion Editor](https://github.com/MetasharpNet/StarWarsRebellionEditor.NET),
  whose reverse-engineered file formats this project builds on.
- [swrebellion.net](https://swrebellion.net) and its community, which has
  kept the game and its mechanics documented for over 25 years.
- [Faction Wars](https://github.com/TeeJS/faction-wars) by TeeJS, whose
  manual-driven audit informed the
  [manual cross-check](docs/qa/2026-09-10-interface-parity-audit/2026-10-06-manual-window-checklists.md).

[CREDITS.md](CREDITS.md) lists every contributor, library and tool.

## Origins and authors

Tom di Mino (Minoan Mystery LLC) started the project as Open Rebellion in
March 2026 at [tdimino/open-rebellion](https://github.com/tdimino/open-rebellion).
Since then Maximilian Ossowski has developed it in this repository, which
began as a fork of that project and now stands on its own. The Git history
keeps every author's commits.

## License

The engine is MIT-licensed; see [LICENSE](LICENSE), which keeps the original
copyright notice. The original game's data, art, sound and movies are not
part of this project and are not distributed with it.

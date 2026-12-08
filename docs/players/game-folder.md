---
title: "Your game folder"
description: "Which folder of your own Star Wars: Rebellion copy the browser build needs, where to find it, and what to do when it is refused"
category: players
created: 2026-12-05
updated: 2026-12-05
tags: [players, own-data, install, help]
---

# Your game folder

Rebellion Reborn is only the engine. To play, you need your own copy of
*Star Wars: Rebellion* (1998). The first time you open the game, the page
asks for the copy's folder. It reads the files in your browser and keeps
what it needs for your next visit. Nothing is uploaded.

## Which folder

Choose the folder that holds `REBEXE.EXE`. Next to it there should be the
`GData`, `EData` and `MDATA` folders and the game's DLLs (`COMMON.DLL`,
`STRATEGY.DLL`, `TACTICAL.DLL` and others). The page reads only those
files. Your saves and anything else in the folder stay untouched.

## Where to find it

Only the first row has been tested. If one of the others works or fails
for you, please [report it](https://github.com/MaxOssowski/rebellion-reborn/issues/new/choose).

| Where you got the game | The folder | Tested |
|---|---|---|
| GOG, installed on Linux with Heroic Games Launcher | Heroic's install folder, such as `~/Games/Heroic/Star Wars - Rebellion` | Yes (2026-11-24) |
| GOG Galaxy on Windows | The game's page, Manage installation, Show folder. The default is `C:\GOG Games\Star Wars - Rebellion` | No |
| GOG on Linux or a Mac without Heroic | GOG sells only a Windows installer. Install it with a Wine-based launcher (Heroic, Lutris) or unpack it with [innoextract](https://constexpr.org/innoextract/), then choose the folder that holds `REBEXE.EXE` | No |
| Steam | Library, the game's Properties, Installed Files, Browse. With Proton on Linux it is under `steamapps/common/` | No |
| The 1998 CD | Install from the CD, then choose the installed folder. A small install may leave the movies and music (`MDATA`) on the CD; if the folder has no `MDATA`, copy the CD's `MDATA` folder into it first | No |
| Another computer | Copy the whole installed folder to this computer first | — |

You need a desktop browser that can open a folder: Chrome, Edge or Firefox.
Phones and tablets cannot. The game data and its movies take about 500 MB
of browser storage. After your first save, the page asks the browser to
keep that storage even when the disk runs low. Firefox shows you this
request; Chrome decides on its own.

## When the folder is refused

- **"That folder has no REBEXE.EXE":** you chose a folder inside the game,
  or the one above it. Choose the folder that holds `REBEXE.EXE` itself.
- **"The game data could not be built from that folder: …":** something
  the game needs is missing or different. A message such as
  `STRATEGY.DLL holds 1040 bitmaps where the release Rebellion Reborn knows
  (GOG) holds 1042` means your copy is a different release from the one
  the builder knows.
  Please report it with the message and the edition you have (GOG, Steam,
  CD, language). **Choose another folder** forgets the data kept so far and
  asks again.

## Starting over

To make the game forget your folder's data, clear this site's data in your
browser's settings. Your saves go too, so export them first with
**Report a problem** (bottom right, beside the picture in a wide window).
Alternatively, open the developer console (F12) and run
`openRebellionOwnData.forget()`. This keeps the saves.

---
title: "The Original's Save Game Format"
description: "How REBEXE writes and reads SAVEGAME.00N: header, the object tree with position markers, per-class payloads, and how to move a fleet between systems in a save"
category: "ghidra"
created: 2026-11-28
updated: 2026-11-29
tags: [save, load, a0, edited-saves, object-tree]
---

# The Original's Save Game Format

Recovered 2026-11-28 from the REBEXE decompile (`~/Games/rebexe-decompile`,
Ghidra 12.0.2) and checked against 60 saves of the A0 VM. It made edited
saves possible that move a fleet between systems; the original loads them
(`.artifacts/a0-vm/2026-11-28-blockade-20/`). Tools: `st.py` (parser),
`survey.py`, `fleetmove2.py`, `setwp.py`, `retarget.py` in that folder's
`tools/` and in `~/VMs/rebellion-win10/savetree/`.

## Entry points

- Save: `FUN_00415600` opens the file (`FUN_005f4b10`), writes the header
  (`FUN_00411970`: six u32 after a string) and the game (`FUN_00401bb0` ->
  `FUN_004095b0`).
- Load: `FUN_00401b70` -> `FUN_00409480` -> `FUN_0041dd60` -> the game state
  `FUN_0051cec0` -> the galaxy `FUN_00513a50`, which reads three trees
  (`FUN_0053a1e0` three times): the master, the Alliance's view and the
  Empire's view.

## Primitives

- u32 read/write: `FUN_005f4d90` / `FUN_005f4db0`, u16: `FUN_005f4dd0`.
- Position marker: `FUN_005f4d70` writes the stream position as a u32;
  `FUN_005f4d40` reads it and returns whether it equals the position. The
  game-state loader stops on a false one, so an edit that shifts bytes must
  rewrite every marker after it.
- String: u16 length, then the bytes (`FUN_005f3850`).

## The object tree (`FUN_0053a1e0`)

A node: u32 flag; when set, u32 data (`FUN_005841a0`), u32 child count, a
marker when the count is non-zero, then the children. A child: u32 type id,
the object made by the factory table (`FUN_0051ebf0` registers 58 type ids,
`FUN_00540500` looks them up), the object's own load (vtable `+0x14`), then
its own node. Systems are children of sectors; fleets, regiments, squadrons,
characters, facilities and the three production managers are children of a
system; ships are children of a fleet; troops, fighters and characters
aboard are children of a ship.

## Payloads

Base (`FUN_004f9340`): id (`+0x18`), KeyAndSide (`+0x24`), parent ref, a
has-name u32 and the name, `+0x50`, two u32, `+0x40..+0x4c`. Only a master
record (`KeyAndSide & 0x30 == 0`) then carries its class's extra object
(vtable `+0xe8` creates it, its `+0x4` loads it); the views do not.

| Type ids | Class load | Bytes after the base | Extra object (u32) |
|---|---|---|---|
| 0x08 fleet | `FUN_004fef40` | 4 (`+0x58`) | 5 (`FUN_00553f60`); u32 #2 is the location or destination |
| 0x10 regiment | `FUN_00504690` | 12 (`+0x58`, `+0x5c`, `+0x60` withdraw percent) | 5 |
| 0x14, 0x18 capital ship | `FUN_00501f00` | 16 | 10 (`FUN_005586f0`) |
| 0x1c squadron | `FUN_00503630` | 12 | 7 (`FUN_0058b260`) |
| 0x20, 0x22..0x25 | `FUN_00526f10` | 0 | 5 |
| 0x28..0x2a yards | `FUN_0052ccd0` -> `FUN_0053ab50` | 12 (`+0x58`, `+0x5c`, `+0x60` flags) | 9 (`FUN_00584660`) |
| 0x2c, 0x2d refinery, mine | `FUN_0055acb0` | 24 | 9 |
| 0x30, 0x34, 0x35, 0x38 characters | `FUN_004ef7e0` | 88 | 13 (`FUN_00540870`) |
| 0x31..0x33 Leia, Luke, Han | `FUN_00572880` | 92 | 13 |
| 0x3c | `FUN_00503f50` | 36 | 5 |
| missions 0x41..0x44, 0x51, 0x54, 0x56, 0x57, 0x61..0x65, 0x69, 0x6a, 0x72, 0x73 | `FUN_0056aaa0` and kin | 48 | 12 (`FUN_005836b0` + its `+0x30` object) |
| 0x52, 0x55, 0x58, 0x71 | `FUN_005730b0`, `FUN_00575080` | 52 | 12 |
| 0x53 | `FUN_0056cb40` | 56 | 12 |
| 0x90, 0x92 system | `FUN_0050e410` | 52 (13 u32: `+0x58..+0x74`, `+0x88`, `+0x78..+0x80`, one more) | 32 (`FUN_0055a280`) |
| 0xa0, 0xa2, 0xa4 production manager | `FUN_0052a470` | 40, then a string | 5, then the queue (`FUN_004f56b0`): count, two u32 per order |

The table covers what a system's subtree holds; the side, mission and
character managers (0xf1..0xfa) were not needed and are not decoded.

## Moving a fleet

`fleetmove2.py` cuts the fleet's subtree out of its system's list in each of
the three trees and appends it to the target system's list, fixes both child
counts and every marker, and rewrites the master's location word. A view that
did not hold the fleet gets a copy of the other view's record with its own
view bits. With `--blockade` it also writes what `FUN_00511300` would: system
`+0x88` bit `0x20`, `+0x74` (`FUN_0050b310`), the fleets' `+0x58` bit 5 and
every processing facility's `+0x60` bit 0.

Limit: such an edit sets state without the transitions the original runs. A
facility's Suspended bit set by hand does not put it in state 4
(`ProcFacil_SetSuspended` `FUN_0053a7f0` -> slot `+0x1d4` -> `FUN_0053b2a0` ->
`FUN_0053ab10`), so its running cycle still ends. Evidence that depends on a
transition needs the game to make it.

# Per-side object views (OBJ-02-C010)

Traced 2026-11-14 from `~/Games/rebexe-decompile/decompiled-typed` and the
REBEXE.EXE disassembly (objdump at `0x4f9ba0`).

## Three copies of every object

Every game object belongs to a group that holds three copies
(`FUN_005844e0(side)`: group `+0x24 + side * 4`, side 0..2):

- copy 0 is the true object (master);
- copy 1 is the Alliance's view, copy 2 the Empire's view.

`FUN_00539fd0(side)` reaches a sibling copy through the object's group
pointer `+0x20`. Each copy's flags word `+0x24` holds:

- bits 0..3: the copy's sync state (`FUN_00540630` sets it,
  `FUN_005404d0` tests it): 1 live, 2 frozen, 3 any;
- bits 4..5: which copy this is (`FUN_00540650`; `FUN_0053a000` is "master",
  `FUN_0053a010` "a side's copy");
- bits 6..7: the owning side (`FUN_00540670`).

(`entity-system.md` calls bits 4..5 "difficulty": that reading is wrong.)

## How a change reaches a side's copy

A master setter changes the master, then calls the matching sync on copy 1
and copy 2 (for example `FUN_004f7720`, `FUN_004f6e60`,
`Character_SetFastHeal` `FUN_004ee8e0`). It passes an update context
(class `0x0065d42c`, `FUN_004fd400` defaults: `+8` = 1, `+0xc` = 1,
`+0x10` = 1). The copy's sync (`FUN_004f9ba0`, `FUN_004f9ca0`) applies the
change only when:

- `FUN_005404d0(context +8)` holds on the copy: its state equals the
  context's, or either is 3. A frozen copy (2) fails against the default
  context (1), so **a frozen copy keeps its old values**;
- `FUN_004fd600(context, copy side)` (`+0xc` Alliance, `+0x10` Empire) is
  set. `FUN_004fd620` clears one of them only in `FUN_004fc840` (the
  object's own side) and sets both in three mission-key paths.

## When a side's copy is live (`FUN_004f9a60`)

For copy 1 and copy 2 of an object (`this` = master):

- live (1) when the master's owner (`+0x24` bits 6..7) is that side;
- live (1) when master `+0x50` has the side's seen bit (bit 7 `0x80`
  Alliance, bit 8 `0x100` Empire) **and** bit 2 `0x4` (completed) **and
  not** bit 4 `0x10` (en route);
- frozen (2) otherwise.

On a change from frozen to live it rebuilds the copy from the master: copy
vtable `+0x24` with a context whose `+8` is 1, then `FUN_004f8340`.

Callers: `FUN_004fae40` (owner change, then children `+0xb0`),
`FUN_004fb310` (container change), `FUN_004fb860` / `FUN_004fb920` (the
Alliance / Empire seen bit changed: self, then each child's vtable `+0x8c`
/ `+0x90`).

## The seen bits

- `FUN_004f7720(value)` writes `+0x50` `0x80` (Alliance), `FUN_004f7790`
  `0x100` (Empire); both sync the copies and run vtable `+0x12c` / `+0x130`.
- A system (`FUN_0050ac80`): Alliance seen = an Alliance fleet in the
  system (`FUN_004ffef0(system, 1, 1)`, child types `0x08..0x0f`) or the
  system is the Alliance's (`+0x24 & 0xc0 == 0x40`). Empire the same with
  side 2 / `0x80`. Run on a fleet entering or leaving (`System_vtc8`
  `FUN_00508660`, child type `0x08..0x0f`) and on an owner change
  (`System_vtf0` `FUN_00510820`).
- Any other object (vtable `+0x8c` default `FUN_004f7bf0`, 80 vtables): the
  container's (`FUN_004f6b50`) Alliance bit, when the object's `+0x50`
  bit `0x20` is clear and its vtable `+0x4c` holds; else 0. Empire the
  same through `+0x90`.
- Always seen (`FUN_004f7720(1)` / `FUN_004f7790(1)`): class `0x00662158`
  (`FUN_00556f10`, `FUN_00556f20`) and the managers `0x00661c08` /
  `0x006630c0` (`FUN_005620a0`, `FUN_005620c0`).

So a side sees an object live while the object is its own, or while it is
complete, not en route, and inside a system where the side has a fleet or
which the side holds. Anywhere else the side's copy stays as it was.

## Intelligence pushes (`Event319_Handle` `FUN_0050d5a0`)

`Event319_Handle(level, side, context)` copies parts of a system's master
into the side's copy, live or frozen (context `+8` = 1, `+0x14..+0x18` =
1, 3):

"Fields" = explored, populated (`System_SyncExplored`, `System_SyncPopulated`)
and owner (`FUN_004f9ca0`). "Whole" = the copy's vtable `+0x24` from the
master. Type ranges are the child object types pushed (`FUN_00520580` into
three range lists: the system's children, then its fleets' children and
their children; which range lands in which list is not traced).

| Level | System | Child type ranges |
|---|---|---|
| 1 | fields; control kind, control data, loyalty | none |
| 2 | fields; energy, raw material | none |
| 3 | fields | `0x10..0x1f`, `0x22..0x27` |
| 4 | fields | `0xa0..0xaf`, `0x28..0x2f` |
| 5 | fields | `0x08..0x0f`, `0x01..0xfe` |
| 6 | fields; control, loyalty, uprising (`FUN_0050f840`, `FUN_0050eea0`) | `0x08..0x0f`, `0x01..0xfe` |
| 7 | fields | `0x08..0x0f`, `0x01..0xfe` twice |
| 8 | whole | `0x20..0x2f`, `0x10..0x1f`, `0xa0..0xaf`, `0x08..0x0f`, `0x01..0xfe`, `0x10..0x1f` |
| 9 | fields | `0x30..0x3f` |
| 10 | whole | `0x01..0xfe` three times |
| 11 | whole | `0x10..0x3f`, `0xa0..0xaf` |
| 12 | fields | `0x20..0x2f` |

Then it walks the system's fleets (`FUN_004ffe70(system, 4)`) and pushes
their ships and units the same way. Child pushes go through
`FUN_004f7e30`.

Callers: Espionage 10 (`FUN_00573610`, `FUN_00573890`), Reconnaissance 8
(`FUN_0056bee0`), 10 for the Empire (`FUN_0051b990`), 6 for both sides
(`FUN_0054b040`, `FUN_0055ff60`), 6 for the mission's side
(`FUN_00592c80`), 11 (`FUN_005650f0`), 12 and 4 (`FUN_00566eb0`), 5
(`FUN_00556c70`), a level table (`FUN_0050d510`). Their triggers are
untraced.

## Who reads the copies

The windows look objects up in the player's side's copy: `FUN_004f2d10(side,
id)` -> `FUN_0053ef00` -> `FUN_0053efd0(id, side)` -> the group's copy. The
side comes from the window's `+0x114 -> +0x9c` (`FUN_0044aa20`,
`FUN_00445c60`, `FUN_00442d70`, 85 typed lookups `FUN_004f2d10..FUN_004f3f10`).
So every window shows the side's copy: live where the side sees the object,
frozen elsewhere. A0 OBJ-02-C010 (Chandrila, regiment frozen at "Enroute,
ETA Day 171" on day 576) fits: the regiment's Alliance copy froze while it
was en route and never became live again.

## The port

The port has one object per id. `opposing_contents_visible` (render
`system_window.rs`) shows the true objects when the player holds the system
or its fog has ever revealed it; the fog never forgets. Untraced here:
vtable `+0x4c` of `FUN_004f7bf0`, `+0x50` bit `0x20`, and the triggers of
the level 1..12 pushes.

## The pushes' triggers (traced 2026-11-14, stage 4)

| Caller | Level, side | Trigger | Port |
|---|---|---|---|
| `FUN_00573610`, `FUN_00573890` | 10, mission's side | Espionage success | ported (`queue_push`) |
| `FUN_0056bee0` | 8, mission's side | Reconnaissance success | ported |
| `FUN_0055ff60` | 6, both | an encounter set at a system (`encounter.md`) | ported (its `SystemIntelligenceGathered`) |
| `FUN_0054b040` | 6, both | the Final Battle at a system (`final-battle.md`) | ported (`final_battle::fight`) |
| `FUN_00592c80` | 6, mission's side | a mission's end (slot `+0x284`) at a system target (`0x90..0x97`, `FUN_00521070`); the gate `FUN_00520af0` (last phase ≥ 5 or target changed) is not ported | ported for every mission result that ends the mission |
| `FUN_005650f0` (`Event319_Fire`) | 11, both | an orbital bombardment (`bombardment-order.md`) | ported (`bombardment::apply`) |
| `FUN_0050d510` via `FUN_00511860` | `FUN_00559db0`'s level, the side other than the owner | an informant incident's rising edge (`informant-incident.md`) | ported for each informant report's recipient |
| `FUN_0051b990` | 10, Empire | untraced | not ported |
| `FUN_00556c70` | 5, a computed side | untraced | not ported |
| `CoreSystem_vtd8` `FUN_00566eb0` | 12 and 4, both | a core-system notification, untraced | not ported |

port: every ported level copies the whole system and its contents (the
regiment, system and extras copies), not the level's own type ranges.

## When a copy goes (traced 2026-11-14)

A side's copy is never dropped on its own. An object is deleted only through
`GameObj_SetReadyForDelete` (`FUN_004f7a30`, `+0x50` bit `0x8000`), which
`FUN_004f82d0` sets only when `FUN_004f6da0` holds: `FUN_004f6c70` walks the
three copies (`FUN_00539fd0(0..2)`) and needs each one's `+0x50` bit 3
(destroyed). A frozen copy takes the destroyed bit only when it next syncs,
that is when its side sees the object (or its container) live again. Then
`Event31A_GameObjReadyForDeleteChanged_Fire` (`FUN_0057bd00`) runs
`FUN_004f83b0`, which removes all three copies from their group
(`FUN_0053f3a0` -> `FUN_00585c70`; `FUN_00584470` clears a slot). So a side
keeps seeing a dead or departed fleet in its frozen copy of a system until it
sees that system again.

port: the copies of a system's fleets and missions (`SystemDetails`, v120)
stay as seen until the side's copy of the system goes live again, when they
are rebuilt from the live system.

port: each side's copies of the other side's characters
(`CharacterCopy`, v121) follow every rebuilt or live system copy: aboard a
fleet in orbit with the ship's name, or on the planet. A character the
rebuilt copy no longer holds is left in no place, and the Personnel Finder
reads it as "Location Unknown" (`personnel-finder.md`, A0
1x-personnelfinder-empire-d85/d91).

port (v122): a character the side saw leave for a system it does not see
gets a copy in the destination with its en route bit (`CharacterCopyState`,
`FUN_00556390`, `FUN_004f9a60` `+0x50` bit 4); every character copy also
keeps whether it was on a (hidden) mission when copied
(`personnel-finder.md`, "Characters on missions").

## A side's own captives (traced 2026-11-18, EVT-01-C018)

`Character_SetCaptured` (`FUN_004ee800`) syncs `+0xac` bit 0 into both
copies, then `FUN_004eec60` gives the captive its captor's side
(`FUN_004f6f40` -> vtable `+0xf0` -> `FUN_004fae40` -> `FUN_004f9a60`).
From then on the old side's copy follows the rule above like any other
side's object: live only where the side sees the captive, frozen
elsewhere with its Captured bit. A0 2026-11-18-edited-saves-7 b-19 and the
day-34 save: the Alliance's copies of Luke, Leia, Han and Chewbacca stay in
its copy of Jabba's Palace after the masters reach Coruscant
(`jabba-palace.md`). port: `object_views::record_own_captives`.


port (v147, v148): each squadron is an object of its own in the original
(`FightSquad`, families `0x1c..0x1f`), but the port's squadrons are entries
of a class and a count. Each entry now keeps its squadrons' ids
(`FighterEntry::ids`, `SquadronTransit::ids`; `squadrons::number_squadrons`
at the day's step), and `ObjectViews::squadron_copies` keeps where each
side's copy of each other-side squadron stands: on a planet, aboard a fleet
in orbit, or on a trip (`FUN_005844e0`: one copy per side; `FUN_00556390`
moves it to its destination). When the copy moves
(`object_views::move_squadron_copy`), one of its class leaves the frozen
system, fleet or trip copy that held it. A side copies a squadron leaving
once, by its own copy, so two squadrons on two trips arriving the same day
are two and a trip seen on two days is copied once. The copies of a system
whose copies are taken today (seen now, seen the day before, or pushed) are
rebuilt from the live system, so a copy there is placed, not taken from.

port (2026-12-14): the same one-copy rule holds for characters, a side's
own included (copy 1 and copy 2 exist for every object). The port's
system copies list characters by id, so when the day's step syncs a
system's copy, every character it holds, on the planet or aboard a copied
fleet, leaves the other system copies of that side
(`object_views::drop_characters_copied_elsewhere`). Found by a campaign
check (seed 12, day 888): the Alliance's frozen Yavin copy still listed
six heroes the live F'tral copy held.

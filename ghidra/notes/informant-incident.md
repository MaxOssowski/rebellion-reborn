# The informant incident (timer `0x38e`)

Read 2026-10-17 for F-029. The port had raised the informant incident
whenever a held system was short of regiments; the original runs it on a
per-system timer.

## Arming

- `FUN_0050c820(old_side, new_side)` arms timer `0x38e` on the system's
  record `+0x54`+`0x40` twice, with `old_side != 3` and then
  `new_side != 3` (`FUN_0053fa60`). Arming with an unchanged flag changes
  nothing, so the timer runs while the system has a side and stops when it
  has none (side bits 3).
- Callers: the side hook `FUN_00510820` (System slot `+0xf0`) and the
  system's setup `FUN_0050e200`, which first sets the record's minimum to
  GNPRTB 7703 (30) and spread to 7704 (970) (disassembly `0x50e38e`..
  `0x50e39b`). So it fires every 30 to 1000 days, with a new delay each
  time (`FUN_005862a0`).

## Firing

`FUN_0050cbe0`:
- with side bits other than 3, it takes the holder's support
  (`FUN_00507270(side)`) and calls `FUN_00559f90`: `FUN_0053e2f0(support)`,
  a 0..99 draw below the support, and the incident happens when that fails.
  So the chance is `100 - support` percent;
- it then pulses `+0x88` bit 17, InformantIncident (`FUN_0050aac0(1)`,
  then `(0)`).

The bit's hook (System slot `+0x24c`, `FUN_00511860`) syncs the bit to both
sides' views, which post notification `0x153`, Informants Provide
Information (builder `FUN_00491060`, picture `0x3e8`, TEXTSTRA 29008
"Informants Provide Information" and 29009 "Informants have provided us
with information about {system}."). On the rising edge it runs
`FUN_0050d510`.

## The information

`FUN_0050d510`:
- draws `FUN_00559db0`: INFORMTB (table `0x2a`) at GNPRTB 7709 (1) +
  rand(0..=7710 (7));
- passes the code to `FUN_0050d5a0` with side 2 when the holder is side 1,
  else side 1 (side 3 stays 3), so the informants tell the other side.

INFORMTB's rows (threshold, code): (1,1) (2,2) (3,3) (4,4) (5,7) (6,8)
(7,9) (8,10). The draw is 1..8, so codes 5, 6, 11 and 12 never occur.

`FUN_0050d5a0(code, side)` syncs parts of the system to `side`'s view
(`FUN_004f7e30` per type range, and the system's own fields):

| Code | What the side learns |
|---|---|
| 1 | explored, populated, support and control fields |
| 2 | energy and raw materials |
| 3 | units `0x10..0x20` and defense facilities `0x22..0x28` |
| 4 | managers `0xa0..0xb0` and facilities `0x28..0x30` |
| 7 | fleets `0x08..0x10` and all objects twice (`1..0xff`) |
| 8 | the system's own fields (slot `+0x24`); of its children only fleets `0x08..0x10`, units `0x10..0x20`, facilities `0x20..0x30` and managers `0xa0..0xb0`; each fleet's children all (`1..0xff`); each capital ship's children `0x10..0x20` only (read 2026-12-15, below) |
| 9 | characters and special forces `0x30..0x40` |
| 10 | the system's own fields (slot `+0x24`) and all its children, each fleet's and each capital ship's (`1..0xff`) |

## Levels 8 and 10 in the machine code (read 2026-12-15)

Reconnaissance pushes level 8 (`FUN_0056bee0`), Espionage level 10
(`FUN_00573610`). `FUN_0050d5a0` fills three range lists before the walk
(objdump of REBEXE.EXE; each range is stored by `FUN_00520580` into the
list `ecx` names):

- `[esp+0x68]`, four entries: the system's direct children, synced by
  `FUN_004f7e30` per range;
- `[esp+0x18]`, one entry: each fleet's children (the walk
  `FUN_004ffe70(system, 4)`);
- `[esp+0x38]`, one entry: each capital ship's children
  (`GetFleetCapitalShips`).

Level 8 (`0x50d9d0..0x50db64`): `[esp+0x68]` = `0x20..0x30`, `0x10..0x20`,
`0xa0..0xb0`, `0x08..0x10`; `[esp+0x18]` = `1..0xff`; `[esp+0x38]` =
`0x10..0x20`. Level 10: `1..0xff` in all three. Both take the system's own
fields through slot `+0x24` (the `test ebx, ebx` branch at `0x50dd3f`;
level 8 leaves `ebx` = `0x10`). Level 8's store to `[esp+0x34]` is never
read.

So a Reconnaissance does not copy the system's characters (`0x30..0x3c`),
special forces (`0x3c..0x40`) or missions (`0x40..0x7f`) on the planet,
nor anything aboard a capital ship but its regiments and squadrons; an
Espionage copies all of them. Fleets, their ships and squadrons, the
planet's regiments, squadrons, defenses, facilities and production are the
same at both levels.

Port (2026-12-15): `object_views::PushLevel::Recon`. A Reconnaissance
alone (no fuller push that day, the copy neither seen nor live the day
before) copies the system's fields, fleets, regiments, squadrons and
facilities, and keeps the copy's planet characters, special forces,
missions, the characters aboard its fleets, and the characters and
special forces on their way in, as it held them.

## Levels 6 and 11 in the machine code (read 2026-12-15)

The level is the index of the jump table at `0x50e18c` (`0x50d6a7`;
level 6 `0x50d872`, 8 `0x50d9d0`, 10 `0x50dbb6`, 11 `0x50dc76`). After the
switch (`0x50dd37`) a level that sets `ebx` takes the system's own fields
through slot `+0x24`; one that sets only `esi` takes its explored bit
(`System_SyncExplored` `FUN_0050fc80`) and its populated bit
(`System_SyncPopulated` `FUN_0050fbf0`) and no other field.

- Level 6 (an encounter `FUN_0055ff60`, the Final Battle `FUN_0054b040`,
  a mission's end `FUN_00592c80`): `esi` = 1, `ebx` = 0. System children
  `0x08..0x10` (the fleets) only; each fleet's children `1..0xff` (its
  capital ships); no list for the ships' children. So the copy takes the
  fleets in the system and their ships, the explored and populated bits,
  and nothing on the planet: no field (control, support, resources), no
  regiment, squadron, facility, character, special force or mission, and
  nothing aboard the ships.
- Level 11 (a bombardment, `Event319_Fire` `FUN_005650f0` for both
  sides): `ebx` = 1. System children `0x10..0x40` (regiments, squadrons,
  defenses, manufacturing, production, characters, special forces) and
  `0xa0..0xb0`; no fleet list and no mission range. So the copy takes the
  system's fields and the planet's contents, people included, but not the
  fleets in orbit or the missions there.

Port (2026-12-15): `object_views::PushLevel::{Encounter, Bombardment}` and
`PushScope`. A partial push (no level 10 that day, the copy neither seen
nor live the day before) takes the families its level reaches and keeps
the copy's others; pushes of one day join. Level 6 syncs no uprising bit.
port: a character copy counts as aboard when it names a ship or fleet.

## The mission end's level 6 (read 2026-12-15)

Every agent class (Diplomacy `0x51` .. Pickup `0x73`, mission-lifecycle.md
"Slots per class") has slot `+0x284` = `FUN_00592c80`
(`Mission_RaiseObservationLevel6`). `FUN_00592f50` calls it after slot
`+0x280` in phase 10 and again on entering phase `0xb`. Its gate
`FUN_00520af0` passes unless the phase is below 5 and the lead is away
from the origin. It then pushes `Event319_Handle(6, mission side)` when
`FUN_00521070` resolves the mission's object to a system (family
`0x90..0x97`), and syncs the side's copy of the target object through
slot `+0x24` or `FUN_004f7f20` when that target is not a system.

`FUN_00521070` resolves the target location `+0x78` (`0x521089`: `add ecx,
0x78` before `FUN_00504dc0`): the system the members travel to
(`FUN_00556430`, mission-lifecycle.md), also when the mission aims at a
character or an object (`+0x70`). The slot itself compares `+0x78` with that
target's system (`0x592eb8`). So every agent mission ending at a system
pushes, whatever it aims at; only an abode (`0x98`: Dagobah, the palace) is
no system. Corrected 2026-12-16: the first port (87e63619f) pushed only for a
mission with no target object.
Port: `missions::observe_target` in phases 10 and `0xb`
(`PushLevel::Encounter`).

### The target's copy (read 2026-12-16, `0x592d90..0x592f17`)

After the push, the slot takes the side's copy of the target `+0x70`
(`FUN_00521160` -> `GetSideViewObjectIfTypeRange01ToFE`, `[esp+0x10]`) and
the target itself (`FUN_00521030`, `[esp+0x18]`). It stops when either is
missing or the copy is a system (`0x90..0x97`) or an abode (`0x98..0x9f`).
Otherwise it builds a sync context from the event (`FUN_004fd450`, `+4` =
1, `+8` = 3) and reads, through slot `+0xc` (`GameObj_vtc` `FUN_004f6a80`:
up the container chain to its system; none while on the road), the copy's
system (`[esp+0x20]`) and the target's (`[esp+0x1c]`):

- target's system = `+0x78`: the copy's slot `+0x24` with the context.
  Read from the executable's vtables: Fleet `0x4fe7d0` (Fleet_SyncCopy),
  FightSquad `0x5034c0`, TroopReg `0x504660`, the special forces' Role
  `0x503d40`, the characters' `0x56f1f0` / `0x575590` / Luke `0x56f860` /
  Leia `0x56ff70` / Han `0x5727e0`, facilities `0x52c350` / `0x52d040`,
  capital ships `0x500100`. Each is a mode-1 full sync
  (`GameObj_SyncAllFields` `FUN_004f9540`: `GameObj_ReparentSideCopy`
  first, then the object's fields; a character adds `Role_SyncAllFields`
  `FUN_00534de0` and its own fields).
- else, copy's system = `+0x78`: `FUN_004f7f20` on the copy:
  `FleetCopy_SendEnRouteToLocationUnknown` (`FUN_004fca30` ->
  `FleetCopy_MoveToLocationUnknownContainer`) and `FUN_004fc710` for its
  children. The copy keeps its fields.

Port (2026-12-16): `MissionEffect::TargetCharacterObserved` ->
`object_views::queue_target_sync`, taken at the end of the day's
`object_views::advance` after the pushes: a target character's copy moves to
the planet or the copied fleet where it stands, with its state and command,
or to "Location Unknown". port: the other targets (facilities, regiments,
special forces, ships, squadrons) have no copy of their own in the port's
system copies, so their copies wait for the system's next sync.

## Port (2026-10-17)

`informant.rs`: `InformantState` (each held system's timer, save v66),
`InformantSystem::advance`. The headless simulation runs it after the
uprisings and reveals the system in the fog it keeps when that is the
recipient's. The app reveals it in the recipient's fog and posts the
message to the recipient.

port: the port's fog knows systems, not their objects or fields, so every
code reveals the system; the code is kept in the report. The economy's
invented trigger (a troop deficit) is gone.

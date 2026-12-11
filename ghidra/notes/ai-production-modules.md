# The AI's production modules: a first read

Started 2026-10-14. The modules are listed in `ai-mission-planning.md`, "The
fourteen modules", and the records they query are in
`ai-galaxy-records.md`. This note collects each module's state machine as
it is read.

## Module 1 (`FUN_004da950`, step `FUN_004dabe0`)

Read in full 2026-10-14, the uncertain decompiles (`FUN_004db2f0`,
`FUN_004db820`, `FUN_004dbd60`, `FUN_004daca0`) checked in assembly.
Module 1 keeps the side's construction yards ("sites") and builds mines,
refineries and more yards with them. The manual's agent does the same
for the player under Manage Production (p. 87).

### Fields

The module base (`FUN_004e4fb0`) holds:

| Field | Meaning |
|---|---|
| `+0x1c` | ready (1, set by slot `+0x10` `FUN_004cc990`) |
| `+0x20` | complete |
| `+0x24` | a percent, 4 for module 1 |
| `+0x2c` | the controller (the side's AI player state) |
| `+0x30` | the side |
| `+0x34` | the priority |

Module 1 adds:

| Field | Meaning |
|---|---|
| `+0x38` | 0, or `0x3ec` while a cycle runs |
| `+0x3c` | the cycle's state |
| `+0x40` | the target: a sector, then a system |
| `+0x44` | the yard: a site system, then its construction manager (`FUN_00509670(system, 1)`, family `0xa0..0xa1`) |
| `+0x48` | the class to build |
| `+0x4c` | how many |
| `+0x50` | the target's free room `v[0x33]` |
| `+0x54` | the yard's construction yards `v[6]` |
| `+0x58` | the sites, a list of systems marked `0x800000` |
| `+0x60` | the claimed sites, record `+0x30` bit `0x10000000` |

The constructor sets `+0x24 = 4` and clears `+0x38`, `+0x3c`, `+0x4c`,
`+0x50`, `+0x54`.

### Controller fields

The AI player's tallies (phase 4, `FUN_00418500` case 5) feed:

- `+0x1d0`: the side's mines, the sum of its sector records' `+0xa8` over
  `FUN_0041b7e0` (own systems' `v[2]`);
- `+0x1d4`: the side's refineries, `+0xac` (`v[3]`);
- `+0x184`: the side's maintenance capacity (side `+0x58`, `FUN_0041bde0`,
  set at setup by `FUN_004182a0` and later through slot `+0x64`);
- `+0x188`: the side's maintenance requirement (side `+0x70`, slot `+0x68`).

Three words share the construction yards between the modules that use
them (`FUN_004199b0`):

- `+8`: the requests, one bit a module (module 1 asks with `0x80`; module
  2 clears `0x40`, `FUN_004e2400` state 7);
- `+0xc`: the bit that holds the yards now;
- `+0x10`: the next free bit.

`FUN_004199b0` passes the yards on. With no request it hands `+0x10` to
`+0xc` and shifts `+0x10` right, from `0x80` again after 1. With requests
it shifts `+0xc` right (wrapping to `0x80`) until it meets a requesting
bit, and clears that request.

Controller `+4` bit `0x40` means no site is left (`FUN_004daf10`); no code
clears it (searched for every mask of `+4`).

### The step (`FUN_004dabe0`)

1. Not ready (`+0x1c != 1`): clear `+0x38`, `+0x3c`; complete.
2. `+0x38 == 0x3ec`: run the cycle. Any other value: clear `+0x38`.
3. `+0x38 == 0`:
   - `FUN_004daca0` keeps a site. Success: `+0x38 = 0x3ec` (the cycle
     state stays as it was).
   - Else `FUN_004daf10` finds one. Success: `+0x38 = 0x3ec`,
     `+0x3c = 0`.
   - Else, unless controller `+0xc == 0x80` with `+4` bit `0x40` clear,
     run `FUN_004dcc40`. Then `FUN_004dd120`, clear `+0x38`, `+0x3c`, and
     complete.

Neither success completes the module, so the scheduler steps it again at
once (`FUN_00485b40`: a module without `+0x20` stays current).

**`FUN_004daca0`** clears `+0x54` and walks `+0x58`:
- a site with no record leaves the list;
- one that is not the side's (`+0x30` bit 1 clear) or lost its mark
  `0x800000` drops the mark and leaves;
- one with no idle construction yard (`+0x28` bit `0x800` clear) stays,
  unless it is the list's only site and has no construction yard
  (`v[6] == 0`): then it drops the mark and leaves;
- the first calm one (`+0x28 & 3 == 0`) with an idle yard is taken:
  `+0x54 = v[6]`, `+0x44` = the system. The walk stops.

Then `+0x44` becomes the system's construction manager. Success needs a
manager.

**`FUN_004daf10`** runs only with `+0x58` empty, and clears `+0x54`:
- sector: `FUN_00419a00` over sector `+0x24` bit `0x2000`, keys 4
  (order 2), `0x15` and 8 (order 1), picked (`FUN_004357b0`) into `+0x40`;
- system: `FUN_0041a340` over that sector, `+0x28` bit `0x800`, `+0x30`
  bit 1, forbidding `+0x28` `0x3800000`, keys 6, 0, `0x33` (order 1);
- failing that, sector `+0x2c` bit 4, key `0x14`; system `+0x30` bit 1,
  key 6;
- no system: controller `+4 |= 0x40`, fail;
- a system: add it to `+0x58`, set its mark (clearing `0x3800000` first),
  mark the record dirty. Success when it has an idle construction yard
  (`0x800`) and a manager: `+0x54 = v[6]`, `+0x44` = the manager.

### The cycle (`FUN_004db2f0`), by `+0x3c`

| State | Action |
|---|---|
| other | `+0x3c = 1`. |
| 1 | Clear controller `+8` bit `0x80`. Controller `+0xc != 0x80`: go to 10. Else `FUN_004199b0`, go to 2. |
| 2 | `FUN_004db510` chooses the target. None: `+0x38 = 0`, `+0x3c = 0`, complete. Else go to 3. |
| 3 | `FUN_004db820`: a Scrap order or none; with one, complete and `+0x34 += 1`. Go to 4. |
| 4 | `+0x3c` = `FUN_004dbd60` (5, 6 or 8). 0: `+0x38 = 0`, complete. |
| 5 | `FUN_004dbe70`: a Scrap order or none. `+0x3c = 0`, `+0x38 = 0`, complete. |
| 6 | The refinery class `0x2d000002` (`FUN_004dc3f0`) when controller `+0x1d4 < +0x1d0`, else the mine `0x2c000001` (`FUN_004dc150`), into `+0x48`. Success: `+0x4c = 1`, `+0x3c = 7`. Failure: `+0x3c = 0`, `+0x38 = 0`. Either way state 7 runs at once. |
| 7 | `FUN_004dc650`: a Scrap order or none; with one, complete and `+0x34 += 1`. `+0x3c = 8`. |
| 8 | `FUN_004dc9f0`: a Destination order. With one, `+0x3c = 9`, complete, `+0x34 += 1`. Without: `+0x3c = 0`, `+0x38 = 0`, complete. |
| 9 | `FUN_004dcb30`: a Build order. `+0x3c = 0`, `+0x38 = 0`, complete. |
| 10 | `FUN_004dcc40`, then `+0x3c = 0`, `+0x38 = 0`, complete. |

State 6's failure sets `+0x3c = 0` before state 7 sets it to 8, so the
next cycle resumes at state 8 once `FUN_004daca0` keeps a site; `+0x40`
then holds no system and state 8 orders nothing.

**State 2 (`FUN_004db510`)** clears `+0x50` and takes from `+0x58` the
own, calm site with free room `v[0x33] > 0` and the fewest construction
yards (`v[6]` below the best so far, from 1000): `+0x40` = it, `+0x50 =
v[0x33]`. With none it queries a new one: sector `+0x24` bit `0x80`,
keys 4 (order 2), `0x15`, 8; system `+0x30` bit 1, forbidding `+0x28`
`0x3800003` and `+0x30` `0x40000000`, keys 6, 0, `0x33`. A system found
is added to `+0x58` and marked `0x800000`. Success means a target.

**State 3 (`FUN_004db820`)**, at a target system with a record:
- unless it is marked `0x200000`, every shipyard (`0x28`) joins the team;
- unless marked `0x400000`, every training facility (`0x29`);
- every `0x25` defense;
- when the target has no free energy (`v[15] == 0`) and the last list
  added nothing: one refinery (`0x2d`) when controller `+0x1d4 > +0x1d0`
  or the target has no mine (`v[2] == 0`); then, if still nothing, one
  mine (`0x2c`) when `+0x1d0 >= +0x1d4` or it has no refinery (`v[3] ==
  0`).

A team gives a Scrap order `0x200` for the side.

**State 4 (`FUN_004dbd60`)**: `+0x4c = 0`; no target system gives 0.
`w` = `FUN_004dd050`:
- `w > 0`: `FUN_0041b230(&+0x48, 0x2a, 0x10000, 0x4000, 2)` chooses a
  construction yard class into `+0x48` and returns its maintenance `m`;
  `+0x4c = w / m`, capped by `min(+0x50, v[15])` and `+0x54`: 8, or 6
  when that is 0;
- otherwise 6. The code stores 5 for `w < 0`, but then finds `+0x4c == 0`
  and stores 6 over it (`0x4dbe48` falls into `0x4dbe50`), so state 5 is
  never reached.

**`FUN_004dd050`**: the maintenance the side wants in construction yards
less what its sites hold. That is `+0x24 * capacity / 100 - Σ v[36]` over
`+0x58` (`v[36]` = `+0xd8`, the construction yards' maintenance), and 0
when `capacity - requirement` is below it.

**`FUN_0041b230` → `FUN_0042e3c0`**: the side's buildable classes of the
family (`FUN_0052e580`) whose class record has the flag bits (`0x10000`,
a construction yard), ranked by the key the record's slot `+4` gives for
`0x4000` (`FUN_00473060`: `+0x30`, the yard's processing rate, class
`+0x5c`) and picked in the order: order 2 gives the lowest rate, the
fastest yard. It writes the class and returns its maintenance (`+0x20`),
0 with none.

**State 5 (`FUN_004dbe70`)** walks `+0x58`:
- a site with no construction yard (`v[6] < 1`) leaves, dropping its
  mark;
- one with no active yard (`+0x28` bit `0x1000` clear) is passed over;
- one with a single construction yard stops the walk; it leaves (and
  drops its mark) when the list holds more than one site;
- one with two or more is chosen: its first construction yard
  (`0x2a`) is ordered Scrap.

**State 7 (`FUN_004dc650`)**, at an unmarked (`+0x28 & 0x3e00000 == 0`)
target system: every shipyard, training facility and construction yard
joins a Scrap team.

**State 8 (`FUN_004dc9f0`)**: with a target system and a manager at
`+0x44`, Destination `0x214` on the manager, targeting `+0x40`.

**State 9 (`FUN_004dcb30`)**: with a manager and a class, Build `0x210` on
the manager: class `+0x48`, count `+0x4c`.

**State 10 (`FUN_004dcc40`)** clears `+0x40`; `w` = `FUN_004dd050`:
- `w > 0`: walk sectors with `+0x24` bit `0x80` by key `0x15` (picked one
  by one, best first); in a sector with unmarked construction yards
  (`+0xc4 > 0`), walk its systems (`+0x30` bit 1, forbidding `0x3800003`
  and `+0x30` `0x40000000`, key 6) for one with yards (`v[6] > 0`) whose
  yard maintenance fits (`v[36] <= w`). Found: add it to `+0x58` and mark
  it `0x800000`.
- None found, and `+0x58` holds fewer than two sites none of which (the
  first) has a construction yard: when the yard class's maintenance
  (`FUN_0041b230`, order 2) is at most `w`, request the yards (controller
  `+8 |= 0x80`).

**`FUN_004dd120`** rebuilds `+0x60` with one site: from `+0x58`, the site
with the most construction yards that has active regiments (`v[18] > 0`)
and is not claimed by another module (record `+0x30` bit `0x10000000` set
only if already in `+0x60`). The old sites lose `0x10000000`, the new one
gets it.

**A refused order** (`FUN_00485b40` calls slot `+0x18`, `FUN_004dd810`):
complete, `+0x38 = 0`, `+0x3c = 0`, `+0x34 = 0`.

### Site choice for state 6

- **Mine** (`FUN_004dc150`). Sectors by `+0x24` bit `0x100`, keys 7, 10
  and 9 (order 1). Then systems by `+0x28` bit `0x80`, keys `0xe` (free
  raw), 0 (support) and `0xf` (free energy) (order 1). Failing that, the
  sector nearest the yard (`+0x44`) with `+0x24` bit `0x800`
  (`FUN_00419b80`, order 2), then its system nearest with `+0x28` bit
  `0x40` (`FUN_0041a400`, order 2).
- **Refinery** (`FUN_004dc3f0`). Sectors by `+0x24` bit `0x200`, keys 7
  and 9. Then systems by `+0x28` bit `0x100`, `+0x30` bit 1, forbidding
  `0x3e00003`, keys `0xf` and 0. Failing that, the nearest sector with
  `+0x24` bit `0x400`, then its nearest system with `+0x28` bit `0x20`.

The nearest-site queries are ported (`ai-galaxy-records.md`, "By
distance"); order 2 with `FUN_004357b0`'s pick gives the nearest.

## Module 2 (`FUN_004e1e50`, step `FUN_004e2120`)

Read in full 2026-10-15, the queries' arguments checked in assembly.
Module 2 keeps its own sites (marked `0x1000000`) and builds a mine or a
refinery at a time with them, or more construction yards. Half of its
functions are module 1's with the fields moved: the assembly matches
instruction for instruction except for the offsets, marks and token
(`FUN_004e3a40` = `FUN_004db820` on `+0x48`; `FUN_004e4020` =
`FUN_004dbe70`; `FUN_004e4300` = `FUN_004dc9f0` with the target as an
argument; `FUN_004e4440` = `FUN_004dcb30` without its class check;
`FUN_004e4540` = `FUN_004dcc40`; `FUN_004e4950` = `FUN_004dd050`;
`FUN_004e4a20` = `FUN_004dd120`).

### Fields

The constructor sets `+0x24 = 3` (the percent of the capacity it wants in
construction yards) and clears `+0x38`, `+0x3c`, `+0x54`, `+0x58`,
`+0x5c`.

| Field | Meaning |
|---|---|
| `+0x38` | 0, or the cycle: `0x3ea` mine, `0x3eb` refinery, `0x3ec` yards |
| `+0x3c` | the cycle's state |
| `+0x40` | the mine site |
| `+0x44` | the refinery site |
| `+0x48` | the target |
| `+0x4c` | the yard: a site, then its construction manager |
| `+0x50` | the class to build |
| `+0x54` | how many |
| `+0x58` | the borrowed yard's construction yards |
| `+0x5c` | the target's free room `v[0x33]` |
| `+0x60` | the sites, marked `0x1000000` |
| `+0x68` | the claimed sites (record `+0x30` bit `0x10000000`) |

### The step (`FUN_004e2120`)

1. Not ready: clear `+0x38`, `+0x3c`; complete.
2. `+0x38 == 0`: `FUN_004e21d0` keeps a site. Success: `+0x38 =
   0x3eb` when controller `+0x1d4 <= +0x1d0` (refineries no more than
   mines), else `0x3ea`. Failure: `+0x38 = 0x3ec`. Neither completes.
3. `0x3ea`, `0x3eb`: `FUN_004e25c0`; `0x3ec`: `FUN_004e2400`; any other
   value: clear `+0x38`.

**`FUN_004e21d0`** walks `+0x60` into `+0x4c`:
- a site that is not a system, or has no record, leaves;
- one not the side's (`+0x30` bit 1) or that lost its mark `0x1000000`
  drops the mark (dirty) and leaves;
- the first with construction yards (`v[6] > 0`), an idle one (`+0x28`
  bit `0x800`) and calm (`& 3 == 0`) is taken; others stay.

Then `+0x4c` becomes the side's construction manager there. Success needs
one; otherwise `+0x4c` is cleared.

### The mine and refinery cycle (`FUN_004e25c0`), by `+0x3c`

The site is `+0x44` for `0x3eb`, `+0x40` for `0x3ea`.

| State | Action |
|---|---|
| other | `+0x3c = 1`. |
| 1 | `FUN_004e2760`: 2 when it finds a system over budget, else 3. |
| 2 | `FUN_004e2940`: a Scrap order or none; with one, complete and `+0x34 += 1`. Go to 3. |
| 3 | `FUN_004e2f10` (refinery) or `FUN_004e2c70` (mine): a site; go to 4. None: end. |
| 4 | `FUN_004e31b0(site)`: a Scrap order or none (as state 2). Go to 8. |
| 8 | `FUN_004e4300(site)`: Destination; with one, `+0x3c = 9`, complete, `+0x34 += 1`. None: end. |
| 9 | `+0x50` = `0x2d000002` (refinery) or `0x2c000001` (mine), `+0x54 = 1`, `FUN_004e4440`: Build. End. |

End: `+0x3c = 0`, `+0x38 = 0`, complete.

**`FUN_004e2760`**, only when the capacity `+0x184` is below the
requirement `+0x188`: sectors by `+0x24` bits `0xe0`, keys `0x15`, `0x11`,
`0x13` (order 1), picked into `+0x48`; its systems with `+0x30` bit 1,
forbidding `+0x28` `0x3e00000`, keys 6, 4, 5 (order 1), picked into
`+0x48`. A system there gives 0 (state 2), anything else 1.

**`FUN_004e2940`**, at a system `+0x48` with a record: the side's first
shipyard (`FUN_0052cab0`), else its first training facility
(`FUN_0052c740`), else its first construction yard (`FUN_0052c420`). One
member gives a Scrap order.

**`FUN_004e2c70` (mine)**: keep `+0x40` when it is a calm system with
`+0x28` bit `0x80`. Otherwise the sector nearest the yard `+0x4c` with
`+0x24` bit `0x100` (`FUN_00419b80`, order 2), then its nearest system
with `+0x28` bit `0x80`, forbidding 3 (`FUN_0041a400`, order 2); failing
that, sector bit `0x800` and system bit `0x40`. Success: `+0x40` is a
system. **`FUN_004e2f10` (refinery)** is the same on `+0x44` with bits
`0x100` (kept), sector `0x200` then system `0x100`, and sector `0x400`
then system `0x20`.

**`FUN_004e31b0(site)`**, at a system with a record: every shipyard unless
the site is marked `0x200000`, every training facility unless
`0x400000`, every construction yard unless `0x3800000`. A team gives a
Scrap order.

### The yard cycle (`FUN_004e2400`), by `+0x3c`

| State | Action |
|---|---|
| other | `+0x3c = 1`. |
| 1, 2 | As in the other cycle. |
| 3 | `FUN_004e3530` chooses the target: go to 7. None: end. |
| 4 | `FUN_004e3a40` (module 1's state 3 on `+0x48`): a Scrap order or none. Go to 5. |
| 5 | `+0x3c` = `FUN_004e3f80` (8, 6 or 0); 0 ends. |
| 6 | `FUN_004e4020` (module 1's state 5): a Scrap order or none. End. |
| 7 | Clear controller `+8` bit `0x40`. With `+0xc == 0x40` and `FUN_004e3810`: `FUN_004199b0`, go to 4. Else go to 10. |
| 8 | `FUN_004e4300(+0x48)`: as in the other cycle. |
| 9 | `FUN_004e4440`: Build. End. |
| 10 | `FUN_004e4540` (module 1's state 10, mark `0x1000000`, request `0x40`), then `FUN_004e4a20` (module 1's `FUN_004dd120`). End. |

**`FUN_004e3530`** clears `+0x48` and `+0x5c` and takes from `+0x60` the
own, calm site with room `v[0x33] > 0` and the fewest construction yards
(below 1000): `+0x5c = v[0x33]`. With none: sectors by `+0x24` bit `0x80`,
key `0x15` (order 1) and key 4 (order 2), picked; their systems with
`+0x30` bit 1, forbidding `+0x28` `0x3800003` and `+0x30` `0x40000000`,
key 6, and key `0x33` too when `+0x60` is not empty (order 1), picked.
Success means a system. One with a record joins `+0x60` and gets the
mark `0x1000000` (the other marks are not cleared).

**`FUN_004e3810`** borrows module 1's yard nearest the target: the
sector nearest `+0x48` with `+0x24` bit `0x1000` (a calm system with
module 1's mark and an idle construction yard; `FUN_00419b80`, order 2),
then its system with `+0x28` bits `0x800800`, `+0x30` bit 1, forbidding
`+0x28` 3, key 6 (order 1). With a record and a manager there: `+0x58 =
v[6]`, less one when above 1, and `+0x4c` = the manager. Success then
adds the target to `+0x60` (unless listed) and marks it `0x1000000`.

**`FUN_004e3f80`**: `+0x54 = 0`; `w` = `FUN_004e4950` (3% of the
capacity less the sites' `v[36]`, 0 when unaffordable):
- `w < 0`: 6; `w == 0`: 0;
- `w > 0`: the construction yard class (`FUN_0041b230`, as module 1) into
  `+0x50`; `+0x54 = w / m`. When positive it is capped by `+0x58` and by
  `min(v[15], +0x5c)` of the target's record, and the result is 8 (even
  if the cap makes it 0). Otherwise 0.

So state 6 is reachable here, unlike module 1's state 5. A target found
by query leaves `+0x5c` at 0, so its Build asks for 0 yards.

## Module 3 (`FUN_004d6b20`, step `FUN_004d6d30`)

Read in full 2026-10-15, the queries' arguments taken from the assembly.
Module 3 balances the side's planetary defenses: it scraps a surplus
(record `v[37]` above 0), builds where defenses fall short (`v[37]`
below 0, or Coruscant short of shields), and builds mines, refineries and
construction yards with its own sites (mark `0x2000000`). Like module 2,
many of its functions are module 1's or 2's with the fields moved
(assembly matches but for offsets, marks and token): `FUN_004d7ac0` =
`FUN_004e21d0`; `FUN_004d8fe0` = `FUN_004e3a40` on `+0x58`; `FUN_004d95c0`
= `FUN_004e4020`; `FUN_004d9e70` = `FUN_004e4300`; `FUN_004d9fb0` =
`FUN_004e4440`; `FUN_004da0d0` = `FUN_004e4540` (request bit 1);
`FUN_004da610` = `FUN_004e4a20`; `FUN_004d9b00` = `FUN_004dc650` without
its mark check or record.

### Fields

The constructor sets `+0x24 = 9` and clears `+0x38`, `+0x3c`, `+0x60`,
`+0x64`, `+0x68`.

| Field | Meaning |
|---|---|
| `+0x38` | the cycle: `0x3ed` defense surplus, `0x3ee` defenses and mines, `0x3ec` yards |
| `+0x3c` | the cycle's state |
| `+0x40` | the merged query lists (as module 2's `+0x70`) |
| `+0x50` | the yard: a site, then its construction manager |
| `+0x54` | the site to scrap at or build at |
| `+0x58` | the yard cycle's target |
| `+0x5c` | the class to build |
| `+0x60` | how many |
| `+0x64` | the borrowed yard's construction yards |
| `+0x68` | the target's free room `v[0x33]` |
| `+0x6c` | the sites, marked `0x2000000` |
| `+0x74` | the claimed sites |

Controller `+0x1dc` is the side's defense maintenance: the sector
records' `+0x100` (system `v[31]`) summed by `FUN_0041b7e0`.

### The step (`FUN_004d6d30`)

Not ready: clear `+0x38`, `+0x3c`; complete. `+0x38` `0x3ec`:
`FUN_004d7060`; `0x3ed`: `FUN_004d6da0`; `0x3ee`: `FUN_004d6e70`; any
other value: `+0x38 = 0x3ed`, `+0x3c = 0`. The cycles hand on in turn:
`0x3ed` to `0x3ee` to `0x3ec` to `0x3ed`.

### The surplus cycle (`FUN_004d6da0`)

| State | Action |
|---|---|
| other | `+0x3c = 1`. |
| 1 | `FUN_004d71e0` finds a system: go to 2. None: `+0x38 = 0x3ee`, `+0x3c = 0`. |
| 2 | `FUN_004d7330`: a Scrap order or none. `+0x38 = 0x3ee`, `+0x3c = 0`, complete (no raise). |
| 3, 7 | Unreachable (nothing sets them in this cycle): `FUN_004d76a0`, `FUN_004d8520`, then `0x3ec`. |

**`FUN_004d71e0`**: sectors by `+0x24` bit `0x10000`, key `0x1d` (order
1), picked into `+0x54`; their systems with `+0x30` bit 1, key `0x25`
(order 1), picked. Success: a system whose record has `v[37] > 0`.

**`FUN_004d7330`**, at `+0x54` with a record: up to `v[7] - v[9]` of the
side's `0x24` defenses (`FUN_005278c0`), then up to `v[11] - v[13]`
batteries, the `0x22` ones first (`FUN_00527550`), then `0x23`
(`FUN_005272e0`). A team gives a Scrap order.

### The defense cycle (`FUN_004d6e70`)

| State | Action |
|---|---|
| other | `+0x3c = 4`. |
| 4 | `FUN_004d7ac0` keeps a site (module 2's `FUN_004e21d0`, mark `0x2000000`, `+0x50`): go to 1. None: `+0x38 = 0x3ec`, `+0x3c = 0`. |
| 1 | `FUN_004d76f0` finds a system short of defenses: 6, else 9. |
| 6 | `FUN_004d7cf0`: a Scrap order or none (complete and raise with one). Go to 5. |
| 5 | `+0x3c` = `FUN_004d8460` (`0xb`, 9 or 7). |
| 7 | `FUN_004d8520`: a Scrap order ends the cycle; none goes to 9. |
| 9 | The refinery `0x2d000002` (`FUN_004d99d0`) when `+0x1d4 < +0x1d0`, else the mine `0x2c000001` (`FUN_004d98a0`), into `+0x5c`. Success: `+0x60 = 1`, go to 10. Failure: `+0x38 = 0x3ec`, `+0x3c = 0`. Either way state 10 runs at once. |
| 10 | `FUN_004d9b00`: a Scrap order or none (complete and raise with one). `+0x3c = 0xb`. |
| `0xb` | `FUN_004d9e70(+0x54)`: Destination; with one, `+0x3c = 0xc`, complete, raise. None: end. |
| `0xc` | `FUN_004d9fb0`: Build. End. |

End: `+0x3c = 0`, `+0x38 = 0x3ec`, complete. As in module 1, a failed
state 9 still runs state 10, which overwrites `+0x3c` with `0xb`, and the
next step runs the yard cycle's state `0xb` with `+0x58`.

**`FUN_004d76f0`** puts Coruscant (`0x90000109`) in `+0x54`:
- not the side's, or blockaded (`+0x28` bit 2): cleared;
- `+0x28` bit `0x40000000`, or fewer `0x24` defenses than the side's
  `+0x36c` (`v[7] < 2`): found.

Otherwise:
- sectors by `+0x24` `0x4000` key `0x1c` (order 1), merged with the
  sectors nearest the yard `+0x50` with `0x4000` (`FUN_00419b80`, order
  2), picked; their systems with `+0x28` `0x4000`, `+0x30` 1, forbidding
  `+0x28` `0x4000003`, key `0x25` (order 2), picked;
- no system: Coruscant again, found when it is the side's, not
  blockaded, and `v[37] < 0`;
- still none: the sector nearest the yard with `0x8000`, its systems with
  `0x4000`, `+0x30` 1, forbidding 3, key `0x25` (order 2);
- a system: found when its record has `v[37] < 0`;
- none: when `FUN_004da4d0 > 0` and the side's `+0x374` is below 2,
  `FUN_00418240(4)` raises `+0x374` by one and marks every system record
  dirty.

**`FUN_004d7cf0`**, at `+0x54`: every shipyard unless marked `0x200000`,
training facility unless `0x400000`, construction yard unless
`0x3800000`. With none and no free energy (`v[15] == 0`): one refinery
when `+0x1d0 < +0x1d4` or `v[2] == 0`; else one mine when `+0x1d4 <=
+0x1d0` or `v[3] == 0`; else one shipyard, else one training facility,
else one construction yard. A team gives a Scrap order.

**`FUN_004d8460`**: `+0x60 = 0`; `w` = `FUN_004da4d0`: 90% of `+0x24`
(9) percent of the capacity, less `+0x1dc`, and 0 when `capacity -
requirement` is below it.
- `w < 0`: 7; `w == 0`: 9;
- `w > 0`, with a record at `+0x54` that has free energy (`v[15] > 0`):
  the class by `FUN_0041b230(&+0x5c, 0x2a, flags, key, 1)`: `0x40000`
  by key `0x10000` when `+0x28` has `0x40000000`; `0x20000` by
  `0x10000` when it has `0x8000` (short of shields); else `0x80000` by
  `0x40000`. Key `0x10000` is the class record's `+0x34` (shields),
  `0x40000` its `+0x30` (attack) (`FUN_00473250`); order 1 picks the
  highest. When the class's maintenance is at most `w`, `+0x60 = 1` and
  the result is `0xb`; otherwise 9.

**`FUN_004d8520`** chooses `+0x54`: the sector with `0x10000` by key
`0x1d` and its system by `0x25` (as `FUN_004d71e0`); failing that,
sectors `0x200e0` key 3 and systems with `+0x30` 1, forbidding `+0x28`
`0x3e00000` and `+0x30` `0x40000000`, keys 7 and `0xb`; failing that,
sectors `0x20000` key 3 and systems forbidding only `+0x30`
`0x40000000`, keys 7 and `0xb` (all order 1). At a system: the side's
first `0x22` defense, else its first `0x23`, else its first `0x24`, as a
Scrap order.

**`FUN_004d98a0` (mine)**: the sector nearest the yard `+0x50` with
`0x100`, its nearest system with `+0x28` `0x80`, forbidding `0x3e00003`
(order 2), into `+0x54`. **`FUN_004d99d0` (refinery)**: sector `0x200`,
system `0x100` with `+0x30` 1, forbidding `0x3e00003`. Success: a
system. There is no kept site and no fallback pair.

**`FUN_004d9b00`**: at `+0x54`, every shipyard, training facility and
construction yard of the side, as a Scrap order.

### The yard cycle (`FUN_004d7060`)

| State | Action |
|---|---|
| other | `+0x3c = 1`. |
| 1 | `FUN_004d8ad0` chooses the target `+0x58`: go to 4. None: end. |
| 4 | Clear controller `+8` bit 1. With `+0xc == 1` and `FUN_004d8db0`: `FUN_004199b0`, go to 6. Else go to `0xd`. |
| 6 | `FUN_004d8fe0` (module 1's state 3 on `+0x58`): a Scrap order or none. Go to 5. |
| 5 | `+0x3c` = `FUN_004d9520` (`0xb`, 8 or 0). 0: `+0x38 = 0x3ed`, complete. |
| 8 | `FUN_004d95c0` (module 1's state 5): a Scrap order or none. End. |
| `0xb` | `FUN_004d9e70(+0x58)`: Destination (as above). |
| `0xc` | `FUN_004d9fb0`: Build. End. |
| `0xd` | `FUN_004da0d0` (adopt or request bit 1, `FUN_004da530`), then `FUN_004da610` (claim). End. |

End: `+0x3c = 0`, `+0x38 = 0x3ed`, complete.

**`FUN_004d8ad0`** is module 2's `FUN_004e3530` on `+0x58`, `+0x68` and
`+0x6c`, except that the sector list by key 4 (order 2) joins only when
`+0x6c` is not empty, as the systems' key `0x33` list does.

**`FUN_004d8db0`** is module 2's `FUN_004e3810`, except that the system
is the one nearest the target (`FUN_0041a400` from `+0x58`, `+0x28`
`0x800800`, `+0x30` 1, forbidding 3, order 2) rather than by key 6;
`+0x64` takes the yards.

**`FUN_004d9520`** is module 2's `FUN_004e3f80` on `+0x58`, `+0x64` and
`+0x68` with `w` = `FUN_004da530` (10% of `+0x24` percent of the
capacity, less the sites' `v[36]`), and gives `0xb` and 8 for 8 and 6.

## Module 5 (`FUN_004cfb20`, step `FUN_004cfed0`)

Read in full 2026-10-15, the queries' arguments taken from the assembly.
Module 5 trains special forces at its own training facility sites (mark
`0x400000`), and with a yard it borrows from module 1 builds more
training facilities there. Its yard cycle is module 3's adapted to
training facilities (assembly compared): `FUN_004d0860` =
`FUN_004d8ad0`, `FUN_004d0d30` = `FUN_004d8fe0`, `FUN_004d1270` =
`FUN_004d9520`, `FUN_004d1310` = `FUN_004d95c0`, `FUN_004d1710` =
`FUN_004d9e70`, `FUN_004d1850` = `FUN_004d9fb0`, `FUN_004d1970` ~
`FUN_004da0d0`, `FUN_004d1ed0` = `FUN_004da610`, `FUN_004d1df0` ~
`FUN_004da530`, with the differences below.

### Fields

The constructor sets `+0x24 = 4` and clears `+0x38`, `+0x3c`, the short
`+0x40`, `+0x48..+0x54`.

| Field | Meaning |
|---|---|
| `+0x38` | the cycle: `0x3f4` special forces, `0x3ec` yards |
| `+0x3c` | the cycle's state |
| `+0x40` | the next special force kind, `0x5a..0x5d` (short) |
| `+0x44` | the target's free room `v[0x33]` |
| `+0x48` | how many |
| `+0x4c` | the borrowed yard's construction yards |
| `+0x50` | the special force class flags (`0x1000000..0x8000000`) |
| `+0x54` | the class key (1, the maintenance) |
| `+0x5c` | the yard cycle's target |
| `+0x60` | the yard: a site, then its manager |
| `+0x64` | the class to build |
| `+0x68` | the merged query lists |
| `+0x78` | the sites, marked `0x400000` |
| `+0x80` | the claimed sites |

Controller tallies (phase 4, while controller `+4` has `0x10000000`;
`FUN_0041bc10` over the object records `+0x8c`):
- `+0x2c4`: the summed `+0x64` of the side's own records. `FUN_00402230`
  sets `+0x64` only for non-characters: the class maintenance
  (`FUN_004f2990` -> `FUN_0053b870`). So it is the special forces' upkeep.
- `+0x2dc..+0x2e8`: own non-character records by the kind bit in `+0x34`
  (`0x10000000..0x80000000`, `FUN_00402e80`: `0x3c000001`/`5`,
  `2`/`6`, `3`/`7`, `4`/`8`); `+0x2ec..+0x2f8` the same with `+0x34`
  bit `0x800000` as well. No code sets `+0x34` bit `0x800000`
  (`FUN_00402720` sets bits 0 to 13; a search for writes found none), so
  `+0x2ec..+0x2f8` stay 0.
- `+0x2fc`: the most of the sector records' `+0x140` (`FUN_0041b7e0`).

### The step (`FUN_004cfed0`)

Not ready: return 0 (nothing cleared). `+0x38` `0x3ec`: `FUN_004d0010`;
`0x3f4`: `FUN_004cff20`; any other value: `+0x38 = 0x3f4`. The cycles
alternate.

### The special force cycle (`FUN_004cff20`)

| State | Action |
|---|---|
| other | `+0x3c = 9`. |
| 9 | `FUN_004d01a0` keeps a training site: 1. None: 6. |
| 1 | `FUN_004d0480` picks a kind short of units: 5. None: 6. |
| 5 | `+0x3c` = `FUN_004d0590` (`0xb`, 2 or 0); 0: `+0x38 = 0x3ec`, complete. |
| 6 | `FUN_004d0570`: the special force budget below 0: 2. Else end. |
| 2 | `FUN_004d0610`: a Retire order or none. End. |
| `0xb` | `FUN_004d15f0`: Build `0x212`. End. |

End: `+0x3c = 0`, `+0x38 = 0x3ec`, complete.

**`FUN_004d01a0`** is module 2's `FUN_004e21d0` on `+0x78` and `+0x60`
with mark `0x400000`, the training facilities `v[5]` and the idle
training bit `+0x28` `0x400`, taking the manager of kind 2 (troops,
`FUN_00509670(system, 2)`). With no site it tries controller `+0x14`
under the same conditions; that field's writer was not found.

**`FUN_004d0480`** starts `+0x40` at `0x5a` and walks the four kinds once
from there: for kind `k` it sets `+0x48` to 1 when controller `+0x184 +
4k` (`+0x2ec..+0x2f8`) is below `max(+0x2fc, 8)`, and moves `+0x40` on
(`0x5a` -> `0x5b` -> `0x5c` -> `0x5d` -> `0x5a`) with `+0x50` =
`0x1000000`, `0x2000000`, `0x4000000`, `0x8000000` for the kind just
tested and `+0x54 = 1`. It stops at the first kind with `+0x48 > 0`.
Since `+0x2ec..+0x2f8` stay 0, the first kind tested always passes.

**`FUN_004d1d90`**: `+0x24` (4) percent of the capacity, 70% of that,
less `+0x2c4`; 0 when `capacity - requirement` is below it.
`FUN_004d0570` is that budget `< 0`.

**`FUN_004d0590`**: `w` = `FUN_004d1d90`: `w < 0` gives 2, `w == 0` 0.
Otherwise the class from the training facility's list
(`FUN_0041b230(&+0x64, 0x29, +0x50, +0x54, 1)`: the kind's flag, by
maintenance, order 1: the dearest); when `m * +0x48 > w`, `+0x48 = w /
m`. With `+0x48 > 0` it clears controller `+0x18` and gives `0xb`;
otherwise 0.

**`FUN_004d0610`** queries the object records (`FUN_00403460`) for
flags `0x802000`, none of `0xa0`, by `+0x64` (index 9) from 0 to 1000,
order 1, then for `0x2000`; a special force found (`0x3c..0x3f`) gets a
Retire order `0x242`. No code sets record flag `0x2000`, and
`FUN_00402230` clears it at every refresh (mask `0x7080440e`), so no
Retire is ever given.

**`FUN_004d15f0`**: with a troop manager (`0xa4..0xa5`) at `+0x60`, Build
`0x212` of `+0x64`, count `+0x48`.

### The yard cycle (`FUN_004d0010`)

| State | Action |
|---|---|
| other | `+0x3c = 3`. |
| 3 | `FUN_004d0860` chooses the target `+0x5c`: 9. None: 7. |
| 9 | Clear controller `+8` bit 4. With `+0xc == 4` and `FUN_004d0b40`: `FUN_004199b0`, go to 4. Else `0xc`. |
| 4 | `FUN_004d0d30`: a Scrap order or none (complete and raise with one). Go to 5. |
| 5 | `+0x3c` = `FUN_004d1270` (10, 8 or 0); 0: `+0x38 = 0x3f4`, complete. |
| 7 | `FUN_004d0d10`: the training budget below 0: 8. Else `+0x38 = 0x3f4`, `+0x3c = 0`. |
| 8 | `FUN_004d1310`: a Scrap order or none. End. |
| 10 | `FUN_004d1710(+0x5c)`: Destination; with one, `0xb`, complete, raise. None: end. |
| `0xb` | `FUN_004d1850`: Build. End. |
| `0xc` | `FUN_004d1970` (adopt or request bit 4), then `FUN_004d1ed0` (claim). End. |

End: `+0x3c = 0`, `+0x38 = 0x3f4`, complete.

Differences from module 3's yard cycle:
- `FUN_004d0860`: sectors by `+0x24` `0x40`, key `0x13` (and key 4 with
  sites); systems forbidding `+0x28` `0x400003`, key 5 (and `0x33` with
  sites); the walk compares training facilities `v[5]`; mark `0x400000`.
- `FUN_004d0b40`: no distance: the sector with `0x1000` by key `0x14`
  (order 1), its system with `0x800800`, `+0x30` 1, forbidding 3, by key
  6 (order 1); `+0x4c` = `v[6]`, less one when above 1. The target is
  not added to the sites.
- `FUN_004d0d30`: shipyards unless `0x200000`, construction yards (not
  training facilities) unless `0x3800000`, then as module 1.
- `FUN_004d1270`: the training facility class (`0x8000`, key `0x4000`,
  order 2); 10 and 8 for 8 and 6.
- `FUN_004d1df0`: 30% of 4% of the capacity, less the sites' `v[35]`.
- `FUN_004d1310`: training facilities `v[5]` and family `0x29`, mark
  `0x400000`.
- `FUN_004d1970`: runs only while `+0x78` holds fewer than two sites;
  sectors by `0x40`, key `0x13`, sector `+0xbc`; systems forbidding
  `0x400003`, key 5, `v[5] > 0`, `v[35] <= w`; mark `0x400000`; the
  request is bit 4 with the training facility class.
- `FUN_004d1ed0`: the most training facilities `v[5]`.

## Module 6 (`FUN_004dd460`, step `FUN_004dd7a0`)

Read 2026-10-15, the queries' arguments taken from the assembly. Module 6
balances the side's regiments. It moves them from systems with a surplus
to systems short of garrison, trains regiments at training facility
sites and sends them on, and builds training facilities. It shares
module 5's sites: the same mark `0x400000` on its own list `+0x7c`.

The constructor sets `+0x24 = 0x16` (22), `+0x78 = 1`, and clears
`+0x38`, `+0x3c`, `+0x60..+0x74`.

| Field | Meaning |
|---|---|
| `+0x38` | the cycle: `0x3ef` moves, `0x3f0` regiments, `0x3ec` yards |
| `+0x50` | the source system, or the troop manager |
| `+0x54` | the destination system |
| `+0x58` | the yard cycle's target |
| `+0x5c` | the class to build |
| `+0x60` | how many |
| `+0x64` | the site's training facilities `v[5]` |
| `+0x68` | the target's free room `v[0x33]` |
| `+0x6c`, `+0x70`, `+0x74` | the class choice's flags, key and order |
| `+0x78` | the destination query to start from (1 to 4) |
| `+0x7c` | the sites, marked `0x400000` |
| `+0x84` | the claimed sites |
| `+0x28` | bits 1, 2, 4, 8: a destination query found no system |

### The step (`FUN_004dd7a0`)

Not ready: clear `+0x38`, `+0x3c`; complete. `0x3ec`: `FUN_004dda00`;
`0x3ef`: `FUN_004dd840`; `0x3f0`: `FUN_004dd8d0`; any other value: `+0x38
= 0x3ef`, `+0x3c = 0`. The cycles run in turn: `0x3ef`, `0x3f0`, `0x3ec`.

### The move cycle (`FUN_004dd840`)

States 1 to 4 try `FUN_004ddb70`, `FUN_004de130`, `FUN_004de6f0` and
`FUN_004deba0` in turn; the first that gives an order ends the cycle
(`+0x38 = 0x3f0`, complete), as does state 4 either way. Each builds a
Move `0x201` of regiments to a destination `+0x54`:
- the destination: a system short of garrison, by the sector query
  (`FUN_00419a00` sector `0x40010` or `0x40000`, key `0x1e`, order 2, then
  systems with `+0x28` `0x2001` or `0x2000`, forbidding 2, by key `0x15`)
  or, in the first two, by `FUN_00419e90` over the sector planners
  (sector `+0x2c` `0x2000000`) and the systems with `+0x30` `0x20001` or
  `0x10001`, forbidding 2, by key `0x10`;
- how many: the destination's `v[21]` (`+0x9c`), or in the first two the
  count the sector's fleet planner asks for (`FUN_0042f310` finds the
  planner of module 8 whose `+0x40` is the system, `FUN_00476b70` asks
  it); at most the source's `v[19]` (`+0x94`);
- the source: by distance from the destination (`FUN_00419b80`, order 1
  at `0x4ddce1`, `0x4de85d`, `0x4ded0b` and `0x4dee02`), so with
  `FUN_004357b0` taking the last entry the farthest sector with `+0x24`
  `0x80000` (in the first and last also `+0x2c` `0x1000`, in the second
  `0x800`; failing that, in the first and last, sector `0x280000` and
  system `+0x28` `0x18000` or `0x20010000`, in the second sector
  `0x180000` and system `0x10010000`), its system with `+0x28` `0x10000`,
  forbidding 2, `+0x30` `0x8001` (first and last) or `0x4001` (second)
  or 1, forbidding `0x30000`, by key `0x13` (order 2);
- the team: one at a time, the source's regiment (`FUN_00504c40`) with
  the lowest slot `+0x1e0` not yet taken; the first and last take only
  classes with record flag `0x2000` (defensive), the second only `0x1000`
  (offensive).

The first runs only while controller `+4` has `0x20`, which `FUN_0041b7e0`
sets for a sector record with `+0x2c` `0x2000000`; the second (read
2026-10-16) while it has `0x10`, set for `+0x2c` `0x1000000`, with that
sector bit and the base `+0x30` `0x10001`.

### The regiment cycle (`FUN_004dd8d0`)

| State | Action |
|---|---|
| other | `+0x3c = 5`. |
| 5 | `FUN_004df160` keeps a training site (module 5's `FUN_004d01a0` on `+0x7c` and `+0x50`, `+0x64 = v[5]`; fallback controller `+0x18`): 6. None: `0xb`. |
| 6 | `FUN_004df440` chooses the destination: 7. None: `0xb`. |
| 7 | `+0x3c` = `FUN_004df9a0` (`0xc`, 8 or 0); 0: `+0x38 = 0x3ec`, complete. |
| 8 | `FUN_004dfa80`: a Move or none. End. |
| `0xb` | `FUN_004dfa70` always gives 0: `+0x38 = 0x3ec`, `+0x3c = 0`. |
| `0xc` | `FUN_004e0a30(+0x54)`: Destination `0x214` on the troop manager `+0x50` (`0xa4..0xa5`); with one, `0xd`, complete, raise. None: end. |
| `0xd` | `FUN_004e0b70`: Build `0x212` on `+0x50`, class `+0x5c`, count `+0x60`. End. |

End: `+0x3c = 0`, `+0x38 = 0x3ec`, complete. State 8 is unreachable
(`FUN_004dfa70` gives 0).

**`FUN_004df440`** clears `+0x60`, `+0x6c..+0x74` and `+0x28` bits
`0xf`, then runs the destination queries in an order set by `+0x78`
(1: `e1060`, `e0ef0`, `e1430`, `e12e0`, `e11a0`; 2: `e0ef0`, `e1430`,
`e1430`, `e12e0`, `e11a0`, `e1060`; 3: `e12e0`, `e11a0`, `e1060`,
`e0ef0`, `e1430`; 4: `e11a0`, `e1060`, `e0ef0`, `e1430`, `e12e0`), each
only while `+0x54` holds no system, and moves `+0x78` on (4 back to 1).
Success: `+0x54` is a system with a record. When all four query bits
are set, controller `+4` has `0x800000` and `FUN_004e19c0 > 0`, it
raises side `+0x384` (below 12), `+0x380` (below 6) and `+0x37c` (below
4) by one (`FUN_00418240(8, 7, 6)`).

The queries, each from the troop manager `+0x50` (order 2 by distance
where named; systems by key `0x15`, order 2) and setting `+0x60` from the
system's `v[21]`:
- `FUN_004e1060`: nearest sector `0x800000`; system `+0x28` `0x2000`,
  `+0x30` 1, forbidding `0x4000003`; flags `0x2000`, key `0x2000`, order
  1. None: `+0x28 |= 1`.
- `FUN_004e0ef0`: nearest sector `0x400000`; system `0x20000`, forbidding
  3; when the system has `0x83e00000`, as `e1060`, else flags `0x2000`,
  key 1, order 2. None: `+0x28 |= 8`.
- `FUN_004e1430`: nearest sector `0x40000`; system `0x2000`, forbidding 3;
  flags `0x2000`, key 1, order 2. None: `+0x28 |= 4`.
- `FUN_004e11a0`: sector `0x40000000` by key `0x1e`; system `0x2000`,
  forbidding 3; as `e1060`. None: `+0x28 |= 2`.
- `FUN_004e12e0`: the system that holds the troop manager; `+0x60 =
  +0x64`; flags `0x1000`, key `0x1000`, order 1.

**`FUN_004df9a0`**: `w` = `FUN_004e19c0` (80% of 22% of the capacity,
less controller `+0x250` and `+0x1d8`); `w < 0` gives 8, `w == 0` 0. Else
the class from the training facility's list (`FUN_0041b230(&+0x5c, 0x29,
+0x6c, +0x70, +0x74)`); when `m * +0x60 > w`, `+0x60 = w / m`; capped by
`+0x64`; with `+0x60 > 0` it clears controller `+0x14` (module 5's
fallback site, as module 5 clears `+0x18`, this module's) and gives
`0xc`. Then, when controller `+4` has `0x400000`
and `w < 1`, it lowers `+0x384` (above 9), `+0x380` (above 3) and
`+0x37c` (above 0) by one (`FUN_00418270`).

Controller `+4` bits `0x400000` and `0x800000` are the strategy module's
(`0xd`, around `0x4bf6ab` and `0x4bf6ca`).

### The yard cycle (`FUN_004dda00`)

Module 5's yard cycle (training facilities, mark `0x400000`) with these
differences: the token is `0x20`; the borrow (`FUN_004dffd0`) takes the
sector nearest the target with `0x1000` and its system with `0x800800` by
key 6 (order 1), and adds no site; the budget (`FUN_004e1a20`) is 20% of
22% of the capacity less the sites' `v[35]`; the plan (`FUN_004e06b0`)
gives `0xc`, `0xa` or 0; a choice with no target ends the cycle (no
budget check); the adoption (`FUN_004e15b0`) is not limited to fewer
than two sites.

| State | Action |
|---|---|
| other | 6 |
| 6 | `FUN_004dfcf0` (module 5's `FUN_004d0860`) chooses the target `+0x58`: 5. None: end. |
| 5 | Clear controller `+8` bit `0x20`; with `+0xc == 0x20` and `FUN_004dffd0`: `FUN_004199b0`, 9. Else `0xe`. |
| 9 | `FUN_004e0170` (module 5's `FUN_004d0d30`): a Scrap or none. 7. |
| 7 | `+0x3c` = `FUN_004e06b0`; 0: `+0x38 = 0x3ef`, complete. |
| 10 | `FUN_004e0750` (module 5's `FUN_004d1310`): a Scrap or none. End. |
| `0xc` | `FUN_004e0c90(+0x58)`: Destination; `0xd`. |
| `0xd` | `FUN_004e0dd0`: Build. End. |
| `0xe` | `FUN_004e15b0` (adopt or request `0x20`), `FUN_004e1b00` (claim by `v[5]`). End. |

End: `+0x3c = 0`, `+0x38 = 0x3ef`, complete.

### Open for the port

- The sector fleet planners of module 8 (`FUN_0042f310`, `FUN_00476b70`).
- Controller `+0x250` (from `FUN_0041ba80` over the fleet records),
  `+0x18`, and the strategy's `+4` bits.
- The regiment record's slot `+0x1e0` and its keys `0x1000`, `0x2000`.

## Module 7 (`FUN_004d2ef0`, step `FUN_004d3100`)

Read 2026-10-15, the queries' arguments taken from the assembly and the
shared functions compared instruction by instruction. Module 7 balances
the side's fighter squadrons on planets: it sends a planet's surplus to a
fleet with hangar room or a system short of squadrons, or scraps it; builds
squadrons at its shipyard sites for systems short of them; and builds
shipyards. Its sites carry the mark `0x200000`.

The constructor sets `+0x24 = 0x11` (17) and clears `+0x38`, `+0x3c`,
`+0x60..+0x68`.

| Field | Meaning |
|---|---|
| `+0x38` | the cycle: `0x3f1` surplus, `0x3f2` squadrons, `0x3ec` yards |
| `+0x50` | the source system, or the site, then its manager |
| `+0x54` | where squadrons go: a fleet or a system |
| `+0x58` | the yard cycle's target |
| `+0x5c` | the class to build |
| `+0x60` | how many |
| `+0x64` | the site's shipyards `v[4]`, or the borrowed yard's construction yards |
| `+0x68` | the target's free room `v[0x33]` |
| `+0x6c` | the sites, marked `0x200000` |
| `+0x74` | the claimed sites |

### The step (`FUN_004d3100`)

Not ready: clear `+0x38`, `+0x3c`; complete. `0x3ec`: `FUN_004d3350`;
`0x3f1`: `FUN_004d3170`; `0x3f2`: `FUN_004d3220`; any other value: `+0x38
= 0x3f1`, `+0x3c = 0`. The cycles run in turn: `0x3f1`, `0x3f2`, `0x3ec`.

### The surplus cycle (`FUN_004d3170`)

| State | Action |
|---|---|
| other | 1 |
| 1 | `FUN_004d34c0` finds the source: 2. None: `+0x38 = 0x3f2`, `+0x3c = 0`, not complete. |
| 2 | `FUN_004d3610` chooses the destination: 3. None: 4. |
| 3 | `FUN_004d3a90`: a Move ends the cycle; none: 4. |
| 4 | `FUN_004d3db0`: a Scrap or none. End. |

End: `+0x3c = 0`, `+0x38 = 0x3f2`, complete.

- `FUN_004d34c0`: sectors with `+0x24` `0x2000000` (a squadron surplus)
  by key `0x22`, order 1; their systems with `+0x30` 1, forbidding
  `+0x28` 2 and `+0x30` `0x40000`, by key `0x35`, order 1, into `+0x50`.
  Found when `v[53] > 0`.
- `FUN_004d3610`, into `+0x54`: the fleet records with `0x100009`,
  forbidding 2, by distance from the source's sector (`FUN_0041a600`,
  order 2) merged with the same by key `0x17` (hangar room, `FUN_0041a4c0`,
  order 1); failing that the same with `0x100005`; failing that the sector
  nearest the source with `0x10000000` and its system with `+0x28`
  `0x140000`, `+0x30` 1, forbidding 2, by key `0x26` (order 2); failing
  that module 8's sector planners (`FUN_00419e90`, `FUN_00476f90`). Fleet
  record bit 8 has no writer found; 4 is the constructor's; `0x100000` is
  hangar room left (`v[23] > 0`).
- `FUN_004d3a90`: how many: a system's `-v[38]`, a fleet's hangar room
  (record `+0xac`), at most the source's `v[53]`. The loop takes the
  squadron with the lowest slot `+0x1f4` (`FUN_005031e0`: slot `+0x244`,
  the fighters left, times `FUN_005574f0`) among the source's squadrons
  (`FUN_005039d0` mode 1) on each pass, without leaving out the one taken
  (no `FUN_004f5940` check, unlike module 6), so the team holds one
  squadron. A team gives Move `0x201` to `+0x54`.
- `FUN_004d3db0`: the same team, while the source's `v[38] > 0`, as Scrap
  `0x200`.

### The squadron cycle (`FUN_004d3220`)

| State | Action |
|---|---|
| other | 5 |
| 5 | `FUN_004d3ff0` keeps a site: 2. None: 10. |
| 2 | `FUN_004d4370` chooses the system: 6. None: 10. |
| 6 | `+0x3c` = `FUN_004d46e0` (`0xb`, 7 or 0); 0: `+0x38 = 0x3ec`, complete. |
| 10 | `FUN_004d47b0`: over budget: 7. Else `+0x38 = 0x3ec`, `+0x3c = 0`, not complete. |
| 7 | `FUN_004d4800`: a Move or Scrap. End. |
| `0xb` | `FUN_004d5dd0(+0x54)`: Destination on the shipyard manager (`0xa2..0xa4`); with one, `0xc`, complete, raise. None: end. |
| `0xc` | `FUN_004d5f10`: Build `0x211`, class `+0x5c`, count `+0x60`. End. |

End: `+0x3c = 0`, `+0x38 = 0x3ec`, complete.

- `FUN_004d3ff0` is module 2's `FUN_004e21d0` on `+0x6c` with the mark
  `0x200000`, the idle bit `0x200` and `v[4]` into `+0x64`, falling back
  on controller `+0x20`, then `+0x24`; the manager is the shipyard's
  (`FUN_00509670(0)`).
- `FUN_004d4370`, from the site: the sector nearest it with `0x4000000`
  and its system with `+0x28` `0x40000`, `+0x30` 1, forbidding
  `0x4000003`, by key `0x26` (order 2); failing that sector `0x40000000`,
  then `0x1000000`, with systems forbidding 3. Found when `v[38] < 0`.
  With no system and `FUN_004d66a0 > 0` it raises side `+0x388`, `+0x38c`
  and `+0x390` by one (`FUN_00418240(9, 10, 11)`, no limit) and marks the
  records dirty.
- `FUN_004d46e0`: `w` = `FUN_004d66a0`; `w < 0` gives 7, `w == 0` 0. Else
  `+0x60 = -v[38]` and the class by `FUN_0041b230(&+0x5c, 0x28, 0x200000,
  key, order)`: key 1 (maintenance), order 2 for a system with no
  `0x83e00000`; key `0x400` (`+0x34`, `FUN_00473640`), order 1 otherwise.
  When `m * count > w`, `count = w / m`; capped by `+0x64`; `0xb`.
- `FUN_004d66a0`: 80% of `+0x24` percent of the capacity, less controller
  `+0x1e0` (the sector records' `+0x104`, own systems' `v[32]`); 0 when
  the free maintenance falls short. `FUN_004d47b0`: 90% of it, less
  `+0x1e0`, below 0.
- `FUN_004d4800`: the source (`+0x50`): sectors `0x2000000` by key `0x22`
  and systems `+0x30` 1, forbidding `+0x30` `0x40000`, by key `0x35`
  (order 1); failing that sectors `0x8000000`, forbidding `0x40000000`, by
  key `0x19`, systems `+0x28` `0x80000`, forbidding `0x80000000` and
  `+0x30` `0x40000`, by key `0x17` (order 2); failing that the same
  without the forbidden bits. The weakest squadron as in `FUN_004d3a90`;
  the destination as in `FUN_004d3610` but for the short system; a fleet
  gives Move `0x201`, else Scrap `0x200`. No source gives no order.

### The yard cycle (`FUN_004d3350`)

Module 6's yard cycle (`FUN_004dda00`) for shipyards, renumbered: the
token is 8; the borrow is module 2's (`FUN_004d52e0` = `FUN_004e3810`,
clearing `+0x64` first, adding the target as a site with `0x200000`); the
plan gives `0xb`, 9 or 0.

| State | Action |
|---|---|
| other | 2 |
| 2 | `FUN_004d5000` (`FUN_004dfcf0`: sector `0x20` key `0x11`, systems forbidding `0x200003` key 4) chooses the target `+0x58`: 5. None: end. |
| 5 | Clear controller `+8` bit 8; with `+0xc == 8` and `FUN_004d52e0`: `FUN_004199b0`, 8. Else `0xd`. |
| 8 | `FUN_004d5510`: a Scrap or none (complete and raise with one). 6. |
| 6 | `+0x3c` = `FUN_004d5a50` (`0xb`, 9 or 0); 0: `+0x38 = 0x3f1`, complete. |
| 9 | `FUN_004d5af0`: a Scrap or none. End. |
| `0xb` | `FUN_004d6030(+0x58)`: Destination; `0xc`. |
| `0xc` | `FUN_004d6170`: Build. End. |
| `0xd` | `FUN_004d6290` (adopt or request bit 8; sector `+0xb4`, upkeep `v[34]`), `FUN_004d67e0` (claim). End. |

End: `+0x3c = 0`, `+0x38 = 0x3f1`, complete.

- `FUN_004d5510`: training facilities unless `0x400000`, construction
  yards unless `0x3800000`, Death Star shields, then module 1's refinery
  or mine; never shipyards.
- `FUN_004d5a50`: the shipyard class (`0x4000`); `FUN_004d6700`: 20% of
  `+0x24` percent of the capacity, less the sites' `v[34]`.

### Module 7 ported (2026-10-15)

`crates/rebellion-core/src/ai_module7.rs`. Save v47.
- The squadron Move is `AIAction::MoveSquadrons`; across systems a
  squadron travels on its own (`squadrons::SquadronTransits`, in
  `TroopTransportState`), at its FIGHTSD speed (`FUN_00502f80`).
- A squadron on a planet takes Scrap (`ScrapTarget::PlanetFighter`).
- Side `+0x388..+0x390` are `Controller::squadron_goals`, read by the
  system records.
- The shared yard steps take `YardKind::SHIPYARD`; `scrap_at` spares two
  families per kind.
- The heuristic's squadron loading is removed: the surplus cycle sends a
  planet's squadrons onto fleets.

port: fleet record bit 8 is never set, so the first fleet query finds
none; module 8's planners are not ported; the fallbacks controller `+0x20`
and `+0x24` have no counterpart; every squadron is at full strength, so
the weakest is the smallest class.

## Module `0xb` (`FUN_004c8820`, step `FUN_004c8b30`)

Read 2026-10-15, the queries' arguments taken from the assembly and the
shared functions compared instruction by instruction. Module `0xb` keeps
the side's capital ships: it sends damaged ships to a shipyard site and
the Death Star home, builds capital ships at its shipyard sites, scraps
one when their upkeep is over budget, and builds shipyards. Its sites
carry the mark `0x200000`, as module 7's do.

The constructor sets `+0x24 = 0x1e` (30) and clears `+0x38`, `+0x3c` and
`+0x60..+0x74`.

| Field | Meaning |
|---|---|
| `+0x28` | the roles tried: bits `0x1000000..0x40000000` (module base word) |
| `+0x38` | the cycle: `0x3f8` fleets, `0x3f9` ships, `0x3ec` yards |
| `+0x50` | the site, then its shipyard manager; in the yard cycle the borrowed construction yard's manager |
| `+0x54` | the fleet the fleet cycle works on |
| `+0x58` | the yard cycle's target |
| `+0x5c` | the class to build |
| `+0x60`, `+0x64`, `+0x68` | the role: class flags, class key, its tried bit |
| `+0x6c` | how many |
| `+0x70` | the borrowed yard's construction yards (`v[6]`, less one above 1) |
| `+0x74` | the target's free room `v[0x33]` (`FUN_004cacc0`) |
| `+0x78` | the sites, marked `0x200000` |
| `+0x80` | the claimed sites |

### The step (`FUN_004c8b30`)

Not ready: clear `+0x38`, `+0x3c`; complete. `0x3ec`: `FUN_004c8d20`;
`0x3f8`: `FUN_004c8ba0`; `0x3f9`: `FUN_004c8c20`; any other value: `+0x38
= 0x3f8`, `+0x3c = 0`. The cycles run in turn: `0x3f8`, `0x3f9`, `0x3ec`.

### The fleet cycle (`FUN_004c8ba0`)

| State | Action |
|---|---|
| other | 2 |
| 2 | `FUN_004c8e90`: a Move or none; 3. With one, complete and raise. |
| 3 | `FUN_004c94c0`: a Move, a Create Fleet or none; 4. With one, complete and raise. |
| 4 | `FUN_004c9cb0`: a Move or none. `+0x3c = 0`, `+0x38 = 0x3f9`, complete. |

- `FUN_004c8e90` sends damaged ships to a shipyard. The fleets with record
  bits `0x1005` (own, a damaged ship that can move), forbidding `0x802`
  (en route), by key 0 (ships), order 1 (`FUN_0041a4c0`), are walked best
  first into `+0x54`: first for one at an opponent's system (`+0x30` bit
  4), failing that for one at a system without the mark `0x200000`. Its
  ships whose record has `0x1000` and not `0x800800` form the team; the
  destination is the system nearest the fleet with the mark `0x200000`
  and no blockade (`FUN_00419b80`: sector `+0x24` 8, `+0x2c` `0x20000`;
  `FUN_0041a400`: `+0x28` `0x200000`, forbidding 2; both order 2), else
  the nearest own system without a blockade (sector `+0x2c` 4; system
  `+0x30` 1, forbidding `+0x28` 2). A team and a system give Move `0x201`.
- The ship record (`FUN_00484630`) sets `0x1000` for a damaged ship
  (object `+0x50` bit `0x200`, `GameObj_SetDamaged`) whose slot `+0x34(1)`
  gives a speed, and `0x800000` for one that has none. A capital ship's
  slot `+0x34` is `FUN_00500820` (vtables `0x65d650`, `0x65d930`,
  `0x65dc10`): its hyperdrive less its damage, else its damaged rating,
  else the default speed `DAT_006b9050` while byte `+0x41` is clear (the
  port's `movement::capital_ship_speed`). `FUN_00501c00` sets Damaged
  while the hull damage (slot `+0x274`, `+0x60`) or a system damage nibble
  (`FUN_005006a0`, `+0x64`) is not 0. A ship with `0x1000` keeps no
  bombardment (`+0x48`, class `+0x38`), and its fleet takes `0x1000`
  instead of counting it among the armed ships (`FUN_00433780`).
- `FUN_004c94c0` walks the fleets with `5` (own), forbidding `0x3802`
  (en route, damaged), by key 0, order 2, until one gives an order. For a
  fleet with no inactive ship (`+0x38` `0x400` clear), at a system with a
  record:
  - with the Death Star (`0x10`), while Coruscant (`0x90000109`) is the
    side's and the fleet is elsewhere: Move the fleet there;
  - else, when its system is not an own base (`+0x30` 1 and `0x40000`):
    the base nearest it in its sector (`FUN_0041a400`, `+0x30` `0x40001`,
    forbidding `+0x28` 2), else, in a sector with a headquarters (`+0x24`
    `0x40000000`), the headquarters (`+0x28` `0x80000000`, `+0x30` 1);
    else the nearest base in another sector (`FUN_0041b2b0`: the sectors
    by distance, skipping the fleet's own), else the nearest own system in
    another sector. Move the fleet there.
  A fleet with an inactive ship and a standing one (`0x4000`) gives Create
  Fleet (`0x270`) to its standing own ships (`FUN_0041ac80`: ship `0x4000`,
  forbidding `0x803800`).
- The bases (`+0x30` `0x40000`, kept across refreshes) are set by the
  fleet plan objects' slots `FUN_004b24b0` (`0x60000`), `FUN_004b5b20` and
  `FUN_004b8070` (`0x50000`), in vtables `0x65c100`, `0x65c1b0` and
  `0x65c210`.
- `FUN_004c9cb0` (read in full 2026-10-16, ported in stage 5i) runs while
  controller `+4` has `0x30`. Over the planned sectors (`FUN_00419e90`,
  sector `+0x2c` `0x8000000`, order 2) in pick order it takes the first
  whose planner (`+0x38`, `FUN_005f5500`) asks for more than 0
  (`FUN_00476b70`) and whose base (`+0x40`) is not blockaded (`+0x28` bit
  2). Failing that, it clears the base (`FUN_004ece80`) and takes the
  first pick's (kept at `0x30(%esp)` from `0x4c9dad`) base, blockaded or
  not, while its planner asks. With a base,
  it walks the side's fleets (`FUN_0041a4c0(5, 2, 0xc)`, order 1) and
  their own ships (`FUN_0041ac80`: `0x24000`, forbidding `0x800`, key 9);
  the first fleet whose ships carry regiments (`FUN_00504c40`,
  `FUN_00513120`) gives them all, and Move `0x201` (`FUN_004f5cd0`, slot
  `+0x24`, `+0x2c`) sends them to the base. The fleets pass through
  `+0x54`, which is left at the next pick. With no planner it gives
  nothing.

### The ship cycle (`FUN_004c8c20`)

| State | Action |
|---|---|
| other | 8 |
| 8 | `FUN_004ca300` keeps a site: 5. None: `0xd`. |
| 5 | `FUN_004ca5e0` chooses the role: 9. |
| 9 | `+0x3c` = `FUN_004ca910` (`0xf`, 10 or 0); 0: `+0x38 = 0x3ec`, complete. |
| `0xd` | `FUN_004caad0`: over budget: 10. Else `+0x3c = 0`, `+0x38 = 0x3ec`, not complete. |
| 10 | `FUN_004cab20`: a Scrap or none. End. |
| `0xf` | `FUN_004cba90`: Build `0x211`, class `+0x5c`, count `+0x6c`, on the manager `+0x50`. End. |

End: `+0x3c = 0`, `+0x38 = 0x3ec`, complete. No Destination precedes the
Build.

- `FUN_004ca300` is module 5's `FUN_004d01a0` for shipyards: the first
  site still the side's and marked `0x200000` with shipyards (`v[4] > 0`),
  idle (`+0x28` `0x200`) and calm (`+0x28 & 3` clear), its manager area 0;
  a site that lost its mark leaves the list; falling back on controller
  `+0x1c`.
- `FUN_004ca5e0` counts the requests of module 8's sector planners
  (controller `+0xd8`, request `+0x64` bits 4, 1, `0x80`, `0x10`, 8 and,
  with controller `+4` bit `0x1000000`, `0x800`) whose role was not
  tried, and takes the role with the most. With none:
  - troop carriers when the fleets' troop room (controller `+0x260`) is
    below the most regiments a system needs to be taken (`+0x20c`, the
    sector records' greatest `+0x134`, systems' `v[52]`);
  - the Death Star for the Empire (`+0x30 == 2`) with two sites or more,
    no Death Star in its fleets (controller `+4` bit 4) and the role not
    tried;
  - armed ships when its fleets have none (`+0x268 < 1`);
  - ships with lasers when none (`+0x26c < 1`);
  - carriers when the fleets' hangar room `+0x27c` is at most controller
    `+0x16c` (the class tree's best hangar room, `FUN_0042e210`; found
    2026-11-21).

  | Role | Class flags `+0x60` | Key `+0x64` | Tried `+0x68` |
  |---|---|---|---|
  | troop carrier | `0x100004` | `0x100`: troop capacity | `0x4000000` |
  | armed | `0x100001` | `0x80000`: attack per maintenance | `0x1000000` |
  | lasers | `0x100002` | `0x400`: the laser figure | `0x2000000` |
  | bombardment | `0x100800` | `0x800`: bombardment | `0x10000000` |
  | carrier | `0x100102` | `0x80`: fighter capacity | `0x8000000` |
  | interdictor | `0x100400` | `0x10000`: shield recharge | `0x40000000` |
  | Death Star | `0x80` | `0x200`: attack | `0x20000000` |

  The keys are the ship class record's slot `+4` (`FUN_00473930`, vtable
  `0x65a398`).
- `FUN_004ca910` clears the tried bits, then with `w` = `FUN_004cc220`:
  `w < 0` gives 10, `w == 0` 0. Else the side's shipyard classes with the
  role's flags (`FUN_0041b270(0x28, +0x60, +0x64, 1)`, `FUN_0042e720`) are
  taken best first until one's maintenance is at most `w`: count 1,
  `0xf`. With none, the role's bit is tried (`+0x28 |= +0x68`), 0. With no
  role (flags 0) every shipyard class qualifies, fighters too, at key 0.
- `FUN_004cc220`: 90% of `+0x24` percent of the capacity, less the
  capital ships' upkeep (controller `+0x24c`); 0 when the side's free
  maintenance falls short. `FUN_004caad0`: the same, below 0.
- `FUN_004cab20`: the side's fleet not en route and with no inactive ship
  (`5`, forbidding `0x402`) with the least upkeep (key `0xe`, order 2),
  its own ship (`0x24000`, forbidding `0x2800`) with the least
  maintenance (key `0xb`, order 2): Scrap `0x200`.
- The controller sums (`FUN_0041ba80`, the side's own fleet records):
  `+0x24c` `+0x88` (upkeep), `+0x260` `+0xbc` (the troop carriers' room),
  `+0x268` `+0x98` (armed ships), `+0x26c` `+0x9c` (ships with lasers),
  `+0x27c` `+0x78` (hangar room); a Death Star fleet (`0x10`) sets `+4`
  bit 4.

### The yard cycle (`FUN_004c8d20`)

Module 7's yard cycle (`FUN_004d3350`) renumbered, with the token 2 and
module 2's borrow (`FUN_004cafa0` = `FUN_004e3810`, on `+0x58`, marking
`0x200000`). Every state function matches module 7's but for the fields:
`FUN_004cacc0` = `FUN_004d5000`, `FUN_004cb1d0` = `FUN_004d5510`,
`FUN_004cb710` = `FUN_004d5a50` (giving `0xe`, `0xc` or 0),
`FUN_004cb7b0` = `FUN_004d5af0`, `FUN_004cbbb0` = `FUN_004d6030`,
`FUN_004cbcf0` = `FUN_004d6170`, `FUN_004cbe10` = `FUN_004d6290` (token
2), `FUN_004cc360` = `FUN_004d67e0`.

| State | Action |
|---|---|
| other | 7 |
| 7 | `FUN_004cacc0` chooses the target `+0x58`: 8. None: end. |
| 8 | Clear controller `+8` bit 2; with `+0xc == 2` and `FUN_004cafa0`: `FUN_004199b0`, `0xb`. Else `0x10`. |
| `0xb` | `FUN_004cb1d0`: a Scrap or none (complete and raise with one). 9. |
| 9 | `+0x3c` = `FUN_004cb710` (`0xe`, `0xc` or 0); 0: `+0x38 = 0x3f8`, complete. |
| `0xc` | `FUN_004cb7b0`: a Scrap or none. End. |
| `0xe` | `FUN_004cbbb0(+0x58)`: Destination; with one, `0xf`, complete, raise. None: end. |
| `0xf` | `FUN_004cbcf0`: Build. End. |
| `0x10` | `FUN_004cbe10` (adopt or request bit 2), `FUN_004cc360` (claim). End. |

End: `+0x3c = 0`, `+0x38 = 0x3f8`, complete.

- `FUN_004cc280`: 10% of `+0x24` percent of the capacity, less the sites'
  `v[36]` (`+0xd8`; module 7's `FUN_004d6700` reads `v[34]`). It is module
  3's `FUN_004da530` on another list.

### Module `0xb` ported (2026-10-15)

`crates/rebellion-core/src/ai_module_b.rs`. Save v48.
- Ship records take Damaged (`ai_records::ship_damaged`: hull below the
  class's) as `0x1000`, or `0x800000` without a speed
  (`movement::capital_ship_speed`).
- `AIAction::MoveShips` is the Move of ships or a fleet, carried out by
  `fleet_join::move_ships_to_system`; its validation is the whole fleet's
  dispatch check. 2026-12-10: a move to the fleet's own system is accepted
  (`FUN_00578d00` accepts a move within one system, and the effect puts
  the ships in the spare there). The port refused it until then: the
  go-home (`FUN_004c94c0`) of a fleet at a headquarters that no plan made
  a base sends it to that headquarters, the refusal (`FUN_004dd810`)
  restarted module `0xb` at its fleet cycle, and the module gave the same
  order again without reaching its ship and yard cycles, holding the yard
  token (seed 1, Alliance AI: from day 122 to 600, 1263 refusals).
- `ScrapTarget::Ship` scraps a capital ship (`FUN_005575f0`): half its
  refined cost back; a fleet left with nothing disbands, and the regiments
  beyond the room left are lost.
- `Tallies` gains `ship_upkeep` (`+0x24c`), `troop_room` (`+0x260`),
  `armed` (`+0x268`), `lasers` (`+0x26c`), `hangars` (`+0x27c`),
  `death_star` (`+4` bit 4) and `troops_wanted` (`+0x20c`).
- Module 2's borrow is the shared `ai_module2::borrow_yard`, and module
  3's budget `ai_module3::tenth_less_yards`.
- The production heuristic builds no ships or fighters any more.

port:
- `FUN_004c94c0`'s move to a base is ported since 2026-11-27
  (`ai_module_b::home_base`): every plan kind's object now marks its base
  (kinds 3 to 6, `ai_plan.rs`). No ship is inactive, so its Create Fleet
  (`0x270`) never comes up.
- `FUN_004c9cb0` is ported (stage 5i, `ModuleB::carry_to_base`). A
  fleet's regiments are its cargo, not a ship's, so a fleet gives all its
  cargo when any of its ships is free and its own.
- `FUN_004ca5e0`'s role requests read module 8's planners (`+0x64`) since
  2026-11-27; before, the port skipped them (written before module 8),
  so with every need met module `0xb` took no role and drew among all its
  shipyards' classes, cheap squadrons often. The bombarders
  (`0x100800`, key `0x800`, `values[2]`) and interdictors (`0x100400`,
  key `0x10000`, `values[3]`; class record slot `+4`, `FUN_00473930`)
  come up with them.
- A fleet of squadrons alone (the port's seeding) is passed over by the
  fleet queries.
- hyp: controller `+0x16c` has no writer found and reads as 0.
  Refuted 2026-11-21: `FUN_0042e210` writes it (`ai-sector-plans.md`,
  "The class tree's floors").

### The scheduler, read again (`FUN_00485b40`)

Phase 3 steps the current module (`+0x80`). A returned order is
validated (slot `+0x1c`); a refused one goes to the module's slot `+0x18`;
an accepted one is submitted and counted unless it is a Rename (`0x203`).
A module that did not set `+0x20` stays current and steps again at the
next call; a complete one is no longer ready and the call returns 1 (the
tick ends) only if this step gave an order. So a module may take several
steps, and give an order, within one tick.

`FUN_004357b0` takes the entry with the highest place sum and removes it
from the first list, dropping the entries missing from another list;
calling it again gives the next best.

### Ported (2026-10-15)

`crates/rebellion-core/src/ai_module1.rs`, save v41:
- `Module1` holds `+0x38..+0x60`, with `step` (`FUN_004dabe0`) and every
  cycle state; `Controller` holds the yard token (`+8`, `+0xc`, `+0x10`;
  `FUN_004199b0`) and `+4`'s `0x40`; `Tallies` reads the mines and
  refineries from the sector records and the maintenance capacity and
  requirement from `side_resources::maintenance_totals`.
- The orders are `AIAction::Scrap { team }`, `SetDestination` and
  `Build { count }`. `ai::accepts` validates them (slot `+0x1c`); a
  refusal runs `Module1::refused` (`FUN_004dd810`).
- The scheduler steps a module until it completes (`FUN_00485b40`).
- The record `+0x30` bits a refresh keeps (`KEPT_KIND`) live in
  `AIState::record_kinds`; module 1's claim `0x10000000` is one.

port:
- A construction manager stands while the side has a construction yard
  in the system (hyp, `has_construction_yard`).
- Only module 1 of the eight modules that share the yard token is ported,
  so a pass hands on the yards that an unported module holds.
- The ranked lists' coin draws from the planner's generator.

On the seed-42 campaign (dual AI, 600 days) each side orders
construction yards on day 1 (Destination, then Build). From then on its
sites' yards stay busy with the heuristics' queues or blockaded, so no
site is idle and the cycle waits. The original waits under the same
conditions.

### Module 2 ported (2026-10-15)

`crates/rebellion-core/src/ai_module2.rs`, save v42. `Module2` holds
`+0x38..+0x68`, with `step` (`FUN_004e2120`) and both cycles. The steps it
shares with module 1 are free functions in `ai_module1.rs` that take the
module's fields (`scrap_at`, `wanted`, `yard_class`, `scrap_spare_yard`,
`nearest`, `destination`, `build`, `adopt_or_request`, `claim`).

port:
- The site lists `+0x58`/`+0x60` are sorted trees (`FUN_005f4f10` inserts
  by the list's comparator, slot `+8`, and `+0x10` threads them in order);
  both ports keep them in insertion order. The comparator is not read.
- The pass hands the yard token on unless module 1 or 2 holds it.
- The production heuristic's manufacturing facilities, which stood in for
  module 2, now stand in for module `0xa` (shipyard placement).

On the seed-42 campaign (dual AI, 600 days) the Empire's module 2 scraps
one manufacturing facility on day 2, then orders a mine at Xyquine from
Coruscant's yard (Destination, then Build). From day 215 it orders a mine
or a refinery every 12 days from Yaga Minor's yard, at Yaga Minor,
Coruscant, Xyquine and Sullust in turn. The Alliance's module 2 orders
nothing in this campaign.

### Module 3 ported (2026-10-15)

`crates/rebellion-core/src/ai_module3.rs`, save v43. `Module3` holds
`+0x38..+0x74` with the step (`FUN_004d6d30`) and the three cycles. The
steps shared with modules 1 and 2 are the free functions of
`ai_module1.rs` and `ai_module2.rs` (`keep_site`, `scrap_in_the_way`
joined them); `best_class` generalizes `FUN_0041b230` to any class
flags and key, and `adopt_or_request` takes the module's budget.
Controller `+0x374` is `Controller::shield_goal`, which the system
records read (`SystemInputs::shield_goal`); `Tallies::defenses` is
`+0x1dc`.

port:
- The heuristic's defenses, which stood in for module 3, are gone: no
  other module builds defenses.
- The pass hands the yard token on unless module 1, 2 or 3 holds it.

On the seed-42 campaign (dual AI, 600 days) module 3 scraps a surplus
defense four times for the Empire (days 1 to 4) and once for the Alliance
(day 1), and once scraps a facility at its yard target (`FUN_004d8fe0`).
Its defense cycle never starts: it needs one of its own sites with an
idle construction yard (`FUN_004d7ac0`). It borrows module 1's yard at
times, but its yard budget (`FUN_004da530`, 10% of 9% of a capacity of
650 to 1000, so 5 to 9) stays below a construction yard's maintenance
(10), so it never builds or adopts one. The AI therefore builds no
defenses in that campaign.

### Module 5 ported (2026-10-15)

`crates/rebellion-core/src/ai_module5.rs`, save v44. `Module5` holds
`+0x38..+0x80` with the step (`FUN_004cfed0`) and both cycles. The steps
it shares with modules 1 to 3 take a `YardKind` (`CONSTRUCTION`,
`TRAINING`): the yards' family, record count and upkeep, class flag,
idle bit, the yard family a target scrap spares by mark, and the adoption
query's bits and keys. `best_class` takes the manager's area and a
`ClassKey` (a record value or the maintenance). The troop cycle's tallies
are `Tallies::special_upkeep` (`+0x2c4`), `special_goal` (`+0x2fc`) and
`special_ready` (`+0x2ec..+0x2f8`, always 0, as above). A Build's
validator needs the side's yard of its class's area.

port:
- The heuristic's regiments, which stood in for module 5, now stand in
  for module 6 (garrison balance): module 5 trains only special forces.
- Controller `+0x14` (the fallback site) and `+0x18` (cleared before a
  Build) have no port counterpart.
- No Retire is given, as in the original (record flag `0x2000`).

On the seed-42 campaign (dual AI, 600 days) the Alliance trains special
forces at Vagran from day 75 (44 Build orders, the four basic kinds in
turn) and the Empire at Yaga Minor from day 391 (21). With more agents
the Alliance's missions rise from 17 (module 3's run) to 192.

### Module 6 ported (2026-10-15)

`crates/rebellion-core/src/ai_module6.rs`, save v45. `Module6` holds
`+0x38..+0x84` with the step (`FUN_004dd7a0`) and the three cycles. The
regiment Move is `AIAction::MoveRegiments`; its validation runs
`TroopTransportState::check_move_regiment` for each member, and the
integrator and the interactive loop carry it out with `move_regiment`.
`Tallies` gains `regiment_upkeep` (`+0x1d8`), `cargo_upkeep` (`+0x250`)
and `sector_short` (controller `+4` bit `0x20`). A Destination's validator
needs the side's yard of its area.

port:
- The first two moves (`FUN_004ddb70`, `FUN_004de130`) take their count
  from module 8's sector planners. Ported 2026-10-16 (stage 5h) with kind
  4's request; kinds 5 and 6 still ask for nothing. The same stage made
  the source sector the farthest (order 1), as the original pushes, in
  `FUN_004de6f0` and `FUN_004deba0` too; the port had the nearest.
- The raise and lowering of the side's garrison goals need the strategy
  module's controller `+4` bits `0x800000` and `0x400000`. Ported
  2026-10-15 with the posture (`ai-sector-plans.md`, save v49): the goals
  live on the controller (`+0x37c..+0x384`) and the records read them.
- Controller `+0x14` and `+0x18` have no counterpart.
- The heuristic's regiments are gone: module 6 trains them.

On the seed-42 campaign (dual AI, 600 days) the Empire moves regiments
five times (day 1 to Yaga Minor, day 4 five to Drall) and trains 5
regiments from day 487; the Alliance moves regiments five times (Hoth,
then Ghorman) and trains 10 from day 3, each sent on with a Destination.
Module 5 trains no special forces in this campaign: a temporary trace
shows it keeping one or two sites, none with an idle training facility
(`FUN_004d01a0`), while module 6, which runs first, trains regiments at
the training facilities of the sites both mark `0x400000`.

### The stand-in for module `0xa` ordered the headquarters (2026-11-20)

Module `0xa` (shipyard placement, `FUN_004cc9c0`) is not ported; the
production heuristic's manufacturing facilities stand in for it. Its class
was the first facility of the side in the world, which for the Alliance is
often the headquarters (ALLFACSD `0x20000001`, no refined cost). The
original lists only classes with a refined cost (`FUN_0052e580`), and
module `0xa`'s Build (`FUN_004ce350`) passes the same validation (slot
`+0x1c`) as module 1's, so it can never queue the headquarters. The port
queued it, and the item never completed: the construction yard of the
headquarters' system stayed busy for good.

Every seed from 1 to 10 (dual AI) queued it for the Alliance (3 to 32
times in 5000 days). Where module 1's only site was that system (seed 4,
Woostri), the site kept no idle yard (`FUN_004daca0`), and module 1, which
holds the yard token from setup (`+0xc = 0x80`), never reached state 1
(`FUN_004199b0`) nor state 10 (skipped while it holds the token). The
token never moved, so the Alliance's other yard cycles (modules 2, 3, 5,
6, 7, `0xb`) never ran: no shipyard or construction yard was built.
Module `0xb`'s only site, Commenor, held two training facilities and no
shipyard, so its ship cycle kept no site (`FUN_004ca300` needs `v[4] > 0`)
and passed to the yard cycle, which waits for the token: no capital ship
was ordered. The Alliance kept its 2 starting capital
ships and 3 fleets until the Empire took its headquarters on day 1391 and
won on day 1516. A permanently busy yard would stall the token in the
original as well; the deviation is the unlisted order.

`ai::accepts` now validates `EnqueueProduction` as a Build: a yard of the
class's area and a listed class. Seeds 1-10 (dual AI, 5000 days) before:
two victories (1: Death Star, day 3669; 4: headquarters, day 1516) and
two seeds where the Alliance never grew (4: max 3 fleets, day 1; 9: max 4,
day 1). After: no victory in 5000 days, and each side's fleets peak at 12
to 36. The seed-42 golden and the sweep gate are unchanged.

### Module `0xa`, a first read, and its stand-in removed (2026-11-20)

Read from the decompile (`FUN_004cc6b0`, `FUN_004cc9c0`, `FUN_004cca20`,
`FUN_004ccb50`, `FUN_004cccc0`, `FUN_004cd040`, `FUN_004cd230`,
`FUN_004ce350`, `FUN_004ce490`); not checked in assembly, not ported.

- The constructor sets `+0x24 = 8`. The step runs the ship cycle
  (`+0x38 = 0x3f2`, `FUN_004cca20`) and the yard cycle (`0x3ec`,
  `FUN_004ccb50`) in turn, as module `0xb`'s.
- Ship cycle: state 3 keeps a site (`FUN_004cccc0`, module `0xb`'s
  `FUN_004ca300` with a fallback on controller `+0x1c` and `+0x24`: an own
  system marked `0x200000` with shipyards `v[4]` (`+0x58`) above 0, idle `0x200` and
  calm). State 2 (`FUN_004cd040`) takes a count `+0x68` from a request
  list (`+0x44`, entries' `+0x9c`), else from a fleet query
  (`FUN_0041a4c0(0x100005, 0xc02, 0x17)`). State 4 (`FUN_004cd230`), with
  the budget `FUN_004cec20` above 0, chooses a shipyard-built class with
  flag `0x200000` (`FUN_0041b230(&+0x64, 0x28, 0x200000, key, 1)`, key
  `0x8000` or `0x400` by `FUN_0041cd80(10) > 5`) and caps the count by the
  budget and the site; below 0 it goes to state 5. States 9 and 10 give
  Destination `0x214` and Build `0x211` (class `+0x64`, count `+0x68`) on
  the site's shipyard manager (`0xa2..0xa3`, `FUN_004ce350`,
  `FUN_004ce490`).
- Yard cycle: state 3 clears controller `+8` bit `0x10` and goes on only
  while controller `+0xc == 0x10` (`FUN_004199b0`), as modules 7 and
  `0xb`'s with their tokens.

So module `0xa` never queues a construction yard at a system that has
one, which is what the port's stand-in, the production heuristic's
manufacturing facilities, did up to three at a time, with no budget and
no yard token. The Empire's stand-in ordered the construction yard class
`0x2a000003` (661 orders in seed 8's 5000 days, 20 systems holding 259
manufacturing facilities with upkeep 2675 of capacity 3100: the Empire
was over its limit from day 2500 on, its capital ships at 16 or fewer
from day 1500);
the Alliance's ordered the headquarters until the validation above
refused it. The stand-in is removed: module `0xa` orders nothing in the
port, like modules 9 and `0xe`. With it gone, `GameConfig` (the
`--config` tuning) has no reader left in the simulation; the
`run_simulation_tick` parameter stays for its callers.

Seeds 1-10 (dual AI, 5000 days) with the stand-in removed: each side's
fleets peak at 17 to 61; the Empire wins seeds 2 (day 3949) and 3 (day
3373) by taking the Alliance headquarters; no side stays at its starting
fleets. The sweep gate and the seed-42 golden pass unchanged;
`a_sweep_run_counts_what_its_days_report` now runs 330 days, as seed 1's
first ground battle moved from inside 210 days to day 323.

Open: on seed 8 the Empire holds 49 systems and 61 fleets (102 capital
ships) from about day 4000, the Alliance 3 systems (Urdur, Vjun, Linuri)
with its headquarters, and the Empire does not take it by day 5000: after
day 4000 it fights no battle and bombards Urdur three times. Whether its
strategy and sector planners (`ai-sector-plans.md`) should send an
assault there is not traced.

## Module `0xa` (`FUN_004cc6b0`, step `FUN_004cc9c0`), read in full and ported (2026-11-21)

Read from the decompile and checked in the assembly where it was unclear
(`0x4cd253`, `0x4cd740`, `0x4cd040..0x4cd1d4`, `0x4cccf3`, `0x4cec9e`).
The first read above has one error: the class module `0xa` builds in its
first cycle is a **squadron** (`FUN_0041b230(.., 0x28, 0x200000, ..)`:
class flag `0x200000` is a fighter class, `FUN_004736c0`, as in module
7's `FUN_004d46e0`), not a ship. Module `0xa` keeps the squadrons of the
side's fleets: it builds squadrons at its shipyard sites for a sector
planner's base short of hangar squadrons or for a fleet with hangar room,
scraps a fleet's weakest squadron when their upkeep is over budget, and
builds shipyards under the yard token `0x10`. Its vtable `0x65c6f8` has
slot `+0x18` = `FUN_004dd810` (the shared refusal: `+0x38`, `+0x3c` = 0).

| Field | Meaning |
|---|---|
| `+0x24` | 8: the percent of the maintenance capacity it budgets |
| `+0x38` | the cycle: `0x3f2` squadrons, `0x3ec` yards |
| `+0x40`, `+0x44` | the sector planner whose base is served, and the next one (ids in controller `+0xd8`) |
| `+0x58` | the site, then its shipyard manager; in the yard cycle the borrowed construction yard's manager |
| `+0x5c` | where the squadrons go: a system or a fleet; in `FUN_004cd310` a fleet, then its ship |
| `+0x60` | the yard cycle's target |
| `+0x64` | the class: a squadron class, or the shipyard class |
| `+0x68` | how many |
| `+0x6c` | the borrowed yard's construction yards (`v[6]`, less one above 1) |
| `+0x70` | the target's free room `v[0x33]` |
| `+0x74` | the sites, marked `0x200000` |
| `+0x7c` | the claimed sites |

The step: `0x3ec` runs `FUN_004ccb50`, `0x3f2` `FUN_004cca20`, any other
value sets `0x3f2`, state 0.

### The squadron cycle (`FUN_004cca20`)

| State | Action |
|---|---|
| other | 3 |
| 3 | `FUN_004cccc0` keeps a site: 2. None: 8. |
| 2 | `FUN_004cd040` chooses where and how many: 4. None: 8. |
| 4 | `+0x3c` = `FUN_004cd230` (9, 5 or 0); 0: `+0x38 = 0x3ec`, complete. |
| 8 | `FUN_004cd2f0` (the budget below 0): 5. Else `+0x3c = 0`, `+0x38 = 0x3ec`, not complete. |
| 5 | `FUN_004cd310`: a Scrap or none. End. |
| 9 | `FUN_004ce350(+0x5c)`: Destination `0x214` on the shipyard manager (`0xa2..0xa3`); with one, 10, complete, raise. None: end. |
| 10 | `FUN_004ce490`: Build `0x211`, class `+0x64`, count `+0x68`. End. |

End: `+0x3c = 0`, `+0x38 = 0x3ec`, complete.

- `FUN_004cccc0` is module `0xb`'s `FUN_004ca300` on `+0x74` (the first
  site still the side's, marked `0x200000`, with shipyards `v[4] > 0`,
  idle `0x200`, calm), falling back on controller `+0x1c`, then `+0x24`;
  the manager is the shipyard's (`FUN_00509670(0)`).
- `FUN_004cd040`: `+0x68 = 0`. The walk of module 8's sector planners
  (controller `+0xd8`) starts at the one `+0x44` names
  (`FUN_005f5500`), else at the head, and does not wrap. For each,
  `FUN_00476f90` sets planner `+0x9c` to the hangar room left in the
  fleets it holds (`FUN_0041acd0(id, 1, 0, 0x17)`, fleet record `+0xac`,
  `values[23]`) less the squadrons on its base's planet (`v[23]`,
  `+0xa4`), and gives the base (`+0x40`) when that is above 0 and the
  base has a record without a blockade (`+0x28` bit 2). The first such
  base goes to `+0x5c`, `+0x9c` to `+0x68`; `+0x40` takes the planner's
  id and `+0x44` the next one's (0 at the end). With none both clear, and
  the side's fleets with `0x100005` (own, free, hangar room left),
  forbidding `0xc02`, by key `0x17`, order 2 (`FUN_0041a4c0`), are
  picked: a fleet with a record gives `+0x68 = 1`.
- `FUN_004cd230`: `w` = `FUN_004cec20`; `w < 0` gives 5, `w == 0` 0.
  Else the key is `0x8000` (the squadron class record's `+0x48`,
  `values[6]`: torpedoes × squadron) on a draw `FUN_0041cd80(10) >= 6`
  (`0x4cd253`: `cmp eax,6; setge`), else `0x400` (`+0x34`, `values[1]`);
  the class is `FUN_0041b230(&+0x64, 0x28, 0x200000, key, 1)`. When the
  class and its maintenance `m` are set and `m * count > w`,
  `count = w / m`. A count above 0 is capped by the site manager's
  shipyards (`FUN_004f2f60`, `FUN_00528040(0)`: those not suspended,
  `+0x60` bit 0); controller `+0x20` clears (`FUN_004ece80`), and 9. A
  count of 0 or less gives 0. With no class the count stands and 9
  follows: the Build carries no class and is refused.
- `FUN_004cec20`: 80% of `+0x24` percent of the capacity, less controller
  `+0x254` (`FUN_0041ba80`: the own fleet records' `values[16]`, the
  squadrons' maintenance aboard); 0 when the free maintenance falls short.
- `FUN_004cd310`: the side's fleets `FUN_0041a4c0(5, 2, 9, 1)` (own,
  free, not en route, by squadrons, the most); its ships
  `FUN_0041ac80(0x24000, 0x800, 6, 1)` (own, free, not travelling, by
  squadrons aboard); of that ship's squadrons (`FUN_005039d0(ship, 1)`)
  the one with the lowest slot `+0x1f4` (`FUN_005031e0`): Scrap `0x200`.

### The yard cycle (`FUN_004ccb50`)

Module 7's (`FUN_004d3350`) with the token `0x10`, renumbered; every
state function matches module 7's or module `0xb`'s but for the fields,
and `FUN_004cd580` ranks its second system list on key 1 (`0x4cd740`)
where module 7's `FUN_004d5000` and module `0xb`'s `FUN_004cacc0` rank
on `0x33`.

| State | Action |
|---|---|
| other | 2 |
| 2 | `FUN_004cd580` chooses the target `+0x60`: 3. None: end. |
| 3 | Clear controller `+8` bit `0x10`; with `+0xc == 0x10` and `FUN_004cd860` (`FUN_004e3810`): `FUN_004199b0`, 6. Else `0xb`. |
| 6 | `FUN_004cda90` (`FUN_004d5510`): a Scrap or none (complete and raise with one). 4. |
| 4 | `+0x3c` = `FUN_004cdfd0` (9, 7 or 0); 0: `+0x38 = 0x3f2`, complete. |
| 7 | `FUN_004ce070` (`FUN_004d5af0`): a Scrap or none. End. |
| 9 | `FUN_004ce5b0(+0x60)`: Destination on the construction manager (`0xa0..0xa1`); with one, 10, complete, raise. None: end. |
| 10 | `FUN_004ce6f0`: Build `0x210` of `+0x64`, count `+0x68`. End. |
| `0xb` | `FUN_004ce810` (module `0xb`'s `FUN_004cbe10`: adopt or request bit `0x10`, budget `FUN_004cec80`), `FUN_004ced60` (claim, `+0x7c`). End. |

End: `+0x3c = 0`, `+0x38 = 0x3f2`, complete. `FUN_004cec80` is module
7's `FUN_004d6700`: 20% of `+0x24` percent, less the sites' `v[34]`.

### Ported (2026-11-21)

`crates/rebellion-core/src/ai_module_a.rs`, save v136
(`SaveState::ai_module_a`, the last field; the AI's own encoding skips
it). The scheduler steps it with modules 1 to 7 and `0xb`
(`ai::step_module`), its refusal is `ModuleA::refused`, and the pass no
longer hands on the token `0x10` at its start.

- `Inputs::random` is `FUN_0041cd80(n)` from the planner's draws;
  `Tallies::wing_upkeep` is controller `+0x254`.
- `ai_module3::choose_target_keyed` takes the second key;
  `ai_module7::fifth_less_yards` is the 20% yard budget.

port:
- The original's Destination takes a fleet from a shipyard manager
  (`FUN_00537180` refuses a non-system only from the construction
  managers `0xa0..0xa1`). Since 2026-11-26 the port gives it as
  `AIAction::SetFleetDestination` (`ManufacturingState::set_fleet_destination`),
  so the squadrons go aboard. Before, the port named the fleet's system
  and the squadrons landed on that planet, where module 7's relief
  (`FUN_004d4800`) scrapped them whenever the squadrons were over budget.
- A fleet's squadrons ride on its first ship's record (`ai_records`), so
  `FUN_004cd310`'s ship is that one; the squadron is the fleet's weakest
  (the smallest class, losses not counted).
- The site fallbacks, controller `+0x1c`, `+0x20` and `+0x24`, have no
  counterpart (as for modules 7 and `0xb`).

Seeds 1-10 (dual AI, 5000 days), before (module `0xa` ordering nothing)
and after:

| Seed | Before: end | Systems A/E | Max fleets A/E | After: end | Systems A/E | Max fleets A/E |
|---|---|---|---|---|---|---|
| 1 | day 5000 | 38/22 | 31/26 | day 5000 | 32/28 | 27/34 |
| 2 | Empire, day 3949 | 24/33 | 20/31 | day 5000 | 17/29 | 17/22 |
| 3 | Empire, day 3373 | 6/37 | 17/32 | day 5000 | 25/26 | 32/18 |
| 4 | day 5000 | 37/31 | 33/32 | day 5000 | 17/39 | 22/30 |
| 5 | day 5000 | 43/14 | 32/20 | day 5000 | 33/24 | 20/15 |
| 6 | day 5000 | 38/38 | 32/21 | day 5000 | 48/16 | 37/22 |
| 7 | day 5000 | 17/56 | 32/28 | Empire (Death Star), day 2350 | 8/45 | 12/25 |
| 8 | day 5000 | 3/49 | 22/61 | day 5000 | 26/26 | 21/30 |
| 9 | day 5000 | 30/25 | 22/25 | Empire (Death Star), day 3241 | 32/24 | 24/23 |
| 10 | day 5000 | 23/41 | 33/48 | day 5000 | 22/50 | 25/42 |

Before, seeds 2 and 3 ended with the Alliance headquarters taken. After,
no side exceeds 42 fleets (seed 8's Empire reached 61 before), and the
two victories are the Death Star's (`victory_check` `DeathStarVictory`).
The seed-42 golden is regenerated (save v136 and module `0xa`'s orders);
`a_sweep_run_counts_what_its_days_report` runs 460 days, as seed 1's
first ground battle moved from day 323 to day 457.

### Modules 9 and `0xe`, looked at (2026-11-21)

- Module `0xe` (`FUN_004d2810`, step `FUN_004d29b0`) gives only Rename
  `0x203` to up to 10 capital ships with `+0x24` bit `0x4000`, readied
  only while controller `+0x264` > 0 (`FUN_004d2970`). A Rename is not
  counted against the day's orders. Ported 2026-12-10 (below, "Module
  `0xe`: the AI's ship names").
- Module 9 (`FUN_004cf0a0`, step `FUN_004cf290` -> `FUN_004cf2c0`) walks
  its planners (`FUN_00474070`, vtable `0x65a3a0`; `+0x40`/`+0x44` as in
  module `0xa`'s walk, `FUN_004cf350`) and steps one (`FUN_00474390`,
  states 1 to 8, about 900 lines with `FUN_004744b0`, `FUN_004749b0`,
  `FUN_00474c00`, `FUN_00474ce0`, `FUN_00474ff0`, `FUN_00475330`,
  `FUN_004742b0`, `FUN_004747b0`). The strategy's state 5
  (`FUN_004e69d0`) keeps as many planners as controller `+0x224`, the
  sum of the sector records' `+0x1a0` (`FUN_0041b7e0`): the side's
  systems with `+0x28` `0x80000000` (its headquarters) without `+0x28`
  bit 2 (`FUN_00432350`). State 1 (`FUN_004744b0`) lets a planner go
  when its system is no longer an own headquarters or is blockaded. So
  module 9 plans for the headquarters, usually one planner. Its orders
  (the pushes before `FUN_004f5cd0`): Create Fleet `0x270` in state 2
  (`0x474b1b`) and Move `0x201` in states 5, 6 and 7 (`0x474f5e`,
  `0x4752d2`, `0x475434`). Worth porting next, as a stage of its own
  (not traced further here). Read in full and ported 2026-11-21:
  `ai-module-9.md`.

### W8: the yard token stalled on module 3 (2026-12-09)

Release item W8: the Empire never built the Death Star and seldom won.
Seeds 1-3 (Empire AI, idle Alliance, Standard galaxy, Fast, 6000 days)
ordered 3, 5 and 3 shipyards in all; module `0xb` kept one shipyard site,
so the Death Star role (sites above 1) never opened, and only seed 3
ended in a victory (day 5530).

The yard token (controller `+0xc`, `FUN_004199b0`) passes only after a
borrow succeeds. From day 765 (seed 1; 555 seed 2, 479 seed 3) it stayed
with module 3 for good: module 3's defense cycle (`FUN_004d6e70`) chose a
system whose record showed free energy (`v[15]`, `FUN_00433e40` = system
`+0x5c` - `+0x60`) and ordered a shield there; the Build failed the room
check (`FUN_005385f0`), the refusal (`FUN_004dd810`) reset the module to
its surplus cycle, and the yard cycle (`0x3ec`) was never reached again.
Seed 1, days 1-1000: 468 such refusals at Svivren (energy 14; 1 defense,
3 manufacturing facilities, 10 mines and refineries).

The cause was the port's energy in use (`+0x60`): it counted mines and
refineries only. `FUN_0050ad80` sums one unit (`FUN_0040f340`) for every
object of the families `0x20` to `0x2f` (`FUN_00539df0`), so shipyards,
training facilities, construction yards and defenses take energy too.
With them counted, the same seeds order 20, 13 and 16 shipyards in their
first 1000 days, module `0xb` holds up to 5 sites, and the Empire wins
seeds 2 (day 2344) and 3 (day 1260).

The original, same setup (VM, idle Alliance, Intermediate, 2026-12-09):
from day 21 to day 260 the Empire went from 3 to 15 shipyards (6 systems)
and from 7 to 19 construction yards, about 10 and 9 of them built, few
mines; it destroyed the Alliance headquarters about day 430. One game
only; the port's seeds 1 and 2 at day 260 had 3 and 9 shipyards.

Still open: the Death Star. Module `0xb` now takes the Death Star role
(key `0x200`) about 2000 times in seed 1, but its ship budget
(`FUN_004cc220`: 27% of the capacity less the ships' upkeep) stays at
16 to 330 while the Death Star's upkeep is 600, as the cheaper roles fill
it first.

The Death Star after the fix (2026-12-09, after `292ee59c4`, 25 seeds of
6,000 days, idle Alliance):

- The budget is the original's: `FUN_004cc220` and `FUN_004caad0` take
  `+0x24` percent, which `FUN_004c8820` sets to `0x1e` once and nothing
  changes. Capacity is 50 per mine/refinery pair, the Death Star's upkeep
  600 (CAPSHPSD 136), so an order needs the role while
  `0.27 x capacity` exceeds the ships' upkeep by 600. The AI buys a ship
  whenever the budget allows, so that gap opens only early, while capacity
  grows faster than the fleet.
- Seeds 2, 5 and 10 order one (days 554, 821 and 628; seed 10 orders two
  and finishes one). Each finishes about 850 days later and is not
  scrapped: scrapping takes the cheapest free ship. The other 22 seeds
  order none. In the 3 games no Death Star fires; the Alliance has no
  systems left by then. The earlier "0 in 25" (`2026-11-28` evidence) was
  the stalled yard token; the scrapped Death Star there was a fixture
  given on day 0, whose upkeep the budget never allowed.
- 18 of the 25 seeds end in an Empire win (days 965 to 4174, median about
  1,770); the original's one game ended about day 430.
- Not checked: how often the original orders a Death Star. Its games with
  an idle Alliance end before the port's first order (day 554), so a check
  needs a longer original game.

### W8: the starting characters (2026-12-09)

World-build stage `0x15` (`FUN_005136d0` -> `FUN_0051b710` ->
`FUN_0055f7b0`, after the army seeds of stage `0x12`) places the starting
characters with `FUN_0055fe70`, which recruits each (`+0x50` bit 1):

- the Emperor (`0x34000280`) at Coruscant;
- Vader (`0x35000281`), Jerjerrod, Ozzel, Piett, Veers and Needa
  (`0x38000380..383`, `0x3800038c`) each at a random object of the Empire
  (`FUN_00562680` -> `FUN_00562710`: one draw over the side's usable
  systems, then its usable fleets; a fleet takes a second draw over its
  usable capital ships);
- SDPRTB 5120/5121/5122 (by galaxy size; 1, 2 and 4) random pool
  characters of the Empire (`FUN_0055d7d0(2, ..)`, `FUN_00562610`,
  `FUN_0055fc80`: the object first, then a draw over the pool);
- Mon Mothma at the headquarters, Luke, Leia, Han, Chewbacca, Dodonna and
  Wedge at Yavin;
- the same number of random Alliance pool characters.

The VM's day-2 save (Intermediate, Standard) agrees: Vader at Drall, the
five at Empire systems, Noval Garaint for the Empire and Sarin Virgilio
for the Alliance. The port placed only the named characters, Vader at
Coruscant, so the Empire began with no minor character and its Diplomacy
planners had no members for months (5 wanted, 3 missions in 260 days in
seed 1). With the fix (25 seeds, 6000 days, idle Alliance) the Empire
holds a median 13 systems on day 250 (was 11; the original's two games: 16
on day 260, 14 on day 412).

### W8: the army seeds' budget (2026-12-10)

The Empire AI scrapped about five capital ships in its first fifteen days
in every port game: module `0xb`'s ship cycle (`AIModuleB_ShipCycle`,
`FUN_004c8c20`) scraps the cheapest free ship while `AIModuleB_OverBudget`
(`FUN_004caad0`: 90% of 30% of the capacity `+0x184`, less the capital
ships' upkeep `+0x24c`) is below zero, and the port's Empire opened 65 to
146 short (12 seeds). The original's opening fleets sit near that budget.
VM saves (Standard, Intermediate, Alliance player; class from each ship's
class index after the base payload, `GameObj_LoadWithClassRecord`) give:

| Save | Side | Capacity | Requirement | Ships' upkeep | Margin |
|---|---|---|---|---|---|
| `w8b-d002` (day 2) | Empire | 1650 | 952 | 461 | -16 |
| `w8-d021` (day 21) | Empire | 1700 | 945 | 435 | +24 |
| `w8b-d002` | Alliance | 1000 | 454 | 181 | +89 |
| `w8-d021` | Alliance | 950 | 404 | 187 | +69 |

Small-galaxy saves from earlier sessions open between -31 and +33. In game
2 eleven of the twelve starting Empire ships were still there on day 412.

Two faults in the port's army seeds (`FUN_0051b1f0`):

- **Regiments and special forces were free.** `GetSeedGroupCost`
  (`FUN_0051be20`) sums every item's class maintenance. The port loaded the
  regiment, special-force and facility classes (`buildable_classes`) after
  the seeds, so a group's regiments cost nothing and the budget bought more
  groups; a Victory Destroyer group cost 47 instead of 52.
- **The budget read the totals too late.** `RunWorldBuildStage`
  (`FUN_005136d0`) runs `ComputeMaintenanceTotalsBothSides` at stage
  `0x11`, then `RunFixedAndArmySeeds` (`FUN_0051b710`) at `0x12`: the
  garrisons, the fixed fleets, then the armies. Creating objects only
  queues the recount events (`PostSimulationEvent` ->
  `QueueGameEventReturnTrue`), and stage `0x13` recounts, so the armies'
  budget is the capacity less the facilities' upkeep. The port took the
  totals after the fixed fleets and garrisons.

With both fixed, the same 12 seeds open the Empire at -37 to +6 (median
-17) and the Alliance at +29 to +122 (median +80), and requirement over
capacity is 0.56 (the original's 0.57). Over 25 seeds of 6,000 days (Empire
AI, idle Alliance) the trajectory barely moves: median 32 Empire systems
and 22 ships on day 1000 (was 33.5 and 22), 18 Empire wins (median day
2182; was 17, median 1528), Death Stars ordered in 2 games (was 6). The
original's second VM game had 28 systems and 28 ships on day 827 and 38
and 30 on day 1306, the Alliance still holding 3 systems, so the port's
pace is close to it; its first game, over by day 430, was the fast one.

### Module `0xe`: the AI's ship names (2026-12-10)

The original's AI names its capital ships from TEXTSTRA. VM saves show it
(ship names from the save tree, `savetree/st.py`):

- `w8b-d002.sav` (Standard, day 2): the Empire's twelve ships are Master,
  Tyrant, Dictator, Inquisitor, Despot, Ruler, Hydra, Medusa, Judicator,
  Punisher, Galleon 2 and Victory Destroyer 4 (travelling). The player's
  Alliance ships keep their numbers ("Corellian Corvette 1").
- `w8-21.sav` (day 827): 32 Empire ships, named but for a travelling Star
  Galleon 6 and two inactive ships (object `+0x50` 0x142).
- `slot3-DS_E-backup.sav`: ten named and two standing ships with their
  numbers (Victory Destroyer 2, Galleon 3).
- A0 `personnel-states/27-ship-finder-all.png` (Empire player): the
  Alliance AI's ships are Swift, Quick, Arrow and Haste, the first four of
  its small list (`0x5200`); the player's Death Star, Galleons and Victory
  Destroyer 2 keep theirs.

The step (`AiModule0xE_Step`, `FUN_004d29b0`):

- Below ten names this cycle (`+0x38`): with no record at hand (`+0x3c`)
  it takes the record of `+0x40` when that is a capital ship, else the
  first of the list, and returns. Else, when the record has `+0x24`
  `0x4000` (the side's) and none of `0x8002800`, it names it
  (`AssignNextShipNameFromTextstra`, `FUN_004d2b30`) and counts it; then it
  moves to the next record (`+0x10`). Past the last the cycle completes
  (`+0x38` 0, `+0x20` 1). `+0x40` is not changed there.
- At ten: `+0x38` 0, complete, and `+0x40` keeps the record the walk is at,
  where the next cycle resumes. Since the list's end leaves `+0x40` as
  it is, every later cycle starts there again: records before it wait
  until that record leaves the list (`IdSet_Find` fails and the walk
  takes the first), which is why ships can stay numbered.

The bits: `0x4000` the side's ship, `0x800` travelling, `0x2000` inactive
(`FUN_00484630`), and `0x8000000` named. The AI player's slot `+0x15c`
(`FUN_00419580`) sets `0x8000000` on the record of a capital ship whose
name notification `0x500` arrives (`GameObjNameNotif`, `FUN_004fbb80`;
message factory `Class_00659838`, `RegisterUiMessageFactory(0x500, ..)` in
`FUN_0041e580`). The refresh keeps it (mask `0x1b0204ff`) but clears it on
an inactive ship. The readiness, controller `+0x264`, is the own fleet
records' `values[17]` (`FUN_0041ba80` adds `+0x94`): the ships without
`0x8000000` (`FUN_00433780`).

The name (`FUN_004d2b30`, side `+0x30`, counters `+0x44`, `+0x46`,
`+0x48`): the ship record's class bits `0x10` (hull < 1100), `0x20` (< 2000)
and `0x40` (`FillAIShipClassRecord`, `FUN_004739b0`) pick the list.

| Size | Empire | Alliance | Falls back to |
|---|---|---|---|
| small `0x10` | `0x5100`, 39 | `0x5200`, 20 | the ship's own name |
| medium `0x20` | `0x5160`, 34 | `0x5260`, 35 | small |
| large `0x40` | `0x51c0`, 32 | `0x52c0`, 16 | medium, then small |

With every list used up the order renames the ship to its own name or its
class's (`GetObjectNameOrClassName`). The Death Star (family `0x18`) is in
the walk and its class record takes a size bit too (`LAB_00473ee2` falls
into the size test), so the code names it as well; no save or capture holds an AI
Death Star to confirm it (the A0 capture's is the player's).

Ported as `ai_module_e`. port: the walk takes the side's records by ship
id, the order the port numbers its ships (hyp: the original's list is in
the order its records were made). The record is marked named when the
order is issued; the setter's notification follows the order at once in
the original. The port keeps no inactive ship in a fleet. The names come
from the player's TEXTSTRA at load (`GameWorld::ship_names`) and the save
keeps them with the module (v143, `SaveState::ai_ship_names`).

### W8: the Alliance AI's growth against the original (2026-12-10)

The original's Alliance AI, from the HQE saves (Empire player, nearly idle;
100 systems; counts of master objects, `survey.py`), against the port's
Alliance AI with an idle Empire (25 seeds, median):

| | Original d393 | Original d553 | Port d500 | Port d750 |
|---|---|---|---|---|
| Systems | 15 | 27 | 21 | 28 |
| Capital ships | 12 | 18 | 10 | 12 |
| Shipyards (`0x28`) | 16 | 23 | | |
| Training (`0x29`) | 6 | 15 | | |
| Construction yards (`0x2a`) | 15 | 22 | | |
| Ship budget (`FUN_004caad0`) | +166 | +598 | +289..+896 (seed 2) | |

The original's Alliance started with 8 capital ships, one shipyard, one
training facility and two construction yards (ALHQ-d2, another game). By
day 553 the port's Alliance orders a median 4 capital ships, 7 shipyards,
5 training facilities and 7 construction yards, but as many regiments,
squadrons and special forces as the original gained (about 70, 70 and
100). Systems keep pace; ships and yards do not. The ship budget is not
the limit: module `0xb` reaches its plan (`FUN_004ca910`) a few times in
600 days and orders a ship each time.

Found and fixed (50f310a52): a move to the fleet's own system was refused,
which kept module `0xb` in its fleet cycle (see "Module `0xb` ported").
After it, in seed 1 module `0xb` reaches its ship cycle 976 times in 600
days, and the yard token moves between modules 1, 2, 3, 5, 6, 7, `0xa`
and `0xb`; it still plans a ship 5 times, as its only site is a planned
shipyard site with no yard yet (`FUN_004ca300` keeps a site with an idle
shipyard).

The site fallbacks: `FUN_004ca300` and `FUN_004cccc0` fall back on
controller `+0x1c` (and `+0x24`), module 5's `FUN_004d01a0` on `+0x14`,
`FUN_004df160` on `+0x18`, module 7's `FUN_004d3ff0` on `+0x20` and
`+0x24`. The controller's constructor (`AIController_Construct`,
`FUN_004178f0`) makes them empty ids, and no write was found: every use
reads them through the module's `+0x2c`, and no method between
`0x417000` and `0x41d000` stores into them. So the fallbacks are likely
dead, and their absence does not explain the gap. Open: why the
original's Alliance builds about three times the yards; next, trace
module 2's and module 7's site choice and the yard token on a probe run
(the probe patch is in `target/claude-tmp/w8/probe-full.patch`, not
committed).

### W8: unfinished facilities in the system records (2026-12-11)

The original's yards cluster: in the Empire AI game at day 827 (VM,
`w8-21.sav`) one system holds 10 shipyards, another 8, and three hold 8, 7
and 6 construction yards, their mines and refineries scrapped; the HQE
Alliance between days 393 and 553 built 17 yards and no net mine or
refinery (`HQE-d393` -> `HQE-d553`, per system). The port spread them
(at most about 5 a system) and built about 25 mines and refineries a game.

Found and fixed (17308e001): `FUN_00433e40` walks the mines
(`FUN_0052d370`), refineries (`FUN_0052cf40`), yards and defenses with mode
3 (Existing, the `3` pushed before each walk), and an ordered product sits
in its destination from the order (`unfinished-products.md`), so the
record counts the facilities queued for the system and travelling there;
their upkeep counts too, but their strengths (`v[8]`, `v[12]`), `+0x30`
bit `0x80` and the yards' `0x1000` and idle bits need the active bit.
The energy in use (`FUN_0050ad80`, `HasSystemFacilityOfSide(sys, 3,
side)`) is mode 3 as well. The port counted finished facilities only, so
a site whose last slot was ordered elsewhere kept its room bit `0x100`;
module 2's mine cycle chose it every day, the Build's room check refused
it, and the refusal (`FUN_004dd810`) restarted module 2 before its yard
cycle while it held the yard token (seed 1, Alliance: 202 refusals in 600
days, 3 after; the token now passes through every module).

After it (25 seeds, 800 days, Empire AI): 21 shipyards, 19 training
facilities and 22 construction yards at day 800 (was 18, 14, 18; the
original 30, 20, 28 at day 827, also 28 systems). Still open: the sites'
concentration (the Build count is capped by the borrowed site's
construction yards, `+0x58`/`+0x70`, so a site with one or two yards
builds one at a time).

### W8: energy in use of an unpopulated system (2026-12-11)

A module 1 trace (state 4, `FUN_004dbd60`; 3 seeds a side, 800 days)
shows the construction yard Build count mostly 1: `wanted / maintenance`
gives 0 to 3, the target's free energy (`v[15]`) is often 1, and the
borrowed site's yards (`capacity`) cap it. Module 1 keeps one target
until its free slots (`v[0x33]`) run out, so it does stack yards (1 to
5 or 6 a site), but it plans only 6 to 14 times in 800 days. The
original's 8 to 10 yards a system would need more energy per site or more
plans; not settled.

The same trace found a second module 2 refusal loop (seed 2, Alliance,
from day 550: 234 refused Builds). Its mine site, Filve, was unpopulated
with raw materials 1 and one mine, but its record showed 1 free. The
record took the energy and raw materials in use from the economy's daily
totals, which `FUN_0050b0b0` keeps for populated systems only; the
original's record calls `FUN_0050ad80` and `FUN_0050ad60` itself for every
system. Fixed in a07ffe478: the record counts the facilities, and the AI
pass no longer takes the economy state. After it, no room refusal in 50
games (25 seeds a side, 800 days); the medians of yards and mines did not
move (they were loops of a few seeds).

### W8: where the port's yard growth falls short (2026-12-11, measurements)

Free maintenance is not the limit. From the saves (requirement = class
upkeep of every unit, DAT `maintenance_cost` by the object's class index;
capacity 50 x min(mines, refineries); the scanner reproduces the day-2
table above):

| Game | Day | Capacity | Requirement | Free | Ships | Yards (upkeep) |
|---|---|---|---|---|---|---|
| original Empire, game 1 (`w8-01`) | 260 | 2900 | 1825 | 1075 | 519 | 475 |
| original Empire, game 2 (`w8-20`) | 412 | 2300 | 1884 | 416 | 588 | 352 |
| original Empire, game 2 (`w8-21`) | 827 | 4600 | 3741 | 859 | 1130 | 961 |
| port Empire, median of 12 | 400 | 3025 | 1649 | 1355 | 435 | 272 |
| port Empire, median of 12 | 800 | 4425 | 3536 | 727 | 789 | 748 |
| original Alliance (`HQE-d393`) | 393 | 2300 | 1508 | 792 | 428 | 418 |
| original Alliance (`HQE-d553`) | 553 | 4650 | 2385 | 2265 | 630 | 704 |
| port Alliance, median of 12 | 400 | 2850 | 1183 | 1766 | 228 | 287 |
| port Alliance, median of 12 | 550 | 3700 | 2077 | 1970 | 306 | 447 |

The port keeps as much free maintenance or more, yet spends less on
ships and yards. The limit is construction yard time: in four Alliance
games (600 days) a side's construction yards were idle on 0 to 0.55 of
their sites on an average day, and by points their queues held 75 to 80%
mines and refineries (20 points each, processing rate 4) against 20 to
30% shipyards. The yard modules (2's yard cycle, 5, 6, 7, `0xa`, `0xb`)
wait with the token for an idle construction yard at a module 1 site,
while module 2 takes every idle yard at its own sites for a mine or a
refinery (`FUN_004e2120` keeps a site with an idle yard every step). At
day 800 (Empire, 3 seeds) module 2's sites (`0x1000000`) held 9 to 16
construction yards and module 1's (`0x800000`) 6 to 9. The token rotation
(seed 1, Alliance) took 15 to 80 days a holder, so module 1 held it about
once in 200 days; its Build count is then capped by the target's free
energy (often 1). Module 1's and module 6's cycles, the request rule
(`FUN_004dcc40`) and the modules' percents (`+0x24`: 4, 3, 9, 4, 0x16,
0x11, 8, 0x1e) match the decompile. Not settled: how the original splits
its construction yards between module 1 and module 2 sites (the save
does not keep the AI's marks), and whether its yards are idle more often.

The saves do keep the construction queues (manager `0xa0`, each entry an
object id whose top byte is its family), so the original's yards can be
compared at the moment of each save. Its construction yards are busy
too (no idle site in eight of nine saves; one item queued a site), and
its queues by points vary as much as the port's: Alliance `HQE-d553` 56%
shipyards, 28% refineries; Empire `w8-21` 42% mines, 28% refineries, 14%
shipyards; `w8-22` 70% mines. Its construction yards per site (1 to 8,
`w8-21`; 2 to 4, `HQE-d553`) are like the port's (1 to 6). So the mine
share of the port's yard time is within what the original does; the
yard and ship gap stays open, with no faithfulness fault found in the
paths read. Scanners (`~/VMs/rebellion-win10/saves-w8/tools`, run from `savetree`): `req.py`
(capacity and requirement), `cyq.py` (construction queues).

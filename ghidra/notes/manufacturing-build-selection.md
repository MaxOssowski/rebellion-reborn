---
title: "Manufacturing and Build Selection windows"
description: "Window type 9 and its 210 by 261 Build Selection child: pages, producer bands, resource IDs, controls, commands, quantities, costs, and completion/deployment fields"
---

# Manufacturing and Build Selection windows

Recovered 2026-10-06 from `REBEXE.EXE` with Homebrew Ghidra 12.1.4 in
headless, read-only mode on an isolated copy of the project. The trace was
cross-checked against the owned `STRATEGY.DLL` resources and the preserved
manual's Manufacturing and Production and Build Selection figures. No analysis
or lock files were written to the repository project.

This note separates facts recovered directly from code and resources from the
remaining inferences. See also [production-destination.md](production-destination.md)
for destination state and [build-delivery.md](build-delivery.md) for completion,
transit, and arrival behavior.

## Manufacturing window

`FUN_00452fc0` allocates `0x26c` bytes and constructs window type 9 through
`FUN_0045aac0`. The window is 226 by 304. Its content rectangle is
`(8,57)-(230,282)`, and it starts on page `0x67`.

`FUN_004568a0` selects these pages:

| Page | Object family | Recovered purpose |
|---:|---:|---|
| `0x67` | none | Manufacturing overview |
| `0x68` | `0x28` | Ship construction |
| `0x69` | `0x29` | Troop and special-forces training |
| `0x6a` | `0x2a` | Facility construction |
| `0x6b` | `0x2d` | Refinery facilities |
| `0x6c` | `0x2c` | Mine facilities |

The family meanings are corroborated by `FUN_00537ff0`, which maps production
manager type 0 to `0x28`, type 1 to `0x2a`, and type 2 to `0x29`, and by the
manual's three overview labels.

### Overview producer bands

`FUN_00458480` installs three selectable producer regions:

| Area | Rectangle |
|---|---|
| Ship Construction | `(55,57)-(221,136)` |
| Troops in Training | `(55,138)-(221,217)` |
| Facilities Under Construction | `(55,219)-(221,298)` |

The third source rectangle extends below the nominal content rectangle; the
port should preserve the source hit geometry until an original-runtime probe
proves clipping behavior. `FUN_00457690` draws the active or inactive shell,
the current page label, and overview capacity values at x=6 and y=119, 200,
and 280. Its producer counts and capacities come from `FUN_0052c8c0`,
`FUN_0052c5a0`, and `FUN_0052c270`.

Facility rows use 69 by 40 miniatures. `FUN_00454160` selects these page-label
or facility resource IDs:

| Family/page | Decimal | Hex |
|---|---:|---:|
| `0x2c` / `0x6c` | 10321 | `0x2851` |
| `0x2d` / `0x6b` | 10324 | `0x2854` |
| `0x28` / `0x68` | 10327 | `0x2857` |
| `0x29` / `0x69` | 10330 | `0x285a` |
| `0x2a` / `0x6a` | 10333 | `0x285d` |

`FUN_00458fe0` selects four-state item art from these bases:

| Type code | Families `0x28..0x2a` | Other facility families |
|---:|---:|---:|
| 1 | 9006 (`0x232e`) | 9001 (`0x2329`) |
| 2 | 9014 (`0x2336`) | 9030 (`0x2346`) |
| 3 | 9022 (`0x233e`) | not observed |
| 4 | 9010 (`0x2332`) | not observed |
| 5 | 9018 (`0x233a`) | not observed |
| 6 | 9026 (`0x2342`) | not observed |

The state offset is 0 through 3: see "Facility pages" below. The manual
pictures the three looks (p. 84: completed, under construction, en route).

`FUN_004534f0` owns page selection, overview producer selection, list/item
selection, dragging, and release. Command `0x70` selects a page. The overview
routes one of its three producer regions to its corresponding production page;
non-overview pages route the pointer through the item list.

### Window composition (2026-10-06, second pass)

Recovered by Claude from `FUN_00455060` (slot 14, `WM_CREATE`),
`FUN_00456230`, `FUN_00458080`, `FUN_00457c90`, `FUN_00457b40`,
`FUN_00457f30`, `FUN_00458040` and `FUN_00453ee0`. Type 9 is the window the
port calls the System window (`system_window.rs`); the manual names it the
Manufacturing and Production window (pp. 82–86, Figs. 2.10, 3.24, 3.27).

**Chrome.** Background 10297 (226 by 304). Title strip by the system's side
(`+0x148`, its `+0x24` bits 6..7), focused or not: side 1 10299/10200, side 2
10201/10302, otherwise 10303/10304 (`FUN_00456230`, the Fleet and Defenses
windows' strips). Title text font 5 at (x, 2), x = the sector button's width
plus 5, 179 by 16. Sector button 10209/10208 (`0xc9`) at (3, 3); minimize
10253/10254 (100) and close 10108/10109 (`0x65`) right-aligned.

**Tabs** (`FUN_0060d590` at (0, 20), 226 by 33, command `0x70`; 36 by 33
buttons):

| x | Page | Normal / pressed | Empty | Enabled when | Help |
|---:|---|---|---|---|---|
| 0 | `0x67` overview | side 1 10312/10311, side 2 10315/10314, other 10318/10317 | — | always | 6197 "Manufacturing" |
| 39 | `0x68` shipyards | 10327/10326 | 10328 | `FUN_0052c8c0(system, side, 3)` != 0 | 6184 "Shipyards" |
| 77 | `0x69` training | 10330/10329 | 10331 | `FUN_0052c5a0(.., 3)` != 0 | 6192 "Training Facilities" |
| 115 | `0x6a` construction | 10333/10332 | 10334 | `FUN_0052c270(.., 3)` != 0 | 6194 "Construction Yards" |
| 152 | `0x6b` refineries | 10324/10323 | 10325 | `FUN_0052d270` walk not empty | 6183 "Refineries" |
| 190 | `0x6c` mines | 10321/10320 | 10322 | `FUN_0052d690` walk not empty | 6182 "Mines" |

The empty art replaces the normal one when the count is zero; the creation
code passes the empty id as the normal bitmap. Counts are of the shown side.

**Overview** (page `0x67`, `FUN_00457690`):

- The left column 10298 (46 by 226) at (6, 71): the three yard pictures.
- Each yard count "N:M" (the executable's ":" at `DAT_006a872c`, read
  from REBEXE.EXE) in font 10 at (6, 119), (6, 200),
  (6, 280): N = `FUN_0052c8c0(system, side, 1)`, M = the same with 3
  (ships, then `FUN_0052c5a0` troops, then `FUN_0052c270` facilities). The
  manual: the first is the yards at the site, the second also counts those
  being built or deployed there (Fig. 2.10, Fig. 3.24).
- Three bands (`FUN_00458480`), 166 by 79: (55, 57), (55, 138), (55, 219).
  Band n is manager `FUN_00509670(system, k)`, k = 0 ships, 2 troops,
  1 facilities. Each band paints, into a copy of the background under it,
  10290 keyed, then its title strip: 10291 selected / 10292 not (side 1),
  10293/10294 (side 2), 10295/10296 (other). Then, font 10, white:
  - title at (5, 1): 6185 "Ship Construction", 6193 "Troops in Training",
    6195 "Facilities Under Construction";
  - at (5, 16): the product's name, or 6198 "No Ships are being built",
    6199 "No Troops in training", 6200 "No Facilities are being built";
  - with a product: its GOKRES picture, class `+0x30 & 0xfff` (`FUN_00457c90`
    loads it through `FUN_005fbd20(gokres, id, 10)`), at (40, 15). That is
    the class's 122 by 50 portrait, not its mini (`(class & 0xfff) +
    0x4000`, `FUN_0042c3b0`): A0 build-selection2/07 shows the Imperial
    Army Regiment's portrait 1154 there, 0 of 580 pixels off between its
    lines (2026-11-04). With it come
    6209 "Building: " (ships, facilities) or 6208 "Training: " with the
    units left (`+0x58`) at (5, 47);
  - at (5, 57): 6201 "Destination: " and the destination system's name.
- The band's Status (`FUN_0044acd0`, families `0xa0..0xaf`): the title
  6185/6193/6195, the manager's name and the picture 262/263/264
  (`FUN_00443130`). `FUN_004f62d0` names it `+0x34`, else its class: TEXTSTRA
  11524 "Construction", 11525 "Shipyard", 11526 "Training". A0
  pending-facility/34: Pzob's "Ship Construction", "Shipyard", GOKRES 262
  exact (2026-11-04).
- A progress bar per band (`FUN_004acec0`, ids `0x6d..0x6f`) at (56, 127),
  (56, 208), (56, 289), 160 by 4: position `+0x5c` of range `+0x68`.

**Selection and menu.** A press in a band selects it (band `+0x30` bit 0;
Ctrl toggles). The window's selection is the selected bands' managers
(`FUN_00453ee0`), so a right release opens their menu (`FUN_004ac5c0`).
The manager classes' order lists (vtable slot `+0x3c`; `FUN_0052ae30`,
`FUN_0055b580`, `FUN_0055b900`, `FUN_0055bd30`), with Encyclopedia and
Status from `FUN_0051d990`, in STRATEGY sort order:

| Band | Orders |
|---|---|
| ships | Build (`0x211`), Stop (`0x213`), Destination (`0x214`), Rename (`0x215`), Encyclopedia, Status, Reserved (`0x216`) |
| troops | Build (`0x212`), Stop, Destination, Encyclopedia, Status, Reserved |
| facilities | Build (`0x210`), Stop, Destination, Encyclopedia, Status, Reserved |

STRATEGY `RT_RCDATA`: `0x210..0x212` sort 100, TEXTSTRA 12288 "Build";
`0x213` 110, 12289 "Stop"; `0x214` 120, 12290 "Destination"; `0x215` 500,
12291 "Rename"; `0x216` 1002, 12294 "Reserved" (check mark 11902). A left
release on a selected band's status text issues `0x215` there
(`FUN_00528720`), the in-place rename the Fleet window uses.

**Facility pages** (`0x68..0x6c`, `FUN_004568a0`). The list (`FUN_00607ea0`,
id 2) at (8, 77), 222 by 225, 69 by 40 cells. Each page lists the shown
side's facilities of its family that are not hidden (`+0x50` bit 3), in walk
order. An item's picture is its type's base (`FUN_00458fe0`) plus a state:
0 built, 1 under construction (2 when its side is 1), 3 en route
(`+0x50` bits 2 and 4). Bases, families `0x28..0x2a` by type code 1..6:
9006, 9014, 9022, 9010, 9018, 9026; mines and refineries (`0x2c..0x2f`):
9001 and 9030. Its selected picture adds the side frame (`+0x15c`: 10262,
10263, 10264) keyed. The mines page then adds one empty-slot picture 9005
per raw-material deposit (system `+0x64`) beyond the mines it walked.

## Build Selection window

`FUN_0041d640` calls `FUN_00437df0`, which allocates `0x154` bytes and invokes
`FUN_00437880` with width `0xd2` (210), height `0x105` (261), and background
resource 10800 (`0x2a30`). The owned 210 by 261 STRATEGY bitmap matches the
manual's Build Selection figure. The class vtable is `PTR_FUN_00658db8`.

### List construction

`FUN_00437880` loads GOKRES module 10, initializes a candidate list with
`FUN_0052d720`, and filters it for the selected production manager through
`FUN_00537ff0`. For each buildable class it:

1. reads the class picture from `class + 0x30 & 0xfff`, its portrait (A0
   build-selection/10: the Construction Yard's 258; pending-facility/32:
   the Mine's 1, 0 sampled pixels off, 2026-11-04);
2. centers the miniature in a 195 by 63 buffer;
3. attaches the class name, which A0 inks in the window's rows 75..84 for
   both portraits (hyp: a fixed place in the item); and
4. appends it to the drop-down list.

`FUN_00537ff0` scans production-manager families `0xa0..0xaf`, observes their
current producer state, and maps producer type 0 to ship classes (`0x28`),
type 1 to facility classes (`0x2a`), and type 2 to regiment/special-force
classes (`0x29`). It calls `FUN_0052e580` to add the eligible classes. This is
the recovered per-producer build-list boundary; it is not one global list.

### Layout and fields

`FUN_00437f80` creates these fields:

| Field | Rectangle or origin | Notes |
|---|---|---|
| Selected item | `(6,22)`, 195 by 63 | Resource 10650 (`0x299a`) |
| First cost | `(36,110)`, 64 by 23 | Plain text/value field |
| Second cost | `(138,110)`, 64 by 23 | Plain text/value field |
| Best completion time | `(140,145)`, 60 by 15 | Updated by `FUN_00438f30` |
| Best deployment time | `(140,165)`, 60 by 15 | Updated by `FUN_00438f30` |
| Number to build | `(141,196)`, 45 by 17 | Starts at 1; input limit `0x19` |

`FUN_00439160` recomputes availability, costs, completion, and deployment
whenever the selected class or quantity changes. `FUN_00538220` multiplies the
two class costs by the selected quantity, evaluates the available producers,
and derives the best completion and deployment values. `FUN_00438dd0` caps
displayed costs at 9999; `FUN_00438f30` applies the same display cap to the two
time values. Invalid values use text resource `0x3816`; the time format uses
`0x3815`.

The code confirms that completion and deployment are separate computed values.
It does not support treating the display as one generic ETA or replacing it
with a single destination combo.

### Controls and commands

`FUN_00438620` creates the source controls:

| Control | Origin | Rest/pressed resources | Command | Help/string |
|---|---|---|---:|---:|
| Close | source chrome | 10108/10109 (`0x277c/0x277d`) | 100 (`0x64`) | 6403 (`0x1903`) |
| Drop-down | `(79,90)` | 10606/10607 (`0x296e/0x296f`) | 108 (`0x6c`) | 6406 (`0x1906`) |
| Confirm | `(73,224)` | 10594/10595 (`0x2962/0x2963`) | 101 (`0x65`) | 6409 (`0x1909`) |
| Cancel | `(141,224)` | 10596/10597 (`0x2964/0x2965`) | 102 (`0x66`) | 6410 (`0x190a`) |
| Encyclopedia | `(5,224)` | 10592/10593 (`0x2960/0x2961`) | 103 (`0x67`) | 6411 (`0x190b`) |
| Quantity up | `(189,196)` | 10610/10611 (`0x2972/0x2973`) | 105 (`0x69`) | 6407 (`0x1907`) |
| Quantity down | `(189,205)` | 10612/10613 (`0x2974/0x2975`) | 106 (`0x6a`) | 6408 (`0x1908`) |

The two quantity controls repeat after 500 ms. `FUN_00438500` applies top trim
resource 10801 for side 1 and 10802 for the other side. It also creates label
resources `0x3810..0x3813`; their exact English strings remain to be bound.

`FUN_00438800` dispatches the commands:

- Close and Cancel discard the pending selection and close.
- Confirm calls `FUN_00438980` and closes.
- Encyclopedia opens the selected class through `FUN_0041d6b0`.
- Quantity up and down change the count.
- Drop-down opens the buildable-class list.

`FUN_00438b60` handles Enter as Confirm, Escape as Close, keypad `+` as
increment, and keypad `-` as decrement. `FUN_00438c30` and `FUN_00438c60`
clamp the quantity to 1 through 255; `FUN_00438c90` writes it to the edit.

The number edit (read 2026-11-13) is a `CoolStringField` (`FUN_00604cf0`)
holding text, limit 25 (`FUN_006050c0(0x19)`). It opens with "1", the
caret after it and nothing selected (`FUN_00604f90` sets the caret to -1,
the end; `WM_SETFOCUS` selects nothing). `WM_CHAR` (`Class_0066e038_vt14`)
puts any printable character (`FUN_0061a050`, mask `0x157`) at the caret
under the limit; Backspace removes the one before it and may empty the
edit. `FUN_00438d30` reads `atoi` of the text (`FUN_00619560`) held to
1..255 and does not write it back, so the edit keeps "300" or "" while the
order uses 255 or 1. Up and down step only within 1..255 and then write the
number (`FUN_00438c30`, `FUN_00438c60`, `FUN_00438c90`). Typing "9" at
once gives "19"; Backspace first gives "9".

Confirm copies the selected class key and quantity into the pending order,
updates the remembered selection for its producer category, and calls
`FUN_0041ce20(target, 0)`. `FUN_00439160` disables Confirm when
`FUN_00538220` reports that the order is not currently valid.

### Fields, labels and pricing (2026-10-06, third pass)

Recovered by Claude from `FUN_00437f80`, `FUN_00438500` (disassembled; the
decompile drops the `DrawTextA` arguments), `FUN_00439160`, `FUN_00438dd0`,
`FUN_00438f30`, `FUN_00538220`, `FUN_00528d30`, `FUN_00528b30`,
`FUN_00528960`, `FUN_00520b70`, `FUN_0052e580` and the class accessors
`FUN_0053b860`/`FUN_0053b870`.

**Labels** (`FUN_00438500`, `FUN_00606b40(id, rect, font, color, flags)`),
after the side's strip 10801 (side 1) or 10802 at (2, 2):

| String | Rect | Font | Color | Flags |
|---|---|---:|---|---|
| 14352 "Build Selection" | (2,2)-(204,16) | 5 | `0x2000000` black | `0x21` centered |
| 14353 "Number to build:" | (20,196)-(138,211) | 4 | `0x2f0fbff` | `0x22` right |
| 14354 "Best Time To Completion:" | (10,145)-(135,160) | 10 | `0x2f0fbff` | `0x24` left, v-centered |
| 14355 "Best Time To Deployment:" | (10,165)-(135,180) | 10 | `0x2f0fbff` | `0x24` |

**Values** (`FUN_00437f80`, white `0x2ffffff`): `+0x134` at (36,110) and
`+0x138` at (138,110), 64 by 23, font 4, flags `0x25` (centered);
`+0x12c` at (140,145) and `+0x130` at (140,165), 60 by 15, font 10, flags
`0x26` (right). `FUN_00439160` passes `FUN_00538220`'s outputs in this
order: `+0x134` = refined material, `+0x138` = maintenance, `+0x12c` =
completion, `+0x130` = deployment. The background's left cost box carries
the refined-material picture and the right one the wrench.

**Class records.** A class record in memory sits 0x28 bytes past its DAT
record: troop detection at `+0x5c` is TROOPSD offset 0x34, special-force
skills at `+0x58` are SPECFCSD 0x30, and a yard's `+0x5c` is MANFACSD
`processing_rate` at 0x34. So `FUN_0053b860` (`+0x48`) is the refined
material cost and `FUN_0053b870` (`+0x4c`) the maintenance cost.

**Pricing** (`FUN_00538220`): each cost times the quantity (`+0x48` of the
order). Times come from the manager:

- `FUN_00528960` sums, over the manager's yards whose `+0x60` bit 0 is
  clear, `FUN_0053e1b0(1, period)`; `FUN_00520b70(yard)` is the period, the
  yard class's `+0x5c` (MANFACSD `processing_rate`: 4 for the standard
  yards, 2 for the advanced ones).
- `FUN_00528b30(days)` counts the progress `days / period` summed over the
  same yards (with the active unit's credit when asked);
  `FUN_00528d30` starts from `ceil(work * 100 / rate)` (`DAT_00661a88` =
  100, `FUN_0053e160` the ceiling division) and steps to the least day
  whose progress reaches the work, the class's `+0x48` times the quantity.
  This is the "best case" of manual p. 84.
- Deployment is the trip from the manager's system to its destination
  (`FUN_00555f90` -> `FUN_00555d90` -> `FUN_00555b30`): ship speed
  `+0x6c` for families `0x14..0x1f`, else `DAT_006b9050`.
- Several managers keep the largest (`FUN_0053e130` is `max`).
- An invalid order (`param_5 +4 != -1`) shows 14358 "n/a" in all four
  fields and disables Confirm; times read "N" + 14357 " Days", capped at
  9999.

**The order's validation** (2026-11-02). `FUN_00538220` runs the order's
`vt+0x1c` before the times. The build orders 0x210, 0x211 and 0x212
(`FUN_0051f4b0` registers `FUN_00538cc0`, `FUN_00538d90`, `FUN_00538e60`;
vtables `0x00661148`, `0x006611a0`) share `vt+0x1c` = `FUN_0051ff30`, which
calls `vt+0x50` = `FUN_005385f0`. After the producer's side
(`FUN_00553b80`) and the per-manager checks, it takes the side object
(`FUN_00506ea0`: `DAT_006b2bb0 +0xc4` side 1, `+0xc8` side 2) and calls
`FUN_0052e970(side, order +0x44 class, order +0x48 quantity)`:

- cost = the class's `vt+0x24` (`FUN_0053b870`, maintenance) x quantity;
- unallocated = side `+0x58` - `+0x5c` (capacity less its allocated half);
- when cost != 0 and unallocated < cost, status `{0xf3, 1}`.

So an order whose maintenance exceeds what the side has not yet allocated
is not valid. This explains A0 `manufacturing/11`, `12` (the Empire at
-402). The Alliance's refusal at Vjun (`20`..`26`: monitor 239,
Construction Yard maintenance 10) is not explained by it; the later
checks explain it (read 2026-11-13, below).

**The destination's side** (read 2026-12-18). Before the side object,
`FUN_005385f0` walks the ordering managers (`Class_0066c668_vtc`) and
resolves each one's TargetKey (`ManuMgr_GetTargetKey` ->
`ResolveObjectByDatId`, mask `{1, 0x22}`). When the target's holder
(`+0x24 >> 6 & 3`, 0 for a neutral system) is not the producer's side
(`FUN_00553b80`) and the order's class (`FUN_00451110`) is not a capital
ship (`0x14..0x1b`), the status is `{1, 0x28}`. The Destination order's
check (`FUN_00537180`) sets the same `{1, 0x28}` when the destination's
holder is not the producer's side and a manager of the team holds a
product (its child list) that is not a capital ship; an empty queue
passes. So a shipyard may point an empty queue at another side's planet,
but its fighters, regiments and facilities cannot be ordered there; only
capital ships can. Ported 2026-12-18:
`build_selection::builds_for_other_side` (Build Selection's estimate,
the AI's Build), `destination_for_other_side` (the player's Destination,
the AI's Destination, the replay). Found by the dual-AI checker, seed 12:
module A's squadron cycle ordered TIE Defenders for Delaya, a base the
Alliance took the day before (state 9 `FUN_004ce350` names the planner's
base without re-checking it).

**The facility room** (read 2026-11-13). After `FUN_0052e970`,
`FUN_005385f0` builds route nodes for the manager's TargetKey
(`FUN_004c27b0`; `FUN_005513a0` -> `FUN_00552d10` -> `FUN_00550700`) and
then, per unit, calls `FUN_00551a20(type, target)`:

- `FUN_005504d0` counts the unit in each of the nine type ranges of
  `FUN_0054f5b0` that hold its type (`0x14`, `0x18`, `0x1c`, `0x20..0x2f`,
  `0x2c`, `0x30..0x3f`, `0x10..0x13`, `0x08..0x0f`, `0x40..0x7f`).
- `FUN_00552300` scores the target (`FUN_00552b10`); `FUN_00552dd0` ->
  `FUN_00550eb0` checks the node's room per range (`FUN_00550bd0` ->
  `FUN_0054fd90` -> `FUN_0054fca0`: room less need below 0 takes the
  room's refusal) and writes the lowered room back (`FUN_0054ff00`), so
  each unit takes one.
- A system's room is slot `+0x78`, `FUN_00507750`: facilities
  (`0x20..0x2f`) are limited by its energy `+0x5c` (`FUN_00509650`) less
  the facilities `FUN_00539d70` walks (`0x20..0x2f`, mines included),
  refusal `{0x90, 1}`; a mine (`0x2c`) also by its raw materials `+0x64`
  (`FUN_00509660`) less its mines (`FUN_0052d610`), refusal `{0x90, 2}`.
  Regiments, fighters, fleets, characters and `0x40..0x7f` are unlimited.
- The walk's mode is the route context's `+0x20` (`FUN_00551100`), the 3
  that `FUN_005385f0` passes to `FUN_00551190`: existing objects. It has
  no side filter. A product exists from its order (`FUN_0052a140`), so
  queued and travelling facilities count.

So a facility order needs one free energy slot per unit at its
destination, counting both sides' facilities; a mine also needs a free
raw deposit. Ported as `build_selection::lacks_facility_room`. A0
2026-11-13-build-confirm/21, 23 (Jerijador: Construction Yard and GenCore
Level I n/a at number 1) fits it; Jerijador's energy and facility count
are not in those captures.

**The AI's build orders** (2026-11-26). The AI modules' Build `0x210`,
`0x211`, `0x212` are the same order objects (`FUN_0051f4b0`), so the
same `vt+0x1c` (`FUN_0051ff30` -> `FUN_005385f0`) checks them, room
included, and the same manager slot `+0x1f0` (`FUN_00529ab0`) carries
them out: the queue is scrapped and the units created. The port had let
the AI's Build skip the room and append to the queue; in long dual-AI
runs construction yards across the galaxy kept building mines and
refineries for one system (seed 20, day 10,000: 1,736 mines and 2,259
refineries at Oetrago, energy 9). Ported 2026-11-26: `ai::build_lacks_room`
at the order's check, `build_selection::confirm_order` to carry it out.
port: the maintenance check (`FUN_0052e970`) is left to the modules'
budgets.

**List** (`FUN_0052e580`): the classes of the manager's production family
(`0x28` ships, `0x29` regiments and special forces, `0x2a` facilities) that
its side builds and has researched, the side's level at `+0x9c`, `+0xa0`,
`+0xa4`.

The research gate (read 2026-10-20). `FUN_0052e580` calls
`FUN_0051cb20(side, family, level, 1, 1, 0, ctx, &max)`, which goes to
`FUN_00567880`. For each class record of the family whose side flag is
set (`+0x40` Alliance, `+0x44` Empire), it keeps the largest research
order (`+0x50`) in `max`. It lists the class by the order's comparison
with the level:
- below: the 4th argument (1), listed;
- equal: the 5th (1), listed;
- above: the 6th (0), not listed.

So a class is buildable when its order is at most the side's level. The
side's constructor (`FUN_00533300`) zeroes `+0x9c`, `+0xa0` and `+0xa4`
(`xor edi, edi` at `0x533327`, stored at `0x5333cf..0x5333db`), and only
the level-up (`FUN_0052f280`) raises them. So every tree starts at level
0. The port's `ResearchState::is_unlocked` (`level >= order`) and its
zero start match. `FUN_00437f80` reopens on the class last confirmed by the same
kind of manager (`DAT_006b289c` facilities, `DAT_006b28a0` troops,
`DAT_006b28a4` ships), else the first.

## Port contract

An authentic replacement for the current manufacturing panel must preserve:

- a type-9 modeless window with overview plus the five recovered pages;
- three independently selectable production-manager bands on the overview;
- producer-specific buildable lists rather than a global catalog;
- a separate bitmap-backed 210 by 261 Build Selection child window;
- the exact control geometry, source resources, commands, quantity range, and
  keyboard routes above;
- two distinct costs and two distinct best-time values;
- per-production-area Destination behavior and absolute completion/deployment
  day presentation where required by the surrounding runtime contract; and
- source-disabled Confirm behavior for an invalid order.

The invented Personnel, Fleets, Defenses, and Troops tabs are gone
(2026-10-06). Their characters, special forces and regiments open their
menus from the Defenses window (type 10), and their fleets drag from the
Fleet window (type 4), as the original's do.

### Ported (2026-10-06)

`system_window.rs` draws type 9 as traced: the 226 by 304 chrome with the
side's title strip and buttons, the six tabs with their side, pressed and
empty art, the overview's yard column, counts and three bands with their
progress bars, and the five facility pages with their label, pictures and
selected frame (`manufacturing_window.rs` models what they show). A press
on a band selects it; a right release opens its manager's menu
(`MenuObject::Producer`, `object_menu.rs`) with the traced orders. Stop
clears the band's area (manual p. 84) and Destination targets a system for
that area alone (manual p. 83); Build waits on the Build Selection window.

- port: Stop and Destination are enabled on the bands of a system the
  player holds, Stop only while the band builds; the orders' own `+0x18`
  rules are untraced.

- port: an empty page's tab still opens its empty page, as type 10's do;
  the original's empty art suggests a disabled tab (untraced).
- port: one band at a time; Ctrl's toggle is not ported.
- port: no scroll bar, so a page shows its first rows only.
- port: a facility's own menu (Encyclopedia, Status, Scrap) and the
  window's keys (`FUN_00458980`) are not ported; a facility list item is
  not a drag source.
- port: the in-place rename on a selected band's status text (`0x215`,
  `FUN_00528720`) is not ported.
- hyp: the other side's bands and pages show nothing unless the player sees
  that side's objects there (`opposing_contents_visible`).
- The counts' separator is ":" (`DAT_006a872c`), as manual Fig. 3.24
  prints "0:0" and "1:2"; an earlier pass of this note named TEXTSTRA 6181
  "/", which `FUN_00457690` does not load.

Build Selection (`build_selection.rs`, model in
`rebellion-core/src/build_selection.rs`) draws the traced background,
strip, labels, fields and controls; a band's Build opens it on the band's
list, and Confirm replaces the band's units, each queued at its class
refined cost in build points (`order_items`, `manufacturing-manager.md`). Orders now name classes
(`BuildableKind::Troop(DatId)`, `SpecialForce`, and facility classes with
their builder's side), from `GameWorld::buildable_classes`. The invented
Manufacturing side panel (M) is gone.

- port: the drop-down shows one class at a time and scrolls with the
  wheel; its scroll bar (`0x299a`) is not drawn.
- port: the close box sits 17 pixels in from the right, as the mission
  dialog's; the source chrome's placement is untraced.
- A disabled Confirm shows STRATEGY 11620 (`FUN_00438620`'s states 2
  and 4), as A0 2026-11-13-build-confirm/04, 07, 13, 21, 23 and
  manufacturing/11 show; the enabled one 10594 (02, 05, 06, 11, 12, 15).
- port: every yard counts toward the times; the busy bit (`+0x60` bit 0)
  is not modelled. A unit's days are fixed when queued, so yards built
  or lost later do not change them.
- The order's maintenance counts at once (manual p. 84): the port's
  `maintenance_totals` adds each queued item's upkeep, and A0
  build-selection-empire2/09a, 09 (2026-11-10) shows the counter drop from
  103 to 90 at an Orbital Shipyard's Confirm. port: refined material is
  not drawn down.
- port: a built special force takes its class's base skills, without the
  creation roll.
- hyp: the list is in `DatId` order.

## Open questions

- Where 14356 "Day " is used (not by Build Selection's fields).
- Trace the complete scroll and selection behavior of the drop-down list.
- Name every producer-manager field used by availability and time calculation.
- Any user-facing rejection message: none seen; the window only greys
  Confirm and writes "n/a" (see "Confirm's state" below).
- Capture every Manufacturing and Build Selection state from an owned English
  640 by 480 installation for A0 comparison.


## Confirm's state (read 2026-11-14)

`FUN_00439160` writes the order's quantity (`FUN_00438d30`) into the
pending order, calls `FUN_00538220` with a status `{1, -1}` and enables
Confirm (`0x65`, vtable `+0x10`) only when the status is still `-1`;
otherwise vtable `+0xc` disables it and `FUN_00438dd0`, `FUN_00438f30`
write 14358 "n/a" in all four values. Every check that can set the status:

`FUN_00538220` (the order is `this`):
1. The class key's family is `0x10..0x3f` and its record exists
   (`FUN_0051cab0`); then the two costs are multiplied by the quantity.
   Not reachable from the window: its list holds only existing classes.
2. The order's own check, vtable `+0x1c` (`FUN_0051ff30`, below).
3. The game object `DAT_006b2bb0 +0xbc` exists (`FUN_00506e60`).
4. Per manager of the order (`+0x40` list): completion `FUN_00555f00` ->
   `FUN_00529090` -> `FUN_00528d30`, which fails with no yard to count;
   deployment `FUN_00555f90` -> `FUN_00555d90` -> `FUN_00555b30`, which
   fails only when a system key does not resolve (`FUN_0053efd0`). A
   failure sets `{1, 1}`. A band with no yard is not reached: its menu
   greys Build (`FUN_00527d00`; A0 2026-11-13-build-confirm/08, menus3/30,
   31).

`FUN_0051ff30` (the build orders' `vt+0x1c`): the order's `+0x1c` must be
set (`Class_0065ed28_vt50`, `{1, 1}` otherwise; always set for a Build
Selection order), then `vt+0x50` = `FUN_005385f0`, then `FUN_00553960`
runs each producer node's own `vt+0x1c`.

`FUN_005385f0`:
1. The producer's side (`FUN_00553b80`: the first manager resolves and
   its `+0x24` bits 6..7 are 1..3). A manager is always one side's.
2. Per manager: it resolves (`FUN_00504e60`, kind `{1, 0x22}`); a manager
   of another side than the first refuses a class outside ships
   `0x14..0x1b` with `{1, 0x28}`. Build Selection's order has one manager.
3. The route context (`FUN_00551190`, mode 3: existing objects).
4. Maintenance (`FUN_0052e970`): the class's maintenance times the
   quantity above the side's unallocated (side `+0x58` less `+0x5c`) sets
   `{0xf3, 1}`. A class with no maintenance (Mine, Refinery: A0
   build-selection4/13, 15 read 0) always passes. A0
   2026-11-13-build-confirm/06, 07: 68 regiments (maintenance 204) pass,
   69 (207) do not; 12, 13: 6 Dreadnaughts (198) pass, 7 (231) do not. The
   manager's own queued products keep their maintenance here: nothing
   gives it back before the check.
5. Per manager: its yards (`FUN_00528040(1)`, busy ones included) and the
   destination's route node (`FUN_005513a0`).
6. Per manager, `FUN_00552210`: unless the manager's `+0x24` bits `0x30`
   are set (`FUN_005287f0`; untraced, hyp: clear in a campaign), its
   products (`+0x54 -> +0x18`) each go through `FUN_00552000`: the product
   resolves (`FUN_00552f40`, `{1, 0x12}` if not), lies in one of the nine
   ranges (`FUN_00550200`, `{1, 0x19}`), is not destroyed (`+0x50` bit 3,
   `{1, 0x12}`) and is created (bit 1, `{1, 0x1a}`). Then `FUN_00552dd0`
   applies its need to its node in mode 0. Disassembly: `FUN_00552dd0`
   passes its second argument (the mode) through `FUN_00550eb0` and
   `FUN_00550bd0` to `FUN_0054fd90`/`FUN_0054fca0`'s fourth, which negates
   the need when non-zero. So mode 1 (a new unit, `FUN_00551a20`)
   subtracts a slot and mode 0 adds one: the products the order replaces
   (Confirm scraps them, `FUN_0052a2c0`) give their slots back first. Mode
   0 checks no floor (`FUN_0054fd90`'s `param_4 == 0` branch).
7. The units are spread over the managers by yard count; per unit,
   `FUN_00551a20` asks one slot in each range holding its type
   (`FUN_00507750`: facilities `0x20..0x2f` by energy, `{0x90, 1}`; a
   mine also by raw materials, `{0x90, 2}`), then `FUN_0053e020` builds
   the product's record.

So, from the window, Confirm greys for exactly: (a) an order whose
maintenance exceeds the side's unallocated maintenance, any class kind
with a maintenance cost; (b) a facility order (defenses, yards, mines,
refineries) whose units exceed the destination's free energy slots, both
sides' facilities, queued and travelling ones counting, the band's own
queue excepted; (c) a mine order beyond the free raw deposits, same
counting; (d) a manager left with no yard (completion fails). Ships,
fighters, regiments and special forces take no room.

Port (`build_selection::estimate`, `exceeds_maintenance`,
`lacks_facility_room`): (a), (b), (c), (d). Until 2026-11-14 the port
counted the band's own queued units against the room; they now give their
slots back (unit test `a_facility_order_takes_back_the_slots_of_the_units_it_replaces`).
`build-selection.mjs` asserts the state per class: every listed class of
both sides at number 1 against its own A0 capture (Confirm enabled, art
10594 exact); every class of all three bands over maintenance (grey,
11620 as A0 2026-11-13-build-confirm/04, but Mine and Refinery enabled);
and fixture `BuildSelectionFacilityRoom` (every facility enabled at 1 by
the band's own unit's slot but the Mine, every facility grey at 2, ships
and troops enabled), 11620 as A0 2026-11-13-build-confirm/21.

## Band and count text (read 2026-10-28)

- `FUN_00458080`, the band's lines:
  - the title (TEXTSTRA `0x1831..0x1833` through `FUN_00601700`) at
    (5, 1) in font 10 keeps the text object's default colour, `0x2000000`
    (black, `FUN_00601930`);
  - the status line (5, 0x10), the units line (5, 0x2f) and the
    destination line (5, 0x39) are font 10, `0x2ffffff` (white).
- `FUN_00457690`'s yard counts: the label `+0x19c` (`0x4554e7`), white,
  format 1, 46 by 16 at x 6, rows 0x77, 200 and 0x118. No font is set, so it
  keeps the default (`FUN_00601880` -> `FUN_00603850`, the game root's
  `+0xb0`). The default is a 14-row regular cell: the A0 GID caption, also
  in the default font (`FUN_00425d00`), is 91 pixels wide for "Popular
  Support", Arial at that cell. (A first reading took the count's 10-row
  digits for a 16-row cell; corrected the same day.)
- The progress bar's `0x200f0f0` is yellow in COLORREF order (red `0xf0`,
  green `0xf0`, blue 0). The rail's name in the same colour shows yellow in
  A0.
- A0 2026-10-28 (`system-vjun.png`): "Ship Construction" is black on the
  red strip, and "No Ships are being built", "Destination: Vjun" and
  "0:0" are white.

## Facility menus (read 2026-10-28)

- The System window (vtable `0x659e68`) keeps the base dialog's slots 7
  and 8 (`FUN_004ac5c0`, `FUN_004ac730`). Its slot 22 (`FUN_00453ee0`) gives
  the overview's selected bands' managers, or a facility page's selected
  objects (`FUN_00609410`, `FUN_0042d170`). So a right release opens the
  pop-up for the selected facility, or for nothing over empty list space.
- Order lists, slot `+0x3c`: every facility class keeps the base object's
  `GameObj_006613a8_vt3c` (`FUN_005399e0`). That covers the defense
  facilities (vtables `0x65eaf8`, `0x65f640`, `0x65f828`, `0x65fa10` over
  `0x65f458`), the yards (`0x65fe60`, `0x660280`, `0x660070` over
  `0x660490`) and the mines and refineries (`0x6606a0`, `0x6608c8` over
  `0x662778`). Its list, built once by `FUN_00539c20`, holds order `0x200`
  (Scrap). `FUN_0051d990` adds Encyclopedia and Status.
- The page label `+0x5f` is font 4.

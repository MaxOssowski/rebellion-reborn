---
title: "Ghidra Reverse Engineering — REBEXE.EXE"
description: "Working decompilation corpus for Star Wars Rebellion (1998), including simulation findings and an incomplete interface evidence set"
category: ghidra
created: 2026-03-13
updated: 2026-09-16
tags: [ghidra, reverse-engineering, rebexe, decompilation, combat, ai, gnprtb]
---

# Ghidra Reverse Engineering — REBEXE.EXE

Reverse engineering of Star Wars Rebellion (1998, LucasArts) for the Open
Rebellion reimplementation. Simulation coverage is extensive. Interface
coverage is incomplete and tracked in the
[interface reverse-engineering ledger](../docs/qa/2026-09-10-interface-parity-audit/reverse-engineering-ledger.md).

## What We Decompiled

| Target | Size | Total Functions | Decompiled | Coverage |
|--------|------|-----------------|------------|----------|
| **REBEXE.EXE** | 2.8 MB | 22,741 | **4,934 canonical export targets; 2,144 non-empty** | Partial text export; query the project for empty UI targets |
| COMMON.DLL | 2.9 MB | — | 0 | Imported, not analyzed |
| STRATEGY.DLL | 29 MB | 43 (CRT only) | N/A | Resource-only — no game logic |

**Key finding:** All game logic lives in REBEXE.EXE. STRATEGY.DLL is a resource container (BMPs, strings, data tables). COMMON.DLL handles DirectPlay networking.

## Function Names (2026-12-03)

The project in `~/Games/rebexe-decompile/ghidra-project` names 8,269 of
REBEXE.EXE's 24,033 functions; 11,352 more are compiler `Unwind@` funclets,
and 3,092 plus 1,453 vtable-slot placeholders (`Class_<vtable>_vtNN`) remain.
The names came in four passes, each kept as a table with its evidence:

| Table | Names | Source |
|-------|-------|--------|
| `generated/evidence-names.tsv` | 4,382 | The repo's own descriptions of the address (Rust comments, tests, notes), plus MSVC scalar deleting destructors, destructors and `operator_delete` from the compiler's pattern |
| `generated/code-names.tsv` | 1,740 | The decompiled body once pass 1's names were in: named callees and callers, strings, constructors (vtable stored into `this`, `this` returned) |
| `generated/code-names-pass3.tsv` | 54 | The same on the remaining functions |
| `generated/notes-and-code-names.tsv` | 1,136 | Functions pass 1 skipped for thin notes, named where the notes and the code agree |
| `generated/code-names-pass5.tsv` | 835 | A second code pass (2026-12-03) over the 1,742 unnamed functions with at least two named neighbours, after the CRT, vtable, `this`-typing and class-record work; 166 are `Class_X_Create` wrappers |
| `generated/name-fixes.tsv` | 25 | Corrections: the `SaveStream_ReadWrite*` pair only reads, and thirteen names the audits found wrong or vague |

`high` means the source states the role; `medium` means it is implied. An
independent audit of 60 random names from passes 1-2 found 2 wrong (both pass
1, each taken from the wrong sentence of a note), 5 vague, 53 correct; one of
30 from pass 4 found 2 wrong, 5 vague, 23 correct. All sampled wrong and vague
names are fixed. One of 40 random non-`Create` names from pass 5 was wrong
(`0x49c8a0` loads the galaxy model, not agent fields) and is fixed; the
same pass found four setters named as getters (`CapShip` power allocation,
`Character` effective combat), now in `name-fixes.tsv`. The audit also flagged four
widely called helpers named after one caller: `0x604500` only finds a node
by id (`IdTree_FindById`, was `CloseWindowById`), `0x52bed0` returns a
child walk's current object (was `GetHeadquartersObject`), `0x583c40` a
`String`'s text (was `GetCharacterRecordName`), and `0x5c5eb0` counts any
collection (was `CountFighterUnits`). Evidence columns written before the
fix still quote the old names. Expect a few percent of the unsampled ones to be wrong. Many correct names are structural only (`Class_<vtable>_Ctor`). These
are working names, not verified facts: check a name against its evidence
column and the code before relying on it. Apply a table to a fresh project
with `ApplyEvidenceNames.java` (replaces default and slot names only) and the
fixes with `ApplyNameFixes.java`.

Later on 2026-12-03 two more sources were used:

| Table | Names | Source |
|-------|-------|--------|
| `generated/crt-names.tsv` | 233 | The static Visual C++ runtime (0x618a00-0x629000), named by matching each body against the VC5/VC6 CRT source (constants, Win32 calls, structure). Ghidra's bundled Function ID databases start at VC6 and matched only 21 functions, nearly all already named (`DumpFunctionIdMatches.java`) |
| `generated/vtable-pattern-names.tsv` | 83 | Vtable slots whose role the code itself proves: 65 message `Handle` slots (call a method on the handler argument), 14 `Save`/`Load`-family slots with stream calls of the matching direction, 4 scalar deleting destructors |
| `generated/vtable-family-names.tsv` | 694 | Vtable slots named from the body plus the names of the same virtual slot in related classes (`classes.tsv`, `class-slots.tsv`); a slot is the same virtual only below the length of the highest ancestor that has it |

Copying a role from one related name without the code was tried and
rejected: earlier names often describe one implementation (an override named
`GetShields` in one class counts children in another). An audit of 40 random
family names found 4 wrong, all one pattern (`*_CanTakeOrderKind`: the slot
returns the order list and only records error 0x17 when the kind is
missing); those 42 names were dropped, the source name was corrected in
`name-fixes.tsv`, and the 6 vague ones were dropped. After these 1,010
names the project names 9,279 functions; 2,776 `FUN_` and 784 vtable-slot
placeholders remain.

### Types of `this` from call sites

MSVC passes `this` in ECX. `scripts/DumpThisCalls.java` reports, for every
direct call, whether the caller hands its own entry ECX on: unchanged since
entry in straight-line code (`entry`), or reloaded from a callee-saved
register that is only ever assigned from the entry ECX (`saved`).
`scripts/infer_this_classes.py` starts from functions whose class is known
(vtable slots, `class-methods.tsv`, constructors, class-name prefixes) and
gives each ECX-using callee the lowest common ancestor of its known callers'
classes, until nothing changes. It agreed with the name prefix for 171 of
184 named functions; most of the rest inferred a subclass.

`generated/inferred-methods.tsv` lists the 245 functions whose inferred
class has a field layout; `ApplyClassTypes.java` made them `__thiscall`
methods of that class, so their code reads `this->KeyAndSide` instead of
`param_1 + 0x24`. `generated/typed-method-names.tsv` names 40 of the 107
unnamed ones from the typed code (mostly save/load pairs and side-copy
syncs).

The limit is the field table: `class-fields.tsv` knows fields only where a
named notifying setter or a hand trace gave one (1,564 rows), and many
accesses stay `field_0xNN`. Neither one-line getters (6 new fields) nor the
save-tree tools give names in bulk; more fields need traces of their own.

### Class records from the DAT layouts

Every game object points at its class record at `+0x2c`
(`GameObj_LoadWithClassRecord` looks it up by the object's family, vtable
slot `+4`, and the saved id). The record is the `*SD.DAT` record at `+0x28`:
CAPSHPSD `maintenance_cost` (DAT `0x24`) is read at `+0x4c`, MJCHARSD
`is_alliance`/`is_empire` at `+0x40`/`+0x44`, `hyperdrive` at `+0x6c`. The
DAT file names are RCDATA resources 1700-1717, loaded by `FUN_005674e0`; each
file's header gives the family range its records cover.

`scripts/derive_record_types.py` turns the dat-dumper layouts
(`tools/dat-dumper/src/types`) into `generated/record-fields.tsv` (18 record
types, 300 fields; classes spanning several files get the shared fields:
`ShipRecord`, `UnitRecord`, `AnyFacilityRecord`, `PersonnelRecord`,
`DatRecord`) and maps every class with a family to its record type in
`generated/class-records.tsv`. `ApplyRecordTypes.java` creates the record
structures and types the `ClassRecord` field of 66 class structures, so
`this->ClassRecord->hull` reads by name. Run it after `ApplyClassTypes.java`,
which rebuilds the class structures without it.

The game reads records through few, small getters rather than copying
values into the objects, so this gave names, not fields: about 170 record
reads in the whole program, and `generated/record-getter-names.tsv` (21
getters and their thunks). One old name was wrong: `0x502f60` returns
CAPSHPSD `gravity_well_projector` or FIGHTSD `bombardment_defense`, not a
bombardment value. Some getters are shared code: `0x520b80` (`+0x60`) and
`0x520ba0` (`+0x68`) sit in the vtables of ships, troops and facilities,
whose records hold different fields there, so their names stay
caller-specific. `DumpThisCalls.java` now also reports `load:<off>`, ECX
loaded from a field of `this`; the 198 `load:2c` calls are AI planners,
whose `+0x2c` is not a class record.

## Scholar Documents (7 analysis docs, 6,049 lines)

| Document | Lines | What It Covers |
|----------|-------|----------------|
| `notes/annotated-functions.md` | 1,662 | Struct field layouts (+0x60 hull, +0x64 shield nibbles, +0x96 regiment strength, +0xac alive flag), renamed variables, 50 event IDs (0x127–0x370), game rules |
| `notes/modders-taxonomy.md` | 805 | 10 game systems mapped for total conversion mods (Yuuzhan Vong, Thrawn's Revenge, KOTOR). Per-system function addresses, GNPRTB parameters, mod guidance |
| `notes/rust-implementation-guide.md` | 1,267 | Maps decompiled C to Open Rebellion's stateless `advance()` pattern. `CombatSystem::resolve_space()`, `GnprtbParams`, `MstbTable`, 15 missing CapitalShipClass fields |
| `notes/cpp-class-hierarchy.md` | 445 | CRebObject → CNotifyObject → CCombatUnit hierarchy. 19 vtable slots, 6 vtable pointer constants, field layouts, setter-notify-event pattern |
| `notes/entity-system.md` | 668 | Characters (8 enhanced skills, Force/Jedi 6-tier, betrayal), game objects (5 destruction variants), fleets (4 events), factions (Alliance/Empire/Neutral bit encoding) |
| `notes/mission-event-cookbook.md` | 724 | 9+ mission types (FUN_0050d5a0 13-case switch), 4 story event chains (Dagobah, Vader's Palace, Bounty Hunters, Jabba), event ID registry |
| `notes/economy-systems.md` | 478 | Resources (energy/material at +0x5c–0x68), 5 ControlKind states, uprising tables (UPRIS1TB/2TB), blockade manufacturing halt, repair formulas |

## Combat Subsystem (3 dedicated docs)

| Document | Subsystem | Key Functions |
|----------|-----------|---------------|
| `notes/space-combat.md` | Space combat — 7-phase auto-resolve pipeline | FUN_00549910, FUN_00544030, FUN_005443f0 |
| `notes/ground-combat.md` | Ground combat — troop iteration + per-unit resolution | FUN_00560d50, FUN_004ee350, FUN_005617b0 |
| `notes/bombardment.md` | Orbital bombardment — Euclidean distance formula | FUN_00556430, FUN_0055d8c0, FUN_0055d860 |

## AI Pipeline (6 core functions fully traced)

| # | Function | Purpose | Lines | Status in Open Rebellion |
|---|----------|---------|-------|--------------------------|
| 1 | FUN_00519d00 | Galaxy-wide system bucketing (7 categories) | 252 | DONE — evaluate_galaxy_state() + ratio scoring |
| 2 | FUN_00537180 | Primary fleet deployment (per-system iteration) | 381 | AUGMENTED — per-fleet scoring with 4 factors |
| 3 | FUN_005385f0 | Secondary deployment (redistribution) | 252 | DONE — aggression-scaled redistribution |
| 4 | FUN_00502020 | Garrison strength assessment | 897 | DONE — ships + troops + facilities |
| 5 | FUN_00508250 | Pre-dispatch validation (18 boolean checks) | ~200 | DONE — can_dispatch() with 6 checks |
| 6 | FUN_00520580 | Movement order issuance | ~300 | DONE — with already_moving dedup |

## Key Discoveries

- **111 GNPRTB parameters mapped**: 34 general (28 base + 6 per-side) + 77 combat (25 base + 52 per-side). These are the "knobs" that control game difficulty and balance.
- **Bombardment formula**: `damage = sqrt((atk[0]-def[0])^2 + (atk[1]-def[1])^2) / GNPRTB[0x1400]`
- **Hull and squad_size share offset +0x60** — polymorphism by vtable, not separate structs
- **Shield/weapon recharge packed into 4-bit nibbles** at offset +0x64
- **C++ class hierarchy**: CRebObject → CNotifyObject → CCombatUnit/CCharacter/CStarSystem — all combat dispatched via vtable
- **AI is omniscient** — no fog-of-war check in FUN_00519d00 (galaxy evaluation)
- **Turn processing**: FUN_004927c0 (9K lines) is the master tick function — research dispatch, fleet orders, manufacturing, event processing

## Ghidra Scripts (targeted Python and Java scripts)

| Script | Purpose |
|--------|---------|
| `FindAllFunctions.py` | x86 prologue scanner — finds all function entry points |
| `DumpAllGameFunctions.py` | Exhaustive catalog of 4,938 functions with referenced strings |
| `DumpStrings.py` | Keyword string search → file output |
| `DumpCombatXrefs.py` | String → function cross-reference tracer |
| `DumpCallers.py` | Direct caller finder for a target function |
| `DumpCombatRegion.py` | Function listing in combat address range |
| `FindCombatMath.py` | Pattern search for combat math operations |
| `DumpGNPRTBXrefs.py` | GNPRTB parameter → function tracer |
| `DecompileTargets.py` | Decompile an explicit address list with PyGhidra/Jython-enabled installs |
| `DecompileTargets.java` | Run the same bounded decompilation in standard Ghidra 12 headless installs |
| `DumpScalars.py` | Emit typed scalar values at explicit addresses with PyGhidra/Jython-enabled installs |
| `DumpScalars.java` | Emit the same scalar values in standard Ghidra 12 headless installs |
| `DumpReferences.py` | Emit references to explicit functions or data addresses |
| `DumpInstructions.py` | Emit bounded instruction listings around a target address |
| `ListFunctionsRange.py` | List functions in one bounded address range |
| `DumpPointerTable.py` | Decode a bounded pointer table with referenced symbols |

These targeted probes support reproducible interface work without checking
in the saved Ghidra database or generated decompilation corpus. Other local
scratch scripts remain ignored until separately reviewed.

For P57B2B3, Ghidra 11.3.2 headless ran with OpenJDK 21 and an isolated
temporary user home. The bounded decompilation of
[`FUN_005a9030`](notes/FUN_005a9030.c), its callers, and placement scalars
recovered exact tactical participant X slots and faction lanes without writing
to the saved project.

For P58F8, Ghidra 12.1.3 recovered the maneuver-state bonus, stationary
constructor direction state, effective-power velocity, and millisecond
position integration. See
[`tactical-maneuver-movement.md`](notes/tactical-maneuver-movement.md).

## Decompiled Functions by Game System

| System | Address Range | Functions | Key Entry Points |
|--------|--------------|-----------|-----------------|
| Game init / CRT | 0x401000–0x403e90 | ~100 | entry, __security_init_cookie |
| Galaxy map (GDI) | 0x422000–0x43a000 | ~50 | FUN_00422ce0 (11K), FUN_00433e40 (6K) |
| UI dialogs | 0x43a000–0x470000 | ~200 | FUN_0044c630 (6K), FUN_004665f0 (6K) |
| Turn processing | 0x490000–0x4a0000 | ~50 | FUN_004927c0 (9K master tick) |
| Characters | 0x4ee000–0x4f4000 | ~80 | Enhanced skills, Force system, loyalty |
| Missions | 0x4f4000–0x515000 | ~120 | FUN_0050d5a0 (13-case switch) |
| AI system | 0x515000–0x540000 | ~150 | 6-function pipeline (see table above) |
| Space combat | 0x540000–0x560000 | ~100 | 7-phase pipeline, CombatPhaseFlags |
| Ground combat | 0x560000–0x570000 | ~40 | Troop iteration, regiment damage |
| Economy | 0x570000–0x590000 | ~60 | Manufacturing, resources, blockade |
| Events | 0x590000–0x5a0000 | ~40 | Scripted chains, condition/action eval |
| DirectPlay (net) | 0x5a0000–0x5b0000 | ~30 | Session management, peer-to-peer |
| MSVC runtime | 0x5b0000+ | ~4,000 | CRT, STL, exception handling |

## Directory Structure

```
ghidra/
├── README.md                     ← you are here
├── INDEX.md                      # Detailed project index
├── Open Rebellion Ghidra.gpr     # Ghidra project file (not tracked)
├── Open Rebellion Ghidra.rep/    # Ghidra project data (not tracked)
├── notes/
│   ├── INDEX.md                  # Master index of all notes
│   ├── FUNCTION_INDEX.md         # Function catalog
│   ├── 7 analysis .md files      # Scholar documents (see table above)
│   ├── 3 combat .md files        # Combat subsystem docs
│   ├── 4 review .md files        # Internal review notes
│   └── FUN_*.c files             # Partial pseudocode export; some files are empty
└── scripts/
    └── 14 tracked .py files      # Broad analysis plus bounded UI probes
```

## How to Use

1. Open Ghidra: `ghidra` (alias)
2. Open project: `Open Rebellion Ghidra.gpr`
3. Double-click REBEXE.EXE in Program Trees
4. Navigate to function: Go → Address → `0x00519d00`
5. GhidraMCP plugin: `curl -X POST http://127.0.0.1:8080/decompile -d "FUN_ADDR"`
6. Jython scripts: Window → Jython → `exec(open("path/to/script.py").read())`

## Relationship to Open Rebellion

The decompiled code is the ground truth for the reimplementation. Every simulation system in `crates/rebellion-core/src/` is ported from specific decompiled functions. The `agent_docs/systems/ai-parity-tracker.md` maps each original function to our Rust implementation with DONE/AUGMENTED/PARTIAL/MISSING status.

The `ghidra/` directory is gitignored by default because it contains binary
project files and non-redistributable decompilation output. Bounded reviewed
notes and scripts may be force-added when they are necessary provenance. The
tracked reference for agents is `agent_docs/ghidra-re.md`.

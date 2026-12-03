#!/usr/bin/env python3
"""Derive the class-record struct types from the dat-dumper record layouts.

Every game object keeps a pointer to its class record at `+0x2c`
(`GameObj_LoadWithClassRecord` looks it up by the object's family, vtable
slot `+4`, and the saved id). A class record is the *SD.DAT record placed
at `+0x28`: CAPSHPSD `maintenance_cost` (DAT `0x24`) is read at `+0x4c`
(`UnitClass_GetMaintenanceCost`), MJCHARSD `is_alliance`/`is_empire` (DAT
`0x18`/`0x1c`) at `+0x40`/`+0x44` (`Character_GetExclusiveSide`), and
CAPSHPSD/FIGHTSD `hyperdrive` (DAT `0x44`) at `+0x6c` (build-delivery.md).

Each *SD.DAT header gives the family range its records cover (CAPSHPSD
`0x14..0x1c`). A class's family is the constant its slot `+4` returns; a
class whose own and descendants' families all fall in files that share one
record layout gets that record type. Fields common by name and offset to
every layout form `DatRecord`; a class spanning several layouts gets the
fields they share (`ShipRecord` for capital ships and fighters, and so on).

Output:
  record-fields.tsv  record, offset (in memory), size, name, dat files
  class-records.tsv  class, record, families (every class with a family;
                     ApplyRecordTypes.java skips those without a structure)

Usage: derive_record_types.py DAT_DUMPER_TYPES_DIR GENERATED_DIR DECOMPILED_DIR
"""
import collections
import csv
import pathlib
import re
import sys

types_dir, generated, decompiled = map(pathlib.Path, sys.argv[1:4])
HEADER = 0x28

# File, family range [low, high) from the file's header, layout module:struct.
FILES = [
    ("FLEETSD", 0x08, 0x10, "fleets_seed:FleetSeedEntry"),
    ("TROOPSD", 0x10, 0x14, "troops:Troop"),
    ("CAPSHPSD", 0x14, 0x1C, "capital_ships:CapitalShip"),
    ("FIGHTSD", 0x1C, 0x20, "fighters:Fighter"),
    ("ALLFACSD", 0x20, 0x22, "all_facilities:AllFacilitiesEntry"),
    ("DEFFACSD", 0x22, 0x28, "defense_facilities:DefenseFacility"),
    ("MANFACSD", 0x28, 0x2C, "manufacturing_facilities:ManufacturingFacility"),
    ("PROFACSD", 0x2C, 0x30, "manufacturing_facilities:ManufacturingFacility"),
    ("MJCHARSD", 0x30, 0x38, "major_characters:CharacterEntry"),
    ("MNCHARSD", 0x38, 0x3C, "major_characters:CharacterEntry"),
    ("SPECFCSD", 0x3C, 0x40, "special_forces:SpecialForce"),
    ("MISSNSD", 0x40, 0x80, "missions:Mission"),
    ("SECTORSD", 0x80, 0x90, "sectors:Sector"),
    ("SYSTEMSD", 0x90, 0x98, "systems:StarSystem"),
    ("ABODESD", 0x98, 0xA0, "entity_table:EntityEntry"),
    ("MANMGRSD", 0xA0, 0xB0, "entity_table:EntityEntry"),
    ("UNIQUESD", 0xF0, 0xFF, "entity_table:EntityEntry"),
]
RECORD_NAMES = {
    "fleets_seed:FleetSeedEntry": "FleetRecord",
    "troops:Troop": "TroopRecord",
    "capital_ships:CapitalShip": "CapShipRecord",
    "fighters:Fighter": "FighterRecord",
    "all_facilities:AllFacilitiesEntry": "AllFacilityRecord",
    "defense_facilities:DefenseFacility": "DefenseFacilityRecord",
    "manufacturing_facilities:ManufacturingFacility": "FacilityRecord",
    "major_characters:CharacterEntry": "CharacterRecord",
    "special_forces:SpecialForce": "SpecialForceRecord",
    "missions:Mission": "MissionRecord",
    "sectors:Sector": "SectorRecord",
    "systems:StarSystem": "SystemRecord",
    "entity_table:EntityEntry": "EntityRecord",
}
SIZES = {"u32": 4, "i32": 4, "u16": 2, "i16": 2, "u8": 1, "i8": 1}


def layout(key):
    module, struct = key.split(":")
    src = (types_dir / f"{module}.rs").read_text()
    body = re.search(rf"pub struct {struct}\s*\{{(.*?)\n\}}", src, re.S).group(1)
    fields, offset = [], 0
    for name, kind in re.findall(r"pub (\w+):\s*(\w+),", body):
        fields.append((HEADER + offset, SIZES[kind], name))
        offset += SIZES[kind]
    return fields


layouts = {key: layout(key) for _, _, _, key in FILES}
common = set(layouts[FILES[0][3]])
for fields in layouts.values():
    common &= set(fields)
records = {RECORD_NAMES[k]: v for k, v in layouts.items()}
records["DatRecord"] = sorted(common)
files_of = collections.defaultdict(list)
for name, _, _, key in FILES:
    files_of[RECORD_NAMES[key]].append(name)
files_of["DatRecord"] = ["all"]


def rows(name):
    return list(csv.DictReader(open(generated / name), delimiter="\t"))


classes = {r["vtable"]: r for r in rows("classes.tsv")}
children = collections.defaultdict(list)
for v, r in classes.items():
    children[r["parent_vtable"]].append(v)


def family(function):
    """The constant a slot +4 function returns, or None."""
    try:
        text = (decompiled / f"FUN_{function}.c").read_text()
    except FileNotFoundError:
        return None
    body = text[text.find("{"):]
    returns = re.findall(r"return (0x[0-9a-f]+|\d+);", body)
    return int(returns[0], 0) if len(returns) == 1 and body.count(";") <= 2 else None


own = {}
for r in rows("class-slots.tsv"):
    if int(r["slot"], 16) == 4:
        own[r["vtable"]] = family(r["function"])


def record_of(fam):
    for _, low, high, key in FILES:
        if low <= fam < high:
            return RECORD_NAMES[key]
    return None


def families(v):
    out = {own[v]} if own.get(v) is not None else set()
    for child in children[v]:
        out |= families(child)
    return out


SHARED_NAMES = {
    frozenset({"CapShipRecord", "FighterRecord"}): "ShipRecord",
    frozenset({"TroopRecord", "CapShipRecord", "FighterRecord"}): "UnitRecord",
    frozenset({"AllFacilityRecord", "DefenseFacilityRecord", "FacilityRecord"}): "AnyFacilityRecord",
    frozenset({"CharacterRecord", "SpecialForceRecord"}): "PersonnelRecord",
}


def shared(kinds):
    """The fields every layout in `kinds` has at the same offset."""
    fields = set.intersection(*(set(records[k]) for k in kinds))
    name = SHARED_NAMES.get(kinds, "DatRecord")
    if name != "DatRecord":
        records[name] = sorted(fields)
        files_of[name] = sorted({f for k in kinds for f in files_of[k]})
    return name


with open(generated / "class-records.tsv", "w") as out:
    out.write("class\trecord\tfamilies\n")
    for v, r in sorted(classes.items(), key=lambda x: x[1]["class"]):
        fams = families(v)
        if not fams:
            continue
        kinds = frozenset(record_of(f) for f in fams)
        if None in kinds:
            continue  # a family outside the *SD.DAT files: not a class-record owner
        record = next(iter(kinds)) if len(kinds) == 1 else shared(kinds)
        out.write(f"{r['class']}\t{record}\t{' '.join(f'{f:#x}' for f in sorted(fams))}\n")

with open(generated / "record-fields.tsv", "w") as out:
    out.write("record\toffset\tsize\tname\tdat\n")
    for record, fields in records.items():
        for offset, size, name in fields:
            out.write(f"{record}\t{offset:#x}\t{size}\t{name}\t{' '.join(files_of[record])}\n")

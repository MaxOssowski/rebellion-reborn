---
title: "REBEXE.EXE — Annotated Function Reference"
description: "Cross-referenced annotated function catalog from Ghidra decompilation"
category: "ghidra"
created: 2026-03-13
updated: 2026-12-01
---

# REBEXE.EXE — Annotated Function Reference

Generated from Ghidra decompilation of REBEXE.EXE (Star Wars Rebellion 1998, LucasArts).
Cross-referenced with: combat-formulas.md, space-combat.md, ground-combat.md, bombardment.md.

Entity family byte quick reference (from `id >> 0x18`; corrected 2026-11-22
from the DAT files, see `entity-system.md`; the old list shifted the labels.
On 2026-12-01 the sections were re-read against our decompile
(`rebexe-decompile/decompiled-typed`) and the readings built on the old
labels were removed):
- `0x08-0x0f` — Fleets
- `0x10-0x13` — Regiments
- `0x14-0x1b` — Capital ships (`0x18` the Death Star)
- `0x1c-0x1f` — Fighter squadrons
- `0x30-0x3b` — Characters (major `0x30..0x37`, minor `0x38..0x3b`)
- `0x3c-0x3f` — Special forces
- `0x40-0x7f` — Missions (MISSNSD): `0x71` Dagobah, `0x72` Vacation /
  Sabbatical, `0x73` Pickup (tested in FUN_00544130 and FUN_005445d0).
- `0x90-0x98` — Star Systems

---

## Struct Layout: Object Fields Used Below

Fields read by the functions in this note (re-read 2026-12-01; the March
2026 combat names for `+0x50`, `+0x58`, `+0x78`, `+0x96`, `+0xac` and
`+0xb0` are replaced):

| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x00` | `void*` | vtable | C++ vtable pointer |
| `+0x1c` | `void*` | container | the object holding this one (FUN_004f6b50) |
| `+0x24` | `uint` | side bits | `& 0xc0`: `0x80` the Empire (FUN_005617b0) |
| `+0x50` | `uint` | flags | bit 0 usable; mask `0x8` destroyed (`character-command.md`); mask `0x1000` autorouting (FUN_005439b0, `final-battle.md`) |
| `+0x58` | `uint` | MissionMgr `Flags58` | story flags, see the next table |
| `+0x60` | `int` | hull_current | Current hull / squad size (int for ships, int for squadrons) |
| `+0x66` | `short` | loyalty_current | Character loyalty (0-100) |
| `+0x68` | DatId | mission key | character: the mission it is on (FUN_0042d170) |
| `+0x78` | `byte` | Role `Flags78` | `0x80` OnMission, `0x40` Adrift, `0x10` CanResignFromMission, `0x8` mission resign request (FUN_00534640) |
| `+0x8a` | `short` | enhanced_loyalty | EnhancedLoyalty bonus value (0-100 clamped, also 0-0x7fff raw) |
| `+0x96` | `short` | CommandKind | character command, 0 none (FUN_004ee350, `character-command.md`) |
| `+0x9a` | `short` | hyperdrive_modifier | Mission hyperdrive speed bonus (Han Solo) |
| `+0xac` | `byte` | captured | character: bit 0 set when captured (FUN_005439b0, FUN_005442f0) |
| `+0xb0` | `byte` | Luke's flags | mask `0x2` his FinalBattleReady (FUN_00544da0, `final-battle.md`) |

### Character Struct Additional Fields

| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x66` | `short` | loyalty | Base loyalty skill (0-100) |
| `+0x8a` | `short` | enhanced_loyalty | EnhancedLoyalty mission bonus |
| `+0x9a` | `short` | hyperdrive_mod | MissionHyperdriveModifier (Han Solo) |

### Capital Ship Struct Additional Fields

| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x60` | `int` | hull_damage | Current hull damage value |
| `+0x64` | `uint` | shield_weapon_packed | Packed field: bits 0-3 = shield_recharge_allocated, bits 4-7 = weapon_recharge_allocated |

Note: offset `+0x64` decimal is `0x40` hex = 64 decimal. The code uses `*(uint*)((int)this + 100)` which is decimal 100 = 0x64.

---

## Struct Layout: MissionMgr Story Flags (`+0x58`)

The object the March 2026 reading called the "space combat state" is the
mission manager (`MissionMgr`). Each setter calls
`FUN_0053a640(mask, value, &Flags58)`; on a change it syncs both side
copies and calls a hook slot (`final-battle.md` names the hooks):

| Mask | Flag | Setter | Hook slot |
|------|------|--------|-----------|
| `0x4` | LukeDagobah | FUN_00543b60 | `+0x1c4` |
| `0x20` | LukePalace | FUN_00543bd0 | `+0x1c8` |
| `0x40` | HanCapturedAtPalace | FUN_00543c40 | `+0x1cc` |
| `0x80` | LeiaPalace | FUN_00543cb0 | `+0x1d0` |
| `0x100` | ChewbaccaPalace | FUN_00543d20 | `+0x1d4` |
| `0x200` | DarthPickup | FUN_00543d90 | `+0x1d8` |
| `0x400` | DarthToLukeFinalBattle | FUN_00543e00 | `+0x1dc` |
| `0x800` | DarthToEmperorFinalBattle | FUN_00543e70 | `+0x1e0` |
| `0x1000` | FinalBattleReady | FUN_00543ee0 | `+0x1e4` |
| `0x2000` | FinalBattle | FUN_00543f50 | `+0x1e8` |

`LukeDagobahRequired` (tested by FUN_00544030) is another `Flags58` bit;
its mask is not read here.

---

## FUN_0053a000 — Entity Validity Check

**Purpose**: Validates that `this` is a live, valid entity object. Returns 0 if the entity is in an invalid/dead state. Used as the entry guard in virtually every setter function.

**Called by**: All validate/setter functions before doing any work.

**Pattern**: `bVar2 = FUN_0053a000((int)this); iVar3 = CONCAT31(extraout_var, bVar2); if (iVar3 != 0) { ... }`

The `CONCAT31` + `extraout_var` pattern is Ghidra's way of expressing x86 `movsx`/sign-extension of a bool into a 32-bit int for comparison against zero.

---

## FUN_0053a010 — Entity Validity Check (Notification Path)

**Purpose**: Same as FUN_0053a000 but used by notification-dispatch functions (the ones that fire events without a range-check step). Slightly different signature (likely checks a different validity bit).

**Called by**: All `*_notif` functions (hull damage notif, force notif, etc.)

---

## FUN_0053fc90 — Range Validator

**Purpose**: `validate_range(value, min, max)` — checks that a value falls within [min, max]. Returns 0 if out of range.

**Signature**: `int FUN_0053fc90(int value, int min, int max)`

**Used by**: All validate functions for their range check step.

**Key calls**:
- `FUN_0053fc90(param_1, 0, 100)` — validates 0-100 range (loyalty, force percentages)
- `FUN_0053fc90(param_1, 0, iVar3)` — validates 0 to entity-defined max (hull, squad size)
- `FUN_0053fc90(param_1, 0, param_1)` — validates non-negative (CommandKind, hyperdrive)

---

## FUN_0053e0f0 — Secondary Clamp

**Purpose**: Secondary clamp `clamp(value, min, 0x7fff)`. Applied after `FUN_0053fc90` in loyalty and enhanced loyalty functions to ensure the raw value never exceeds `0x7fff` (32767), likely for the underlying `short` storage.

**Called by**: FUN_004ee030 (enhanced loyalty), FUN_005341a0 (loyalty validate)

---

## FUN_00539fd0 — Side Observer Getter

**Purpose**: `get_side_copy(this, side)` — returns the object's copy for side 1 or 2 (the per-side views, `per-side-object-views.md`). Setters sync both copies through it; FUN_0050d5a0 pushes into one.

**Signature**: `void* FUN_00539fd0(void* this, int side)`

**Pattern seen in all setter functions**:
```c
pvVar4 = FUN_00539fd0(this, 1);  // side 1's copy
FUN_005023b0(pvVar4, context);   // sync it
pvVar4 = FUN_00539fd0(this, 2);  // side 2's copy
FUN_005023b0(pvVar4, context);   // sync it
```

---

## FUN_00501490 — Hull Damage Validator / Setter

**File**: Likely `capship.cpp` or `combat.cpp`
**Called by**: FUN_00501ae0, FUN_00501b70 (not traced)
**Calls**:
- FUN_0053a000 (validity check)
- vtable `*this+0x248` (get max hull — returns string for "Invalid_HullValueDamage_value_")
- FUN_0053fc90 (range check: 0 to max_hull)
- FUN_00539fd0 (get side observers)
- FUN_005023b0 (dispatch hull damage notification to each side)
- vtable `*this+0x29c` (fire damage change event: old_hull, new_hull, context)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x60` | `int` | hull_current | Read old value, write new value |
| vtable `+0x248` | `code*` | get_max_hull | Returns the maximum hull value for range check |
| vtable `+0x29c` | `code*` | on_hull_changed | Event: (old_value, new_value, context) |

### Pseudocode (annotated)
```c
int set_hull_damage(void* ship, int new_hull, void* context) {
    if (!is_valid(ship)) return 0;

    int max_hull = vtable[ship, 0x248]("Invalid_HullValueDamage_value_");
    int valid = range_check(new_hull, 0, max_hull);

    if (valid && ship->hull_current != new_hull) {
        int old_hull = ship->hull_current;
        ship->hull_current = new_hull;

        notify_side(get_observer(ship, 1), context);  // side 1 copy
        notify_side(get_observer(ship, 2), context);  // side 2 copy

        vtable[ship, 0x29c](old_hull, ship->hull_current, context);
    }
    return valid;
}
```

### Game Rules Extracted
- Hull value has a per-entity maximum (read from vtable, not a global constant)
- Hull damage of 0 is valid (dead ship = 0 hull)
- Both sides are notified on every hull change
- The change is only applied and broadcast if `new_hull != current_hull` (no-op guard)
- Error string `"Invalid_HullValueDamage_value_"` confirms this is the hull damage setter

---

## FUN_00501510 — Shield Recharge Rate Validator / Setter

**File**: Likely `capship.cpp`
**Called by**: FUN_0040cfc0, FUN_00501c50 (not traced)
**Calls**:
- FUN_0053a000 (validity check)
- FUN_00500670 (get max shield recharge — returns the 4-bit max, likely 15)
- FUN_0053fc90 (range check: 0 to max)
- FUN_00539fd0 (get side observers)
- FUN_00502430 (dispatch shield recharge notification)
- vtable `*this+0x2a0` (fire shield recharge change event)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x64` (decimal 100) | `uint` | shield_weapon_packed | Bits 0-3 = shield_recharge_allocated |

### Pseudocode (annotated)
```c
int set_shield_recharge(void* ship, uint new_rate, void* context) {
    if (!is_valid(ship)) return 0;

    int max_rate = get_max_shield_recharge();  // FUN_00500670, likely returns 15
    int valid = range_check(new_rate, 0, max_rate);

    if (valid) {
        uint old_rate = ship->shield_weapon_packed & 0xf;  // low 4 bits
        if (old_rate != new_rate) {
            // Write only the low 4 bits, preserving high bits
            ship->shield_weapon_packed = (new_rate ^ old_rate) & 0xf ^ ship->shield_weapon_packed;

            notify_side(get_observer(ship, 1), context);
            notify_side(get_observer(ship, 2), context);

            vtable[ship, 0x2a0](old_rate, ship->shield_weapon_packed & 0xf, context);
        }
    }
    return valid;
}
```

### Game Rules Extracted
- Shield recharge rate is stored in the **low 4 bits** of the packed field at offset +0x64 (decimal 100)
- Max value is 4 bits = 15 max. This matches the in-game 0-15 power allocation system
- The XOR-masking write `(new ^ old) & 0xf ^ packed` is a textbook read-modify-write for bitfields
- Shield recharge allocation and weapon recharge allocation coexist in the same 32-bit word

---

## FUN_005015a0 — Weapon Recharge Rate Validator / Setter

**File**: Likely `capship.cpp`
**Called by**: FUN_0040cfc0, FUN_00501c50 (not traced)
**Calls**:
- FUN_0053a000 (validity)
- FUN_00500670 (get max weapon recharge)
- FUN_0053fc90 (range check)
- FUN_00539fd0 (observers)
- FUN_005024c0 (dispatch weapon recharge notification)
- vtable `*this+0x2a4` (fire weapon recharge change event)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x64` (decimal 100) | `uint` | shield_weapon_packed | Bits 4-7 = weapon_recharge_allocated |

### Pseudocode (annotated)
```c
int set_weapon_recharge(void* ship, uint new_rate, void* context) {
    if (!is_valid(ship)) return 0;

    int max_rate = get_max_weapon_recharge();
    int valid = range_check(new_rate, 0, max_rate);

    if (valid) {
        uint old_rate = (ship->shield_weapon_packed >> 4) & 0xf;  // bits 4-7
        if (old_rate != new_rate) {
            // Write bits 4-7, preserve all others
            ship->shield_weapon_packed = (new_rate & 0xf) << 4 | (ship->shield_weapon_packed & 0xffffff0f);

            notify_side(get_observer(ship, 1), context);
            notify_side(get_observer(ship, 2), context);

            vtable[ship, 0x2a4](old_rate, (ship->shield_weapon_packed >> 4) & 0xf, context);
        }
    }
    return valid;
}
```

### Game Rules Extracted
- Weapon recharge rate lives in **bits 4-7** of the same packed field as shield recharge
- Same 4-bit (0-15) range as shield recharge
- Shield and weapon share a single 32-bit word: `[......WW|WWSSSS]` (high bits unknown)
- vtable slot +0x2a4 vs +0x2a0 for shield: these are distinct event types

### Cross-Reference: Packed Field Structure at +0x64
```
Bit layout of *(uint*)((int)ship + 100):
  bits  0- 3: shield_recharge_allocated   (FUN_00501510)
  bits  4- 7: weapon_recharge_allocated   (FUN_005015a0)
  bits  8-31: unknown (preserved by both)
```

---

## FUN_005032c0 — Squad Size Damage Validator / Setter

**File**: Likely `fighter.cpp` or `squadron.cpp`
**Called by**: FUN_00503370, FUN_00503400 (not traced)
**Calls**:
- FUN_0053a000 (validity)
- vtable `*this+0x244` (get max squad size — same pattern as hull, returns string "Invalid_SquadSizeDamage_value_")
- FUN_0053fc90 (range check)
- FUN_00539fd0 (observers)
- FUN_005037f0 (dispatch squad size damage notification)
- vtable `*this+0x260` (fire squad size change event)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x60` | `int` | squad_size_current | Shares offset with hull_current — different object type |
| vtable `+0x244` | `code*` | get_max_squad_size | Returns max size for range check |
| vtable `+0x260` | `code*` | on_squad_changed | Event: (old_size, new_size, context) |

### Pseudocode (annotated)
```c
int set_squad_damage(void* squadron, int new_size, void* context) {
    if (!is_valid(squadron)) return 0;

    int max_size = vtable[squadron, 0x244]("Invalid_SquadSizeDamage_value_");
    int valid = range_check(new_size, 0, max_size);

    if (valid && squadron->squad_size_current != new_size) {
        int old_size = squadron->squad_size_current;
        squadron->squad_size_current = new_size;

        notify_side(get_observer(squadron, 1), context);
        notify_side(get_observer(squadron, 2), context);

        vtable[squadron, 0x260](old_size, squadron->squad_size_current, context);
    }
    return valid;
}
```

### Game Rules Extracted
- Fighter squadrons use offset `+0x60` for their "size" (same offset as hull in capital ships)
- Max squad size is entity-defined (per class in FIGHTSD.DAT, read from vtable)
- Squad size 0 = squadron destroyed
- vtable offset `+0x260` vs `+0x29c` for hull: distinguishable by vtable slot
- The error string `"Invalid_SquadSizeDamage_value_"` is at `0x006a97e0`

### Cross-Reference with FUN_00501490 (Hull)
Both hull and squad use `+0x60` for current value — this confirms hull (ships) and size (squadrons) are the same field, polymorphically interpreted by object type.

---

## FUN_004ee030 — Enhanced Loyalty Validator / Setter

**File**: Likely `character.cpp`
**Called by**: EnhancedLoyalty mission outcome handler
**Calls**:
- FUN_0053a000 (validity)
- FUN_0053fc90 (range check: 0 to 100)
- FUN_0053e0f0 (secondary clamp: 0 to 0x7fff)
- FUN_00539fd0 (observers)
- FUN_004f0190 (dispatch EnhancedLoyalty notification)
- vtable `*this+0x318` (fire loyalty change event)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x8a` | `short` | enhanced_loyalty | 16-bit signed, 0-100 clamped, also raw-clamped to 0x7fff |
| vtable `+0x318` | `code*` | on_enhanced_loyalty_changed | Event: (old_value, new_value, context) |

### Pseudocode (annotated)
```c
int set_enhanced_loyalty(void* character, int new_loyalty, void* context) {
    if (!is_valid(character)) return 0;

    int valid = range_check(new_loyalty, 0, 100);
    clamp(new_loyalty, 0, 0x7fff);  // secondary safety clamp for short storage

    if (valid && character->enhanced_loyalty != new_loyalty) {
        short old_loyalty = character->enhanced_loyalty;
        character->enhanced_loyalty = (short)new_loyalty;

        notify_side(get_observer(character, 1), context);
        notify_side(get_observer(character, 2), context);

        vtable[character, 0x318](old_loyalty, character->enhanced_loyalty, context);
    }
    return valid;
}
```

### Game Rules Extracted
- EnhancedLoyalty is stored as a `short` (16-bit) at offset `+0x8a`
- Valid range: 0-100 (percentage)
- Secondary 0x7fff clamp guards against short overflow (belt-and-suspenders)
- This is the **mission bonus loyalty** field, not the base loyalty — distinct from FUN_005341a0
- vtable slot +0x318 distinguishes this from the base loyalty notifier at +0x238

---

## FUN_005341a0 — Base Loyalty Validator / Setter

**File**: Likely `character.cpp`
**Called by**: Loyalty change events (diplomacy missions, betrayal)
**Calls**:
- FUN_0053a000 (validity)
- FUN_0053fc90 (range check: 0 to 100)
- FUN_0053e0f0 (secondary clamp: 0 to 0x7fff)
- FUN_00539fd0 (observers)
- FUN_00535380 (dispatch LoyaltyNotif)
- vtable `*this+0x238` (fire loyalty change event)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x66` | `short` | loyalty_base | Base loyalty skill, 0-100 |
| vtable `+0x238` | `code*` | on_loyalty_changed | Event: (old_value, new_value, context) |

### Game Rules Extracted
- Base loyalty at `+0x66` vs enhanced loyalty at `+0x8a` — two separate fields
- Both range-validated 0-100 with the same `0x7fff` secondary clamp
- vtable `+0x238` vs `+0x318`: base vs enhanced use different event slots

### Cross-Reference: Loyalty System Offsets
```
+0x66 — base loyalty         (FUN_005341a0, vtable +0x238)
+0x8a — enhanced loyalty     (FUN_004ee030, vtable +0x318)
```

---

## FUN_004ee470 — Hyperdrive Modifier Setter (Han Solo Speed Bonus)

**File**: Likely `character.cpp`
**Notif string**: `MissionHyperdriveModifier`
**Called by**: Mission outcome when Han Solo completes a mission with hyperdrive bonus
**Calls**:
- FUN_0053a000 (validity)
- FUN_0053fc90 (range check: 0 to param_1 — self-bounded, non-negative check only)
- FUN_00539fd0 (observers)
- FUN_004f0610 (dispatch HyperdriveModifier notification)
- vtable `*this+0x338` (fire hyperdrive modifier change event)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x9a` | `short` | hyperdrive_mod | Mission speed modifier, 16-bit signed |
| vtable `+0x338` | `code*` | on_hyperdrive_changed | Event: (old_value, new_value, context) |

### Pseudocode (annotated)
```c
int set_hyperdrive_modifier(void* character, int new_mod, void* context) {
    if (!is_valid(character)) return 0;

    int valid = range_check(new_mod, 0, new_mod);  // non-negative only (0 = min = max = new_mod)

    if (valid && character->hyperdrive_mod != new_mod) {
        short old_mod = character->hyperdrive_mod;
        character->hyperdrive_mod = (short)new_mod;

        notify_side(get_observer(character, 1), context);
        notify_side(get_observer(character, 2), context);

        vtable[character, 0x338](old_mod, character->hyperdrive_mod, context);
    }
    return valid;
}
```

### Game Rules Extracted
- `FUN_0053fc90(param_1, 0, param_1)`: passing value as both value and max — this is a **non-negative check only**, not a 0-100 clamp. The modifier has no upper bound other than short max.
- Stored as `short` at `+0x9a` — max 32767
- This is the `MissionHyperdriveModifier` bonus, applied to Han Solo's fleet movement speed
- vtable `+0x338` is specific to hyperdrive changes
- In `rebellion-core/movement.rs`: this value should be consulted when calculating `ticks_per_hop` for fleets containing Han Solo

---

## FUN_004ee350 — Character CommandKind setter

> **Re-read 2026-12-01:** the range check's message is "Invalid
> CommandKind value"; `+0x96` is the character's CommandKind
> (`character-command.md`), not a regiment strength. The earlier "ground
> combat" reading came from shifted family labels.

**Called by**: FUN_00560d50 (with 0, when the holder moves); the Command
orders in `character-command.md`
**Calls**:
- FUN_0053a000 (validity)
- FUN_0053fc90(value, 0, value) (rejects a negative value)
- FUN_00539fd0(1), FUN_00539fd0(2) with FUN_004f04f0 (sync both side copies)
- vtable `*this+0x330` (old, new, ctx) (the name prefix, FUN_004f17f0 per `character-command.md`)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `+0x96` | `short` | CommandKind | 0 none, 1 Commander, 2 Admiral, 3 General (`character-command.md`) |
| vtable `+0x330` | `code*` | on_command_kind_changed | called with the old and new values |

### Pseudocode (annotated)
```c
int set_command_kind(Character* c, int kind, void* ctx) {
    int ok = 0;
    if (is_valid(c))
        ok = FUN_0053fc90(kind, 0, kind);   // "Invalid CommandKind value"
    if (ok && c->command_kind != kind) {    // +0x96
        short old = c->command_kind;
        c->command_kind = (short)kind;
        FUN_004f04f0(side_copy(c, 1), ctx);
        FUN_004f04f0(side_copy(c, 2), ctx);
        c->vtable[0x330](old, c->command_kind, ctx);
    }
    return ok;
}
```

### Game Rules Extracted
- No upper bound is checked here.
- Only a change syncs the copies and calls slot `+0x330`.

---

## FUN_004f1e00 — Force Experience Notification Dispatcher

**File**: Likely `character.cpp` or `force.cpp`
**Notif string**: `CharacterForceNotif` / `Force`
**Called by**: Force-related events (Jedi training, Force use)
**Calls**:
- FUN_0053a010 (validity — notification path)
- FUN_004f8980 (dispatch notification: CharacterForceNotif, "Force", param_2, param_1, null, param_3)
- FUN_0053fcf0 (register event 0x1e1 = 481 decimal)

### Pseudocode (annotated)
```c
void fire_force_notification(void* character, uint4 new_value, uint4 old_value, int context) {
    if (!is_valid_for_notification(character)) return;

    dispatch_notification(character,
        "CharacterForceNotif",   // notification type
        "Force",                  // event name
        old_value, new_value,
        null, context);
    register_event(0x1e1, character, new_value, old_value, context);
}
```

### Game Rules Extracted
- Event ID `0x1e1` (481) = Force experience change event
- Uses FUN_004f8980 (the two-entity notification pattern: char + param)
- This is a pure notification dispatcher — the actual Force value modification happens upstream

---

## FUN_004f1ea0 — Force Training Notification Dispatcher

**File**: Likely `character.cpp` or `force.cpp`
**Notif string**: `CharacterForceTrainingNotif` / `ForceTraining`
**Called by**: Jedi training mission completion
**Calls**:
- FUN_0053a010 (validity)
- FUN_004f8980 (dispatch: CharacterForceTrainingNotif, "ForceTraining", param_2, param_1, null, param_3)
- FUN_0053fcf0 (register event 0x1e5 = 485 decimal)

### Game Rules Extracted
- Event ID `0x1e5` (485) = Force training event (distinct from 0x1e1 Force experience)
- Training and experience are separate event channels — the game tracks them independently
- Both use FUN_004f8980 but with different notification strings

### Event ID Map (Force System)
| Event ID | Hex | Notification String | Meaning |
|----------|-----|--------------------|----|
| 481 | 0x1e1 | CharacterForceNotif | Force attribute change |
| 485 | 0x1e5 | CharacterForceTrainingNotif | Training event |

---

## FUN_0058a3f0 — Force User Detection

**File**: Likely `force.cpp` or `mission.cpp`
**Called by**: Mission system when checking for Force-sensitive characters
**Calls**:
- FUN_00505190 (resolve entity pointer from ID)
- FUN_0055e4d0 (Force detection calculation)
- FUN_005897b0 (unknown post-detection call)
- FUN_00506e80 (check: is Jedi-trainable?)
- FUN_0055ff60 (secondary detection check)
- FUN_0058a530 (finalize detection result)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `piVar4[9] >> 6 & 3` | bits | force_potential_tier | 2-bit Force potential level (0-3) |
| `piVar4[0x23]` (short) | `short` | force_experience | Current Force experience |
| `pvVar3+0x8c` (short) | `short` | force_potential_raw | Raw Force potential of target character |
| `*(byte*)(piVar4+0x1e) & 1` | bit | is_unknown_jedi | Character is a Jedi but not yet discovered |
| `this+0x4c` | `uint` | detection_pending | Set to 1 when undiscovered Jedi is detected |

### Pseudocode (annotated)
```c
int detect_force_user(void* detection_context,
                      uint* detector_id, uint* target_id, int mission_ctx) {
    void* detector = resolve_entity(detector_id);
    int* target    = resolve_entity(target_id);

    if (!detector || !target) return 0;

    int potential_tier = target[9] >> 6 & 3;          // 2-bit Force potential level
    short force_xp     = (short)target[0x23];          // Force experience
    short target_pot   = *(short*)((char*)detector + 0x8c);  // detector's Force potential

    int detected = FUN_0055e4d0(potential_tier, force_xp, target_pot, &out1, &out2);
    if (!detected) return 0;

    FUN_005897b0();  // post-detection cleanup

    if (out1 != 0 && detector && target) {
        if (!(target[0x1e] & 1)) {
            // Target is Jedi but unknown — flag for discovery
            detection_context->detection_pending = 1;
        }

        bool jedi_trainable = is_jedi_trainable();
        bool secondary_check = FUN_0055ff60(target, detector, mission_ctx);

        if (FUN_0058a530(context, detector_id, target_id) && jedi_trainable && secondary_check) {
            return 1;
        }
    }
    return 0;
}
```

### Game Rules Extracted
- Force detection uses a **2-bit tier** extracted from `target[9] >> 6 & 3` — four Force potential levels (0-3), matching the game's "Low/Medium/High/Very High" Force sensitivity tiers
- Force experience (`target[0x23]` as `short`) influences detectability — higher-experience Jedi are easier to detect
- An undiscovered Jedi (`!(target[0x1e] & 1)`) triggers a `detection_pending` flag on the context, initiating the discovery event chain
- Detection requires three conditions: `FUN_0055e4d0` (stat check), `FUN_0055ff60` (secondary check), and `FUN_0058a530` (finalization)

---

## FUN_00504a00 — Troop Destruction During Blockade

**File**: Likely `fleet.cpp` or `blockade.cpp`
**Notif string**: `TroopRegDestroyedRunningBlockade` / `TroopRegDestroyedRunningBlockad`
**Called by**: Blockade resolution when troops are caught in a hostile blockade
**Calls**:
- FUN_0053a010 (validity)
- FUN_004f6b70 (get troop transport association)
- FUN_004ece30 (reference counting / object management)
- FUN_004f8aa0 (dispatch TroopRegDestroyedRunningBlockade notification)
- FUN_0053fe40 (register event 0x340 = 832 decimal)
- FUN_00619730 (exception handler cleanup)

### Pseudocode (annotated)
```c
int destroy_troop_in_blockade(void* context, int troop_entity, int battle_ctx) {
    if (!is_valid_for_notification(context)) return 0;

    void* troop_ref = get_troop_ref(context);
    if (!troop_ref || troop_entity == 0) return 0;

    void* troop_ptr = resolve_ref(troop_entity);
    dispatch_notification(context,
        "TroopRegDestroyedRunningBlockad",
        "TroopRegDestroyedRunningBlockade",
        troop_ref, troop_ptr, null, battle_ctx);

    int result = register_event(0x340, context, &troop_ref, &troop_ptr, battle_ctx);
    return result;
}
```

### Game Rules Extracted
- Event ID `0x340` (832) = Troop regiment destroyed during blockade — specific event, not generic damage
- The notification string confirms this is **troop destruction during blockade transit** — troops being transported through a blockaded system are destroyed
- Uses FUN_004f8aa0 (the 2-entity `this` + two-object notification, vs FUN_004f8980's single-object)
- Two distinct notification strings (one slightly truncated) suggests the full name was trimmed in the binary resource

---

## FUN_0049eea0 — "Battle in Progress" UI Handler

**File**: Likely `ui.cpp` or `strategy_view.cpp`
**Called by**: Strategy view update loop when a battle is occurring
**Calls**:
- FUN_006037f0 (load font/resource, arg 7)
- FUN_00601880 (init display struct)
- FUN_004067d0 (check: is battle in progress?)
- FUN_006019a0 / FUN_00601990 (display text or overlay)
- Windows GDI: `GetDC`, `CreateCompatibleDC`, `ReleaseDC`, `SelectObject`, `DeleteDC`
- FUN_005fbd20 (create bitmap object)
- FUN_006075b0 (render to screen)
- FUN_00606980 (update viewport)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| `param_1+0x18` | `HWND` | window_handle | The strategy view window |
| `param_1+0x30` | `uint` | display_id | Display/slot identifier |
| `param_1+0x114` | `void*` | battle_info_ptr | Pointer to current battle info struct |
| `battle_info_ptr+0x9c` | `int` | player_side | 1 = player is side 1, else side 2 |
| `battle_info_ptr+0xcc-0xd8` | `int[4]` | viewport_coords | x, y, w, h of the battle display area |
| `DAT_0065d424` | data | base_bitmap_id | Fallback bitmap when no battle |

### Pseudocode (annotated)
```c
void draw_battle_in_progress(void* strategy_view) {
    // Check battle state
    if (!is_battle_in_progress()) {
        // Show default/empty overlay
        display_bitmap(strategy_view, CONCAT22(DAT_0065d424, 0x1a00));
        return;
    }

    // Battle in progress — set up GDI rendering
    init_display_struct(display, "Battle in Progress...");

    HDC window_dc = GetDC(strategy_view->window_handle);
    HDC compat_dc = CreateCompatibleDC(window_dc);
    ReleaseDC(strategy_view->window_handle, window_dc);

    // Create bitmaps for battle display
    void* bitmap_a = create_bitmap(font_resource, 0x2a11, 10);
    void* bitmap_b = create_compatible_bitmap(bitmap_a, compat_dc);

    // Compose battle display
    compose_battle_display(bitmap_a, bitmap_b, 0, 0, 0, 0, null, 0);

    // Side-dependent color: 0xff (blue/Alliance) or 0xff00 (red/Empire)
    battle_info* bi = strategy_view->battle_info_ptr;
    int color = (bi->player_side == 1) ? 0xff : 0xff00;

    set_display_color(display, color, null_hwnd);
    render_to_dc(display, compat_dc);

    SelectObject(compat_dc, saved_obj);
    DeleteDC(compat_dc);

    // Blit to screen within viewport
    blit_to_screen(strategy_view, bitmap_b, 1);
    update_viewport(strategy_view,
        bi->viewport_x, bi->viewport_y,
        bi->viewport_w, bi->viewport_h);
}
```

### Game Rules Extracted
- `0xff` vs `0xff00` color selection based on `battle_info_ptr+0x9c == 1` — player side 1 = one color, side 2 = another (likely blue for Alliance, red for Empire)
- This is purely a UI/rendering function — no game logic. Does not affect combat outcomes.
- The `0x1a00` suffix in `CONCAT22(DAT_0065d424, 0x1a00)` is a resource ID component
- The "Battle in Progress" string at `0x006a879c` confirms this is the strategy view notification

---

## FUN_005617b0 — Seat-of-power check (the Emperor at Coruscant)

> **Re-traced 2026-11-22 (audit F-039), re-read 2026-12-01:** our typed
> decompile passes its result to `CharacterMgr::CharacterMgr_SetSeatOfPower`
> (FUN_0055f650). Nothing here fires the Death Star; the earlier "planet
> destruction" reading came from shifted family labels. The port is
> `crates/rebellion-core/src/seat_of_power.rs`.

**Called by**: FUN_00560d50 when the moved character is the Emperor
(family `0x34`); `seat_of_power.rs` names further CharacterMgr handlers
**Calls**:
- FUN_005070d0 (the Emperor's object, `FUN_0053efa0(0x34000280)`)
- FUN_004f6b50 (his container, `+0x1c`)
- FUN_004025b0 (the container's DatId)
- FUN_0055f650 `CharacterMgr_SetSeatOfPower(value, ctx)` (CharacterMgr
  `+0x58` mask 1; on change, hook slot `+0x1d8`)

### Key Offsets
| Offset | Type | Field Name | Notes |
|--------|------|-----------|-------|
| Emperor `+0xac` bit 0 | bit | captured | must be clear |
| Emperor `+0x50` bit 0 | bit | usable | must be set |
| container DatId | `uint` | `0x90000109` | Coruscant (`crates/rebellion-data/src/seeds.rs`) |
| container `+0x24` | `uint` | side bits | `& 0xc0 == 0x80`: held by the Empire |

### Pseudocode (annotated)
```c
bool seat_of_power_check(CharacterMgr* mgr, void* ctx) {
    Character* emperor = FUN_005070d0();           // 0x34000280
    if (!emperor) return false;
    void* where = 0;
    bool ok = FUN_004f6b50(emperor, &where);       // container, +0x1c
    if (!where) return ok;

    int seat = 0;
    if (!(emperor->flags_ac & 1)                    // not captured
        && (emperor->flags_50 & 1)                  // usable
        && id_of(where) == 0x90000109               // Coruscant itself
        && (where->side_24 & 0xc0) == 0x80)         // held by the Empire
        seat = 1;
    return CharacterMgr_SetSeatOfPower(mgr, seat, ctx) && ok;
}
```

### Game Rules Extracted
- The seat of power is on only while the Emperor is free, usable, and his
  container is the Coruscant system itself (not a fleet there), held by
  the Empire; otherwise it is set off.

---

## FUN_005029a0 — Hull Damage Notification Dispatcher

**File**: `capship.cpp`
**Notif string**: `CapShipHullValueDamageNotif` / `HullValueDamage`
**Called by**: Combat pipeline after hull damage is validated and applied
**Calls**:
- FUN_0053a010 (validity)
- FUN_004f8980 (dispatch: CapShipHullValueDamageNotif, HullValueDamage)
- FUN_0053fcf0 (register event 0x1c0 = 448 decimal)

### Game Rules Extracted
- Event ID `0x1c0` (448) = Capital ship hull damage event
- This is the **notification dispatcher** called after FUN_00501490 validates and writes the new hull value
- Pattern: validate → write → notify (FUN_00501490) vs just notify (FUN_005029a0). The latter is called by the change-event vtable

---

## FUN_005029f0 — Shield Recharge Rate Notification Dispatcher

**Notif string**: `CapShipShieldRechargeRateCHAllocatedNotif` / `ShieldRechargeRateCHAllocated`
**Event ID**: `0x1c1` (449)

---

## FUN_00502a40 — Weapon Recharge Rate Notification Dispatcher

**Notif string**: `CapShipWeaponRechargeRateCHAllocatedNotif` / `WeaponRechargeRateCHAllocated`
**Event ID**: `0x1c2` (450)

---

## FUN_005038e0 — Squad Size Damage Notification Dispatcher

**Notif string**: `FightSquadSquadSizeDamageNotif` / `SquadSizeDamage`
**Event ID**: `0x1a0` (416)

### Event ID Map (Combat Notifications)
| Event ID | Hex | Notification | Component |
|----------|-----|-------------|-----------|
| 448 | 0x1c0 | CapShipHullValueDamage | Capital ship hull |
| 449 | 0x1c1 | ShieldRechargeRateCHAllocated | Shield power allocation |
| 450 | 0x1c2 | WeaponRechargeRateCHAllocated | Weapon power allocation |
| 416 | 0x1a0 | SquadSizeDamage | Fighter squadron |

---

## FUN_00509620 — Class-record `+0x4c` getter (a system's map position)

> **Re-read 2026-12-01:** not a combat or bombardment stat. Its traced
> callers use the value as a packed `(x, y)` map position
> (`build-delivery.md`, `ai-mission-planning.md`).

**Called by**: FUN_00555b30 (transit ticks between two systems,
`build-delivery.md`), FUN_00433b10 (the AI system record's `+0x34`,
`ai-galaxy-records.md`); also FUN_00425d00, FUN_00441520, FUN_00459e30,
FUN_004ebb90, FUN_00516730 and FUN_0058b060 (not traced)

### Pseudocode (annotated)
```c
void get_record_4c(Object* obj, uint32_t* out) {
    if (obj->record != 0)                  // +0x2c, the class record
        *out = *(uint32_t*)(obj->record + 0x4c);
    else
        *out = 0;
}
```

### Notes
- For a system the class record sits 0x28 bytes past the SYSTEMSD record,
  so `+0x4c` is SYSTEMSD `x_position`/`y_position` (offset `0x24`)
  (`ai-mission-planning.md`).
- An object without a class record gives 0.

---

> **Re-traced 2026-11-22 (audit F-039), re-read 2026-12-01: the sections
> from here to FUN_00534640 are story checks, not combat.** The March 2026
> reading called them a "7-phase space combat pipeline". Our typed
> decompile makes them the mission manager's (`MissionMgr`) story checks,
> their flag setters, and a Role setter; the port follows them in
> `dagobah.rs`, `jabba.rs` and `final_battle.rs` (`final-battle.md`). A
> battle is resolved by the tactical module (`battle-flow.md`).
>
> Helpers used below:
> - the character lookups FUN_005434b0 (Luke), FUN_00543550 (Leia),
>   FUN_005435f0 (Han), FUN_00543690 (Chewbacca), FUN_00543760 (Vader),
>   FUN_00543800 (the Emperor): each gives the object, its container and
>   the container's DatId (see FUN_005434b0);
> - FUN_005439b0 "free": not captured (`+0xac` bit 0 clear), usable
>   (`+0x50` bit 0), not autorouting (`+0x50 & 0x1000` clear), not adrift
>   (`+0x78 & 0x40` clear);
> - FUN_005439e0: free and not on a mission (`+0x78 & 0x80` clear);
> - "pulse": the setter is called with 1, then with 0.

## FUN_005457f0 — Story-check trigger for the six named characters

**Called by**: FUN_00514a60 (`Event320_Handle`, an object changing
container), before FUN_00560d50, with `(object, from, to, ctx)`
**Calls**: FUN_005438a0, FUN_00549910

### Pseudocode (annotated)
```c
int on_container_change_story(DatId* object, DatId* from, DatId* to, void* ctx) {
    if (FUN_005438a0(object))       // one of the six named characters
        return FUN_00549910(ctx);   // MissionMgr story checks
    return 1;
}
```

### Game Rules Extracted
- When Luke, Leia, Han, the Emperor, Vader or Chewbacca changes
  container, the mission manager re-runs its story checks; any other
  object returns 1.

---

## FUN_00549910 — MissionMgr story checks

**Called by**: FUN_005457f0; per `final-battle.md` also the manager's
event handlers (e.g. event `0x313` via FUN_00546e30)

Runs every check in this order and returns 1 only when all return
nonzero:

| Order | Function | Flag |
|---|---|---|
| 1 | FUN_005442f0 | HanCapturedAtPalace |
| 2 | FUN_00544da0 | FinalBattleReady |
| 3 | FUN_00544030 | LukeDagobah |
| 4 | FUN_00544130 | LukePalace |
| 5 | FUN_005443f0 | LeiaPalace |
| 6 | FUN_005444e0 | ChewbaccaPalace |
| 7 | FUN_005445d0 | DarthPickup |
| 8 | FUN_00544a20 | DarthToLukeFinalBattle |
| 9 | FUN_00544be0 | DarthToEmperorFinalBattle |
| 10 | FUN_00544fc0 | FinalBattle |

---

## FUN_005438a0 — Named-Character Check

**Called by**: FUN_005457f0 (story-check trigger on a container change)
**Purpose**: True if the given DatId is one of six named characters

### Accepted Character Ids
| Constant | Hex | Meaning |
|----------|-----|---------|
| `0x31000241` | — | Leia Organa (MJCHARSD, TEXTSTRA 10305) |
| `0x32000242` | — | Luke Skywalker (TEXTSTRA 10306) |
| `0x33000243` | — | Han Solo (TEXTSTRA 10307) |
| `0x35000281` | — | Darth Vader (TEXTSTRA 10369) |
| `0x34000280` | — | Emperor Palpatine (TEXTSTRA 10368) |
| `0x38000343` | — | Chewbacca (MNCHARSD) |

### Pseudocode (annotated)
```c
bool is_named_character(int* entity_id) {
    int id = *entity_id;
    return id == 0x32000242 || id == 0x31000241 || id == 0x33000243 ||
           id == 0x38000343 || id == 0x35000281 || id == 0x34000280;
}
```

### Game Rules Extracted
- Exactly six specific character DatIds pass: Leia, Luke, Han, the Emperor, Vader, and Chewbacca
- Correction (2026-09-26): these were earlier read as ship types and `0x34000280` as the Death Star; MJCHARSD, MNCHARSD, and TEXTSTRA show they are characters

---

## FUN_005442f0 — HanCapturedAtPalace check

**Called by**: FUN_00549910
**Calls**: FUN_005435f0 (Han), FUN_00543c40 `MissionMgr_SetHanCapturedAtPalace`

### Game Rules Extracted
- When Han or his container is missing, the setter is not called.
- Otherwise the flag is set to 1 when Han is captured (`+0xac` bit 0 set),
  usable (`+0x50` bit 0), on no mission and not adrift (`+0x78 & 0xc0`
  clear), not autorouting (`+0x50 & 0x1000` clear), and his container is
  Jabba's Palace (`0x98000481`); else to 0.
- Port: `jabba.rs` `han_captured_at_palace`.

---

## FUN_00544030 — LukeDagobah check

**Called by**: FUN_00549910
**Calls**: FUN_005434b0 (Luke), FUN_005439e0, FUN_00543b60 `MissionMgr_SetLukeDagobah`

### Game Rules Extracted
- Runs only while `Flags58 & LukeDagobahRequired` is set and
  `HanCapturedAtPalace` is clear.
- When Luke is located and free and on no mission (FUN_005439e0), LukeDagobah
  pulses.
- Port: `dagobah.rs`.

---

## FUN_00544130 — LukePalace check (Jabba's palace story)

**Called by**: FUN_00549910
**Calls**: FUN_005434b0 (Luke), FUN_005439b0, FUN_00543bd0
`MissionMgr_SetLukePalace`, FUN_0042d170 (the mission key `+0x68`),
FUN_00505970 (the mission's object), the mission's vtable `+0x1d8`

### Game Rules Extracted
- Runs only while `HanCapturedAtPalace` is set; Luke must be located and
  free (FUN_005439b0).
- Luke on no mission (`+0x78 & 0x80` clear): LukePalace pulses.
- Luke on a mission whose key is family `0x71` (Dagobah, MISSNSD): when
  that mission object's `+0x68` is 8, its vtable `+0x1d8` is called (not
  traced). On any other mission nothing happens. (The code builds the
  range `0x71..0x72` but tests family `0x71` exactly.)
- Port: `jabba.rs`.

---

## FUN_005443f0 — LeiaPalace check

**Called by**: FUN_00549910
**Calls**: FUN_00543550 (Leia), FUN_005439e0, FUN_00543cb0 `MissionMgr_SetLeiaPalace`

### Game Rules Extracted
- Runs only while `HanCapturedAtPalace` is set. When Leia is located and
  free and on no mission, LeiaPalace pulses.
- Port: `jabba.rs`.

---

## FUN_005444e0 — ChewbaccaPalace check

**Called by**: FUN_00549910
**Calls**: FUN_00543690 (Chewbacca), FUN_005439e0, FUN_00543d20 `MissionMgr_SetChewbaccaPalace`

### Game Rules Extracted
- Runs only while `HanCapturedAtPalace` is set. When Chewbacca is located
  and free and on no mission, ChewbaccaPalace pulses.
- Port: `jabba.rs`.

---

## FUN_005445d0 — DarthPickup check

**Called by**: FUN_00549910
**Calls**: FUN_005434b0, FUN_00543550, FUN_005435f0, FUN_00543690,
FUN_00543760 (Luke, Leia, Han, Chewbacca, Vader); FUN_00506ed0 (Jabba's
Palace: the global `DAT_006b2bb0 +0xdc`, named in `jabba.rs`);
FUN_004f2640(palace, 1, 2) (walk the palace's characters, families
`[0x30,0x3c)`); FUN_005439b0; FUN_00543d90 `MissionMgr_SetDarthPickup`;
FUN_0042d170; FUN_00534640 `Role_SetMissionResignRequest`

### Game Rules Extracted
- Luke, Leia, Han, Chewbacca and Vader must all be located.
- Luke, Leia and Han are captured (`+0xac` bit 0); Chewbacca is captured
  or destroyed (`+0x50 & 0x8`).
- Some character in Jabba's Palace is captured (the walk stops at the
  first one with `+0xac` bit 0).
- Vader is free (FUN_005439b0). Then:
  - on no mission (`Flags78 & OnMission` clear): DarthPickup pulses;
  - on a Pickup mission (key family `0x73`, MISSNSD): nothing;
  - on another mission, when `Flags78 & CanResignFromMission` is set and
    FUN_004ece60 returns nonzero (not traced): FUN_00534640 sets his
    mission resign request.
- Port: `jabba.rs` `darth_pickup` (the resign request is not ported).

---

## FUN_00544a20 — DarthToLukeFinalBattle check

**Called by**: FUN_00549910
**Calls**: FUN_005434b0 (Luke), FUN_00543760 (Vader), FUN_00543800 (the
Emperor), FUN_00543e00 `MissionMgr_SetDarthToLukeFinalBattle`

### Game Rules Extracted
- Runs only while `FinalBattleReady` is set.
- When Luke, Vader and the Emperor are located and Vader's container key
  differs from Luke's, DarthToLukeFinalBattle pulses; its hook
  (FUN_0054ac70) sends Vader to Luke (`final-battle.md`).
- Port: `final_battle.rs`.

---

## FUN_00544da0 — FinalBattleReady check

**Called by**: FUN_00549910
**Calls**: FUN_005434b0 (Luke), FUN_00543760 (Vader), FUN_00543800 (the
Emperor), FUN_005439e0, FUN_00543ee0 `MissionMgr_SetFinalBattleReady`

### Game Rules Extracted
- While `FinalBattle` is set, FinalBattleReady is set to 0.
- Otherwise it is set to 1 only when Luke, Vader and the Emperor are
  located; Vader and the Emperor pass FUN_005439e0; Luke is captured
  (`+0xac` bit 0), usable (`+0x50` bit 0), on no mission and not adrift
  (`+0x78 & 0xc0` clear) and not autorouting; Luke's container is not
  Jabba's Palace (`0x98000481`); and Luke's `+0xb0 & 0x2` (his own
  FinalBattleReady) is set. Else 0.
- Port: `final_battle.rs`.

---

## FUN_00543b60 — MissionMgr_SetLukeDagobah

**Called by**: FUN_00544030
**Calls**: FUN_0053a000 (validity), FUN_0053a640(4, value, &Flags58),
`MissionMgr_SyncLukeDagobah` on both side copies (FUN_00539fd0(1), (2)),
hook vtable `+0x1c4(value, ctx)`

### Game Rules Extracted
- Sets `Flags58` mask `0x4`; only a change syncs the copies and runs the
  hook.

---

## FUN_00543d90 — MissionMgr_SetDarthPickup

**Called by**: FUN_005445d0
**Calls**: FUN_0053a000, FUN_0053a640(0x200, value, &Flags58),
`MissionMgr_SyncDarthPickup` on both side copies, hook vtable
`+0x1d8(value, ctx)` (FUN_0054abc0 per `final-battle.md`)

### Game Rules Extracted
- Sets `Flags58` mask `0x200`; only a change syncs the copies and runs the
  hook.

---

## FUN_00534640 — Role_SetMissionResignRequest

> **Re-traced 2026-11-22 (audit F-039):** our typed decompile names it
> `Role::Role_SetMissionResignRequest`. It is not a victory handler.

**Called by**: FUN_005445d0 (asks Vader to leave a mission that is not a Pickup)
**Calls**: FUN_0053a000, FUN_0053a640(8, value, &Flags78),
`Role_SyncMissionResignRequest` on both side copies, vtable `+0x258` (600)
`(value, ctx)`

### Game Rules Extracted
- Sets `Flags78` (`+0x78`) mask `0x8`, the mission resign request; only a
  change syncs the copies and runs slot `+0x258`.

---

## FUN_00560d50 — Container change (event 0x320): command loss and the Emperor's seat of power

> **Re-traced 2026-11-22 (audit F-039), re-read 2026-12-01:** not ground
> combat. It takes a character's command (CommandKind `+0x96`) away when it
> moves and runs the Emperor's seat-of-power check. See `ground-combat.md`
> and `character-command.md`; the port is `Character::move_to` (command,
> `character-command.md` stage 5) and `seat_of_power.rs`.

**Called by**: FUN_00514a60 (`Event320_Handle`, an object changing
container), after FUN_005457f0, as `FUN_00560d50(object, from, to, ctx)`
**Calls**:
- FUN_00504f70 (the capital ship's object), FUN_00505190 (the character's object)
- FUN_004f25c0(ship, 3) (walk the characters aboard, families `[0x30,0x3c)`)
- FUN_004ee350 (CommandKind setter, called with 0)
- FUN_005617b0 (the Emperor's seat-of-power check)
- FUN_00504dc0, FUN_004f6b70 (the fleet of each capital ship container)

### Pseudocode (annotated)
```c
bool on_container_change(DatId* object, DatId* from, DatId* to, void* ctx) {
    uint fam = *object >> 24;

    if (fam < 0x30 || fam > 0x3b) {                  // not a character
        if (fam < 0x14 || fam > 0x1b) return true;    // nor a capital ship
        CapShip* ship = FUN_00504f70(object);
        if (!ship) return false;
        if (family(ship) not in 0x14..0x1b) return false;
        for (Character* c : FUN_004f25c0(ship, 3))    // characters aboard
            if (c->command_kind != 0)                  // +0x96
                FUN_004ee350(c, 0, ctx);               // lose the command
        return ok;
    }

    Character* c = FUN_00505190(object);
    if (!c) return false;
    if (family(c) not in 0x30..0x3b) return false;
    if (family(c) == 0x34)                             // the Emperor
        ok &= FUN_005617b0(ctx);                       // seat of power
    if (c->command_kind == 0) return ok;

    bool clear = true;
    if (family(*from) in 0x14..0x1b && family(*to) in 0x14..0x1b) {
        DatId f1 = fleet_of(*from), f2 = fleet_of(*to);  // FUN_00504dc0, FUN_004f6b70
        if (family(f1) in 0x08..0x0f && family(f2) in 0x08..0x0f && f1 == f2)
            clear = false;                             // ship to ship in one fleet
    }
    if (clear) ok &= FUN_004ee350(c, 0, ctx);
    return ok;
}
```

### Game Rules Extracted
- A capital ship (`0x14..0x1b`) that changes container clears the
  command of every character aboard that holds one.
- A character (`0x30..0x3b`) holding a command loses it when it changes
  container, except when it moves between two capital ships of the same
  fleet (`0x08..0x0f`).
- The Emperor (family `0x34`, an exact check) re-runs the seat-of-power
  check (FUN_005617b0) on every move.
- Any other object returns true without effect.

---

## FUN_0050d5a0 — Event319_Handle: intelligence push into one side's copies

> **Re-traced 2026-11-22 (audit F-039, commit 1932d72e), re-read
> 2026-12-01:** our typed decompile names it `Event319_Handle`. It is not a
> mission dispatcher: its switch is on a level, not a mission type, and its
> ranges are child family ranges. The port follows it in `object_views.rs`
> (`ObjectViews`), `informant.rs` and `final_battle.rs`; callers and
> triggers are in `per-side-object-views.md`.

**Signature**: `Event319_Handle(level, side, ctx)`, `this` a system.
`side` 1 or 2 selects the system's copy for that side (FUN_00539fd0);
any other side does nothing and returns true.

**Calls**: `System_SyncExplored`, `System_SyncPopulated`, FUN_004f9ca0
("fields" below); `System_SyncLoyaltyCausedCurrentControlKind`,
`System_SyncControlData`, `System_SyncLoyalty`; `System_SyncUprising`,
FUN_0050f840; `System_SyncSystemEnergy`, `System_SyncSystemRawMaterial`;
the copy's vtable `+0x24` ("whole"); FUN_00520580 (add a family range);
FUN_004f7e30 (sync a child); FUN_0050eea0; FUN_004ffe70(system, 4) and
FUN_00502db0 (walk the system's fleets and their contents).

### Levels (switch cases)

Ranges are half-open `[lo, hi)` on the family byte. Which of the three
range lists each one fills is not traced.

| Level | System part | Child family ranges |
|---|---|---|
| 0 | nothing | — |
| 1 | fields; control kind, control data, loyalty | — |
| 2 | fields; energy, raw material | — |
| 3 | fields | `[0x10,0x20)` regiments, capital ships, fighter squadrons; `[0x22,0x28)` defenses |
| 4 | fields | `[0xa0,0xb0)` (family not named here); `[0x28,0x30)` manufacturing and production facilities |
| 5 | fields | `[0x08,0x10)` fleets; `[0x01,0xff)` |
| 6 | fields; control kind, control data, loyalty; uprising; FUN_0050eea0 on the system and on each fleet item | `[0x08,0x10)`; `[0x01,0xff)` |
| 7 | fields | `[0x08,0x10)`; `[0x01,0xff)` twice |
| 8 | whole | `[0x20,0x30)`, `[0x10,0x20)` twice, `[0xa0,0xb0)`, `[0x08,0x10)`, `[0x01,0xff)` |
| 9 | fields | `[0x30,0x40)` characters and special forces |
| 10 | whole | `[0x01,0xff)` three times |
| 11 | whole | `[0x10,0x40)`, `[0xa0,0xb0)` |
| 12 | fields | `[0x20,0x30)` defenses and facilities |
| other | nothing; returns false | — |

Known levels from the callers (`per-side-object-views.md`): Espionage 10,
Reconnaissance 8, an encounter or the Final Battle 6, a bombardment 11, an
informant incident its own level.

---

## FUN_00532e00 — Construction Yard Research Order Notification

**Notif string**: `SideConstructionYardRdOrderNotif` / `ConstructionYardRdOrder`
**Event ID**: `0x127` (295)

Note: The original `_victory.c` filename is misleading — this function fires a **construction yard research order** notification, not a victory condition. The victory condition function is elsewhere.

---

## FUN_00532f40 — Recruitment Done Notification

**Notif string**: `SideRecruitmentDoneNotif` / `RecruitmentDone`
**Event ID**: `300` (0x12c)
**Called by**: Recruitment mission completion handler

---

## FUN_00512280 — System Battle Notification

**Notif string**: `SystemBattleNotif` / `Battle`
**Event ID**: `0x14d` (333)
**Called by**: Battle orchestrator when a system battle begins

---

## FUN_005122d0 — System Blockade Notification

**Notif string**: `SystemBlockadeNotif` / `Blockade`
**Event ID**: `0x14e` (334)

---

## FUN_00512580 — System Uprising Incident Notification

**Notif string**: `SystemUprisingIncidentNotif` / `UprisingIncident`
**Event ID**: `0x152` (338)

---

## FUN_0054b7b0 — Luke Dagobah Mission Notification

**Notif string**: `MissionMgrLukeDagobahNotif` / `LukeDagobah`
**Event ID**: `0x221` (545)
**Called by**: Mission manager when Luke's Dagobah prerequisite is met

---

## FUN_0056fc70 — Dagobah Training Completed Notification

**Notif string**: `LukeDagobahCompletedNotif` / `DagobahCompleted`
**Event ID**: `0x210` (528)
**Called by**: Dagobah mission completion handler

### Game Rules Extracted
- Dagobah completed (0x210 = 528) has a lower event ID than Luke Dagobah required (0x221 = 545) — completion is a sub-event of the prerequisite chain

---

## FUN_00572b40 — Han Solo Bounty Attack Notification

**Notif string**: `HanBountyAttackNotif` / `BountyAttack`
**Event ID**: `0x212` (530)
**Called by**: Bounty hunter mission system when Han is attacked

---

## FUN_005738f0 — Mission Espionage Extra System Notification

**Notif string**: `MissionEspionageExtraSystemKeyNotif` / `ExtraSystem`
**Event ID**: `0x370` (880)
**Called by**: Espionage mission when an extra system is involved

---

## FUN_005434b0 — Luke lookup (object, container, container key)

> **Re-traced 2026-11-22 (audit F-039), re-read 2026-12-01:** not a combat
> stat getter. FUN_005434b0 and its five siblings find one named character
> each, as the port reads them (`dagobah.rs`, `jabba.rs`,
> `final_battle.rs`):
>
> | Function | Character | Object lookup |
> |---|---|---|
> | FUN_005434b0 | Luke `0x32000242` | FUN_00507010 |
> | FUN_00543550 | Leia `0x31000241` | FUN_00506fb0 |
> | FUN_005435f0 | Han `0x33000243` | FUN_00506f50 |
> | FUN_00543690 | Chewbacca `0x38000343` | FUN_005066a0 (minor character) |
> | FUN_00543760 | Vader `0x35000281` | FUN_00507070 |
> | FUN_00543800 | the Emperor `0x34000280` | FUN_005070d0 |

**Called by**: the MissionMgr story checks (FUN_00544030, FUN_00544130,
FUN_005445d0, FUN_00544a20, FUN_00544da0, FUN_00544be0, FUN_00544fc0)

### Pseudocode (annotated)
```c
int find_luke(Character** out_obj, void** out_container, Key* out_container_id) {
    *out_obj = 0;
    *out_container = 0;
    Character* luke = FUN_00507010();      // FUN_0053efa0(0x32000242)
    *out_obj = luke;
    if (!luke) return 0;
    int ok = FUN_004f6b50(luke, out_container);   // container = luke->+0x1c
    if (ok)
        FUN_004f26d0(out_container_id, FUN_004025b0(*out_container));  // its DatId
    return ok;                              // nonzero when Luke has a container
}
```

The callers compare the container keys with each other (FUN_00544a20) or
with Jabba's Palace `0x98000481` (FUN_005442f0, FUN_00544da0).

---

## Notification Architecture Summary

All notification-firing functions follow one of two patterns:

**Pattern A: Validate + Set + Notify** (setter functions)
```
FUN_0053a000 (validity check)
→ FUN_0053fc90 (range validate)
→ write new value
→ FUN_00539fd0 × 2 (get observers for side 1 and 2)
→ FUN_005023b0/FUN_004f04f0/etc (dispatch per-type notification)
→ vtable dispatch (fire change event with old/new values)
```

**Pattern B: Notify Only** (event dispatchers)
```
FUN_0053a010 (validity check — notification path)
→ FUN_004f8980/FUN_004f8880/FUN_004f8aa0 (dispatch notification)
→ FUN_0053fcf0/FUN_0053fdd0/FUN_0053fe40 (register event with numeric ID)
```

The three notification dispatchers differ in parameter count:
- `FUN_004f8880`: `(this, notif_str, event_str, param1, null, context)` — 1 entity param
- `FUN_004f8980`: `(this, notif_str, event_str, param2, param1, null, context)` — 2 entity params (reversed order)
- `FUN_004f8aa0`: `(this, notif_str, event_str, param2_ref, param1_ref, null, context)` — 2 entity ref params

The three event registrars differ in parameter count:
- `FUN_0053fcf0`: `(event_id, this, p1, p2, ctx)` — 2 extra params
- `FUN_0053fdd0`: `(event_id, this, p1, ctx)` — 1 extra param
- `FUN_0053fe40`: `(event_id, this, p1_ref, p2_ref, ctx)` — 2 ref params

---

## Cross-Reference: Object Offsets by Function

| Offset | Field | Functions |
|--------|-------|-----------|
| `+0x1c` | container | FUN_004f6b50; the lookups FUN_005434b0, FUN_00543550, FUN_005435f0, FUN_00543690, FUN_00543760, FUN_00543800 |
| `+0x24` | side bits (`& 0xc0`, `0x80` the Empire) | FUN_005617b0 |
| `+0x2c` | class record | FUN_00509620 |
| `+0x50` | flags (bit 0 usable, `0x8` destroyed, `0x1000` autorouting) | FUN_005439b0, FUN_005442f0, FUN_005445d0, FUN_00544da0, FUN_005617b0 |
| `+0x58` | MissionMgr `Flags58` | FUN_00544030, FUN_00544130, FUN_005443f0, FUN_005444e0, FUN_00544a20, FUN_00544da0; setters FUN_00543b60..FUN_00543f50 |
| `+0x60` int | hull_current / squad_size | FUN_00501490, FUN_005032c0 |
| `+0x64` (100) packed | shield+weapon recharge | FUN_00501510, FUN_005015a0 |
| `+0x66` short | base_loyalty | FUN_005341a0 |
| `+0x68` | character: mission key (FUN_0042d170); mission object: compared with 8 | FUN_00544130, FUN_005445d0 |
| `+0x78` | Role `Flags78` (`0x80` OnMission, `0x40` Adrift, `0x10` CanResignFromMission, `0x8` resign request) | FUN_005439b0, FUN_005439e0, FUN_005442f0, FUN_00544130, FUN_005445d0, FUN_00544da0, FUN_00534640 |
| `+0x8a` short | enhanced_loyalty | FUN_004ee030 |
| `+0x96` short | CommandKind | FUN_004ee350, FUN_00560d50 |
| `+0x9a` short | hyperdrive_modifier | FUN_004ee470 |
| `+0xac` bit 0 | captured | FUN_005439b0, FUN_005442f0, FUN_005445d0, FUN_00544da0, FUN_005617b0 |
| `+0xb0` mask `0x2` | Luke's FinalBattleReady | FUN_00544da0 |

---

## Cross-Reference: vtable Slots

| vtable Offset | Decimal | Class | Purpose |
|--------------|---------|-------|---------|
| `+0x238` | 568 | character | on_loyalty_changed (FUN_005341a0) |
| `+0x244` | 580 | fighter squadron | get_max_squad_size (FUN_005032c0) |
| `+0x248` | 584 | capital ship | get_max_hull (FUN_00501490) |
| `+0x258` | 600 | Role | mission resign request changed (FUN_00534640) |
| `+0x260` | 608 | fighter squadron | on_squad_changed (FUN_005032c0) |
| `+0x29c` | 668 | capital ship | on_hull_changed (FUN_00501490) |
| `+0x2a0` | 672 | capital ship | on_shield_recharge_changed (FUN_00501510) |
| `+0x2a4` | 676 | capital ship | on_weapon_recharge_changed (FUN_005015a0) |
| `+0x318` | 792 | character | on_enhanced_loyalty_changed (FUN_004ee030) |
| `+0x330` | 816 | character | CommandKind changed: the name prefix (FUN_004ee350; FUN_004f17f0 per `character-command.md`) |
| `+0x338` | 824 | character | on_hyperdrive_changed (FUN_004ee470) |
| `+0x1c4`..`+0x1e8` | 452..488 | MissionMgr | story-flag hooks, one per `Flags58` bit (table near the top) |
| `+0x1d8` | 472 | CharacterMgr | SeatOfPower changed (FUN_0055f650) |
| `+0x1d8` | 472 | mission object | called by FUN_00544130 on a Dagobah mission whose `+0x68` is 8 (not traced) |

---

## Cross-Reference: Event IDs

| ID (hex) | ID (dec) | Event | Source Function |
|---------|---------|-------|----------------|
| 0x127 | 295 | ConstructionYardRdOrder | FUN_00532e00 |
| 0x12c | 300 | RecruitmentDone | FUN_00532f40 |
| 0x14d | 333 | Battle | FUN_00512280 |
| 0x14e | 334 | Blockade | FUN_005122d0 |
| 0x152 | 338 | UprisingIncident | FUN_00512580 |
| 0x1a0 | 416 | SquadSizeDamage | FUN_005038e0 |
| 0x1c0 | 448 | HullValueDamage | FUN_005029a0 |
| 0x1c1 | 449 | ShieldRechargeRateCHAllocated | FUN_005029f0 |
| 0x1c2 | 450 | WeaponRechargeRateCHAllocated | FUN_00502a40 |
| 0x1e1 | 481 | CharacterForce | FUN_004f1e00 |
| 0x1e5 | 485 | CharacterForceTraining | FUN_004f1ea0 |
| 0x210 | 528 | DagobahCompleted | FUN_0056fc70 |
| 0x212 | 530 | BountyAttack | FUN_00572b40 |
| 0x221 | 545 | LukeDagobah | FUN_0054b7b0 |
| 0x319 | 793 | intelligence push, handled by `Event319_Handle` | FUN_0050d5a0 |
| 0x320 | 800 | an object changes container, handled by `Event320_Handle` | FUN_00514a60 (calls FUN_005457f0, FUN_00560d50) |
| 0x340 | 832 | TroopRegDestroyedRunningBlockade | FUN_00504a00 |
| 0x370 | 880 | MissionEspionageExtraSystem | FUN_005738f0 |

---

## Implementation Notes for Open Rebellion

Re-written 2026-12-01. The March 2026 notes here described a space-combat
phase order, ground-combat damage and a Death Star trigger; all of them
came from shifted family labels and are removed. Battles are resolved by
the tactical module (`battle-flow.md`).

**Story checks:**

1. The mission manager's story checks (FUN_00549910) run in a fixed order
   and set the `Flags58` bits; the port follows them in `dagobah.rs`,
   `jabba.rs` and `final_battle.rs` (`final-battle.md`).
2. A named character (Luke, Leia, Han, the Emperor, Vader, Chewbacca)
   changing container re-runs them (FUN_005457f0).

**Character command and the seat of power:**

1. CommandKind is the character short `+0x96` (FUN_004ee350). A move
   clears it, except between capital ships of one fleet (FUN_00560d50);
   see `character-command.md`.
2. The Emperor's move re-runs the seat-of-power check (FUN_005617b0); the
   port is `seat_of_power.rs`.

**Character system:**

1. Loyalty: base at `+0x66`, enhanced bonus at `+0x8a` — both 0-100, stored as `short`
2. Hyperdrive modifier: `+0x9a` (short), non-negative, no upper bound — affects Han Solo fleet speed
3. Force fields: `piVar4[0x23]` as `short` = Force experience; `[9] >> 6 & 3` = 2-bit Force tier
4. Two distinct Jedi states: `+0x1e & 1` = is_jedi_but_not_discovered (triggers discovery event)

**Object identity:**
- `0x90000109` — Coruscant (`seeds.rs`), the Emperor's seat of power (FUN_005617b0)
- `0x98000481` — Jabba's Palace (FUN_005442f0, FUN_00544da0; `jabba.rs`)

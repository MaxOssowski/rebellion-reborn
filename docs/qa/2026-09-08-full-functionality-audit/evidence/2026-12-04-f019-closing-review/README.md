# F-019 closing review

Date: 2026-12-04. Machine: CachyOS Linux. Base commit `36d276c4`; the code
under review is unchanged since `4996ac93`, which batch b326 (2026-12-02)
passed in full.

## What was still open

The finding listed three open items. The review checked each against the
code:

- **The Subdue success input.** The audit said the port used diplomacy. It
  no longer does: `missions::member_chance` gives Subdue
  `(stormtroopers - opposing support) + leadership` (`FUN_00569b90`).
- **UPRIS1TB as a loyalty table.** The betrayal system that read it was
  removed on 2026-10-19. UPRIS1TB is now read only by the uprising incident
  (`uprising.rs`, `FUN_00559ce0`).
- **The object target's portrait in the mission dialog.** This was still
  open and is fixed here (below).

The native check of the dialog's entry passed on 2026-10-14
(`../2026-10-14-native-mission-targets/README.md`).

## Production callers

Each path the acceptance names has a production caller:

| Path | Code | Original |
|---|---|---|
| Guarded dispatch | `MissionSystem::dispatch_guarded`, called from `player_command.rs`, `ai.rs`, `integrator.rs`, `save.rs`, `uprising.rs`, `jabba.rs`, `dagobah.rs` and `final_battle.rs` | `FUN_0054bb90`, `FUN_00522b30` |
| Decoy walk | `mission_detection.rs` `decoy_walk` | `FUN_0058a020`, `FUN_00589620`, TDECOYTB/FDECOYTB |
| Per-member roll | `missions::member_chance` | slot `+0x274`, phase 10 `FUN_00592f50` |
| Subdue success | `MissionEffect::UprisingSubdued` | `FUN_0055cb10`, `FUN_0050c910` |
| Seeding Force roll | `seeds_tests.rs` | `FUN_004eee60` |

## The object portrait

`FUN_0042c3b0(.., 1, 1)` draws GOKRES `(class +0x30 & 0xfff)`. It treats
only families `0x08..0x0f` and `0x40..0x7f` differently, and no mission
target is in either range. Every other object therefore shows its mini
less `0x4000`.

The Missions window already followed this rule. The dialog drew it only
for characters, capital ships and the Death Star. It now draws it for all
object targets: defense, manufacturing and production facilities,
regiments, special forces and fighter squadrons
(`mission_dialog::target_portrait`).

| Check | Result |
|---|---|
| New test `every_other_object_target_shows_its_mini_less_0x4000` | Passes; fails without the change (left `None`) |
| Scoped `cargo mutants` on `mission_dialog.rs` | 8 mutants: 7 caught, 1 unviable, 0 missed |
| `rebellion-core` tests | 2,082 passed |
| Clippy on the two touched files | No warnings |
| rustfmt on the two touched files | Only the audited baseline hunks remain; none in the new code |

## Browser gate

`tools/interface-parity/mission-dialog.mjs` passed all 26 cases on both
sides (`mission-dialog-summary.json`).

| Item | Value |
|---|---|
| Browser | Arch Chromium 157.0.8103.78 through the Linux manifest, not the pinned Chrome for Testing |
| Test WASM | `ffda308d…4efec`, built with `REBELLION_GAME_DIR` |

In the `sabotage` case, the dialog now shows the Orbital Shipyard's
portrait above its name. Before the fix the target box was empty. See
`alliance-sabotage-opened.png` and `empire-sabotage-opened.png`; both
screenshots were inspected. The gate masks target art, so the pixel
compare does not cover the portrait itself.

## Not covered

- **No A0 capture of a facility or regiment target.** The rule is the same
  `FUN_0042c3b0` branch that A0 `2026-11-16-edited-saves/x-46` confirms for
  the Death Star.
- **The phase 7i ship and fleet targets were not rerun natively.** They
  share the code path that the native run of 2026-10-14 covered.

Hashes are in `SHA256SUMS`.

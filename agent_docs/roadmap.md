---
title: "Roadmap"
description: "Development milestones from Galaxy Viewer through Release packaging"
category: "agent-docs"
created: 2026-03-11
updated: 2026-10-21
tags: [roadmap, planning, milestones, parity]
---

# Roadmap

<!-- interface-parity-status:start -->
Required interface families: 43. Complete: 43. Partial: 0. Failing: 0. Blocked: 0. Strictly accepted cells: 616/616.
The current CMD-02 GID catalog has 38 scenarios (29 baseline cells and nine additional native filter variants) and 152 faction/viewport executions. Its strict original-evidence and cross-browser gate is complete.
<!-- interface-parity-status:end -->

The delivery notes before “Audit-Driven Parity” are historical implementation
records. They do not establish current parity or release acceptance; the active
audit-driven milestones are the source of truth.

PR #11 checkpoint (2026-09-14): [cockpit routing is corrected](../docs/qa/2026-09-10-interface-parity-audit/evidence/2026-09-14-cockpit-routing-correction.md) for commands `0x131` through `0x133`, both factions, and F1/F7. GID uses its authentic bottom control and can open and close its original menu. Encyclopedia remains fail-closed. The [2026-09-26 Game Options review checkpoint](../docs/qa/2026-09-10-interface-parity-audit/evidence/2026-09-26-game-options-review.md) restores the shared bitmap surface and save/audio/display wiring; PRE-03 strict acceptance remains open.

P62 transports all 187 validated original EDATA images through native and
browser builds. A source cross-check corrects P63 as Message Index evidence.
P64 separately reconstructs both authentic Encyclopedia index shells, seven
category states, right-rail states, and native clipping in a bounded exact
browser gate. P65 adds the complete source-derived 356-entry English catalog,
seven category filters, stable selection, and scrolling without changing saves
or exposing the unfinished production route. P66A strictly extracts 348 topic
texts and 191 image mappings, binds 346 complete topics per faction, and keeps
ten source-empty mission records explicit. Browser topic transport and
composition, contextual entry, production routing, A0 comparison, and every
`OBJ-01` cell remain open. See the [P66A evidence](../docs/qa/2026-09-10-interface-parity-audit/evidence/2026-10-01-encyclopedia-topic-source-bindings.md).

The 2026-10-06 strategic-interface batch restores native cockpit accelerators,
the two-sector-window cap, Message Index interaction, Personnel and Troop
Finders, per-area production destinations, absolute completion days, fleet and
ship Rename, and en-route marks. Both-faction bounded browser gates pass. This
raises the planning estimate to approximately 25%, but accepts no strict cells:
the native Manufacturing and Build Selection windows, complete Status-window
coverage, A0 evidence, and complete state matrices remain open. The recovered production-window
contract is indexed in [the Manufacturing and Build Selection Ghidra note](../ghidra/notes/manufacturing-build-selection.md).

## Galaxy Viewer: historical implementation tranche delivered
*Interactive galaxy data viewer -- native + WASM*

Commits: `4e258bb` (scaffold) > `5905497` (dat-dumper + types) > `fc968ec` (renderer + WASM) > `22b61a6` (review fixes)

Delivered:
- Cargo workspace with 5 crates
- dat-dumper: 22/22 documented DAT files parsed, 3 structural patterns, round-trip byte validated
- rebellion-core: DatId newtype, 11 slotmap keys, dat/ enums, world/ structs, GameWorld root
- rebellion-data: DAT to GameWorld loader (sectors > systems > ships > fighters > characters)
- rebellion-render: macroquad galaxy map with pan/zoom/click-to-select, egui info panel + status bar
- WASM build: 2.9MB browser artifact via scripts/build-wasm.sh

## Living Galaxy: historical implementation tranche delivered
*Automated galaxy simulation — shipped 2026-03-13 by Knesset Athirat*

All 11 deliverables shipped. ~8.7K LOC, 105+ unit tests. See `docs/reports/2026-03-13-knesset-athirat-swarm-report.md`.

Delivered:
- TEXTSTRA.DLL string extraction via pelite (real entity names)
- GameClock with pause/1x/2x/4x speed controls
- 9 seed table loaders + fleet instantiation
- All 51/51 DAT parsers with round-trip validation (29 new)
- Manufacturing system with production queues
- Mission system (diplomacy, recruitment) -- ported from rebellion2's Mission.cs
- Event system (conditional triggers, chaining, deterministic rng)
- AI manager (officer assignment, production priority, fleet deployment)
- Message log UI (egui bottom panel, 6 color-coded categories)
- Mod loader: TOML manifests, RFC 7396 merge patch, semver, hot reload
- Main loop integration (all systems wired)

## War Room: historical implementation tranche delivered
*Full strategy game without combat*

Committed: `6d47a10` (integration wiring — fog/fleet/panels/encyclopedia/audio into main loop)

Delivered:
- Player faction selection + 5 UI panels (officers, fleets, manufacturing, missions)
- Fleet movement on galaxy map (diamond icons, dashed routes, ETA labels)
- Fog of war with monotonic reveal + advance intel at 50% transit
- Encyclopedia viewer with 4 tabs + BMP texture cache from EData/
- Audio system via quad-snd (CoreAudio/ALSA/WebAudio)
- Main loop integration: all draw calls + event hooks wired

## War Machine: historical implementation tranche delivered
*Major strategy systems implemented*

1. Space combat: auto-resolve first, then tactical 2D view
2. Ground combat: regiment engagement, orbital bombardment
3. Blockade mechanics, Death Star construction/destruction
4. Asymmetric victory conditions (control Coruscant; destroy and occupy the mobile Alliance HQ; preserve Standard leader requirements)
5. 3D tactical models: nano-banana-pro concept art → Hunyuan3D Pro/Meshy → Blender sprite sheets. Pipeline proven in World War Watcher (14 models). See `agent_docs/assets.md`.

Ghidra RE of REBEXE.EXE has extensive simulation coverage: the combat call
chain, bombardment formula, 111 GNPRTB parameters, and the C++ class hierarchy
are mapped. Interface RE remains active because 2,790 of 4,934 canonical text
exports are empty. Use the saved project and the
[interface RE ledger](../docs/qa/2026-09-10-interface-parity-audit/reverse-engineering-ledger.md)
for UI work.

## Full Parity: historical implementation tranche delivered
*Named delivery tranche shipped 2026-03-16 by Knesset Shapash; final parity remains open*

Delivered (v0.5.0):
- 4 scripted story chains (Luke Dagobah, Final Battle, Bounty Hunters, Jabba's Palace)
- Han Solo speed bonus, betrayal mechanics, decoy system, escape system
- 10 new Character fields promoted from DAT, mission state flags
- 6 new EventConditions + 6 new EventActions, 15 RE event ID constants
- All 9 mission types with world-mutating effects (sabotage, assassination, rescue, abduction, incite uprising)

## Mod Workshop: historical implementation tranche delivered
*Release candidate — Knesset Elat (v0.6.0)*

Delivered:
- Sensor-radius fog (detection field on CapitalShipClass)
- Captivity state tracking (is_captive, captured_by, capture_tick)
- Research pure advance() contract (caller applies level-ups)
- Save format v4 with mod metadata + FNV-1a hash, migration framework
- ModRuntime: discovery, enable/disable, structured errors, config persistence
- Mod Manager egui panel (discover, toggle, reload)
- Captive escape follows timer `0x38a`, the ESCAPETB guard and regiment input, and autorouting (2026-10-14, `ghidra/notes/captive-escape.md`)
- Research runs as the three research missions and the yards' own timer `0x381`, both through the points hook; the rebellion2 projects and Research panel are gone (2026-10-14, save v36, F-040/F-037; yards 2026-10-17, save v65)

## Release: historical packaging tranche delivered
*Release packaging work by Knesset Hokhmah (v0.7.0); release acceptance remains open*

Delivered:
- 8 new story event chains (0x1e1, 0x1e5, 0x390-0x39A)
- 4 new EventCondition variants + 3 new EventAction variants
- Release packaging scripts (macOS + web)
- Example mod (star-destroyer-rebalance)
- GitHub Actions CI (test + WASM build)
- Vendored web/gl.js
- Release profile (LTO, strip, codegen-units=1)

Remaining:
- HD asset pack bulk execution
- Distribution: itch.io (web), Homebrew (macOS), GitHub Releases

## AI Overhaul: historical implementation tranche delivered
*v0.13.0 — AI balance, observability, autoresearch*

Delivered:
- Distance-based fleet transit (Euclidean, DISTANCE_SCALE=2, MIN_TRANSIT_TICKS=10)
- Starting force distribution (Empire 10 systems, Alliance 3)
- Garrison strength scoring (ships + troops + facilities)
- Galaxy-wide strategic bucketing (7 categories)
- Per-fleet attack targeting with deconfliction + battle repeat penalty
- Two-pass deployment (original parity: primary assign + secondary redistribute)
- Faction-asymmetric doctrine (Empire→HQ strike, Alliance→guerrilla)
- Role-based character AI (Jedi reserved, diplomats prioritized)
- Production doctrine (capital ships > fighters > yards)
- Build completion wiring (manufactured items added to GameWorld)
- HQ garrison defense (first fleet defends HQ)
- ControlKind state machine (Uncontrolled, Controlled, Contested, Uprising)
- Human-readable JSONL event payloads (system/character names)
- Enhanced --summary (galaxy control, transit state, combat diagnostics)
- --jsonl streaming flag for stdout
- REPL commands: systems, transit, events N
- eval_game_quality.py (8 sub-metrics, degenerate detection)
- autoresearch_loop.py (Karpathy self-improvement loop)
- AI parity tracker (maps 6 original functions to our implementation)
- Death Star fleet exemption (always targets enemy HQ)

Campaign results: VICTORY at tick 1188, 211 battles, eval score 0.59

## UI Rebuild — IN PROGRESS
*v0.16.0 — Player-facing UI rebuild following `docs/plans/2026-03-22-001-feat-complete-game-ui-rebuild-plan.md`*

### Completed (2026-03-23/24)
- Phase 1.1/1.2 prototype: custom text main menu and separate setup screen. These are now superseded by the authentic cockpit gate below.
- Phase 1.4: TEXTSTRA.DLL string extraction (1,347 entity names)
- Phase 2.4: Star Wars egui theme (dark space + gold/amber accents, Liberation Sans)
- Phase 3.3: System Context Menu (right-click: control, popularity, garrison, actions)
- Phase 3.4: Fleet Context Menu (right-click: composition, commander, transit, actions)
- Phase 4.1: Research Panel (3 tech tree tabs, progress bars, character assignment)
- Phase 4.2: Jedi Training Panel (Force roster, XP bars, training controls)
- Phase 4.3: Fleet Composition Editor (assign/remove officers, merge fleets)
- Phase 4.4: Bombardment Targeting Panel (fleet selection, damage forecast, fire button)
- Phase 4.5: Death Star Control Panel (construction progress, superlaser targeting, movement)
- Phase 4.6: Loyalty & Uprising Dashboard (per-system danger, betrayal risk)
- Phase 4.7: Expanded System Detail Panel (fleets, troops, facilities, popularity bars)
- Phase 4.8: Character Detail View (skills, Force progression, location, assignment)

### Completed (Knesset Demiurge, 2026-03-24)
- Phase 2.1-2.2: Cockpit Frame + Control Buttons (BmpCache, faction chrome, 9 buttons)
- Phase 3.1: Facility Status Icons (colored squares by type, zoom-scaled)
- Phase 3.2: Sector Boundaries (Graham scan convex hull, 3 SectorGroup colors)
- Phase 3.5: Blockade Visual Indicators (red ring + fill on blockaded systems)
- Phase 5: Tactical Combat View (2D arena, phased combat, targeting, retreat, ground)
- Phase 6: Audio Integration (quad-snd soundtrack, 285 voice lines, SFX, context music)
- Phase 7: Entity Portraits (GOKRES.DLL 61 portraits + 57 ship status views)

### Remaining UI — HD Visual Polish (IN PROGRESS)

- [x] Reconstruct the browser's original 640x480 shuttle-cockpit composition, exact pointer regions, visible settings, direct faction start, and single-loop menu music. Browser review R3 passed 11/11 after finding two R2 defects ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-cockpit.md)).
- [x] Complete the cockpit endpoints and lifecycle: Credits, explicit M4 multiplayer status, gain/mute, return-to-menu, clean second-campaign reset, exact `MDATA.300` menu cue, and original `COMMON.DLL` button sounds. All 500 tests pass; completion evidence is recorded in [F-016C](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-completion.md). Native interactive visual acceptance and semantic canvas accessibility remain release-hardening work.
- [x] Expose all 14 authentic controls through clipped browser semantics while preserving the bitmap-only presentation, exact Rust action/SFX paths, and four-request startup. All 502 tests pass; independent review verified 84/84 focus transitions and all browser gates in [F-016D](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-semantics.md). The then-open native visual gate closes in F-016E below.
- [x] Complete F-016E and P03: add a clearly documented, non-original 30×22 music-only cockpit control using Fable-reviewed Jiff Gorda/SWG Project Thorn cues; preserve SFX while muted; complete native visual acceptance; and pass 10/10 browser checks across four viewports, exact hit geometry, semantics, audio, navigation, and error gates. All 504 tests pass ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-music-toggle.md)).

The April 2026 model shootout remains comparison evidence, but its universal
UltraSharp conclusion is superseded by the
[faithful-HD plan](../docs/plans/2026-09-10-faithful-hd-pipeline/). Original
pixels are now the default parity profile. Optional HD uses reviewed manifests
and family-specific routing.

```bash
uv run scripts/faithful_hd_pipeline.py generate # Deterministic candidate generation
uv run scripts/faithful_hd_pipeline.py verify   # Hash and reconstruction gates
python3 scripts/model-shootout.py --html-only    # Regenerate comparison at data/hd/shootout/comparison.html
```

| Item | Status |
|------|--------|
| Historical model shootout (8 models × 20 BMPs) | COMPLETE; preference evidence only |
| Explicit profiles and manifest foundation | COMPLETE under P45A; [evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-10-faithful-hd-foundation.md) |
| Complete-family learned-model comparison | PENDING under P45B |
| EData encyclopedia images (187 owned originals) | TRANSPORT AND EXACT DISPLAY COMPLETE; AUTHENTIC WINDOWS OPEN |

### Knesset Kothar wa Khasis. Historical implementation (2026-04-07)
*U2 plus the first C1 attempt from Knesset Resheph. P44 supersedes the advisor result.*

Delivered:
- **U2 — Native video playback for decoded WebM cutscenes**: new `crates/rebellion-render/src/video_player.rs` with `VideoPlayer::open/advance/current_frame/is_finished/stop`. Runtime path is PNG frame sequences + WAV sidecars (no ffmpeg/libvpx/gstreamer runtime deps). `scripts/decode-cutscenes.sh` is a one-time local ffmpeg decode that produces `assets/references/cutscene-frames/<name>/frame-*.png` + `metadata.json` + `<name>.wav` (ignored by git). `GameMode::Cutscene` added to `rebellion-app/src/main.rs`, plays `000.webm` on startup before MainMenu and `201.webm`/`202.webm` on victory/defeat. ESC/SPACE skip handling. Graceful `VideoError::NotDecoded` path logs a skip message and proceeds when decoded assets are missing. WASM build unaffected via a cfg-gated no-op stub. New dep: `quad-snd` on rebellion-render (player owns its own audio context).
- **C1 first attempt**: a cascading BIN parser and sorted-frame fallback were added, but later interface review showed that this did not prove original motion or even transport the custom type-302 pixels. P44 replaces the visible idle path with the exact indexed anchors and cumulative type-302 deltas for both factions. `RE-ADV-02` still owns authored action, cadence, preemption, and voice mapping.

Known gaps left for future work:
- Only ~24% of advisor BINs (183 of ~752 per faction) match the simple `u16 count + u16 ids` shape. The other ~76% declare inconsistent lengths and are silently skipped — the game almost certainly uses one or more additional header variants (timing bytes, loop counts, control flags) that have not been decoded. The 24% that do parse now drive authored sequence length/variation; the rest fall through to the legacy path.
- Victory/defeat cutscenes return directly to `MainMenu` rather than chaining through the existing egui victory modal.
- Cutscene audio plays at fixed volume through the player's own quad-snd context rather than through `AudioVolumeState`.
- Task #132 report in `docs/plans/2026-04-03-001-feat-knesset-resheph-final-sprint-plan.md` tracks these.

### Game Seeding Parity — CRITICAL GAP (~12% parity)

*Discovered 2026-03-24 via audit against TheArchitect2018/Deep-Dive-into-SW-Rebellion-PC-Game-Internals/initial_game_seeding_logic*

Full report: `.subdaimon-output/seeding-parity-audit.md`

**What works**: 9 seed table DAT parsing + dispatch, Coruscant fleet/garrison/facilities, Yavin garrison, army table distribution.

**Fixed (M1-M4, 2026-03-24):**
1. ~~Character stat rolling + placement~~ — DONE. SkillPair rolled to concrete stats, named characters placed (Luke/Leia/Han at Yavin, Vader/Palpatine at Coruscant, Mon Mothma at random HQ). 8 tests.
2. ~~Alliance HQ randomization~~ — DONE. Random rim system selected as Rebel HQ, deterministic with RNG seed.
3. ~~Fleet distribution model~~ — DONE. 3-system model (Coruscant/Yavin/Rebel HQ) replaces proximity spread.
4. ~~Difficulty/galaxy size affecting seeds~~ — DONE. SeedOptions threaded through to apply_seeds.
5. ~~Energy/raw materials fields~~ — DONE. System struct extended with is_populated, total_energy, raw_materials.

**Fixed (M5-M8, 2026-03-25):**
6. ~~Support/popularity initialization~~ — DONE. Control buckets (core strong/weak/neutral), support 20-100 for controlled, ~41-59 for neutral.
7. ~~Procedural galaxy generation~~ — DONE. Core/rim bucket percentages from SDPRTB 7680/7681. Energy/raw materials from GNPRTB 7721-7727. Facility generation from SYFCCRTB/SYFCRMTB.
8. ~~Maintenance-budget common unit seeding~~ — DONE. Budget from SDPRTB 5168/5169/5170, bundle rolling from CMUNALTB/CMUNEMTB, low-support garrison pass.

**Seeding parity: COMPLETE.** Verified against TheArchitect2018 seed.js — rim exclusion from maintenance budget is parity-correct.

### Combat Review Fixes — DONE (2026-03-25)

All 10 review findings from Knesset Ma'at resolved:
- Shield absorption double-rounding → single i64 integer division
- `recall_fighters` grounded squad loss → `originally_launched` parameter
- Hardcoded `difficulty: 2` → `GameWorld.difficulty_index` threaded everywhere (space, ground, bombardment)
- TroopClassDef fallback warning → `eprintln!` on missing class
- Tactical fighter shield bypass → shield absorption added
- Tactical weapon type from hull_max → actual `CapitalShipClass` weapon stats
- Dead code (`ButtonSprite::disabled`, `atk_class_defense`) → removed
- Deprecated API (`Frame::none()`) → `Frame::NONE`

This tranche corrected the listed combat defects. Formula, tactical/automatic,
and full combat acceptance remain open under P23–P26.

## Knesset Resheph: historical implementation tranche delivered
*Final parity sprint — 10 delivered tasks across combat, AI, WASM, UI, and eval*

Plan: `docs/plans/2026-04-03-001-feat-knesset-resheph-final-sprint-plan.md`

Delivered:
- Combat: per-weapon-type damage in `phase_weapon_fire()` now multiplies turbolaser, ion cannon, and laser cannon arcs by their class-specific `*_attack_strength` scalars using i64 math throughout. Zero attack strength falls back to raw arc count. 3 tests added.
- Death Star docs: replaced "placeholder" / "not yet decompiled" wording with "best available approximation" after exhaustive GNPRTB search confirmed the current values are not parameterized.
- AI parity: `AiConfig` now includes faction-specific deployment budgets (`alliance_deploy_budget = 0.6`, `empire_deploy_budget = 0.8`) and fleet deployment scales `max_fronts` per faction for `FUN_00506ea0` parity.
- AI parity: dispatch validation advanced from 4/18 to 10/18 decoded gates via new `can_dispatch_to_system()` and `can_dispatch_fleet()` helpers, including strength comparison, loyalty gating, faction checks, and empty-fleet rejection.
- AI behavior: `evaluate_uprising_prevention()` now sends diplomats to low-support controlled systems before they flip.
- AI behavior: `evaluate_ds_escort()` now routes the nearest available fleet to the Death Star as an escort.
- WASM save/load: `rebellion-data` replaced browser stubs with a real `localStorage` backend using manual base64 encode/decode, plus save/load/list/delete support and separate metadata keys for fast `list_saves()`.
- WASM UI assets: `BmpCache` gained cfg-gated path rebasing for browser texture loads and a named DLL resource ID catalog grouped by source (`common`, `strategy`, `tactical`, `gokres`).
- WASM audio: `audio_base_path()` and `AUDIO_PREFIX` now normalize browser audio asset paths.
- Eval parity: `scripts/eval_parity.py` was rewritten into a golden-value oracle backed by `scripts/golden_values.json`, covering all mapped 111 GNPRTB bindings plus combat, economy, research, AI, movement, and victory constants with pass/fail reporting.

## Knesset Shamash-Bet Dabora 3: historical implementation tranche delivered
*Story events + betrayal telemetry sprint — 8 R-tasks delivered*

Plan: `docs/plans/2026-04-08-001-feat-knesset-shamash-bet-story-events-cutscene-plan.md`

Delivered:
- R1: EVT_HAN_RESCUE (0x200) — telemetry twin of 0x383, fires same-tick via EventFired chaining. Silent (no actions). +19 lines.
- R2: EVT_JABBA_PRISONERS (0x231) — consolidator for palace captures. Three OR-branch variants (one per capture ID: 0x385 Leia, 0x387 Chewie, 0x399 Luke). Self-guard via EventNotFired ensures exactly one fires per game. +36 lines.
- R3: EVT_HAN_PERMANENT_FREEZE (0x39B) — 5-stage carbonite escape countdown (FAIL_1 through FAIL_5, ticks 145→205) using existing primitives only (EventFired + TickAtLeast + EventNotFired + CharacterIsCaptive). Terminal state when countdown completes without rescue or self-escape. 7 new constants in events.rs. +81 lines.
- R4: Final Battle heritage gate — single 0x220 EVT_FINAL_BATTLE (no event split). 0x396 action flipped `heritage_known` via SetHeritageKnown (removed 2026-10-18, save v75: the confrontation `FUN_00560200` sets it). Render layer branches BMP in `event_screen.rs`: offset 24 (Vader vs Student Luke) when unknown, offset 32 (Emperor & Vader vs Knight Luke) when known. +heritage_known parameter on event_id_to_resource + show_event_screen.
- R5: Bounty Hunters real spawn — EVT_BOUNTY_ATTACK (0x212) now includes SpawnSpecialForce { at_character: han } + CharacterAssignedToFleet precondition (SF-#7). Test helper assign_han_to_fleet() added; 10 existing tests updated with fleet setup.
- R9: EVT_TRAITOR_REVEALED (0x361) — emitted BEFORE faction flip in integrator with original_faction payload.
- R10: EVT_SIDE_CHANGE (0x386) — emitted AFTER faction flip with DI-H2-compliant payload (char_name, not CharacterKey).
- R13: Stale "notifications" removed from section comment.
- 446 tests (347 core + 50 data + 46 render + 3 doc), zero warnings.

## Knesset Tammuz: historical implementation tranche delivered
*Full parity sprint — 7 phases across combat, telemetry, cutscenes, AI, and advisor*

Plan: `docs/plans/2026-04-12-001-feat-knesset-tammuz-full-parity-sprint-plan.md`

Delivered:
- Phase 1: SpecialForceSpawned arena wiring (A2 — creates SpecialForceUnit in world). A1/A3-A6 already shipped in prior sprints.
- Phase 2: Mission telemetry emissions — EVT_INFORMANT_INTEL (R6), EVT_SABOTEUR_DETECTED (R7), EVT_CHARACTER_HEALTH (R8), EVT_CHARACTER_KILLED from assassination (R11). Death Star kill path was already done.
- Phase 3: Emperor Palpatine 1.5× combat modifier (R12) — scales weapon fire damage when Emperor is co-located.
- Phase 4: Cutscene state machine — `GameMode::Cutscene { kind: CutsceneKind }` struct variant with Intro/Victory/Defeat/Story(u32) kinds. Post-cutscene transitions (Story→Galaxy, others→MainMenu). `GameMode::VictoryModal` with egui overlay. Save lock-out during cutscenes/victory. 8 story cutscene triggers (101–108) mapped to event IDs (0x221, 0x210, 0x212, 0x383, 0x220, 0x393, 0x396, 0x397).
- Phase 5: Advisor BIN v2 cascading decoder — parse rate 12%→99%. Four binary formats discovered (v1 explicit, v2 sequential range, v3 BMP-mapped range, v4 BMP single). ~42% of sequences now use direct BMP resource ID lookup instead of modulo. 11 new tests.
- Phase 6: AI parity closeout — dispatch validators 10/18→15/18, troop deployment with frontline awareness, Death Star multi-target selection + retreat logic, reconnaissance mission dispatch. 7 new tests.
- Phase 7: Code hygiene — 5 stale `controlling_faction` doc comments fixed, unused imports removed.
- 465 tests (355 core + 50 data + 57 render + 3 doc), zero failures.

## AI Parity Status (as of 2026-04-12)

Based on 3-agent review + 23-function GhidraMCP session (2026-03-23) + TheArchitect2018 wiki cross-reference + Knesset Tammuz D1-D5. See `agent_docs/systems/ai-parity-tracker.md` for full matrix.

### Core Pipeline (6 Functions)

| # | Original | Status | Gap |
|---|----------|--------|-----|
| 1 | FUN_00519d00 Galaxy evaluation | DONE | 7 buckets + control_ratio + aggression scaling |
| 2 | FUN_00537180 Primary deployment | AUGMENTED | Per-fleet scoring (4-factor). Original was per-system with capacity check only. **Our model is superior.** |
| 3 | FUN_005385f0 Secondary deployment | AUGMENTED | Original uses FUN_0052e970 (capacity check) + FUN_00506ea0 (faction evaluator). Our aggression model is more nuanced. |
| 4 | FUN_00502020 Garrison strength | DONE | Ships + troops + facilities |
| 5 | FUN_00508250 Dispatch validation | DONE | **All 18 checks resolved.** 15 directly ported, #2/#3/#4 CLOSED — per-cycle caps replace C++ allocation budget tracking. |
| 6 | FUN_00520580 Movement orders | DONE | **Decoded: 2-field struct setter** (not transit calc). 9 lines. |

### Remaining Gaps (P2) — ALL CLOSED (2026-04-14)

5. **Defense facility construction** — CLOSED. FUN_00508660 is an entity-type dispatcher, not a priority function. Current order is FAITHFUL.
7. **AI resource rebalancing** — CLOSED. FUN_00559ee0 looks up RESRCTB (table 0x2b) with a random draw; the resource perturbation is minor. Negligible gameplay impact.

---

## Roadmap: AI Parity Completion (v0.14.0)

### Phase A: Config Externalization — COMPLETE, REMOVED 2026-11-21
*Unblocks autoresearch. ~160 LOC.* Removed 2026-11-21 (save v135, replay
format 2): once the ported AI modules replaced the heuristics, no rule read
`GameConfig`, so the type, `--config`, `configs/autoresearch/`,
`autoresearch_loop.py` and `autoresearch/run-001/` went. The list below is
history.

- [x] Created `crates/rebellion-core/src/tuning.rs` — `GameConfig` with 4 sub-configs (`AiConfig`, `MovementConfig`, `ProductionConfig`, `ScoringConfig`), 16 tunable parameters
- [x] Externalized all AI/movement/production constants — threaded `&GameConfig` through `AISystem::advance()`, `score_attack_target()`, `fleet_transit_ticks_with_config()`
- [x] Added `--config <path>` to playtest binary (JSON with `#[serde(default)]`)
- [x] Default config at `configs/autoresearch/default.json`
- [x] Parity/augmentation split documented per-field in tuning.rs
- [x] Updated `autoresearch_loop.py` to write and pass config files

### Phase B: Research Dispatch (P0 Gap #1) — COMPLETE
*Superseded 2026-10-14: research is a mission (F-040); `DispatchResearch` is gone.*
*AI tech tree progression. ~60 LOC.*

- [x] Added `evaluate_research()` to AISystem — assigns idle characters to Ship/Troop/Facility trees
- [x] Characters matched by primary skill (ship_design ≥ 30, troop_training ≥ 30, facility_design ≥ 30)
- [x] `AIAction::DispatchResearch` variant + telemetry event
- [x] Wired into simulation tick (both factions) and interactive app

### Phase C: Ratio-Based Galaxy Evaluation (P0 Gap #2) — COMPLETE
*Aggression scaling. ~30 LOC.*

- [x] Ported FUN_0053e190: `control_ratio` and `aggression` fields on GalaxyState
- [x] Galaxy control % → aggression: 10% → 0.18, 50% → 0.5, 90% → 0.82
- [x] `max_fronts` scaled by aggression (weak faction opens fewer attack fronts)
- [x] Pass 2 behavior: high aggression → pile onto attacks; low → reinforce

### Phase D: Proportional Redistribution (P0 Gap #3) — COMPLETE
*Replace Pass 2. ~25 LOC.*

- [x] Defensive reinforcement distributes across ALL undefended systems (not just first)
- [x] Round-robin by fewest incoming reinforcements (even distribution)
- [x] Falls back to all controlled systems when no undefended remain

### Phase E: Combat Spread — COMPLETE
*Territory expansion via diplomacy. ~20 LOC.*

- [x] Diplomacy-to-control transition: popularity ≥ 0.6 with ≥ 0.1 lead flips ControlKind
- [x] Existing diplomacy targeting already covers neutral/enemy systems
- [x] More controlled territory → more attack targets → diverse battle locations

### Phase F: Autoresearch Execution — COMPLETE
*Run 001: 20 iterations × 3 seeds.*

- [x] Release binary built (1.5MB, LTO)
- [x] Run 20 iterations × 3 seeds × 5000 ticks
- [x] Baseline: 0.5449 → Final: 0.6483 (+19% improvement)
- [x] 2 accepted mutations: distance_scale 2→3, mfg_target 50→55
- [x] Results at `autoresearch/run-001/`, best config at `configs/autoresearch/best_game_config.json`
- [x] Finding: parameter space is narrow — most mutations cause degenerate games

---

## Audit-Driven Parity, Browser, and Multiplayer Roadmap

The completed milestones above describe implementation delivery, not final
release acceptance. The September 2026 [full-functionality audit](../docs/qa/2026-09-08-full-functionality-audit/)
owns behavior acceptance. Its sister [original-interface audit](../docs/qa/2026-09-10-interface-parity-audit/)
owns visible surface, bitmap, geometry, hotspot, navigation, animation, and audio
acceptance. Their JSON ledgers provide stable finding and feature IDs.

### M0: Truth and Critical Integration — 1 week

- [x] Wire Save, Load, Delete, and the main-menu save picker; browser review r2 passed the 33/33 deletion/reload gate after exposing and fixing empty-slot Load activation ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-save-delete.md)).
- [x] Surface browser corruption/quota errors and move production saves to asynchronous IndexedDB. Done 2026-11-20/21: saves live compressed in IndexedDB, a full quota shows the original's failed-save message, and the storage gates run in Chromium and Firefox (`4cea3712`, `b0853bd9`, `e637e7a8`, `3c410a52`).
- [x] Correct the native HD root, prefetch `TROOPSD.DAT`, and package all 52 game-data entries plus 2,231 BMPs in deterministic `runtime.orpk` (`F-014A`; [browser evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-08-runtime-pack.md)).
- [x] Map all 38 fighter/capital-ship records to authentic GOKRES fleet miniatures and pass independent bitmap/interaction proof (`4589d2e`; F-010B).
- [x] Add the F-011A versioned canonical save-state fingerprint, v9 integrity verification, v8 compatibility, and lossless browser metadata; browser review r3 passed all 34 save/reload/load and bitmap assertions ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-08-state-fingerprints.md)).
- [x] Add the F-011B1 v10 continuation envelope for simulation RNG, second AI, repair, combat cooldowns, and active configuration; preserve real v9 artifacts and pass the 40/40 browser continuation gate ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-state-continuation.md)).
- [x] Resolve the original cockpit command-to-animation table from Ghidra and screenshot evidence, implement it without inferred sequential mappings, and pass the browser bitmap/hotspot/audio tranche ([reference](main-menu-parity.md); [evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-cockpit.md)).
- [x] Persist the original cockpit's faction, difficulty, galaxy size, and game type through save v11. All 495 workspace tests passed and browser review R2 passed 18/18 state, bitmap, storage, network, and error gates. The selection path is closed; the source review later reopened victory resolution semantics ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-game-setup-propagation.md)).
- [x] Close P04 and the remaining P03 functional gates: Credits and Multiplayer destinations, gain/mute, return-to-menu audio, original menu SFX, and clean second-campaign reset. Native build/startup passed; F-016D/E later closed the then-open semantic and native visual gates ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-completion.md)).
- [x] Close F-016D browser semantics: one navigation landmark exposes all 14 original hotspots with selection state, cyclic keyboard traversal, bitmap focus, shared action/SFX routing, and no visible replacement controls. Independent review passed all nine acceptance gates ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-semantics.md)).
- [x] Close P03 final presentation: native visual acceptance and a 10/10 browser acceptance pass for the documented music-only extension without changing the original 14-control contract ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-main-menu-music-toggle.md)).
- [x] Make a clean packaged browser artifact boot in CI. Done 2026-12-11:
  the CI job `package` builds the public own-data package, unpacks it into an
  empty folder and boots it in Chrome (`tools/interface-parity/clean-boot.mjs`:
  SHA256SUMS, the folder picker, its links and notice, a wrong folder refused,
  requests and console clean).
- [x] Link README parity claims to current acceptance evidence.
- [x] Add F-011B2 replay format v1: strict JSON, typed `{tick, sequence, actor}` commands, checkpoint positions, configuration identity, and canonical per-file/aggregate hashes for all 51 simulation DATs ([contract](deterministic-replay.md); [evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-replay-contract.md)).
- [x] Add the F-011B3 recorder/executor with fail-fast checkpoints, save-v11 continuation, stable state-affecting iteration, and a five-process native original-data golden ([contract](deterministic-replay.md); [evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-replay-execution.md)).
- [x] Execute one exact F-011B4 artifact in native and WASM. All nine checkpoints, initial/final fingerprints, and artifact text match; independent browser review passed success, fail-closed, and normal four-request startup gates ([contract](deterministic-replay.md); [evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-replay-wasm-equivalence.md)).

### M1: Simulation Correctness and Determinism — 2–3 weeks

- [x] Prevent in-transit fleet redispatch and travel-progress resets. Active
  orders are immutable until arrival or explicit cancellation, AI candidates
  exclude transit and same-pass reservations, and seed 42 reduced attack
  orders from 306,012 to 78,946 ([F-007A evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-fleet-redispatch.md)).
- [x] Model fleet position explicitly, merge compatible arrivals, and prevent
  production from attaching to in-transit fleets ([F-007B evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-fleet-position-consolidation.md)).
  The arrival merge was retired on 2026-10-05 with joining fleets: it had no
  original source (`ghidra/notes/fleet-join-split.md`).
- [x] Wire ordinary player fleet dispatch through the validated authoritative
  departure path and pass independent bitmap acceptance for both factions
  ([F-007C evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-player-fleet-dispatch.md)).
  Reopened 2026-10-01: the egui context menu that set the destination lost
  its caller in 23d15da, so the player cannot move a fleet, and the fleet
  panel's destination banner and Dispatch button are unreachable. The
  original Move order (below) restores it: menu Move, Confirmed Move, and the
  system window drag pass a two-sided browser gate (2026-10-02), and the
  blockade bit follows the original. Regiments load through the Fleet window
  (2026-10-04, below). Native Linux, both sides (2026-11-28): Move and
  Confirmed Move pass ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-11-28-native-player-orders/README.md)).
  Closed 2026-12-04: the dispatch validates and departs through
  `player_command::dispatch_fleet` (`validate_fleet_dispatch`,
  `begin_faction_fleet_transit`), and both sides pass in the browser and
  natively.
- [x] Resolve every hostile task force at a system as one bounded engagement,
  persist fighter attrition, correct fighter launch and shield handling, and
  suppress unchanged five-tick stalemates. Seed 42 now reports two decisive
  engagements instead of 603 repeated combat events
  ([F-007D evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-10-system-combat-resolution.md)).
- [x] Extend stable ordering and versioned random streams through five 5,000-tick campaign seeds.
  Done 2026-12-11: seeds 1-5 repeat and resume (a load every 250 days) to
  the same fingerprints ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-12-11-five-campaign-determinism/README.md)); save v144 keeps the slot maps' free-slot order.
- [x] Close the F-007E logistics checkpoint: require control for AI production,
  eliminate friendly cycling and production-fed transit fan-in, retain an HQ
  defender, preserve blockaded surface troops, load real `TROOPSD.DAT` class
  stats, and persist repair episodes in save v12. Five seeds finish with 0%
  transit, a 1.0 move/arrival ratio, at most 1.2× initial fleets, and only 0–5
  repair starts ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-10-ai-campaign-logistics.md)).
- [x] Close the verified portion of the F-007E conquest checkpoint: transport regiments within living
  ship capacity, preserve cargo through transit and consolidation, land after
  orbital control, continue unresolved surface battles, persist tactical
  casualties, and occupy systems. Deterministic character capture and
  occupation-based Imperial HQ victory are current behaviors, not accepted
  parity, and have been reopened
  ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-10-troop-transport-occupation.md)).
- [x] Add player troop selection to the bitmap fleet workflow with live
  capacity, authoritative embarkation, transit, and automatic landing
  ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-10-player-troop-dispatch.md)).
  Reopened 2026-10-02: the fleet panel's troop picker lost its caller in
  23d15da and was deleted in F-007C phase 6a, so no player path loads
  regiments onto a fleet. Restored 2026-10-04 through the original order: a
  regiment's Move released on the Fleet window's fleet, opened from the
  sector window's fleet icon; the `fleet-window.mjs` gate passes both sides
  (load, hold, move, land, full-fleet refusal). Native Linux, both sides
  (2026-11-28, Xvfb and xdotool): the load, the unload by drag and a
  no-room refusal pass ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-11-28-native-player-orders/README.md)).
  Closed 2026-12-04. The automatic landing this item first named was
  retired on 2026-10-17 by the owner's choice (no original path lands cargo
  without an order); carried regiments land by an order.
- [x] Establish a cited historical campaign baseline from the original manual,
  contemporary guides, and player testimony. It separates binding mechanics,
  observed original-AI behavior, reverse-engineered behavior, desired
  enhancements, and provisional engineering guards
  ([reference](../docs/reference/campaign-history/)).
- [x] Correct victory semantics: distinguish Coruscant capture from destruction
  and occupation of the mobile Alliance HQ; preserve Standard leader
  conjunctions after Death Star fire; make Death Star loss nonterminal; remove
  the uncited 200-tick grace period; and route contested, unopposed, manual, and
  tactical bombardment through the persisted HQ-survival flag
  ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-10-victory-contract.md)).
- [x] Replace deterministic mass capture with validated capture/evasion
  behavior. Done 2026-11-27 (`c0eaf7db`): the original captures nobody on
  a side change; `Character_vtb0` (`FUN_004ef260`) frees the prisoners
  there and sends the other side's characters, not on a mission, to
  safety. Captures come from missions only.
- [ ] Establish faction liveness and the full cited campaign loop, including
  production, diplomacy, recruitment, intelligence, research, blockade
  follow-up, uprisings, bombardment, HQ relocation, and principal missions.
  Do not require symmetric attack counts from an asymmetric game.
- [x] Enable AI Death Star construction/fire/cleanup and repair parity oracles.
  The Death Star is built as CAPSHPSD 136 through manufacturing (save v94),
  fires through Destroy System (`0x223`), its destroyed system keeps its
  fleets and shows the asteroid field, and the destruction message takes
  TEXTSTRA `0x70c8`-`0x70ca` (F-017, 2026-10-20/21); repair runs on timer
  `0x380` (F-035, save v98). The binary has no build-delay rule for
  sabotage. Done 2026-11-20/21: the AI's sector plans see its Death Star fleet, module 9 brings it home, and its bombarder destroys a system (`6b7cb77f`, `c615446e`).
- [x] Wire the recovered rules the 2026-09-25 test-pruning pass found uncalled:
  research gating of buildable ships (F-018), the decoy roll and the SUBDMSTB
  Subdue success check (F-019; both now run, its remaining phases are
  tracked below, and the Subdue success's browser pass passed on
  2026-10-20), mod dependency errors (F-020), and blockade troop
  destruction (F-021; tracking now persists in save v15, browser pass
  pending). Done: F-018 and F-020 remediated, the Subdue pass ran 2026-10-20, and the blockade troop loss passes its browser gate (`841a4614`, `df450e97`, 2026-11-19).
- [x] Correct or re-source the code behaviors the 2026-09-26 citation audit
  found without a binary source: the economy's KDY production modifier
  (F-023), the Emperor's 1.5x battle bonus (F-024, remediated 2026-10-21:
  removed with the round formula, no battle code reads the Emperor), and
  family-`0x34` Death Star detection (F-025, remediated 2026-10-21: the
  CAPSHPSD family `0x18` record 136). The revolt lifecycle, uprising incident, and
  disaster now follow recovered code (F-026, browser verified 2026-10-21).
- [x] Move the remaining probability-table consumers to the recovered step
  lookup (F-028, remediated 2026-10-21: golden change named in `83facd86`)
  and the informant and resource incidents to their recovered timers
  (F-029, remediated 2026-10-18; native run 2026-10-18).
- [x] Port the en-route delivery of manufactured objects on the recovered
  per-object transit (F-030, save v16; browser pass 2026-10-20, autoroute
  save v100). Its messages follow the original classes: Units Deployed at
  departure, Unit Arrival, Facility Lost and per-area Facility Idle
  (2026-10-21).
- [x] Port the mission phases, decoys, and per-member success roll (F-019).
  The rules are in `ghidra/notes/decoy-roll.md`, `mission-lifecycle.md`,
  `ai-mission-planning.md`, and `mission-dialog.md`. Phases 0-6 have landed:
  the lifecycle, detection, the per-member roll, the recruit pool, sabotage
  targets, legality, the AI team and decoy selectors, the original mission
  dialog, dispatch telemetry, and the dialog's browser gate. Phase 7 ports the
  original entry (right click, Mission, targeting cursor, target), removes the
  invented entry points, and traces refusals to the advisor; the entry passes
  its browser gate for both sides and its native check (2026-10-14). Closed
  2026-12-04: the dialog draws every object target's portrait
  (`FUN_0042c3b0(.., 1, 1)`), and the closing review found the two listed
  Subdue and UPRIS1TB divergences already gone
  ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-12-04-f019-closing-review/README.md)).
- [x] Port the Move and Confirmed Move orders (`0x201`/`0x202`): the pop-up
  menu items, targeting with the `+0x70` hit test, and the list drag
  (`FUN_006083c0` notification `0x29a`). This restores player fleet movement
  (F-007C). Retire, the Command submenu, and Status share the menu. Phases
  0-8 have landed and pass the `fleet-move.mjs` and `fleet-window.mjs` gates
  for both sides; the native check passed on both sides on 2026-11-28, Move
  and Confirmed Move with its transit-days window
  ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-11-28-native-player-orders/README.md));
  closed 2026-12-04.
- [x] Trace what sets the system blockade bit (`+0x88` bit `0x20`) and replace
  the uncited `BlockadeSystem::system_is_blockaded` rule (F-007C). It follows
  `FUN_0050b8e0` (`ghidra/notes/blockade-bit.md`); the Move confirmation's
  blockade branch meets only a stale bit in the original, so it stays
  unreachable in the port.
- [x] Trace and port the original order that loads a regiment onto a fleet,
  through the existing capacity and embark core (F-007E player troop
  dispatch). A regiment's Move released on the Fleet window (type 4,
  `FUN_004a2630`) loads it (`ghidra/notes/fleet-window.md`); the port holds
  the cargo aboard at its loading system until the fleet arrives elsewhere
  (save v24). The native check is tracked with F-007C.
- [x] Port the sector window's four quadrant icons (`FUN_00459e30`) and the
  windows the other three open: the System window (type 9), the System
  Defenses window (type 10, `FUN_004a7790`) and the Missions window (type
  11, `FUN_0049f130`), each with its rail icon (`ghidra/notes/sector-quadrants.md`).
  The `sector-quadrants.mjs` gate passes both sides, its pixel compares exact
  against STRATEGY.DLL and GOKRES.DLL. A native check remains.
- [x] Port unloading a regiment by hand and regiment travel
  (`ghidra/notes/regiment-unload.md`). A regiment dragged out of the Fleet
  window's Troops tab, or a surface regiment's Move, issues `0x201` against
  the release window's `+0x70` (`FUN_00556390`): within one system it lands
  or boards at once; across systems it travels at speed GNPRTB 1
  (`FUN_004f63f0`, `FUN_00556430`) and is placed on arrival (save v25).
  Another side's populated destination is refused (`FUN_0053d430`, 1/0x28).
  The `fleet-window.mjs` gate passes both sides. A native check remains.
- [x] Port joining and splitting fleets (`ghidra/notes/fleet-join-split.md`).
  A fleet's or ship's Move released on another fleet joins it
  (`FUN_004ffc90`, `FUN_004feca0`), and an emptied fleet disbands
  (`FUN_004fe630`); a ship's Create Fleet (`0x270`, sort 50, TEXTSTRA 12319)
  or Move to its own system makes it a fleet of its own (`FUN_005809c0`,
  `FUN_00509b40`, `FUN_00507750`). A Capital Ships tab item drags like a
  regiment. Across systems the movers depart as a fleet and join on arrival
  if the target is still there (port: hyp; save v26). The port's merge of
  every compatible arrival (F-007B) is retired: no original rule merges
  fleets the player did not join (Tom, 2026-10-05). The `fleet-window.mjs`
  gate passes both sides. A native check remains.
- [x] Port the Fleet Finder (window type `0x15`, `ghidra/notes/fleet-finder.md`).
  The cockpit's control (`0x12e`) or F3 opens it (`FUN_0042a0c0`); it lists
  the side's fleets, or in Ship Finder mode their capital ships, by name
  under All, Alliance and Imperial tabs (`FUN_00462be0`); a typed name picks
  the row it best begins (`FUN_00609650`), and Display, Enter or a double
  click opens the system's sector window and its Fleet window with the
  fleet or ship selected (`FUN_00429440`). The `fleet-finder.mjs` gate
  passes 18/18 across both sides, including an authentic covered sector
  window and an open Fleet window; its chrome is exact against STRATEGY.DLL.
  The Finder now remains above modeless windows. Transport-limited native
  journeys remain open under F-007C.
- [x] Balance one-ship fleets in the AI. With the arrival merge retired, the
  AI's own fleets no longer combine where they meet: in seed 42's 1,500-tick
  dual-AI run the fleet count at its six snapshots runs 5, 6, 11, 11, 17, 17
  where it ran 4, 4, 9, 9, 15, 15. Teach the AI to avoid lone-ship fleets,
  or join them by condition, and measure against that run (Tom,
  2026-10-05). Closed 2026-11-27 as following the original: every one-ship
  fleet comes from a traced sector planner order (`FUN_004782a0`,
  `FUN_00478aa0`, `FUN_00478690`, `FUN_00477a40`), the original's join
  (`FUN_004b0c90`) is ported, and idle fleets return to a base
  (`720e36d8`); a join by another condition would be invented
  ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-11-27-one-ship-fleets/README.md)).
- [x] Source or retire the port's automatic landing (F-007E: cargo lands
  when its side alone orbits a system). The unloading trace finds no
  original path that lands cargo without an order
  (`ghidra/notes/regiment-unload.md`, "What happens to the rest of the
  cargo"). Retired 2026-10-17 by the user's choice: carried regiments stay
  aboard until an order moves them.
- [x] Port targeting of characters and objects (`+0x68` hit test, the walk up
  from a team member) so the dialog offers Rescue, Assassination, and
  Abduction (F-019; phases 7g-7i, 2026-10-14).
- [x] Trace the galaxy view's right click on a system or fleet, then port
  what it opens. Done: `WM_RBUTTONUP` opens the object menu (`ghidra/notes/galaxy-view-input.md`, `object-popup-menu.md`); the map neither zooms nor pans.
- [x] Play the advisor's mission-refusal reactions (P34; the slots are in
  `ghidra/notes/mission-dialog.md`, "Refusal"), replacing the message-log
  stand-ins. Done 2026-10-29: `AdvisorSchedule::refused` and the app's `refusal_status` (`ghidra/notes/mission-dialog.md`, "Refusal").
- [ ] Add the original mission kinds the port lacks (F-040). Ported:
  Reconnaissance, Research, Palace, Bounty, Jedi Training (no AI planner
  sends it in the original), Dagobah, Pickup, Move, and Return (members of
  an ended agent mission go home to where they joined it, save v91,
  2026-10-20). Vacation is excluded: nothing in the original creates it.
  Adrift `0x44` is an order since 2026-10-20 (save v93) and Autorouting
  `0x43` since 2026-11-27 (save v142, escapes and side changes; abode and
  ship trips keep a direct transit). The jails are excluded: only a side-3
  character can reach one (`ghidra/notes/mission-lifecycle.md`).
- [x] Let the player move characters (F-040, 2026-10-20): the menu's Move
  and Confirmed Move (with its transit window), a Move aboard a fleet (save
  v92), and the Fleet window's Personnel menu and drag. The drag out of
  the Defenses window followed (`6046df4dc`).
- [x] Gate uncited simulation rules with `tools/provenance-scan`; its baseline
  may only shrink (F-031; 130 items after F-032 transit, empty on
  2026-10-21 with `combat.rs`'s items tagged `hyp:` for F-033).
- [x] Port fleet transit time from `FUN_0055d8c0` (F-032 transit; bombardment
  and fog remain).
- [ ] Replace the invented rules found by the invention review, one system at
  a time: transit and bombardment (F-032), strategic combat (F-033), missions
  (F-034), manufacturing and repair (F-035, remediated 2026-10-21), AI
  (F-036), economy and research
  (F-037, remediated 2026-10-17; native run 2026-10-18; setup pass,
  unpopulated systems and the invented support bands 2026-10-21), character timers
  and story events (F-038), and false notes (F-039).
- [x] Pass five reproducibly configured 5,000-tick seeds: Empire ships in
  transit within 0.5-1.5× of the original's 18.0% (owner 2026-12-01, in place
  of transit ≤10%), orders ≤1.5× arrivals, and fleet arena ≤3× initial. Record 50–400 engagements, eight
  systems, busiest-system ≤40%, and 10% minority-faction attack share as
  diagnostics until original telemetry or calibrated playtests justify hard
  lower bounds.
  2026-11-28 (`b7984cda`, seeds 1-5): orders/arrivals 0.55-0.72 and fleets
  1.6-3.0× pass; transit 44-70% fails, from the ported planners' moves and
  a base-choice loop of `FUN_004af8a0` itself ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-11-28-five-campaigns/README.md)).
  The transit guide awaits the owner's decision.
  2026-12-01: the owner replaced the 10% guide by the comparison with the
  original (18.0% of its ships in transit). Seeds 1-5 by ship: Empire 15.5%
  (band 9.0-27.0%) passes; Alliance 28.1% diagnostic
  ([evidence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-12-01-ship-transit/README.md)).
  Same runs: orders/arrivals 0.56-0.76 and fleets 1.1-2.5× pass. Diagnostics:
  battles 45-251 (seed 1 under 50), 21-41 systems, busiest 11-47% (seed 4
  over 40%); the attack share is not in the telemetry.

Parameter autoresearch remains paused until this milestone closes; otherwise it
would tune around known simulation feedback defects.

### M2: One Authoritative Game Engine — 3 weeks

- [x] Route the app and playtest through one simulation tick API and event sink.
  2026-11-20: one day implementation (F-012, `dac89db7`): the app and the
  playtest run the same day functions; the app's presentation is
  `DayPresentation`. The app's events still reach its messages through
  those hooks rather than one shared event sink.
  Done 2026-12-01: the day's API is `begin_simulation_day_with`,
  `run_ai_passes` and `close_simulation_day` (`run_simulation_tick` is
  their burst), and its one event sink is the `PerceptionIntegrator` both
  runners pass in. `the_app_s_day_with_its_presentation_matches_the_headless_runner`
  now also compares the integrator's events: over 40 days of seed 42 the
  app's day with its presentation records the runner's events, one for
  one, and reaches its state. The app's messages read the same step events
  (`DayStep`) before they are applied; they are a view, not a second source.
- [x] Move the panel-action handling out of `rebellion-app/src/main.rs` into
  modules native tests reach; every mutation run leaves survivors there. Done 2026-11-22 (`332a74b6`, `26d9ccfd`, `971f9e43`).
- [x] Make automatic, tactical, and ground combat share resumable core state and calculations. Tactical ground damage and occupation capture now persist.
  Done 2026-12-01 (`docs/plans/2026-11-30-m2-shared-combat-state.md`,
  `cf831615`..`996dfbd4`): one battle, one loss writer and aftermath,
  Simulate fights the day's battle, Simulate Remainder finishes as the
  abstract battle, and the shared calculations are one function. The
  original saves no battle (Save is grey in states `0x14`..`0x17`), and
  its ground assault runs outside the battle module.
- [x] Construct the victory modal and unify win/loss transitions. The tick-loop victory check now opens the modal (F-005 re-check, 2026-10-14); cutscene policy, defeat wording, and a browser pass remain. Done 2026-10-30 to 2026-11-23: the endings, films and their no-repeat rule follow A0 (`1886c2be`, `e3f4ee61`, `4ee3b09a`), and the ending cells pass the interface ledger.
- [x] Remove `AdvanceTicks` or make it execute the real simulation. Done 2026-10-14: queued days run through the simulation (`78c39acd`).
- [x] Prove identical fingerprints for the same seed and command stream across app/playtest, native/WASM, and auto/tactical paths.
  2026-11-20: the `sweep-v1` gate matches native and WASM on seeds 1-3 over
  200 days with the AI passes burst and spread, and on one staged battle on
  each combat engine (`portable_math` fixed a tactical `f32` divergence).
  2026-11-29: the app's player commands and Battle Alert answers replay
  (session log), natively and in the browser. Open: played tactical
  battles, and automatic = tactical, which are different engines
  (`deterministic-replay.md`).
  Done 2026-12-01: app = playtest (state and events, test above); native =
  WASM in Chromium and Firefox (`sweep-v1`, both engines' staged battle;
  `evidence/2026-12-01-firefox-replay/`); a played tactical battle replays
  through its recorded outcome (2026-11-29, `apply_tactical_outcome`); and
  the automatic path is one battle whether the day fights it or the Battle
  Alert's Simulate does (`simulate_results_fights_the_battle_its_day_drew`,
  M2 stage 2). Automatic and tactical stay two engines, as in the original
  (M2 stage 5: `FUN_005b54d0` against the tactical damage slots), so no
  fingerprint can be shared between them.

### M3: Exceptional Browser Runtime — 3 weeks

- [x] Replace thousands of serial startup requests with deterministic `runtime.orpk`; both factions now boot in four requests with lazy bitmap decode and zero loose asset requests (`F-014A`).
- [x] Complete `UIP-T01` through `UIP-T05`: replace the synthetic strategy,
  object-window, report, and tactical surfaces with the original bitmap-driven
  compositions for both factions. No invented visible control may satisfy a
  parity cell. Done 2026-11-20: every interface ledger cell is passed or excluded after a trace.
- [x] Complete P44 / `RE-ADV-01` for the advisor idle-frame tranche: recover
  type-302 decoding, stage all 3,988 ALSPRITE/EMSPRITE frames, render both
  faction pairs in native/WASM, and fail closed with browser-visible diagnostics.
- [x] Complete P46A / the first `RE-STR-01` checkpoint: render both faction
  shells on one centered 640x480 canvas, crop the extra source row, apply the
  recovered galaxy apertures, and share their transform across map layers,
  hit tests, blockades, and advisors. The reference rail and the rest of
  `UIP-T01` remain open.
- [x] Complete P46B / the primary `RE-STR-02` checkpoint: remove the replacement
  text strip; render both factions' six exact normal and captured-press bitmap
  pairs; reproduce native capture, release, palette-key, and strict-edge input;
  prevent them from opening replacement destinations; and withhold the
  replacement message and status bars that covered them. A0 captures, the disabled path,
  original destination windows, speed and GID controls, and the rest of
  `UIP-T01` remain open.
- [x] Complete the first UIP-B01 strategic-navigation checkpoint: replace the
  invented sidebar with recovered sector and detailed-system shells, original
  planet and tab resources, double-click routing, modeless focus and close,
  plus both factions' 12-slot minimize/restore rail geometry. Nested tab
  compositions, commands, exact rail thumbnails, uncommon states, and the
  complete `CMD-03` and `CMD-04` acceptance matrices remain open.
- [x] Complete P46D / the detailed-system item checkpoint: populate all six
  core tabs with source-mapped GOKRES miniatures and displayed entity labels;
  restore selection, foreground focus, and the three-column scrolled viewport
  with STRATEGY `10365` through `10369`; preserve tab, item, and scroll state
  through rail restoration; and prevent stale hostile views from exposing
  opposing objects without current system intelligence. Nested compositions,
  drag and command paths, exact original intelligence semantics, uncommon
  states, exact rail thumbnails, and A0 acceptance remain open.
- [x] Complete P47A / the first `UIP-B02` checkpoint: draw the original bright
  STRATEGY 902 galaxy at canvas origin beneath the strategic layers, preserve
  source-aligned faction crops, use the same original bytes in native and
  packaged WASM, and pass muted browser acceptance with no findings.
  P47B later proves this is the Display Off resource.
- [x] Complete P47B / the default Popular Support checkpoint: select STRATEGY
  903 for active GID, restore the exact faction GID control, compact legend,
  native marker families and support thresholds, remove synthetic overlays
  from the default parity view, preserve system activation, and pass four
  muted faction/viewport browser campaigns with no product findings. The
  code-built menu, expanded legend, remaining modes and overlays, sector art,
  exact map input, and complete `CMD-02` matrix remain open.
- [x] Adopt the interface-parity acceleration sidecar: bundle the complete GID
  family, build one permanent fresh-process muted browser harness, use
  deterministic test-only fixtures, generate repeated status prose from
  canonical JSON, and reserve full workspace, WASM, and browser verification for
  the family gate. The first test-only 38-scenario harness and code-built GID
  command tree are implemented. All 152 muted browser probes pass, but no
  original-executable captures are accepted. The original floating legend,
  non-support filter predicates, special markers, native comparison, and
  complete `CMD-02` acceptance remain open.
- [x] Restore the P49 Message Index rail resting artwork: map nine controls
  per faction from `FUN_00427270` and verify all eighteen STRATEGY BMPs
  pixel-for-pixel in the muted 640x480 browser harness. `CMD-08` remains open
  for illuminated/unread states, pointer routing, the original index window,
  categories, navigation, and its full acceptance matrix.
- [x] Restore the P60 original Game Speed control: the day readout and its
  right-click STRATEGY menu with Pause, Very Slow, Slow, Medium, and Fast (the
  original has no faster speed); the stop-day pause with the REBDLOG "Resume
  Game Play?" alert; and the Alt+P and Alt+NumPad accelerators. Save v14
  persists the speed and pause stop. Statically recover the Message Index
  window, categories, rail resting path, and Advice slowdown. `CMD-05` stays
  open for A0 comparison, the wall-clock rate unit, and font and tooltip
  details; `CMD-08` for rail illumination and the window itself.
- [x] Complete P62, the bounded encyclopedia-artwork transport checkpoint:
  validate all 187 owned `EDATA.NNN` images, package them under a dedicated
  namespace, route them to a lazy native/WASM cache, preserve nearest sampling
  and exact missing-asset diagnostics, and prove `EDATA.042` at 80,000 of
  80,000 source pixels in a fresh muted four-request browser session. The
  authentic catalog, index and topic windows, text and entity bindings,
  navigation, and every `OBJ-01` acceptance cell remain open.
- [x] Correct and preserve the P63 Message Index shell checkpoint: recover the
  470-by-331 faction compositions and ten command `0x79` through `0x82`
  control pairs, block click-through into the galaxy, and compare normal,
  every held state, and one outside edge across two fresh muted browsers at
  3,733,680 of 3,733,680 source pixels. Independent visual review found no
  P0-P3 issue. Populated rows, navigation, clear/delete actions, Advice
  slowdown, chat, production routing, A0, and every `CMD-08` acceptance cell
  remain open. The separate authentic Encyclopedia remains open under P35.
- [x] Complete the P64 bounded Encyclopedia index-shell checkpoint: recover
  both 470-by-330 faction compositions, seven selected category states, three
  rail held states, native `0x75` clipping, modal boundaries, exclusive-edge
  and transparent-pixel rejection, opaque press capture, and drag cancellation.
  Compare 32 states and 4,963,200 source pixels exactly
  in two fresh muted browsers, then retain independent source and visual
  reviews. Production labels, rows, topics, navigation, routing, A0, and every
  `OBJ-01` cell remain open.
- [x] Complete the P65 bounded Encyclopedia index-catalog checkpoint: build the
  immutable 356-entry catalog from the owned DAT and TEXTSTRA sources, apply
  all seven recovered family filters and English labels, preserve compound
  object identity through category changes, and support nine-row selection and
  scrolling. Verify 22 two-faction browser states, including the native
  selected-category no-op, and all 1,567,280 static shell pixels while
  preserving the complete P64 regression matrix. Topic
  composition, ENCYTEXT/EDATA bindings, contextual entry, production routing,
  A0, and every `OBJ-01` cell remain open.
- [x] Complete the P66A Encyclopedia topic-source checkpoint: strictly extract
  the owned English ENCYTEXT and ENCYBMAP resources, reproduce ordinary,
  system-picture, and factional mission lookup identities, bind all supported
  index objects, and report missing source parts without invented fallback.
  Browser transport, topic composition, interactive navigation, contextual and
  production routing, other languages, A0, and every `OBJ-01` cell remain open.
- [x] Restore the P50 GID root and submenu frame from STRATEGY 10100 through
  10107. Paint repeated edges in four batched meshes, remove the invented menu
  fade, and check native-size root pixels against the source BMPs in both
  factions. Menu interior, typography, exact geometry, remaining GID rules,
  original-executable captures, and `CMD-02` acceptance remain open.
- [x] Remove the P51 unproven GID row-hover wash, retain submenu routing, and
  verify every visible source-frame pixel under the detailed system window.
  Original hover/focus art and full window-stacking acceptance remain open.
- [x] Complete the P52 first tactical-shell checkpoint: render TACTICAL 1000
  on the 640×480 canvas, replace active-combat replacement panels, wire bitmap
  pause, red Alliance and green Imperial highlight/dim states, and zoom, and
  verify both factions and viewports
  in fresh muted browser sessions. Procedural battle contents and all 106
  `TAC-01` through `TAC-07` cells remain open.
- [x] Complete the P53 tactical input-state checkpoint: apply the original
  palette-key hit mask and outer-edge exclusion to each working tactical
  control, render zoom pressed resources 1045/1047 while held, and verify
  inert matte pixels plus exact zoom round-trip restoration in both factions
  and viewports. Drag/repeat semantics and all 106 tactical cells remain open.
- [x] Complete P54 reproducible tactical 3D staging: preserve all 87 type-301
  DirectX meshes and 397 type-303 texture or palette resources from an owned
  `TACTICAL.DLL` in a validated content-addressed store. Keep the proprietary
  output ignored. Binary X and type-303 decoding begin in P55.
- [x] Complete P55 deterministic tactical conversion: decode all 87 binary-X
  meshes, 370 indexed images, and 27 palettes into a verified content-addressed
  runtime store. Confirm topology, bounds, materials, and 59 texture links
  against Assimp 6.0.5 raw import. Keep proprietary output ignored.
- [x] Complete P56 single-resource browser rendering: package exact typed
  resource `2560/1033` and `SDESTI52.BMP/1033`, render the pair through a
  normals-aware depth-tested WebGL 1 path, and prove draw submission against a
  negative control in eight fresh muted browser cases. Keep its DAT identity,
  original camera and palette activation, production integration, and all 106
  tactical acceptance cells open.
- [x] Complete P57A source-bound three-LOD selection: package exact resources
  `2560/1033` through `2562/1033` plus both named textures, preserve the far
  mesh material color, reproduce the original divide-then-round predicate, and
  verify all fixed selections in 20 fresh muted browser cases. Keep live
  same-renderer switching, no-churn proof, original view rules, production
  integration, and all 106 tactical acceptance cells open.
- [x] Complete P57B1 live cached-slot switching: exercise one renderer through
  `2560 -> 2561 -> 2562 -> 2561 -> 2560` with the authentic bitmap zoom
  controls, prove exactly one family load, and verify both factions and both
  viewports in 24 fresh muted browser cases. Keep the test-only zoom-to-depth
  bridge excluded from production and all 106 tactical cells open.
- [x] Complete P57B2A source-camera and D-pad proof: recover the two faction
  entry views, field zoom, clip planes, four orbit commands, adaptive step,
  pitch bounds, and Direct3D handedness conversion; render the original normal
  and held directional bitmaps; and pass the 28-case muted browser bundle.
  Keep every strict tactical cell open pending A0 view acceptance.
- [x] Complete P57B2B1 selected-object target proof: recover command 9's
  selection-ID and retained-frame `LookAt` path, activate source resources
  1058/1059, center the selected production fallback ship, and pass the
  focused four-case and complete 28-case muted browser gates. Keep the fixture
  object IDs provisional until P58 joins stable DAT and tactical identities.
- [x] Complete P57B2B2 active-force layout proof: recover the original
  `100 + 3 * max(force object count)` battle extent, exclude docked fighter
  groups, derive the four source lanes, and verify both factions and viewports
  in four fresh muted browser journeys. Keep production object placement and
  every strict tactical cell open pending stable identity and A0 evidence.
- [x] Complete P57B2B3 production participant placement: retain DAT class and
  unfiltered fleet-roster identity, reproduce the exact signed-zero and
  alternating five-unit X slots on all four lanes, target the selected source
  world point through the handedness boundary, and pass the full 28-case muted
  browser bundle. Keep DAT-to-tactical resource joins, production 3D family
  selection, and every strict tactical cell open pending A0 evidence.
- [x] Complete P57B2C1 authored transform and system palette selection: remove
  inferred center-and-fit normalization, preserve source coordinates with only
  the recovered Z reflection and winding reversal, package palettes 5531
  through 5557, select `5530 + SYSTEMSD.picture_id`, and pass the focused
  four-case and complete 28-case muted browser gates. Keep every strict
  tactical cell open pending A0 evidence.
- [x] Complete P57B2C2A source light-rig recovery: replace the provisional
  shader light with `FUN_005d4d10`'s directional RGB `0.8` frame at source
  `(5,5,-1)`, Z-constrained origin target, ambient RGB `0.5`, and transformed
  surface-to-light vector; pass the focused four-case and complete 28-case
  muted browser gates. Keep every strict tactical cell open pending A0 evidence.
- [x] Complete P57B2C2B retained-mode render-state recovery: preserve explicit
  dither-off state, Gouraud lighting, nearest/no-mip filtering,
  `D3DCULL_CCW`, LessEqual depth with writes, specular-off behavior, and
  diffuse-plus-emissive materials; pass the focused four-case and complete
  28-case muted browser gates. Keep every strict tactical cell open pending A0
  evidence.
- [x] Complete P58A tactical resource identity: join all 29 capital ships,
  eight fighters, and the Death Star from stable DAT identities to their
  original tactical ordinals and resource bases; replace approximate ship
  sprite arithmetic; validate and pack all 87 meshes and 397 textures; and
  pass the complete 28-case muted browser gate. Keep production family drawing,
  A0 comparison, and every strict tactical cell open.
- [x] Complete P58B production capital-family rendering: install the complete
  source corpus in native and browser builds, load exact joined three-LOD
  families on demand, render live Mon Calamari and Strike Cruiser participants
  at their recovered source positions, and pass the hardened 36-case muted
  browser gate with paired 3D-off framebuffer controls. Keep fighters,
  selection presentation, effects, commands,
  outcomes, A0 comparison, and every strict tactical cell open.
- [x] Complete P58C tactical fighter rendering and projected interaction:
  render the exact type-303 close, far, and indicator resources through the
  recovered detail predicate; move capital selection, focus, targeting, and
  framing onto projected mesh bounds; and pass the 36-case muted browser gate
  with paired controls. Keep every strict tactical cell open pending A0.
- [x] Complete P58D production fighter-detail journey: focus the test camera on
  each faction's real fighter, exercise the original zoom controls through all
  nine independent indicator/far/close transitions, retain both cached
  families, and pass the 40-case muted browser gate. Keep every strict tactical
  cell open pending A0.
- [x] Complete P58E task-force and fighter-group presentation: restore all
  eight task-force controls and four RGBY fighter controls from source art;
  add source-shaped hit testing, mutual exclusion, Ctrl assignment, F1 through
  F12 routing, and selected fighter portraits; then pass the 44-case muted
  browser gate. Keep automatic production grouping and every strict tactical
  cell open pending A0.
- [x] Complete P58F1 system-selected tactical planets: recover the executable
  selector chain, bind `SYSTEMSD.picture_id` to type-303 planet
  `5500 + selector` and palette `5530 + selector`, reject mismatched pairs,
  and pass the 44-case muted browser gate. Keep exact retained-frame placement,
  visibility conditions, and every strict tactical cell open pending A0.
- [x] Complete P58F2 tactical impact effects: recover the executable hit-message
  and stage dispatcher, restore all six type-303 hit, damage, and destruction
  families with exact frame counts, draw sizes, priority, 10 Hz cadence,
  indexed transparency, and target attachment, and pass the 48-case muted
  browser gate. Keep retained projectile geometry, shield or field semantics,
  fighter emission, audio, and every strict tactical cell open pending A0.
- [x] Complete P58F3 tactical projectiles and fields: recover all retained
  projectile vertices and face variants, weapon thresholds, longitudinal
  scales, material selectors, interpolation and duration; restore both
  128-by-128 field families, 10 Hz animation, source counts, and shared gravity
  priority; then pass the 52-case muted browser gate with selector-color
  framebuffer probes. Keep exact command timing, fighter emission, special
  weapons, audio, and every strict tactical cell open pending A0.
- [x] Complete P58F4 selected-capital damage presentation: bind the source
  tactical ordinal to portraits `2001` through `2029`, composite their lime
  mats over original panel `1302`, render live shield and hull values with
  faction-correct colors, and pass the 56-case muted browser gate. Keep power
  allocation, commands, destroyed selection, Death Star states, and every
  strict tactical cell open pending A0.
- [x] Complete P58F5 selected-capital subsystem and field-source presentation:
  restore the five source-quantized condition families at their exact panel
  positions; retain exact tractor and gravity source IDs; enforce one tractor
  target and four gravity targets per source; preserve gravity priority and
  frame reset; and pass the 60-case muted browser gate. Keep combat-driven
  subsystem damage, interactive command delivery, A0, and every strict
  tactical cell open.
- [x] Complete P58F6 live subsystem damage: route capital and fighter fire
  through one source-derived damage function; preserve inclusive shield-loss
  probability, hull overflow, all five subsystem thresholds and hit limits,
  condition recalculation, and tractor-source cancellation; then pass the
  64-case muted browser gate. Keep exact RNG sequencing, repair, movement
  penalties, A0, and every strict tactical cell open.
- [x] Complete P58F7 subsystem repair and mobility: restore the 50-second
  repair cadence, inclusive damage-control roll, source subsystem order,
  sublight-engine condition, active tractor drag, and full field-frame
  containment; then pass the 68-case muted browser gate. Keep exact global RNG
  sequencing, physical movement, A0, and every strict tactical cell open.
- [x] Complete P58F8 maneuver and movement: restore the source one-through-nine
  maneuver bonus, effective-power velocity, signed faction direction, and
  250-millisecond position integration; then pass the 72-case muted browser
  gate. Keep interactive maneuver delivery, turning, collision, formation,
  A0, and every strict tactical cell open.
- [x] Complete P58F9 tactical command assignment: restore the original
  Maneuvers and Tactics and Missions panels, exact shared order and tactic
  codes, source-shaped controls, disabled states, group delivery, and
  commit/cancel semantics; then pass the 76-case muted browser gate. Keep order
  execution, Death Star enablement, turning, collision, formation, A0, and
  every strict tactical cell open.
- [x] Complete P58F10 tactical order execution: connect Left Hook, Right Hook,
  Hammer, and Anvil to the recovered pi-over-eight, 0.75-scale waypoint
  executors; execute Hold by clearing movement intent; and start Recover
  through same-side carrier reservation and Returning state 2. Pass the
  80-case muted browser gate. Keep exact turning, waypoint completion, carrier
  ingress and docking, attack executors, Death Star execution, collision,
  formation, A0, and every strict tactical cell open.
- [x] Complete P58F11 tactical command progression: apply the recovered
  maneuverability clamp and signed turn rate, snap completed waypoints, and
  advance fighter recovery through Returning, Docking, and Recovered while
  preserving strategic squadron counts. Pass the 84-case muted browser gate.
  Keep exact original arrival callbacks and recovery trajectories, attack
  executors, collision, formation, A0, and every strict tactical cell open.
- [x] Complete P58F12 tactical attack target acquisition: connect Attack
  Fighters and Attack Capital Ships to typed first-eligible target selection
  for both capital and fighter owners, preserve valid live engagements, and
  pass the 88-case muted browser gate. Keep exact weapon resolution,
  target-loss reacquisition, collision, formation, A0, and every strict
  tactical cell open.
- [x] Complete P58F13 tactical attack-target lifecycle: retain valid typed
  targets, replace invalid targets with the first eligible hostile target of
  the requested class, clear exhausted lists, and pass the 92-case muted
  browser gate plus independent A1 review. Keep exact weapon behavior, fighter
  combat, collision, formation, A0, and every strict tactical cell open.
- [x] Complete the consolidated UIP-B06 practical space-battle bundle: exact weapon arcs,
  ranges, availability, projectile events and recharge; fighter combat;
  collision and formation; Death Star and outcome paths; campaign return; and
  direct test launch of the same production scene. Run the complete 120-case
  implementation matrix and independent browser-use review. Keep the separate
  106-cell original-game matrix open until its lossless baselines pass.
  P58F14 through P58F17C are implemented at the current checkpoint. They add
  recovered capital and fighter combat, collision, automatic colored groups,
  capability-sorted task forces, forward-relative retained follower geometry,
  the separate Death Star object, original Battle Results and Battle Options
  surfaces, resource 5030 stars, the superlaser control journey, and exact
  result-state routing to MDATA.201 and MDATA.202. Campaign victory no longer
  reuses the trench-run films. The complete 120-case muted browser matrix
  passes both factions and both viewports with four-request startup, stable
  frames, clean diagnostics, and complete browser cleanup. Independent visual
  review is a qualified A1 pass with no P0 or P1 findings. The authentic Game
  Options window, Alliance Death Star framing baseline, and persistent
  trench-run outcome proof remain bounded follow-ups. See the
  [P58-B06 checkpoint](../docs/qa/2026-09-10-interface-parity-audit/evidence/2026-09-22-tactical-completion-bundle.md).
  Exact beam dimensions and timing, the original trench-run result producer,
  native playback comparison, persistent trench-run outcome, the strict
  106-cell A0 evidence matrix, and release gates remain pending, so this parent
  item is not checked off. Execute the remaining work as the local commit set
  in the [Tactical 106-Cell Acceptance Train](../docs/plans/2026-09-22-tooling-tactical-106-cell-acceptance.md),
  then push only after its strict matrix passes. P58-B07 completes C1: the
  ledger-derived validator fixes the denominator at 106, enforces the
  13/13/20/14/23/9/14 family distribution, validates original-capture
  provenance, and fails closed on missing, duplicate, unknown, or tracked A0
  evidence. P58-B08 completes the fail-closed C2 ingestion path: the guest
  records the running executable hash and per-cell provenance, while the host
  verifies and stores exact 640×480 PNGs only under the ignored A0 tree.
  Authoritative capture remains 0/106 because the owned Windows capture host
  was offline at this checkpoint; C2 is not complete until all 106 source
  states are captured and ingested. P58-B09 begins C5 by schema-validating the
  tactical catalog and mapping 82/106 cells to current deterministic evidence:
  64 journeys and 18 snapshots. The remaining 24 cells have a concrete
  new-scenario queue; none is accepted without its A0 and comparison gates.
  P58-B10 expands that crosswalk to 96/106 cells: 78 journeys and 18 snapshots.
  Four navigation sets, ordered routes and targets, camera memory/chase, Anvil,
  and Stand Off now have deterministic production journeys. The remaining ten
  cells and all A0 comparisons stay open.
  P58-B11 expands the crosswalk to 98/106 cells: 80 journeys and 18 snapshots.
  Production order 6 now proves an active trench-run launch, and Battle Results
  proves exact 3-to-2 strategic capital and fighter losses before system/fleet
  routing. The fleet destination presentation and Alliance Death Star framing
  remain bounded follow-ups. The remaining eight cells and all A0 comparisons
  stay open.
  P58-B12 expands the crosswalk to 100/106 cells: 81 journeys and 19 snapshots.
  The original COMMON Game Options surface now serves shuttle, command-center,
  and tactical routes; its in-battle display controls are disabled as in the
  manual. Empty-space battles retain resource 5030 stars and omit the planet.
  The remaining six cells and all A0 comparisons stay open.
  P58-B13 expands the crosswalk to 101/106 cells: 82 journeys and 19 snapshots.
  The tactical withdrawal command now opens the source TACTICAL 1310 panel,
  uses TEXTTACT 56772/56771, and routes controls 1113 through 1116 through
  cancel and confirm before withdrawal. The remaining five cells and all A0
  comparisons stay open.
  P58-B14 expands the crosswalk to 104/106 cells: 85 journeys and 19 snapshots.
  The selected-capital 1302 contents apertures now use compact GOKRES
  assignments, destroyed presentation retains TACTICAL 3368, and direct
  right-click Escort uses source order code 1 with the protected-target marker
  and target lifecycle. Battle Alert entry, tactical audio, and every A0
  comparison remain open.
  P58-B15 completes deterministic A1 mapping at 106/106 cells: 87 journeys and
  19 snapshots. It restores the source-built faction Battle Alert, Take
  Command entry, MDATA 307 battle score, and TACTICAL WAVE 13054 event routing.
  A0 evidence and strict acceptance remain 0/106; the strict gate was not run.
  P58-B16 corrects event 0x14 from the provisional destruction label to its
  registered torpedo-impact meaning and restores all eight weapon fire/impact
  events across TACTICAL WAVE 13033–13054. Production capital and fighter
  paths now emit the typed cues; exact shared-RNG sequencing, audible native
  comparison, A0 evidence, and strict acceptance remain open.
  P58-B17 restores 90 exact faction command recordings from VOICEFXA and
  VOICEFXE: battle ready plus task-force and RGBY maneuver, attack, formation,
  and mission acknowledgements. Production commands now queue the source event
  and group ordinal; the focused four-case muted browser gate loads and routes
  all 22 weapon and 90 command-voice resources. Result, withdrawal, and Death
  Star voice families, mixing, audible native comparison, A0 evidence, and
  strict acceptance remain open.
  P58-B18 transports every source-addressed tactical voice: 153 Alliance and
  132 Imperial, 285 total. Production paths now dispatch selected withdrawal,
  battle-outcome, Death Star, and RGBY trench-run transitions; the focused
  four-case muted browser gate loads and routes all 307 tactical weapon and
  voice resources. Remaining completion, destruction, recovery, warning, and
  ordered trench callers, exact shared-RNG sequencing, mixing, audible native
  comparison, A0 evidence, and strict acceptance remain open.
  P58-B19 restores `FUN_005a24d0`'s mixed-task-force focus-target rejection.
  Selecting capitals from different task forces now preserves their manual,
  active, and Escort targets and routes exact Alliance `0x84`/WAVE `14101` or
  Imperial `0x102`/WAVE `15105` feedback. The four-case muted browser gate
  passes; the remaining caller families and all strict A0 comparisons stay
  open.
  P58-B20 restores final RGBG fighter recovery, no-carrier-capacity, and
  disabled-hyperdrive withdrawal feedback. `FUN_005b8630` and
  `FUN_005a0240`/`FUN_005b1b70` anchor the recovered source routes; twelve
  muted browser cases pass across both factions and viewports. Remaining
  completion, destruction, warning, and ordered trench callers, audible native
  comparison, and every strict A0 comparison stay open.
  P58-B21 routes interactive and automatic space-battle outcomes through one
  production post-battle entry. Shared bombardment, troop landing, contested
  ground continuation, unopposed occupation, and Battle Results destination
  routing pass seven focused tests, the full workspace, and four muted browser
  cases. Exact global sequencing, native playback, remaining special-state and
  audio routes, and every strict A0 comparison stay open.
  P58-B22 closes the bounded practical launcher implementation. It adds one
  source-compatible tactical RNG stream, persisted shield/weapon allocation,
  exact maneuver/order completion and destruction/loss callbacks, and the
  native timed trench-run producer with ordered chatter and casualty rules.
  The final fresh-process muted matrix passes 144/144, and independent review
  finds no P0/P1 visual blocker across 88 full-resolution captures.
  Whole-process RNG continuity, native beam
  and playback comparison, rare audio routes, and all 106 strict A0 cells stay
  open.
- [ ] After original parity, use a separate Fable and `/ce:plan` design pass for
  an optional X-Wing Alliance-style skirmish setup menu. It may select ship
  distribution, planet, and space background, but it must reuse the production
  battle scene and remain outside the original 106-cell parity denominator.
- [ ] After original 640×480 parity, add an optional enhanced-widescreen layout.
  Preserve authentic bitmap panels and control sizes while extending only the
  galaxy, system, and tactical viewports into the additional horizontal space.
  Treat genuine 16:9 support as a separate modernization track outside the
  original 106-cell parity denominator:
  - anchor authentic cockpit panels to the screen edges;
  - extend backgrounds without stretching their bitmaps;
  - adjust tactical-camera projection and galaxy-map bounds;
  - translate pointer coordinates through the widescreen layout;
  - preserve original hit masks and control geometry;
  - pillarbox videos and other fixed 4:3 surfaces; and
  - maintain separate visual baselines for supported 16:9 resolutions.
- [ ] Execute `RE-ADV-02` for authored SPT/BIN/FDT action, cadence, preemption,
  and voice mappings; extend the decoder/pack to briefings and every other
  required resource kind; then consume the proven shell/control/window mappings.
- [ ] Add Brotli compression plus bounded raw-byte and decoded-texture caches to the verified runtime-pack foundation.
- [ ] Complete P45 faithful-HD modernization. P45A is complete: original parity
  is separate from opt-in HD, manifests are source-bound, and deterministic
  indexed scaling plus fail-closed fallback are verified. P45B-P45E own complete-family model evaluation, protected masks,
  optional browser packs, and cross-browser acceptance.
- [ ] Enable high DPI; use one egui pass; cache sector geometry.
- [x] Move saves from synchronous base64 `localStorage` to compressed asynchronous IndexedDB. Done 2026-11-21 (`3c410a52`; see M0).
- [ ] Add authored advisor voice and preemption after user gesture; advisor idle
  assets are now staged from a contributor-owned installation.
- [x] Exercise real mouse/keyboard input and bitmap screenshots in Chrome, Firefox, and Safari. Done for Chromium and Firefox on Linux, the owner's acceptance scope of 2026-10-30; Safari is not required.
- [ ] Meet budgets: ≤3 s cold start at 50 Mbps/30 ms, ≤4 pre-menu requests, ≤8 ms frame, ≤12 ms WASM tick at 1,000 fleets, ≤5 MB optimized WASM, and ≤256 MB combined memory after 10 minutes.

### M4: Authoritative Multiplayer — deferred (2026-10-30)

Out of v1.0 scope by the owner's decision of 2026-10-30: v1.0 recreates the
original single-player Rebellion in the browser. The original's multiplayer
entry points and Compose Chat stay visible and disabled. The plan below is
kept for a later release.

- [ ] Add validated `{player, tick, sequence}` commands and route single-player through the same boundary. Single-player half done 2026-11-24: player orders are replay commands (`docs/plans/2026-11-24-player-orders-in-replay.md`).
- [ ] Add `rebellion-net` and `rebellion-server` responsibilities for authoritative simulation and fog-filtered faction deltas/snapshots.
- [ ] Start with in-process test transport and secure WebSockets; never expose the hidden full `GameWorld` to clients.
- [ ] Add prediction/reconciliation, reconnect snapshots plus command log, persistence, authentication, rate limits, TLS, and observability.
- [ ] Pass two clients for 5,000 ticks with hashes matching every 250 ticks; no 200 ms RTT input stalls; ≤1 reconcile per 100 commands; reconnect ≤60 s; reject 100% of illegal commands.
- [ ] Consider trusted lockstep/WebRTC only after deterministic replay is proven.

### M5: Continuous Release Proof — parallel from M0

- [x] Restore a reviewed CI provider. Done 2026-12-02 (owner: GitHub-hosted runners, no self-hosted runner): `.github/workflows/ci.yml` runs check, workspace and fixture tests, provenance, the wasm32 build, harness and Go tests on every push and pull request; first run 46904066233 green. The gate batch with the original data stays manual.
- [ ] Enforce format, strict clippy, native, packaged-WASM, and clean-package boot gates.
  Local `make all` now covers tests, formatting, strict all-target Clippy, and
  native build. CI builds the wasm32 engine and, since 2026-12-11, boots the
  clean own-data package. Since 2026-12-11 (bc4b263ba) the workspace is
  formatted and CI's format check blocks; strict Clippy stays informational
  until its baseline closes.
- [x] Add at least 20 app/browser integration cases and promote long campaigns when stable. Done: each batch runs 36 browser gates plus the battle and fixture suites; long campaigns run in the AI sweep.
- [ ] Generate the complete bitmap resource ledger from the entity map; fail on unexplained misses. Fleet-list miniatures are verified in F-010B.
- [x] Establish 627 stable required interface baseline cells, link all 43
  required surface families to 27 bounded retrieval or removal packages, and
  explicitly cover 106 space-battle cells across `TAC-01` through `TAC-07`.
- [x] Close every required surface-state cell in the original-interface audit
  with authoritative captures, exact-resource provenance, screenshot and hotspot
  comparison, complete navigation edges, and zero unknown or invented pixels. Done 2026-11-20: every cell is passed against A0 and the Linux browser build or excluded after a trace.
- [ ] Retain screenshot, console, network, performance, data-hash, and save-schema evidence. F-010B fleet and F-014A runtime-pack evidence are retained; the full ledger remains open.
- [x] Revalidate current project documentation from `main` through GitHub Pages.
  Run `34505121163` built and deployed commit `bcc224f`; the landing page,
  documentation and campaign indexes, contract, source ledger, audit, and
  preserved manual all return HTTP 200.
- [ ] Close every supported P00–P40 functionality pass and every required
  interface surface-state cell from release artifacts before claiming 100%
  functionality.

### v1.0: Public Own-Data Release (owner, 2026-11-25)

The owner chose a public build that carries the engine alone: the player
picks the folder of their own copy and the browser builds the data locally.
The build with `runtime.orpk` stays local for tests and is never deployed
(`docs/plans/2026-11-24-bring-your-own-data.md`, "Release"). This replaces
the password-protected plan below.

- [x] Package the engine alone: `scripts/package-web.sh <version> --own-data`
  (`d0a70808`, batch b298 green).
- [x] Build that package without the original data and optimize it with
  the pinned wasm-opt (binaryen version_133, `WASM_OPT`); it refuses to
  build without it. Two builds gave identical files; the optimized WASM
  is 10.2 MB (3.95 MB gzip -9) and passes `own-data.mjs` and
  `startup-failures.mjs` in Chromium 158 and Firefox 161 (2026-12-06,
  release review W6). CI builds and boots it on every push (`ci.yml`, job
  `package`).
- [x] Choose the host: Cloudflare Pages (owner, 2026-12-21), published only
  from a version tag or a manual run by `.github/workflows/release.yml`;
  setup in `docs/release/cloudflare-pages.md`.
- [x] Deploy the own-data package: https://rebellion-reborn.pages.dev
  (2026-12-21, manual run 50750909776 of commit b02a83d80, version
  `main-b02a83d80`). The first run 50749777862 showed that Pages answers
  missing paths with the page (status 200); the release now adds a
  `404.html`.
- [x] Run the `own-data.mjs` gate against the deployed URL in Chromium and
  Firefox: both pass (2026-12-21; Chromium 158, Firefox 161). In Firefox
  the gate now serves the picked folder on the page's origin.
- [x] Tag the first version: `v1.0` on `7a7c4fb3d` (owner, 2026-12-21),
  published by release run 50753511563; the live WASM matches the
  package's SHA256SUMS (`5d1e989e…`).

Superseded 2026-11-25 (kept for reference, not planned):

- Deploy the self-contained browser artifact to Cloudflare Pages with Pages Functions middleware.
- Keep `SITE_PASSWORD` and `SESSION_SECRET` in encrypted Wrangler/Pages secrets; commit no credentials or reusable auth token.
- Sign an expiring `HttpOnly; Secure; SameSite=Lax` session cookie and provide logout; reject missing, expired, or tampered sessions.
- Gate HTML, WASM, DAT, bitmap/HD packs, and save endpoints—not only the landing page.
- Add CSP and security headers plus immutable caching for hashed public assets; never publicly cache authenticated HTML or auth responses.
- Maintain preview and production environments, commit-linked deploys, smoke checks, retained artifacts, and documented rollback.
- Have `/codex-orchestrator` run an independent browser-use reviewer against the deployed URL for authentication, single-player, input, performance, and bitmap screenshot acceptance in Chromium on Linux (owner's acceptance scope of 2026-10-30; macOS and Safari are not required).

v1.0 scope (owner, 2026-10-30): the original single-player game in the
browser. Multiplayer (M4) and mods in the browser are out of scope; the
native mod loader stays as it is, unextended. The add-on below is not part
of v1.0.

v1.0 exits only when the protected Cloudflare deployment passes P39, the
GitHub Pages documentation passes P40, and every supported earlier pass. This follows the local Pages `functions/_middleware`
pattern while replacing hardcoded passwords/cookie values with encrypted
secrets and signed sessions.

---

## Roadmap: Addons (v0.15.0+)

### Addon 1: Create Your Own Character (Demiurgos)
*Plan at `docs/plans/2026-03-21-addon-create-your-own-character.md`*

**Phase 1: Homeworld System** (universal — enriches base game)
- [ ] Add `homeworld: Option<SystemKey>` to Character
- [ ] Create `data/homeworlds.json` with canon homeworld assignments (Luke→Tatooine, etc.)
- [ ] HomeworldModifier: +10% at homeworld, -5% when enemy controls, -15 loyalty on fall
- [ ] Wire into missions.rs probability and the base loyalty (`betrayal.rs` was removed 2026-10-19)
- [ ] Display in the Character Status window and Encyclopedia (the Officers panel was removed 2026-10-22)

**Phase 2: Character Creation Core**
- [ ] Add `CharacterOrigin`, `AcademyArchetype`, `ArchetypeTemplate` to rebellion-core
- [ ] 6 archetypes: Diplomat, Operative, FleetOfficer, GroundCommander, Engineer, Fringer
- [ ] 7-step creation UI as egui modal (faction → archetype → skills → homeworld → Force roll → name → review)
- [ ] Point-buy within archetype floors/ceilings (5-point increments)
- [ ] Max 3 custom characters per game

**Phase 3: Force Sensitivity**
- [ ] 8-16% base chance depending on species + archetype
- [ ] Success: jedi_probability 15-30 (Luke = 100 — custom characters strictly inferior)
- [ ] Wire to the Force fields (`force_potential`, `force_aware`; `jedi.rs` was removed 2026-10-19)

**Phase 4: Portraits & Flavor**
- [ ] 128 portrait BMPs (8 per species × 2 factions × 8 species)
- [ ] Backstory templates: "Former Separatist Holdout", "Outer Rim Survivor", "Imperial Defector"
- [ ] Encyclopedia integration

**Phase 5: Mod Integration**
- [ ] Extend mod loader for `"action": "add"` entity creation
- [ ] DatId allocation from reserved custom range (0xFF000000+)
- [ ] Example mod: "Kira Noss" character pack

### Addon 2: Expanded Galaxy (Future)
- Additional star systems from EU (200 → 400)
- New sectors (Unknown Regions, Corporate Sector)
- Hyperspace lane network (optional overlay on Euclidean model)

### Addon 3: Tactical Combat Convergence (Future)
- Bring the existing 2D tactical view onto the authoritative combat path.
- Complete ship placement, formation selection, manual targeting, and parity
  with automatic result application.
- 3D model sprite sheets from Hunyuan3D Pro pipeline

---

## Known Technical Debt

- dat-dumper in `tools/` is also a library dep of rebellion-data -- works but unconventional
- Browser data now loads from deterministic `runtime.orpk`; compression, HD
  entries, and bounded caches remain open.
- Saves older than `MIGRATED_VERSION` (v116; current `SAVE_VERSION` 142) are
  rejected with a "start a new game" message; v116 and later migrate
  (`crates/rebellion-data/src/save.rs`).
- `enabled_sorted()` silently returns empty on dependency resolution errors
- `ModConfig::load()` silently drops corrupted config.toml
- No additive entity creation in mods -- patches only modify existing entities (until Addon 1 Phase 5)
- 27 LOC dead code identified by simplicity reviewer (2026-03-21)
- 5 stale doc comments referencing old `controlling_faction` field

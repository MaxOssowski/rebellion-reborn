//! Data loading: converts .DAT binary structs into rebellion-core world types.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Context;
use dat_dumper::codec::ByteReader;
use dat_dumper::dat_record::DatRecord;
use dat_dumper::types::agent_advice;
use dat_dumper::types::all_facilities::AllFacilitiesFile;
use dat_dumper::types::capital_ships::CapitalShipsFile;
use dat_dumper::types::defense_facilities::DefenseFacilitiesFile;
use dat_dumper::types::entity_table::EntityTableFile;
use dat_dumper::types::fighters::FightersFile;
use dat_dumper::types::general_params::GeneralParamsFile;
use dat_dumper::types::gid_legend;
use dat_dumper::types::int_table::IntTableFile;
use dat_dumper::types::major_characters::{CharacterEntry, MajorCharactersFile};
use dat_dumper::types::manufacturing_facilities::ManufacturingFacilitiesFile;
use dat_dumper::types::minor_characters::MinorCharactersFile;
use dat_dumper::types::missions::{Mission, MissionsFile};
use dat_dumper::types::sectors::SectorsFile;
use dat_dumper::types::side_params::SideParamsFile;
use dat_dumper::types::special_forces::{SpecialForce, SpecialForcesFile};
use dat_dumper::types::systems::SystemsFile;
#[cfg(not(target_arch = "wasm32"))]
use dat_dumper::types::textstra;
use dat_dumper::types::troops::TroopsFile;
use rebellion_core::dat::{ExplorationStatus, SectorGroup};
use rebellion_core::gid_legend::{GidLegend, GidLegendItem, GidLegends};
use rebellion_core::ids::{DatId, SectorKey, SystemKey};
use rebellion_core::world::{
    BuildableClass, CapitalShipClass, Character, ClassStats, ControlKind, DefenseFacilityClassDef,
    FighterClass, GameWorld, GnprtbEntry, GnprtbParams, MissionMemberRules, MissionRecord,
    MissionTargetRules, MstbEntry, MstbTable, SdprtbEntry, SdprtbParams, Sector, SeedOptions,
    SkillPair, SpecialForceClassDef, System, TroopClassDef,
};

pub mod browser_saves;
pub mod encyclopedia_catalog;
pub mod encyclopedia_topics;
pub mod install;
pub mod integrator;
pub mod mods;
pub mod player_battle;
pub mod player_command;
pub mod replay;
pub mod replay_fixture;
pub mod replay_sweep;
pub mod save;
pub mod seeds;
pub mod session;
pub mod settings;
pub mod simulation;

/// Load selected named `WAVE` resources from an original Win32 DLL.
#[cfg(not(target_arch = "wasm32"))]
///
/// # Errors
/// Returns an error if the DLL or a requested WAVE resource cannot be loaded.
pub fn load_wave_resources(
    dll_path: &Path,
    resource_ids: &[u32],
) -> anyhow::Result<HashMap<u32, Vec<u8>>> {
    dat_dumper::types::wave_resources::load_waves(dll_path, resource_ids)
}

/// Load all game data from a `GData` directory into a `GameWorld`.
///
/// Expected files under `gdata_path`:
/// - `TEXTSTRA.DLL` (optional: if absent, placeholder names are used)
/// - `SECTORSD.DAT`
/// - `SYSTEMSD.DAT`
/// - `CAPSHPSD.DAT`
/// - `FIGHTSD.DAT`
/// - `MJCHARSD.DAT`
/// - `MNCHARSD.DAT`
///
/// # Errors
/// Returns an error for unreadable or invalid game data, unsupported sector
/// groups, or references to missing sectors.
pub fn load_game_data(gdata_path: &Path) -> anyhow::Result<GameWorld> {
    load_game_data_with_options(gdata_path, &SeedOptions::default())
}

/// Load a new game with explicit seeding options.
///
/// # Errors
/// Returns an error for unreadable or invalid game data, unsupported sector
/// groups, or references to missing sectors.
#[expect(
    clippy::too_many_lines,
    reason = "Keep this existing ordered routine together; splitting its phases is a separate refactor."
)]
pub fn load_game_data_with_options(
    gdata_path: &Path,
    seed_options: &SeedOptions,
) -> anyhow::Result<GameWorld> {
    const MSTB_FILES: &[&str] = &[
        "DIPLMSTB.DAT",
        "ESPIMSTB.DAT",
        "ASSNMSTB.DAT",
        "INCTMSTB.DAT",
        "DSSBMSTB.DAT",
        "ABDCMSTB.DAT",
        "RCRTMSTB.DAT",
        "RESCMSTB.DAT",
        "SBTGMSTB.DAT",
        "SUBDMSTB.DAT",
        "ESCAPETB.DAT",
        "FDECOYTB.DAT",
        "FOILTB.DAT",
        "INFORMTB.DAT",
        "CSCRHTTB.DAT",
        "UPRIS1TB.DAT",
        "UPRIS2TB.DAT",
        "RLEVADTB.DAT",
        "RESRCTB.DAT",
        "TDECOYTB.DAT",
    ];

    // ── 0. String table ──────────────────────────────────────────────────────
    // Load TEXTSTRA.DLL for real entity names. Fall back to placeholders if
    // the file is absent (WASM builds, test environments, stripped installs).
    #[cfg(not(target_arch = "wasm32"))]
    let string_table: HashMap<u16, String> = {
        let textstra_path = gdata_path.join("TEXTSTRA.DLL");
        if textstra_path.exists() {
            textstra::load_strings(&textstra_path)
                .with_context(|| format!("loading strings from {}", textstra_path.display()))?
        } else {
            HashMap::new()
        }
    };
    #[cfg(target_arch = "wasm32")]
    let string_table: HashMap<u16, String> = WASM_STRING_TABLE.lock().unwrap().clone();

    // Convenience closure: look up a string by its DLL id, or fall back to
    // "<kind> <id>" if the DLL was absent or the id is not present.
    let lookup = |id: u16, kind: &str| -> String {
        string_table
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("{kind} {id}"))
    };

    let mut world = GameWorld {
        systems: slotmap::SlotMap::with_key(),
        sectors: slotmap::SlotMap::with_key(),
        capital_ship_classes: slotmap::SlotMap::with_key(),
        fighter_classes: slotmap::SlotMap::with_key(),
        characters: slotmap::SlotMap::with_key(),
        fleets: slotmap::SlotMap::with_key(),
        troops: slotmap::SlotMap::with_key(),
        special_forces: slotmap::SlotMap::with_key(),
        defense_facilities: slotmap::SlotMap::with_key(),
        manufacturing_facilities: slotmap::SlotMap::with_key(),
        production_facilities: slotmap::SlotMap::with_key(),
        gnprtb: GnprtbParams::default(),
        sdprtb: SdprtbParams::default(),
        mission_tables: std::collections::HashMap::new(),
        mission_records: Vec::new(),
        troop_classes: std::collections::HashMap::new(),
        defense_facility_classes: std::collections::HashMap::new(),
        special_force_classes: std::collections::HashMap::new(),
        buildable_classes: std::collections::HashMap::new(),
        difficulty_index: seed_options.gnprtb_index(),
        recruit_pool_empty: [false; 2],
        fleet_names: rebellion_core::world::FleetNames::default(),
        last_ship_id: 0,
        abodes: slotmap::SlotMap::with_key(),
        object_views: rebellion_core::object_views::ObjectViews::default(),
        products: rebellion_core::products::Products::default(),
        seeded_cargo: Vec::new(),
        side_changes: Vec::new(),
        // FUN_004d2b30's name lists (module 0xe).
        ship_names: rebellion_core::ai_module_e::ShipNames::from_lookup(|id| {
            string_table.get(&id).cloned()
        }),
        squadron_seats: Vec::new(),
    };

    // ── 1. Sectors ───────────────────────────────────────────────────────────
    // Must come first: systems reference sectors by dat id.
    let sectors_file: SectorsFile = read_dat_file(&gdata_path.join("SECTORSD.DAT"))?;

    // sector dat id → SectorKey (populated after inserting into the arena)
    let mut sector_key_map: HashMap<u32, SectorKey> =
        HashMap::with_capacity(sectors_file.sectors.len());

    // Galaxy size: SECTORSD tags each sector 1 (Small), 2 (Medium) or 3 (Large).
    // A game includes every sector tagged at or below the chosen size.
    let max_sector_size = seed_options.galaxy_size as u32;
    let mut excluded_sectors: std::collections::HashSet<u32> = std::collections::HashSet::new();

    for dat in &sectors_file.sectors {
        if dat.galaxy_size > max_sector_size {
            excluded_sectors.insert(dat.id);
            continue;
        }
        let group = match dat.group {
            1 => SectorGroup::Core,
            2 => SectorGroup::RimInner,
            3 => SectorGroup::RimOuter,
            other => anyhow::bail!("sector {} has unknown group value {}", dat.id, other),
        };
        let sector = Sector {
            dat_id: DatId::new(dat.id),
            name: lookup(dat.text_stra_dll_id, "Sector"),
            group,
            x: dat.x_position,
            y: dat.y_position,
            systems: Vec::new(), // filled in during the systems pass below
        };
        let key = world.sectors.insert(sector);
        sector_key_map.insert(dat.id, key);
    }

    // ── 2. Systems ───────────────────────────────────────────────────────────
    let systems_file: SystemsFile = read_dat_file(&gdata_path.join("SYSTEMSD.DAT"))?;

    // system dat id → SystemKey (stored for callers that need cross-referencing later)
    let mut system_key_map: HashMap<u32, SystemKey> =
        HashMap::with_capacity(systems_file.systems.len());

    for dat in &systems_file.systems {
        // Systems in sectors left out by the galaxy size are not part of this game.
        if excluded_sectors.contains(&dat.sector_id) {
            continue;
        }
        let sector_key = *sector_key_map.get(&dat.sector_id).with_context(|| {
            format!(
                "system {} references unknown sector_id {}",
                dat.id, dat.sector_id
            )
        })?;

        // family_id 0x90 (144) = Explored, 0x92 (146) = Unexplored (per SYSTEMSD.DAT format).
        let exploration_status = if dat.family_id == 0x90 {
            ExplorationStatus::Explored
        } else {
            ExplorationStatus::Unexplored
        };

        // Coruscant (0x109) is the Empire HQ; Yavin (0x121) is the Alliance base.
        // The lower 24 bits of `dat.id` are the sequential index.
        let seq_id = dat.id & 0x00FF_FFFF;
        let is_headquarters = seq_id == 0x109 || seq_id == 0x121;

        let system = System {
            last_arrival: None,
            dat_id: DatId::new(dat.id),
            name: lookup(dat.text_stra_dll_id, "System"),
            sector: sector_key,
            x: dat.x_position,
            y: dat.y_position,
            exploration_status,
            popularity_alliance: 0.0,
            popularity_empire: 0.0,
            is_populated: is_headquarters,
            total_energy: 0,
            raw_materials: 0,
            fleets: Vec::new(),
            ground_units: Vec::new(),
            special_forces: Vec::new(),
            defense_facilities: Vec::new(),
            manufacturing_facilities: Vec::new(),
            production_facilities: Vec::new(),
            fighters: Vec::new(),
            is_headquarters,
            is_destroyed: false,
            control: ControlKind::Uncontrolled,
            espionage_rating: 0.0,
        };
        let key = world.systems.insert(system);
        system_key_map.insert(dat.id, key);

        // Register the system in its parent sector.
        world.sectors[sector_key].systems.push(key);
    }

    // ── 3. Capital ship classes ──────────────────────────────────────────────
    let capships_file: CapitalShipsFile = read_dat_file(&gdata_path.join("CAPSHPSD.DAT"))?;

    for dat in &capships_file.ships {
        let class = CapitalShipClass {
            dat_id: DatId::new(dat.id),
            name: lookup(dat.text_stra_dll_id, "CapShip"),
            is_alliance: dat.is_alliance != 0,
            is_empire: dat.is_empire != 0,
            refined_material_cost: dat.refined_material_cost,
            maintenance_cost: dat.maintenance_cost,
            research_order: dat.research_order,
            research_difficulty: dat.research_difficulty,
            hull: dat.hull,
            shield_strength: dat.shield_strength,
            sub_light_engine: dat.sub_light_engine,
            maneuverability: dat.maneuverability,
            hyperdrive: dat.hyperdrive,
            fighter_capacity: dat.fighter_capacity,
            troop_capacity: dat.troop_capacity,
            detection: dat.detection,
            turbolaser_fore: dat.turbolaser_fore,
            turbolaser_aft: dat.turbolaser_aft,
            turbolaser_port: dat.turbolaser_port,
            turbolaser_starboard: dat.turbolaser_starboard,
            ion_cannon_fore: dat.ion_cannon_fore,
            ion_cannon_aft: dat.ion_cannon_aft,
            ion_cannon_port: dat.ion_cannon_port,
            ion_cannon_starboard: dat.ion_cannon_starboard,
            laser_cannon_fore: dat.laser_cannon_fore,
            laser_cannon_aft: dat.laser_cannon_aft,
            laser_cannon_port: dat.laser_cannon_port,
            laser_cannon_starboard: dat.laser_cannon_starboard,
            shield_recharge_rate: dat.shield_recharge_rate,
            damage_control: dat.damage_control,
            bombardment_modifier: dat.bombardment_modifier,
            // Extended combat stats — wired from CAPSHPSD.DAT
            overall_attack_strength: dat.overall_attack_strength,
            weapon_recharge_rate: dat.weapon_recharge_rate,
            turbolaser_attack_strength: dat.turbolaser_attack_strength,
            ion_cannon_attack_strength: dat.ion_cannon_attack_strength,
            laser_cannon_attack_strength: dat.laser_cannon_attack_strength,
            turbolaser_range: dat.turbolaser_range,
            ion_cannon_range: dat.ion_cannon_range,
            laser_cannon_range: dat.laser_cannon_range,
            tractor_beam_power: dat.tractor_beam_power,
            tractor_beam_range: dat.tractor_beam_range,
            gravity_well_projector: dat.gravity_well_projector,
            interdiction_strength: dat.interdiction_strength,
            uprising_defense: dat.uprising_defense,
            hyperdrive_if_damaged: dat.hyperdrive_if_damaged,
        };
        world.capital_ship_classes.insert(class);
    }

    // ── 4. Fighter classes ───────────────────────────────────────────────────
    let fighters_file: FightersFile = read_dat_file(&gdata_path.join("FIGHTSD.DAT"))?;

    for dat in &fighters_file.fighters {
        let class = FighterClass {
            dat_id: DatId::new(dat.id),
            name: lookup(dat.text_stra_dll_id, "Fighter"),
            is_alliance: dat.is_alliance != 0,
            is_empire: dat.is_empire != 0,
            refined_material_cost: dat.refined_material_cost,
            maintenance_cost: dat.maintenance_cost,
            research_order: dat.research_order,
            research_difficulty: dat.research_difficulty,
            squadron_size: dat.squadron_size,
            torpedoes: dat.torpedoes,
            torpedoes_range: dat.torpedoes_range,
            overall_attack_strength: dat.overall_attack_strength,
            bombardment_defense: dat.bombardment_defense,
            // Extended fighter stats — wired from FIGHTSD.DAT
            shield_strength: dat.shield_strength,
            sub_light_engine: dat.sub_light_engine,
            maneuverability: dat.maneuverability,
            detection: dat.detection,
            uprising_defense: dat.uprising_defense,
            turbolaser_fore: dat.turbolaser_fore,
            ion_cannon_fore: dat.ion_cannon_fore,
            laser_cannon_fore: dat.laser_cannon_fore,
            turbolaser_range: dat.turbolaser_range,
            ion_cannon_range: dat.ion_cannon_range,
            laser_cannon_range: dat.laser_cannon_range,
            turbolaser_attack_strength: dat.turbolaser_attack_strength,
            ion_cannon_attack_strength: dat.ion_cannon_attack_strength,
            laser_cannon_attack_strength: dat.laser_cannon_attack_strength,
            hyperdrive: dat.hyperdrive,
            hyperdrive_if_damaged: dat.hyperdrive_if_damaged,
        };
        world.fighter_classes.insert(class);
    }

    // ── 5. Major characters ──────────────────────────────────────────────────
    let major_file: MajorCharactersFile = read_dat_file(&gdata_path.join("MJCHARSD.DAT"))?;

    // FUN_004f17f0: a command renames a character to TEXTSTRA of its name
    // plus 0x6800 (Commander), 0x6c00 (Admiral) or 0x7000 (General).
    let command_names = |id: u16, name: &str| -> [String; 4] {
        [0, 0x6800, 0x6c00, 0x7000].map(|offset: u16| {
            if offset == 0 {
                name.to_owned()
            } else {
                string_table
                    .get(&id.wrapping_add(offset))
                    .cloned()
                    .unwrap_or_default()
            }
        })
    };
    for dat in &major_file.characters {
        let name = lookup(dat.text_stra_dll_id, "Character");
        let mut c = convert_character(dat, true, name);
        c.command_names = command_names(dat.text_stra_dll_id, &c.name);
        world.characters.insert(c);
    }

    // ── 6. Minor characters ──────────────────────────────────────────────────
    let minor_file: MinorCharactersFile = read_dat_file(&gdata_path.join("MNCHARSD.DAT"))?;

    for dat in &minor_file.characters {
        let name = lookup(dat.text_stra_dll_id, "Character");
        let mut c = convert_character(dat, false, name);
        c.command_names = command_names(dat.text_stra_dll_id, &c.name);
        world.characters.insert(c);
    }

    // ── 6b. Abodes (ABODESD.DAT) ─────────────────────────────────────────────
    // FUN_00519910 creates each as a galaxy child with its side.
    let abodes_path = gdata_path.join("ABODESD.DAT");
    if file_available(&abodes_path) {
        let abodes: EntityTableFile = read_dat_file(&abodes_path)?;
        for entry in &abodes.entries {
            world.abodes.insert(rebellion_core::world::Abode {
                dat_id: DatId::new(entry.id),
                name: lookup(entry.text_stra_dll_id, "Abode"),
                side: abode_side(entry.id),
                special_forces: Vec::new(),
            });
        }
    }

    // ── 7. GNPRTB / SDPRTB seeding parameters ───────────────────────────────
    let gnprtb_path = gdata_path.join("GNPRTB.DAT");
    if file_available(&gnprtb_path) {
        let gnprtb_file: GeneralParamsFile = read_dat_file(&gnprtb_path)?;
        let entries = gnprtb_file
            .entries
            .into_iter()
            .map(|e| GnprtbEntry {
                parameter_id: e.parameter_id,
                development: e.development,
                alliance_sp_easy: e.alliance_sp_easy,
                alliance_sp_medium: e.alliance_sp_medium,
                alliance_sp_hard: e.alliance_sp_hard,
                empire_sp_easy: e.empire_sp_easy,
                empire_sp_medium: e.empire_sp_medium,
                empire_sp_hard: e.empire_sp_hard,
                multiplayer: e.multiplayer,
            })
            .collect();
        world.gnprtb = GnprtbParams::new(entries);
    }

    let sdprtb_path = gdata_path.join("SDPRTB.DAT");
    if file_available(&sdprtb_path) {
        let sdprtb_file: SideParamsFile = read_dat_file(&sdprtb_path)?;
        let entries = sdprtb_file
            .entries
            .into_iter()
            .map(|e| SdprtbEntry {
                parameter_id: e.parameter_id,
                dev_alliance: e.dev_alliance,
                dev_empire: e.dev_empire,
                alliance_sp_easy_alliance: e.alliance_sp_easy_alliance,
                alliance_sp_easy_empire: e.alliance_sp_easy_empire,
                alliance_sp_medium_alliance: e.alliance_sp_medium_alliance,
                alliance_sp_medium_empire: e.alliance_sp_medium_empire,
                alliance_sp_hard_alliance: e.alliance_sp_hard_alliance,
                alliance_sp_hard_empire: e.alliance_sp_hard_empire,
                empire_sp_easy_alliance: e.empire_sp_easy_alliance,
                empire_sp_easy_empire: e.empire_sp_easy_empire,
                empire_sp_medium_alliance: e.empire_sp_medium_alliance,
                empire_sp_medium_empire: e.empire_sp_medium_empire,
                empire_sp_hard_alliance: e.empire_sp_hard_alliance,
                empire_sp_hard_empire: e.empire_sp_hard_empire,
                multiplayer_alliance: e.multiplayer_alliance,
                multiplayer_empire: e.multiplayer_empire,
            })
            .collect();
        world.sdprtb = SdprtbParams::new(entries);
    }

    // ── 7b. Special-forces classes (SPECFCSD.DAT) ─────────────────────────
    // Before the seeds: a seeded unit rolls its skills from its class.
    let specfc_path = gdata_path.join("SPECFCSD.DAT");
    if file_available(&specfc_path) {
        let specfc_file: SpecialForcesFile = read_dat_file(&specfc_path)?;
        for dat in &specfc_file.units {
            let (class_dat_id, class) = special_force_class(specfc_file.family_id, dat);
            world.special_force_classes.insert(class_dat_id, class);
        }
    }

    // The class tables come before the seeds: the army seeds price each
    // group by its classes' maintenance (FUN_0051be20) and read the side's
    // unallocated maintenance (FUN_0051b1f0), which counts regiments,
    // special forces and facilities.
    // ── 9. Troop classes ──────────────────────────────────────────────────
    let troops_path = gdata_path.join("TROOPSD.DAT");
    if file_available(&troops_path) {
        let troops_file: TroopsFile = read_dat_file(&troops_path)?;
        for dat in &troops_file.troops {
            // TROOPSD stores a sequential record id (1..N), while army
            // deployments reference the original compound DatId. Reattach
            // the file header's family byte so combat resolves the real class
            // statistics instead of falling back to generic 10/10 values.
            let class_dat_id = if dat.id >> 24 == 0 {
                DatId::new((troops_file.family_id << 24) | dat.id)
            } else {
                DatId::new(dat.id)
            };
            world.troop_classes.insert(
                class_dat_id,
                TroopClassDef {
                    attack_strength: dat.attack_strength,
                    defense_strength: dat.defense_strength,
                    detection: dat.detection,
                    uprising_defense: dat.uprising_defense,
                },
            );
        }
    }

    // ── 10. Defense facility classes ─────────────────────────────────────────
    let deffac_path = gdata_path.join("DEFFACSD.DAT");
    if file_available(&deffac_path) {
        let deffac_file: DefenseFacilitiesFile = read_dat_file(&deffac_path)?;
        for dat in &deffac_file.facilities {
            // Keyed like the seeded instances' `class_dat_id`: the record's
            // family byte over its sequential id (0x22000001..).
            world.defense_facility_classes.insert(
                class_dat_id(dat.family_id, dat.id),
                DefenseFacilityClassDef {
                    bombardment_defense: dat.bombardment_defense.cast_signed(),
                },
            );
        }
    }

    // ── 10a. Buildable classes ─────────────────────────────────────────────
    // What each regiment, special-force and facility class costs to build,
    // for Build Selection (FUN_00437880 lists them, FUN_00538220 prices them).
    let mut buildable =
        |family: u32, id: u32, text: u16, head: [u32; 6], rate: u32, stats: ClassStats| {
            let [is_alliance, is_empire, refined, maintenance, order, difficulty] = head;
            world.buildable_classes.insert(
                class_dat_id(family, id),
                BuildableClass {
                    name: lookup(text, "Class"),
                    is_alliance: is_alliance != 0,
                    is_empire: is_empire != 0,
                    refined_material_cost: refined,
                    maintenance_cost: maintenance,
                    research_order: order,
                    research_difficulty: difficulty,
                    processing_rate: rate,
                    stats,
                },
            );
        };
    let troops_path = gdata_path.join("TROOPSD.DAT");
    if file_available(&troops_path) {
        let file: TroopsFile = read_dat_file(&troops_path)?;
        for d in &file.troops {
            let head = [
                d.is_alliance,
                d.is_empire,
                d.refined_material_cost,
                d.maintenance_cost,
                d.research_order,
                d.research_difficulty,
            ];
            let stats = ClassStats {
                bombardment: d.bombardment_defense,
                ..ClassStats::default()
            };
            buildable(d.family_id, d.id, d.text_stra_dll_id, head, 0, stats);
        }
    }
    if file_available(&specfc_path) {
        let file: SpecialForcesFile = read_dat_file(&specfc_path)?;
        for d in &file.units {
            let head = [
                d.is_alliance,
                d.is_empire,
                d.refined_material_cost,
                d.maintenance_cost,
                d.research_order,
                d.research_difficulty,
            ];
            buildable(
                d.family_id,
                d.id,
                d.text_stra_dll_id,
                head,
                0,
                ClassStats::default(),
            );
        }
    }
    if file_available(&deffac_path) {
        let file: DefenseFacilitiesFile = read_dat_file(&deffac_path)?;
        for d in &file.facilities {
            let head = [
                d.is_alliance,
                d.is_empire,
                d.refined_material_cost,
                d.maintenance_cost,
                d.research_order,
                d.research_difficulty,
            ];
            let stats = ClassStats {
                bombardment: d.bombardment_defense,
                attack_strength: d.attack_strength,
                shield_strength: d.shield_strength,
            };
            buildable(d.family_id, d.id, d.text_stra_dll_id, head, 0, stats);
        }
    }
    // ALLFACSD: the Alliance HQ (family 0x20). It builds nothing, but its
    // side flags decide whether it survives a change of holder
    // (FUN_004f27d0). Its record has the common head after the 24-byte
    // prefix; its last word is class +0x58, the bombardment defense
    // (FUN_0058cf80 via slot +0x1c0).
    let allfac_path = gdata_path.join("ALLFACSD.DAT");
    if file_available(&allfac_path) {
        let file: AllFacilitiesFile = read_dat_file(&allfac_path)?;
        for d in &file.entries {
            let head = [d.extra1, d.extra2, d.extra3, d.extra4, d.extra5, d.extra6];
            buildable(
                d.family_id,
                d.id,
                d.text_stra_dll_id,
                head,
                0,
                ClassStats {
                    bombardment: d.extra7,
                    ..ClassStats::default()
                },
            );
        }
    }
    for name in ["MANFACSD.DAT", "PROFACSD.DAT"] {
        let path = gdata_path.join(name);
        if file_available(&path) {
            let file: ManufacturingFacilitiesFile = read_dat_file(&path)?;
            for d in &file.facilities {
                let head = [
                    d.is_alliance,
                    d.is_empire,
                    d.refined_material_cost,
                    d.maintenance_cost,
                    d.research_order,
                    d.research_difficulty,
                ];
                let stats = ClassStats {
                    bombardment: d.bombardment_defense,
                    ..ClassStats::default()
                };
                buildable(
                    d.family_id,
                    d.id,
                    d.text_stra_dll_id,
                    head,
                    d.processing_rate,
                    stats,
                );
            }
        }
    }

    // ── 8. Seed tables ──────────────────────────────────────────────────────
    // Populate starting fleets, ground units, and facilities from the DAT
    // tables after seeding parameters are available.
    seeds::apply_seeds(gdata_path, &mut world, &system_key_map, seed_options)?;

    // ── 8b. Derive control (ControlKind) from seeded assets (fallback only) ──
    // For systems that still have no explicit control after the M5 procedural
    // bucket assignment, infer control from asset ownership. Systems already
    // assigned control by the seed pipeline (special systems, bucket assignment)
    // are left untouched.
    {
        let fleet_factions: Vec<(SystemKey, bool)> = world
            .fleets
            .values()
            .map(|f| (f.location, f.is_alliance))
            .collect();

        // A facility takes its system's side, never gives it
        // (ghidra/notes/facility-ownership.md), so only units count here.
        let mut asset_factions: Vec<(SystemKey, bool)> = Vec::new();
        for (sys_key, sys) in &world.systems {
            for &k in &sys.ground_units {
                if let Some(t) = world.troops.get(k) {
                    asset_factions.push((sys_key, t.is_alliance));
                }
            }
            for &k in &sys.special_forces {
                if let Some(sf) = world.special_forces.get(k) {
                    asset_factions.push((sys_key, sf.is_alliance));
                }
            }
        }

        for (sys_key, sys) in &mut world.systems {
            // Skip systems that already have explicit control from seeding.
            if sys.control != ControlKind::Uncontrolled {
                continue;
            }
            let mut has_alliance = false;
            let mut has_empire = false;
            for &(fk, is_a) in &fleet_factions {
                if fk == sys_key {
                    if is_a {
                        has_alliance = true;
                    } else {
                        has_empire = true;
                    }
                }
            }
            for &(fk, is_a) in &asset_factions {
                if fk == sys_key {
                    if is_a {
                        has_alliance = true;
                    } else {
                        has_empire = true;
                    }
                }
            }
            if has_alliance && !has_empire {
                sys.control = ControlKind::Controlled(rebellion_core::dat::Faction::Alliance);
            } else if has_empire && !has_alliance {
                sys.control = ControlKind::Controlled(rebellion_core::dat::Faction::Empire);
            }
        }
    }

    // ── 8b'. Facilities take their system's side ───────────────────────────
    seeds::assign_facility_sides(&mut world);

    // ── 8c. Populate character location tracking ────────────────────────────
    // Scan all fleets to back-fill each character's current_system and current_fleet.
    let fleet_keys: Vec<_> = world.fleets.keys().collect();
    for fleet_key in fleet_keys {
        let fleet = &world.fleets[fleet_key];
        let location = fleet.location;
        let char_keys: Vec<_> = fleet.characters.clone();
        for char_key in char_keys {
            if let Some(c) = world.characters.get_mut(char_key) {
                c.current_fleet = Some(fleet_key);
                c.current_system = Some(location);
            }
        }
    }

    // port: a character placed at game start begins recruited (`+0x50` bit
    // 1); the rest form the recruit pool, which Recruitment places at its
    // target (`FUN_0055fe70`).
    for (_, c) in &mut world.characters {
        c.recruited = c.current_system.is_some() || c.current_fleet.is_some();
    }

    // ── 10. Mission probability tables (*MSTB.DAT and *TB.DAT) ──────────────
    // All 19 IntTableFile tables. Missing files are silently skipped.
    for filename in MSTB_FILES {
        let path = gdata_path.join(filename);
        if file_available(&path) {
            let table_file: IntTableFile = read_dat_file(&path)?;
            let entries = table_file
                .entries
                .into_iter()
                .map(|e| MstbEntry {
                    threshold: e.threshold,
                    value: e.value,
                })
                .collect();
            // Key = file stem without extension, uppercase (e.g. "DIPLMSTB")
            let stem = filename.trim_end_matches(".DAT").to_string();
            world.mission_tables.insert(stem, MstbTable::new(entries));
        }
    }

    // ── 10b. Mission records (MISSNSD.DAT) ─────────────────────────────────
    let missions_path = gdata_path.join("MISSNSD.DAT");
    if file_available(&missions_path) {
        let missions_file: MissionsFile = read_dat_file(&missions_path)?;
        world.mission_records = missions_file.missions.iter().map(mission_record).collect();
    }

    // ── 11. Apply enabled mods ──────────────────────────────────────────────
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mods_dir = gdata_path
            .parent()
            .and_then(|p| p.parent())
            .unwrap_or(Path::new("."))
            .join("mods");
        if mods_dir.exists() {
            let runtime = crate::mods::ModRuntime::discover(&mods_dir);
            let errors = runtime.apply_enabled(&mut world);
            for err in &errors {
                eprintln!("Mod error: {err:?}");
            }
        }
    }

    world.number_ships();
    Ok(world)
}

// NOTE: load_game_data_from_files() was removed — the WASM file cache approach
// (set_file_cache + load_game_data) is simpler and avoids duplicating 250 lines
// of conversion logic.

/// Initialize the mod runtime for UI access. Returns `None` if the mods
/// directory does not exist (common for first-time players).
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn init_mod_runtime(gdata_path: &Path) -> Option<crate::mods::ModRuntime> {
    let mods_dir = gdata_path
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(Path::new("."))
        .join("mods");
    if mods_dir.exists() {
        Some(crate::mods::ModRuntime::discover(&mods_dir))
    } else {
        None
    }
}

/// A SPECFCSD record's class id and definition. Like TROOPSD, a sequential
/// record id takes the header's family; the skill pairs are the class record's
/// `+0x58..+0x94` and the mission mask its `+0x98`
/// (ghidra/notes/mission-lifecycle.md, "The mission record").
/// A class record's `DatId`: files store a sequential id (1..N) under the
/// record's family byte, which the seeded instances carry compounded.
fn class_dat_id(family_id: u32, id: u32) -> DatId {
    if id >> 24 == 0 {
        DatId::new((family_id << 24) | id)
    } else {
        DatId::new(id)
    }
}

fn special_force_class(family_id: u32, dat: &SpecialForce) -> (DatId, SpecialForceClassDef) {
    let class_dat_id = if dat.id >> 24 == 0 {
        DatId::new((family_id << 24) | dat.id)
    } else {
        DatId::new(dat.id)
    };
    let pair = |base, variance| SkillPair { base, variance };
    let class = SpecialForceClassDef {
        skills: [
            pair(dat.diplomacy_base, dat.diplomacy_variance),
            pair(dat.espionage_base, dat.espionage_variance),
            pair(dat.ship_design_base, dat.ship_design_variance),
            pair(dat.troop_training_base, dat.troop_training_variance),
            pair(dat.facility_design_base, dat.facility_design_variance),
            pair(dat.combat_base, dat.combat_variance),
            pair(dat.leadership_base, dat.leadership_variance),
            pair(dat.loyalty_base, dat.loyalty_variance),
        ],
        mission_mask: dat.mission_id,
    };
    (class_dat_id, class)
}

/// A MISSNSD record: its DatId is `family << 24 | id`, and the timer and flag
/// fields are the in-memory record `+0x50..+0x64`
/// (ghidra/notes/mission-lifecycle.md, "The mission record").
fn mission_record(m: &Mission) -> MissionRecord {
    MissionRecord {
        dat_id: DatId::new(m.family_id << 24 | m.id),
        timer_min_days: m.timer_min_days,
        timer_spread_days: m.timer_spread_days,
        repeats: m.repeats != 0,
        hidden: m.hidden != 0,
        detection_phases: m.detection_phases != 0,
        can_resign: m.can_resign != 0,
        leave_rule: m.flag_col10,
        rules: MissionTargetRules {
            container_loss_ends: m.container_loss_ends != 0,
            explored_container: m.explored_container != 0,
            needs_populated_container: m.needs_populated_container != 0,
            target_loss_ends: m.target_loss_ends != 0,
            own_side_target: m.own_side_target != 0,
            other_side_target: m.other_side_target != 0,
            opponent_target: m.opponent_target != 0,
            revolting_target: m.revolting_target != 0,
            calm_target: m.calm_target != 0,
            prisoner_target: m.prisoner_target != 0,
            free_target: m.free_target != 0,
        },
        // File 0x18..0x24 is the in-memory +0x40..+0x4c (FUN_00583320).
        members: MissionMemberRules {
            alliance: m.is_alliance != 0,
            empire: m.is_empire != 0,
            special_force_mask: m.special_force_eligibility,
            character_mask: m.target_flags,
        },
    }
}

/// Convert a DAT character entry into a world Character.
/// The side `FUN_00519910` creates an abode with: `0x98000440` (Alliance
/// Jail) 1, `0x98000441` (Dagobah) and `0x98000442` (Hermitage) 3,
/// `0x98000480` (Empire Jail) and `0x98000481` (Jabba's Palace) 2.
///
/// port: an abode the setup does not name has no side.
fn abode_side(id: u32) -> rebellion_core::dat::Faction {
    match id {
        0x440 => rebellion_core::dat::Faction::Alliance,
        0x480 | 0x481 => rebellion_core::dat::Faction::Empire,
        _ => rebellion_core::dat::Faction::Neutral,
    }
}

fn convert_character(dat: &CharacterEntry, is_major: bool, name: String) -> Character {
    Character {
        dat_id: DatId::new(dat.id),
        name,
        is_alliance: dat.is_alliance != 0,
        is_empire: dat.is_empire != 0,
        is_major,
        diplomacy: SkillPair {
            base: dat.diplomacy_base,
            variance: dat.diplomacy_variance,
        },
        espionage: SkillPair {
            base: dat.espionage_base,
            variance: dat.espionage_variance,
        },
        ship_design: SkillPair {
            base: dat.ship_design_base,
            variance: dat.ship_design_variance,
        },
        troop_training: SkillPair {
            base: dat.troop_training_base,
            variance: dat.troop_training_variance,
        },
        facility_design: SkillPair {
            base: dat.facility_design_base,
            variance: dat.facility_design_variance,
        },
        combat: SkillPair {
            base: dat.combat_base,
            variance: dat.combat_variance,
        },
        leadership: SkillPair {
            base: dat.leadership_base,
            variance: dat.leadership_variance,
        },
        loyalty: SkillPair {
            base: dat.loyalty_base,
            variance: dat.loyalty_variance,
        },
        jedi_probability: dat.jedi_probability,
        jedi_level: SkillPair {
            base: dat.jedi_level_base,
            variance: dat.jedi_level_variance,
        },
        can_be_admiral: dat.can_be_admiral != 0,
        can_be_commander: dat.can_be_commander != 0,
        can_be_general: dat.can_be_general != 0,
        is_unable_to_betray: dat.is_unable_to_betray != 0,
        is_jedi_trainer: dat.is_jedi_trainer != 0,
        is_known_jedi: dat.is_known_jedi != 0,
        hyperdrive_modifier: 0,
        enhanced_loyalty: 0,
        on_mission: false,
        on_hidden_mission: false,
        on_mandatory_mission: false,
        captured_by: None,
        capture_tick: None,
        is_captive: false,
        current_system: None,
        current_fleet: None,
        heritage_known: false,
        is_killed: false,
        is_retired: false,
        recruited: false,
        injury: 0,
        // FUN_004f11f0: ForceAware is the class is_known_jedi; ForcePotential
        // and the Force base are rolled with the skills (seeds.rs).
        force_potential: false,
        force_aware: dat.is_known_jedi != 0,
        force_base: 0,
        force_discoverer: None,
        force_training: 0,
        current_abode: None,
        dagobah_completed: false,
        encounter: None,
        encounter_day: 0,
        escape_barred: false,
        adrift: false,
        bounty_captured: false,
        command: rebellion_core::character_command::CommandKind::None,
        command_names: Default::default(),
        ship: None,
    }
}

/// Read and parse a single .DAT file into type `T` from the filesystem.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn read_dat_file<T: DatRecord>(path: &Path) -> anyhow::Result<T> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    parse_dat_bytes::<T>(&data, &path.display().to_string())
}

/// WASM variant: reads from the pre-loaded file cache set by `set_file_cache`.
#[cfg(target_arch = "wasm32")]
pub(crate) fn read_dat_file<T: DatRecord>(path: &Path) -> anyhow::Result<T> {
    let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let cache = WASM_FILE_CACHE.lock().unwrap();
    let data = cache.get(filename).with_context(|| {
        format!(
            "file not in WASM cache: {} (have: {:?})",
            filename,
            cache.keys().collect::<Vec<_>>()
        )
    })?;
    parse_dat_bytes::<T>(data, filename)
}

/// Pre-load DAT file bytes for WASM. Call before `load_game_data()`.
#[cfg(target_arch = "wasm32")]
pub fn set_file_cache(files: std::collections::HashMap<String, Vec<u8>>) {
    *WASM_FILE_CACHE.lock().unwrap() = files;
}

/// TEXTSTRA's message texts (`RT_RCDATA`): the titles and bodies of the
/// original messages, with substitutions kept as `{parameter:kind}`
/// (`dat_dumper::types::textstra::decode_message_text`). Native builds read
/// the player's TEXTSTRA.DLL; browser builds use the table extracted from
/// it at build time (`textstra-messages.json`). Empty when neither exists.
///
/// The Side's names join them from the string table (`RT_STRING`), for a
/// side substitution: [`SIDE_NAME_STRINGS`].
#[must_use]
pub fn message_texts(gdata_path: &Path) -> HashMap<u16, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dll = gdata_path.join("TEXTSTRA.DLL");
        if dll.exists() {
            let mut texts = textstra::load_message_texts(&dll).unwrap_or_default();
            let strings = textstra::load_strings(&dll).unwrap_or_default();
            with_side_names(&mut texts, &strings);
            texts
        } else {
            HashMap::new()
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = gdata_path;
        let mut texts = WASM_MESSAGE_TEXTS.lock().unwrap().clone();
        with_side_names(&mut texts, &WASM_STRING_TABLE.lock().unwrap());
        texts
    }
}

/// TEXTSTRA's string table (`RT_STRING`), for the interface's own texts
/// such as tooltips. Native builds read the player's TEXTSTRA.DLL; browser
/// builds use the table extracted from it (`textstra.json`). Empty when
/// neither exists.
#[must_use]
pub fn ui_strings(gdata_path: &Path) -> HashMap<u16, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        textstra::load_strings(&gdata_path.join("TEXTSTRA.DLL")).unwrap_or_default()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = gdata_path;
        WASM_STRING_TABLE.lock().unwrap().clone()
    }
}

/// Another DLL's string table (`RT_STRING`), such as TEXTCOMM, TEXTTACT or
/// REBDLOG, for the tooltips (`FUN_005fefd0`). Native builds only: the
/// browser takes the table extracted at build time from its runtime pack.
/// Empty when the DLL is absent.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn dll_strings(gdata_path: &Path, dll: &str) -> HashMap<u16, String> {
    textstra::load_strings(&gdata_path.join(dll)).unwrap_or_default()
}

/// The string ids the Side's text provider (`FUN_0052d920`, vtable
/// `0x660ae8`) names a side by, Alliance then Empire: kind 1 `0x4d50` /
/// `0x4d51` ("Alliance", "Empire"), kind 2 `0x4d60` / `0x4d61` ("Rebel
/// Alliance", "Galactic Empire"), kind 4 `0x4d70` / `0x4d71` ("Alliance",
/// "Imperial").
pub const SIDE_NAME_STRINGS: [u16; 6] = [0x4d50, 0x4d51, 0x4d60, 0x4d61, 0x4d70, 0x4d71];

/// Adds the side names from TEXTSTRA's string table to its message texts,
/// keeping any message text of the same id.
fn with_side_names(texts: &mut HashMap<u16, String>, strings: &HashMap<u16, String>) {
    for id in SIDE_NAME_STRINGS {
        if let Some(name) = strings.get(&id) {
            texts.entry(id).or_insert_with(|| name.clone());
        }
    }
}

/// Pre-load TEXTSTRA's message texts for WASM.
#[cfg(target_arch = "wasm32")]
pub fn set_message_texts(texts: HashMap<u16, String>) {
    *WASM_MESSAGE_TEXTS.lock().unwrap() = texts;
}

#[cfg(target_arch = "wasm32")]
static WASM_MESSAGE_TEXTS: std::sync::LazyLock<std::sync::Mutex<HashMap<u16, String>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

/// The agent's advice records of one side (`FUN_0048b460`: TEXTSTRA
/// `RT_RCDATA` `0x6000` for the Alliance, `0x6800` for the Empire), in
/// record order. Native builds read the player's TEXTSTRA.DLL; browser
/// builds use the records extracted from it at build time
/// (`textstra-advice.json`). Empty when neither exists.
#[must_use]
pub fn agent_advice_records(
    gdata_path: &Path,
    alliance: bool,
) -> Vec<rebellion_core::agent_advice::AdviceRecord> {
    #[cfg(not(target_arch = "wasm32"))]
    let tables = {
        let dll = gdata_path.join("TEXTSTRA.DLL");
        if dll.exists() {
            agent_advice::load(&dll).unwrap_or_default()
        } else {
            agent_advice::AgentAdviceTables::default()
        }
    };
    #[cfg(target_arch = "wasm32")]
    let tables = {
        let _ = gdata_path;
        WASM_AGENT_ADVICE.lock().unwrap().clone()
    };
    advice_side(&tables, alliance)
}

fn advice_side(
    tables: &agent_advice::AgentAdviceTables,
    alliance: bool,
) -> Vec<rebellion_core::agent_advice::AdviceRecord> {
    let side = if alliance {
        &tables.alliance
    } else {
        &tables.empire
    };
    side.iter()
        .map(|record| rebellion_core::agent_advice::AdviceRecord {
            number: record.number,
            kind: record.kind(),
            key: record.key,
        })
        .collect()
}

/// Pre-load the advice records (`textstra-advice.json`) for WASM; a table
/// that does not parse leaves none.
#[cfg(target_arch = "wasm32")]
pub fn set_agent_advice_json(data: &[u8]) {
    *WASM_AGENT_ADVICE.lock().unwrap() = serde_json::from_slice(data).unwrap_or_default();
}

#[cfg(target_arch = "wasm32")]
static WASM_AGENT_ADVICE: std::sync::LazyLock<std::sync::Mutex<agent_advice::AgentAdviceTables>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(agent_advice::AgentAdviceTables::default()));

/// The galaxy view's legend windows (`FUN_004522f0`), by their
/// STRATEGY.DLL `RT_RCDATA` id, with their texts read from TEXTSTRA's string
/// table. Native builds read the player's STRATEGY.DLL; browser builds use
/// the layouts extracted from it at build time (`gid-legends.json`). Empty
/// when neither exists; a text without its string is left out.
#[must_use]
pub fn gid_legends(gdata_path: &Path) -> GidLegends {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dll = gdata_path.join("STRATEGY.DLL");
        let records = if dll.exists() {
            gid_legend::load(&dll).unwrap_or_default()
        } else {
            HashMap::new()
        };
        let strings = textstra::load_strings(&gdata_path.join("TEXTSTRA.DLL")).unwrap_or_default();
        resolve_gid_legends(&records, &strings)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = gdata_path;
        resolve_gid_legends(
            &WASM_GID_LEGENDS.lock().unwrap(),
            &WASM_STRING_TABLE.lock().unwrap(),
        )
    }
}

fn resolve_gid_legends(
    records: &HashMap<u16, gid_legend::GidLegendRecord>,
    strings: &HashMap<u16, String>,
) -> GidLegends {
    let channel = |value: u16| u8::try_from(value).unwrap_or(u8::MAX);
    records
        .iter()
        .map(|(&id, record)| {
            let items = record
                .items
                .iter()
                .filter_map(|item| match *item {
                    gid_legend::GidLegendItem::Bitmap { x, y, id, .. } => {
                        Some(GidLegendItem::Bitmap { x, y, id })
                    }
                    gid_legend::GidLegendItem::Text {
                        x,
                        y,
                        string,
                        font,
                        rgb,
                    } => strings.get(&string).map(|text| GidLegendItem::Text {
                        x,
                        y,
                        text: text.clone(),
                        font,
                        rgb: rgb.map(channel),
                    }),
                })
                .collect();
            let legend = GidLegend {
                width: record.width,
                height: record.height,
                items,
            };
            (id, legend)
        })
        .collect()
}

/// Pre-load the legend layouts (`gid-legends.json`) for WASM; a table that
/// does not parse leaves none.
#[cfg(target_arch = "wasm32")]
pub fn set_gid_legends_json(data: &[u8]) {
    *WASM_GID_LEGENDS.lock().unwrap() = serde_json::from_slice(data).unwrap_or_default();
}

#[cfg(target_arch = "wasm32")]
static WASM_GID_LEGENDS: std::sync::LazyLock<
    std::sync::Mutex<HashMap<u16, gid_legend::GidLegendRecord>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

/// Pre-load TEXTSTRA string table for WASM. Call before `load_game_data()`.
/// The HashMap maps string resource IDs to their display names.
#[cfg(target_arch = "wasm32")]
pub fn set_string_table(strings: std::collections::HashMap<u16, String>) {
    *WASM_STRING_TABLE.lock().unwrap() = strings;
}

/// A file's bytes from the WASM file cache.
#[cfg(target_arch = "wasm32")]
pub(crate) fn wasm_file(name: &str) -> Option<Vec<u8>> {
    WASM_FILE_CACHE.lock().unwrap().get(name).cloned()
}

#[cfg(target_arch = "wasm32")]
static WASM_FILE_CACHE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

#[cfg(target_arch = "wasm32")]
static WASM_STRING_TABLE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<u16, String>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Check if a file exists. On native: filesystem. On WASM: checks the file cache.
pub(crate) fn file_available(path: &Path) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        path.exists()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        WASM_FILE_CACHE.lock().unwrap().contains_key(filename)
    }
}

/// A side's advisor messages: GDATA `C3POACT.SPT` for the Alliance,
/// `IMP22ACT.SPT` for the Empire (`FUN_004c2c70`, `FUN_004c0ba0`; the
/// codec is `dat_dumper::types::advisor_script`).
///
/// # Errors
/// Returns an error when the file is missing or malformed.
pub fn load_advisor_script(
    gdata: &Path,
    alliance: bool,
) -> anyhow::Result<dat_dumper::types::advisor_script::AdvisorScriptFile> {
    let name = if alliance {
        "C3POACT.SPT"
    } else {
        "IMP22ACT.SPT"
    };
    read_dat_file(&gdata.join(name))
}

/// Parse a DAT file from raw bytes. Platform-independent.
///
/// # Errors
/// Returns an error if the bytes do not contain a valid record of type `T`.
pub fn parse_dat_bytes<T: DatRecord>(data: &[u8], name: &str) -> anyhow::Result<T> {
    let mut reader = ByteReader::new(data);
    T::parse(&mut reader).with_context(|| format!("parsing {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads the original GDATA advisor scripts under data/base"]
    fn each_sides_advisor_script_holds_its_briefing_and_short_form() {
        // FUN_004c27f0 schedules 0x29, FUN_004c0710 0x4a; a skip schedules
        // 0x28 or 0x49 (FUN_004c2dd0, FUN_004c0d00).
        let gdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/base");
        for (alliance, briefing, short) in [(true, 0x29, 0x28), (false, 0x4a, 0x49)] {
            let script = load_advisor_script(&gdata, alliance).unwrap();
            assert_eq!(script.message(briefing).unwrap().entries.len(), 34);
            assert_eq!(script.message(short).unwrap().entries.len(), 3);
        }
    }

    #[test]
    #[ignore = "reads the original TEXTSTRA.DLL under data/base"]
    fn each_side_holds_thirty_one_advice_records_nine_of_kind_seven() {
        // FUN_0048b460: count 0x1f at 0x6000 / 0x6800; advice 1..9 are
        // kind 7 with keys 10..90, and advice 31 is kind 5 with key 310.
        let gdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/base");
        for alliance in [true, false] {
            let records = agent_advice_records(&gdata, alliance);
            assert_eq!(records.len(), 31);
            assert!(records[..9].iter().all(|record| record.kind == 7));
            assert_eq!(records[8].key, 90);
            assert_eq!((records[30].kind, records[30].key), (5, 310));
        }
    }

    #[test]
    fn a_sides_advice_takes_the_records_kind_nibble() {
        let tables = agent_advice::AgentAdviceTables {
            alliance: vec![agent_advice::AgentAdviceRecord {
                number: 2,
                kind_byte: 0x17,
                pad: 0,
                key: 20,
            }],
            empire: Vec::new(),
        };
        assert_eq!(
            advice_side(&tables, true),
            [rebellion_core::agent_advice::AdviceRecord {
                number: 2,
                kind: 7,
                key: 20
            }]
        );
        assert!(advice_side(&tables, false).is_empty());
    }

    #[test]
    fn a_legend_reads_its_texts_from_the_string_table() {
        // FUN_00452630: a text item names a TEXTSTRA string (0x1655,
        // "Loyalty to the Alliance", in RCDATA 0x27c7).
        let record = gid_legend::GidLegendRecord {
            width: 180,
            height: 135,
            bitmap_module: 7,
            string_module: 2,
            items: vec![
                gid_legend::GidLegendItem::Text {
                    x: 21,
                    y: 1,
                    string: 0x1655,
                    font: 4,
                    rgb: [255, 300, 0],
                },
                gid_legend::GidLegendItem::Bitmap {
                    op: 2,
                    x: 7,
                    y: 20,
                    id: 10181,
                },
                gid_legend::GidLegendItem::Text {
                    x: 30,
                    y: 20,
                    string: 0x1656,
                    font: 10,
                    rgb: [1, 2, 3],
                },
            ],
            tail: Vec::new(),
        };
        let strings = HashMap::from([(0x1655, "Loyalty to the Alliance".to_string())]);
        let legends = resolve_gid_legends(&HashMap::from([(0x27c7, record)]), &strings);
        assert_eq!(
            legends[&0x27c7],
            GidLegend {
                width: 180,
                height: 135,
                items: vec![
                    GidLegendItem::Text {
                        x: 21,
                        y: 1,
                        text: "Loyalty to the Alliance".to_string(),
                        font: 4,
                        rgb: [255, 255, 0],
                    },
                    GidLegendItem::Bitmap {
                        x: 7,
                        y: 20,
                        id: 10181
                    },
                ],
            }
        );
    }

    #[test]
    fn the_side_names_join_the_message_texts_without_replacing_one() {
        // FUN_0052d920 names a side from string ids 0x4d50..0x4d71.
        let mut texts = HashMap::from([(0x4d50, "kept".to_string())]);
        let strings = HashMap::from([
            (0x4d50, "Alliance".to_string()),
            (0x4d71, "Imperial".to_string()),
            (0x1234, "Other".to_string()),
        ]);
        with_side_names(&mut texts, &strings);
        assert_eq!(texts[&0x4d50], "kept");
        assert_eq!(texts[&0x4d71], "Imperial");
        assert!(!texts.contains_key(&0x1234));
    }

    #[test]
    fn an_abode_takes_the_side_the_galaxy_setup_gives_it() {
        // FUN_00519910: 0x98000440 side 1, 0x98000441 and 0x98000442 side 3,
        // 0x98000480 and 0x98000481 side 2.
        use rebellion_core::dat::Faction;
        assert_eq!(abode_side(0x440), Faction::Alliance);
        assert_eq!(abode_side(0x441), Faction::Neutral);
        assert_eq!(abode_side(0x442), Faction::Neutral);
        assert_eq!(abode_side(0x480), Faction::Empire);
        assert_eq!(abode_side(0x481), Faction::Empire);
    }

    /// A one-record DAT file: a 16-byte header, then `record`.
    fn one_record_file(family_id: u32, record: &[u32]) -> Vec<u8> {
        [1, 1, family_id, 0]
            .iter()
            .chain(record)
            .flat_map(|word| word.to_le_bytes())
            .collect()
    }

    #[test]
    fn a_missnsd_record_id_combines_family_and_index_and_reads_its_flags() {
        // File fields 0x18..0x3c are the in-memory +0x40..+0x64
        // (ghidra/notes/mission-lifecycle.md, "The mission record";
        // FUN_00583320 reads +0x40..+0x4c).
        let mut record = [0_u32; 28];
        record[0] = 0x10; // id
        record[4] = 0x51; // family
        record[6] = 1; // Alliance members, file 0x18
        record[7] = 0; // Empire members, file 0x1c
        record[8] = 0x402; // special-force bits, file 0x20
        record[9] = 0x1_0000; // character bits, file 0x24
        record[10] = 5; // timer minimum, file 0x28
        record[11] = 10; // timer spread, file 0x2c
        record[12] = 1; // repeat
        record[13] = 0; // hidden
        record[14] = 2; // detection phases: any nonzero value is on
        record[15] = 1; // can resign
        record[16] = 1; // leave rule, file 0x40 (in-memory +0x68)
                        // Target rules, file 0x44..0x6c: the odd words 17..27 set, so each
                        // column lands in its own field (in-memory +0x6c..+0x94).
        for word in (17..28).step_by(2) {
            record[word] = 1;
        }
        let file: MissionsFile =
            parse_dat_bytes(&one_record_file(0x40, &record), "MISSNSD.DAT").unwrap();

        assert_eq!(
            mission_record(&file.missions[0]),
            MissionRecord {
                dat_id: DatId::new(0x5100_0010),
                timer_min_days: 5,
                timer_spread_days: 10,
                repeats: true,
                hidden: false,
                detection_phases: true,
                can_resign: true,
                leave_rule: 1,
                rules: MissionTargetRules {
                    container_loss_ends: true,
                    explored_container: false,
                    needs_populated_container: true,
                    target_loss_ends: false,
                    own_side_target: true,
                    other_side_target: false,
                    opponent_target: true,
                    revolting_target: false,
                    calm_target: true,
                    prisoner_target: false,
                    free_target: true,
                },
                members: MissionMemberRules {
                    alliance: true,
                    empire: false,
                    special_force_mask: 0x402,
                    character_mask: 0x1_0000,
                },
            }
        );
    }

    #[test]
    fn a_sequential_specfcsd_id_takes_the_header_family() {
        // FUN_00535e40 reads the skill pairs at class record +0x58..+0x94
        // (file 0x30..0x6c) and FUN_00503b40 the mission mask at +0x98
        // (file 0x70).
        let mut record = [0_u32; 29];
        record[0] = 3; // sequential id
        record[12] = 55; // diplomacy base, file 0x30
        record[13] = 4; // diplomacy variance
        record[26] = 70; // loyalty base, file 0x68
        record[28] = 0x21; // mission mask, file 0x70
        let file: SpecialForcesFile =
            parse_dat_bytes(&one_record_file(0x3c, &record), "SPECFCSD.DAT").unwrap();

        let (id, class) = special_force_class(file.family_id, &file.units[0]);
        assert_eq!(id, DatId::new(0x3c00_0003));
        assert_eq!((class.skills[0].base, class.skills[0].variance), (55, 4));
        assert_eq!(class.skills[7].base, 70);
        assert_eq!(class.mission_mask, 0x21);

        let (full, _) = special_force_class(
            0x3c,
            &SpecialForce {
                id: 0x3d00_0001,
                ..file.units[0].clone()
            },
        );
        assert_eq!(full, DatId::new(0x3d00_0001));
    }
}

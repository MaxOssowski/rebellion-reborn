//! Module `0xe` of the AI player (`FUN_004d2810`, step `FUN_004d29b0`): it
//! names the side's capital ships. It walks the side's ship records and
//! gives Rename `0x203` to each of its own standing ships not yet named,
//! with the next name of its size's list from TEXTSTRA
//! (`AssignNextShipNameFromTextstra`, `FUN_004d2b30`), at most ten a cycle
//! (`ghidra/notes/ai-production-modules.md`, "Module `0xe`").
//!
//! The original's saves show it: on day 2 of a Standard game the Empire's
//! twelve ships were Master, Tyrant, Dictator, Inquisitor, Despot and Ruler
//! (the medium list), Hydra and Medusa (the small), Judicator and Punisher
//! (the large), the travelling Victory Destroyer 4 and Galleon 2, the
//! eleventh standing ship, past the ten (VM save `w8b-d002.sav`). With the
//! player on the Empire, the Alliance's ships were Swift, Quick, Arrow and
//! Haste (A0 `personnel-states/27-ship-finder-all.png`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::ai::AIAction;
use crate::ai_module1::Step;
use crate::ai_records::{Galaxy, ShipHold, FLEET_OWN, SHIP_KEPT, SHIP_OWN};
use crate::ids::FleetKey;
use crate::world::GameWorld;

/// Ship record `+0x24` bit `0x8000000`: the ship has its name. The AI
/// player's slot `+0x15c` (`FUN_00419580`) sets it on the name notification
/// `0x500` (`GameObjNameNotif`, `FUN_004fbb80`) and the refresh
/// (`FUN_00484630`) keeps it, but for an inactive ship.
pub const SHIP_NAMED: u32 = 0x800_0000;

/// The record bits that keep a ship from a name (`FUN_004d29b0`): named,
/// travelling (`0x800`) or inactive (`0x2000`).
const UNNAMEABLE: u32 = SHIP_NAMED | 0x2800;

/// The most ships a cycle names (`FUN_004d29b0`, `+0x38` < 10).
pub const NAMES_PER_CYCLE: u32 = 10;

/// The TEXTSTRA name lists (`FUN_004d2b30`): each list's first string id
/// and length, the Empire's small, medium and large ships, then the
/// Alliance's.
pub const NAME_LISTS: [(u16, usize); 6] = [
    (0x5100, 0x27),
    (0x5160, 0x22),
    (0x51c0, 0x20),
    (0x5200, 0x14),
    (0x5260, 0x23),
    (0x52c0, 0x10),
];

/// The ship names the AI gives, from the player's TEXTSTRA ([`NAME_LISTS`]),
/// in their order. Empty without the strings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipNames {
    pub lists: [Vec<String>; 6],
}

impl ShipNames {
    /// Each list's strings through `lookup`; a list stops at the first id
    /// it lacks.
    pub fn from_lookup(lookup: impl Fn(u16) -> Option<String>) -> Self {
        let mut names = Self::default();
        for (list, &(first, len)) in names.lists.iter_mut().zip(NAME_LISTS.iter()) {
            *list = (0..len)
                .map_while(|i| lookup(first + u16::try_from(i).unwrap_or(u16::MAX)))
                .collect();
        }
        names
    }
}

/// The size lists: small (`0x10`), medium (`0x20`), large (`0x40`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    Small,
    Medium,
    Large,
}

/// Module `0xe`'s fields (`FUN_004d2810`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleE {
    /// `+0x38`: the ships this cycle named.
    pub named: u32,
    /// `+0x3c`: the record the walk is at, by ship id; `None` before the
    /// walk begins.
    pub at: Option<u64>,
    /// `+0x40`: the ship the walk resumes at when a cycle stopped at ten.
    pub resume: u64,
    /// `+0x44`, `+0x46`, `+0x48`: the next name of the small, medium and
    /// large lists.
    pub next: [u16; 3],
}

/// What a step of module `0xe` reads and changes.
pub struct InputsE<'a> {
    pub world: &'a GameWorld,
    pub galaxy: &'a Galaxy,
    /// [`crate::ai::AIState::ship_holds`]: the named bit is kept there.
    pub ship_holds: &'a mut HashMap<u64, ShipHold>,
    pub is_alliance: bool,
}

/// The side's ship records in the order the walk takes them, with their
/// fleets and flags.
///
/// hyp: the original walks its ship record list (`List_GetFirstItem`, `+0x10`
/// links) in the order the records were made; the port takes them by ship
/// id, the order [`GameWorld::number_ships`] numbers them.
fn walk(galaxy: &Galaxy) -> Vec<(u64, FleetKey, u32)> {
    let mut ships: Vec<(u64, FleetKey, u32)> = galaxy
        .fleets
        .iter()
        .flat_map(|(&fleet, record)| record.ships.iter().map(move |s| (s.id, fleet, s.flags)))
        .collect();
    ships.sort_unstable_by_key(|s| s.0);
    ships
}

/// Module `0xe`'s readiness (`FUN_004d2970`): controller `+0x264`, the own
/// fleet records' count of ships without [`SHIP_NAMED`] (`FUN_0041ba80` sums
/// `values[17]`, `FUN_00433780`), above 0.
#[must_use]
pub fn ready(galaxy: &Galaxy) -> bool {
    galaxy
        .fleets
        .values()
        .filter(|f| f.flags & FLEET_OWN != 0)
        .flat_map(|f| &f.ships)
        .any(|s| s.flags & SHIP_NAMED == 0)
}

impl ModuleE {
    /// One step (`FUN_004d29b0`): below ten names, the walk takes its
    /// record and names it when it is an own standing ship without its
    /// name, then moves on; at the end of the list the cycle completes. At
    /// ten it completes and keeps where to resume.
    pub fn step(&mut self, io: &mut InputsE<'_>) -> Step {
        let ships = walk(io.galaxy);
        if self.named >= NAMES_PER_CYCLE {
            self.named = 0;
            self.resume = self.at.unwrap_or(0);
            self.at = None;
            return Step::complete();
        }
        let Some(at) = self.at else {
            // The record +0x40 names, else the first.
            self.at = ships
                .iter()
                .find(|s| s.0 == self.resume)
                .or_else(|| ships.first())
                .map(|s| s.0);
            if self.at.is_none() {
                return Step::complete();
            }
            return Step::pending();
        };
        let index = ships.iter().position(|s| s.0 == at);
        let mut order = None;
        if let Some(&(id, fleet, flags)) = index.map(|i| &ships[i]) {
            if flags & SHIP_OWN != 0 && flags & UNNAMEABLE == 0 {
                order = self.rename(io, id, fleet, flags);
                self.named += 1;
            }
        }
        self.at = index.and_then(|i| ships.get(i + 1)).map(|s| s.0);
        if self.at.is_none() {
            self.named = 0;
            return Step {
                order,
                complete: true,
                raise: false,
            };
        }
        Step {
            order,
            complete: false,
            raise: false,
        }
    }

    /// `FUN_004d2b30`: the next name of the ship's size list, falling back
    /// to the smaller lists when it is used up, else the ship's own name;
    /// Rename `0x203` with it. The name notification marks the record
    /// named (`FUN_00419580`).
    fn rename(
        &mut self,
        io: &mut InputsE<'_>,
        id: u64,
        fleet: FleetKey,
        flags: u32,
    ) -> Option<AIAction> {
        let index = io
            .world
            .fleets
            .get(fleet)?
            .capital_ships
            .iter()
            .position(|s| s.id == id)?;
        let size = if flags & 0x10 != 0 {
            Some(Size::Small)
        } else if flags & 0x20 != 0 {
            Some(Size::Medium)
        } else if flags & 0x40 != 0 {
            Some(Size::Large)
        } else {
            None
        };
        let name = size
            .and_then(|size| self.next_name(&io.world.ship_names, size, io.is_alliance))
            .or_else(|| io.world.ship_name(fleet, index).map(str::to_owned))?;
        let hold = io.ship_holds.entry(id).or_default();
        hold.flags = (hold.flags & SHIP_KEPT) | SHIP_NAMED;
        Some(AIAction::RenameShip {
            fleet,
            ship: id,
            name,
        })
    }

    /// The name `FUN_004d2b30` takes for a ship of `size`, moving its
    /// list's counter on. The Empire's lists hold 39, 34 and 32 names and
    /// the Alliance's 20, 35 and 16; a large ship falls back to the
    /// medium list, a medium one to the small.
    fn next_name(&mut self, names: &ShipNames, size: Size, is_alliance: bool) -> Option<String> {
        let base = if is_alliance { 3 } else { 0 };
        let order: &[usize] = match size {
            Size::Small => &[0],
            Size::Medium => &[1, 0],
            Size::Large => &[2, 1, 0],
        };
        for &list in order {
            let (_, len) = NAME_LISTS[base + list];
            let next = usize::from(self.next[list]);
            if next < len {
                self.next[list] += 1;
                return names.lists[base + list].get(next).cloned();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_records::{ClassRecords, SystemInputs};
    use crate::ids::DatId;
    use crate::world::{CapitalShipClass, Fleet, ShipInstance, System};

    /// Names that tell their list and place: `0x5160` + 2 is "5162".
    fn names() -> ShipNames {
        ShipNames::from_lookup(|id| Some(format!("{id:x}")))
    }

    struct Fx {
        world: GameWorld,
        holds: HashMap<u64, ShipHold>,
        module: ModuleE,
    }

    /// A world with one Empire fleet of `hulls`, ships numbered in order,
    /// and one Alliance fleet of a small ship.
    fn fixture(hulls: &[u32]) -> Fx {
        let mut world = GameWorld::default();
        world.ship_names = names();
        let at = world.systems.insert(System::default());
        let mut class_of = HashMap::new();
        for (n, &hull) in hulls.iter().chain([&100]).enumerate() {
            class_of.entry(hull).or_insert_with(|| {
                world.capital_ship_classes.insert(CapitalShipClass {
                    dat_id: DatId::new(0x1400_0001 + u32::try_from(n).unwrap()),
                    name: format!("Hull {hull}"),
                    hull,
                    is_empire: true,
                    ..Default::default()
                })
            });
        }
        let ships = |list: &[u32]| -> Vec<ShipInstance> {
            list.iter()
                .map(|h| ShipInstance::new(class_of[h], 1, false))
                .collect()
        };
        world.fleets.insert(Fleet {
            location: at,
            capital_ships: ships(hulls),
            ..Default::default()
        });
        world.fleets.insert(Fleet {
            location: at,
            capital_ships: ships(&[100]),
            is_alliance: true,
            ..Default::default()
        });
        world.number_ships();
        Fx {
            world,
            holds: HashMap::new(),
            module: ModuleE::default(),
        }
    }

    /// The Empire's records, with the named bits the holds keep.
    fn galaxy(fx: &Fx) -> Galaxy {
        let classes = ClassRecords::build(&fx.world);
        let fleets = HashMap::new();
        let economy = crate::economy::EconomyState::default();
        let uprisings = crate::uprising::UprisingState::default();
        let manufacturing = crate::manufacturing::ManufacturingState::new();
        let research = crate::research::ResearchState::new();
        let inputs = SystemInputs {
            en_route: &[],
            world: &fx.world,
            classes: &classes,
            fleets: &fleets,
            person: &|_| None,
            economy: &economy,
            uprisings: &uprisings,
            manufacturing: &manufacturing,
            research: &research,
            is_alliance: false,
            minor_classes: 0,
            shield_goal: 0,
            squadron_goals: crate::ai_records::SQUADRON_GOALS,
            garrison_goals: crate::ai_records::GARRISON_GOALS,
            transport: None,
        };
        let mut galaxy = Galaxy::build(
            &inputs,
            &crate::movement::MovementState::new(),
            &crate::troop_transport::TroopTransportState::new(),
            &HashMap::new(),
            &HashMap::new(),
        );
        crate::ai_records::apply_ship_holds(&mut galaxy, &fx.holds);
        galaxy
    }

    /// One cycle: steps until the module completes; the names it gives.
    fn cycle(fx: &mut Fx) -> Vec<String> {
        let galaxy = galaxy(fx);
        let mut given = Vec::new();
        for _ in 0..100 {
            let mut io = InputsE {
                world: &fx.world,
                galaxy: &galaxy,
                ship_holds: &mut fx.holds,
                is_alliance: false,
            };
            let step = fx.module.step(&mut io);
            if let Some(AIAction::RenameShip { name, .. }) = step.order {
                given.push(name);
            }
            if step.complete {
                return given;
            }
        }
        panic!("module 0xe never completed");
    }

    #[test]
    fn the_empire_names_ten_ships_a_cycle_from_their_sizes_lists() {
        // VM save w8b-d002 (day 2): medium ships took Master, Tyrant,
        // Dictator, ... (TEXTSTRA 0x5160 on), small Hydra and Medusa
        // (0x5100), large Judicator and Punisher (0x51c0), ten in all; the
        // eleventh standing ship kept its number (FUN_004d29b0, +0x38 < 10).
        let mut fx = fixture(&[
            1500, 900, 2500, 1500, 900, 2500, 1500, 1500, 1500, 1500, 900,
        ]);
        let start = galaxy(&fx);
        assert!(ready(&start));
        assert_eq!(
            cycle(&mut fx),
            ["5160", "5100", "51c0", "5161", "5101", "51c1", "5162", "5163", "5164", "5165"]
        );
        // The next cycle resumes at the eleventh (+0x40) and names it.
        assert_eq!(cycle(&mut fx), ["5102"]);
        // All named: the module waits (controller +0x264 is 0 but for the
        // other side's ship).
        assert!(galaxy(&fx)
            .fleets
            .values()
            .filter(|f| f.flags & FLEET_OWN != 0)
            .flat_map(|f| &f.ships)
            .all(|s| s.flags & SHIP_NAMED != 0));
        assert!(!ready(&galaxy(&fx)));
        assert_eq!(cycle(&mut fx), Vec::<String>::new());
    }

    #[test]
    fn a_cycle_starts_at_the_ship_the_last_one_stopped_at() {
        // FUN_004d29b0 begins at the record +0x40 keeps, not the list's
        // first, and the list's end leaves +0x40 as it was: the ships
        // before it wait while that record stays in the list.
        let mut fx = fixture(&[900, 900, 900, 900]);
        let third = fx
            .world
            .fleets
            .values()
            .find(|f| !f.is_alliance)
            .unwrap()
            .capital_ships[2]
            .id;
        fx.module.resume = third;
        assert_eq!(cycle(&mut fx), ["5100", "5101"]);
        assert_eq!(fx.module.resume, third);
        assert_eq!(cycle(&mut fx), Vec::<String>::new());
        assert!(ready(&galaxy(&fx)));
    }

    #[test]
    fn a_used_up_list_falls_back_to_the_smaller_then_to_the_ships_own_name() {
        // FUN_004d2b30: the Empire's large list holds 32 names, the medium
        // 34 and the small 39; past them all the ship keeps its own name
        // (the third and fourth ships stay "Hull 2500 3" and "4").
        let mut fx = fixture(&[2500, 2500, 2500, 2500]);
        fx.module.next = [0x26, 0x22, 0x1f];
        assert_eq!(
            cycle(&mut fx),
            ["51df", "5126", "Hull 2500 3", "Hull 2500 4"]
        );
        assert_eq!(fx.module.next, [0x27, 0x22, 0x20]);
    }

    #[test]
    fn the_alliance_takes_its_own_lists() {
        // FUN_004d2b30 with side +0x30 == 1: 0x5200, 0x5260, 0x52c0.
        let mut module = ModuleE::default();
        let names = names();
        assert_eq!(
            module.next_name(&names, Size::Large, true).as_deref(),
            Some("52c0")
        );
        assert_eq!(
            module.next_name(&names, Size::Medium, true).as_deref(),
            Some("5260")
        );
        assert_eq!(
            module.next_name(&names, Size::Small, true).as_deref(),
            Some("5200")
        );
        module.next = [0x14, 0x23, 0x10];
        assert_eq!(module.next_name(&names, Size::Large, true), None);
    }

    #[test]
    fn the_lists_read_their_ids_and_stop_at_a_missing_one() {
        let names =
            ShipNames::from_lookup(|id| (id < 0x5103 || id >= 0x5160).then(|| id.to_string()));
        assert_eq!(names.lists[0].len(), 3);
        assert_eq!(names.lists[1].len(), 0x22);
        assert_eq!(names.lists[5].len(), 0x10);
        assert_eq!(names.lists[5][0x0f], 0x52cf.to_string());
    }
}

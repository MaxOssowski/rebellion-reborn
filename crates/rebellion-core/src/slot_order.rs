//! The order in which the world's slot maps reuse their free slots.
//!
//! port: a slot map hands out its most recently freed slot first, but its
//! serde encoding keeps only the slots and rebuilds the free list from the
//! highest free slot down. After a save and a load, the next regiment,
//! fleet or facility took another key than in the game that went on, and
//! every walk in key order changed with it, so a reloaded campaign played
//! out differently. A save keeps each map's free slots in reuse order
//! ([`SlotOrder`]) and the loader rebuilds the maps with them.

use serde::{Deserialize, Serialize};
use slotmap::{Key, KeyData, SlotMap};

use crate::dat::Faction;
use crate::ids::DatId;
use crate::world::{
    Character, DefenseFacilityInstance, Fleet, GameWorld, ManufacturingFacilityInstance,
    ProductionFacilityInstance, SpecialForceUnit, TroopUnit,
};

/// The free slots of the world's maps that gain and lose entries during a
/// game, each list in the order the map reuses them, as the key each slot
/// held last ([`KeyData::as_ffi`]: its index and its free version).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotOrder {
    pub characters: Vec<u64>,
    pub fleets: Vec<u64>,
    pub troops: Vec<u64>,
    pub special_forces: Vec<u64>,
    pub defense_facilities: Vec<u64>,
    pub manufacturing_facilities: Vec<u64>,
    pub production_facilities: Vec<u64>,
}

/// A key's version, from [`KeyData::as_ffi`] (`from_ffi` would make it
/// odd, and a free slot's is even). port: slotmap's key layout.
fn version(key: u64) -> u32 {
    (key >> 32) as u32
}

/// A key's slot. port: slotmap's key layout.
fn index(key: u64) -> usize {
    (key & 0xffff_ffff) as usize
}

fn ffi<K: Key>(key: K) -> u64 {
    key.data().as_ffi()
}

/// `map`'s free slots in the order its inserts take them. An insert into a
/// free slot gives it an odd version of at least 3; one that appends a slot
/// gives version 1, so the free list ends there. port: slotmap's key
/// layout.
fn free_slots<K: Key, V: Clone>(map: &SlotMap<K, V>, placeholder: &impl Fn() -> V) -> Vec<u64> {
    let mut probe = map.clone();
    let mut free = Vec::new();
    loop {
        let key = ffi(probe.insert(placeholder()));
        if version(key) == 1 {
            return free;
        }
        free.push(key - (1 << 32));
    }
}

/// Rebuild `map` so its free slots are `free` in reuse order, with every
/// key and value unchanged. A list that names no slot or that disagrees
/// with the map's free slots leaves it as it is. port: slotmap's key
/// layout.
fn restore<K: Key, V: Clone>(map: &mut SlotMap<K, V>, free: &[u64], placeholder: &impl Fn() -> V) {
    let current = free_slots(map, placeholder);
    if free.is_empty() || current == free {
        return;
    }
    let mut wanted = free.to_vec();
    let mut have = current;
    wanted.sort_unstable();
    have.sort_unstable();
    if wanted != have {
        return;
    }
    let slots = map
        .keys()
        .map(|k| index(ffi(k)))
        .chain(free.iter().map(|&k| index(k)))
        .max()
        .unwrap_or(0);
    // The version each slot must reach while it is filled: an occupied
    // slot's own, a free slot's one below its free version.
    let mut target = vec![1u32; slots + 1];
    for key in map.keys() {
        target[index(ffi(key))] = version(ffi(key));
    }
    for &key in free {
        target[index(key)] = version(key) - 1;
    }
    let mut rebuilt: SlotMap<K, V> = SlotMap::with_capacity_and_key(slots);
    let mut keys = Vec::with_capacity(slots + 1);
    keys.push(K::null());
    for _ in 0..slots {
        keys.push(rebuilt.insert(placeholder()));
    }
    for (slot, key) in keys.iter_mut().enumerate().skip(1) {
        // A remove frees the slot at the head of the list, so the next
        // insert takes it back two versions on.
        while version(ffi(*key)) < target[slot] {
            rebuilt.remove(*key);
            *key = rebuilt.insert(placeholder());
        }
    }
    for (key, value) in map.drain() {
        if let Some(slot) = rebuilt.get_mut(key) {
            *slot = value;
        }
    }
    // The last slot freed is the first reused.
    for &key in free.iter().rev() {
        rebuilt.remove(K::from(KeyData::from_ffi(key - (1 << 32))));
    }
    *map = rebuilt;
}

/// The stand-ins `restore` fills slots with. port: placeholders only.
fn troop() -> TroopUnit {
    TroopUnit {
        class_dat_id: DatId::new(0),
        is_alliance: false,
        regiment_strength: 0,
    }
}

/// port: placeholder only.
fn special_force() -> SpecialForceUnit {
    SpecialForceUnit {
        class_dat_id: DatId::new(0),
        is_alliance: false,
        skills: [0; 8],
        on_mission: false,
        on_hidden_mission: false,
    }
}

fn defense() -> DefenseFacilityInstance {
    DefenseFacilityInstance {
        class_dat_id: DatId::new(0),
        side: Faction::Neutral,
    }
}

fn manufacturing() -> ManufacturingFacilityInstance {
    ManufacturingFacilityInstance {
        class_dat_id: DatId::new(0),
        side: Faction::Neutral,
        is_shipyard: false,
    }
}

fn production() -> ProductionFacilityInstance {
    ProductionFacilityInstance {
        class_dat_id: DatId::new(0),
        side: Faction::Neutral,
        is_mine: false,
    }
}

impl SlotOrder {
    /// `world`'s maps' free slots in reuse order.
    #[must_use]
    pub fn of(world: &GameWorld) -> Self {
        Self {
            characters: free_slots(&world.characters, &Character::default),
            fleets: free_slots(&world.fleets, &Fleet::default),
            troops: free_slots(&world.troops, &troop),
            special_forces: free_slots(&world.special_forces, &special_force),
            defense_facilities: free_slots(&world.defense_facilities, &defense),
            manufacturing_facilities: free_slots(&world.manufacturing_facilities, &manufacturing),
            production_facilities: free_slots(&world.production_facilities, &production),
        }
    }

    /// Give `world`'s maps these free slots in this order. An older save
    /// keeps none, and its maps reuse their free slots highest first.
    pub fn restore(&self, world: &mut GameWorld) {
        restore(&mut world.characters, &self.characters, &Character::default);
        restore(&mut world.fleets, &self.fleets, &Fleet::default);
        restore(&mut world.troops, &self.troops, &troop);
        restore(
            &mut world.special_forces,
            &self.special_forces,
            &special_force,
        );
        restore(
            &mut world.defense_facilities,
            &self.defense_facilities,
            &defense,
        );
        restore(
            &mut world.manufacturing_facilities,
            &self.manufacturing_facilities,
            &manufacturing,
        );
        restore(
            &mut world.production_facilities,
            &self.production_facilities,
            &production,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TroopKey;

    fn map_with_holes() -> (SlotMap<TroopKey, TroopUnit>, Vec<TroopKey>) {
        let mut map: SlotMap<TroopKey, TroopUnit> = SlotMap::with_key();
        let keys: Vec<TroopKey> = (0..6)
            .map(|n| {
                map.insert(TroopUnit {
                    regiment_strength: n,
                    ..troop()
                })
            })
            .collect();
        // Freed in the order 2, 5, 1: an insert takes 1, then 5, then 2.
        for i in [2, 5, 1] {
            map.remove(keys[i]);
        }
        (map, keys)
    }

    fn reloaded(map: &SlotMap<TroopKey, TroopUnit>) -> SlotMap<TroopKey, TroopUnit> {
        serde_json::from_str(&serde_json::to_string(map).unwrap()).unwrap()
    }

    #[test]
    fn a_reloaded_map_reuses_its_slots_highest_first() {
        // port: the reason this module exists.
        let (mut map, keys) = map_with_holes();
        let mut copy = reloaded(&map);

        assert_eq!(index(ffi(map.insert(troop()))), index(ffi(keys[1])));
        assert_eq!(index(ffi(copy.insert(troop()))), index(ffi(keys[5])));
    }

    #[test]
    fn a_restored_map_reuses_its_slots_as_the_saved_one_did() {
        let (mut map, keys) = map_with_holes();
        let order = free_slots(&map, &troop);
        let mut copy = reloaded(&map);

        restore(&mut copy, &order, &troop);

        for (key, value) in &map {
            assert_eq!(copy[key].regiment_strength, value.regiment_strength);
        }
        assert_eq!(copy.len(), map.len());
        for _ in 0..4 {
            assert_eq!(copy.insert(troop()), map.insert(troop()));
        }
        assert!(!copy.contains_key(keys[2]));
    }

    #[test]
    fn a_restored_map_keeps_slots_reused_many_times_at_their_versions() {
        // Slot 1 is reused twice before it is freed again, slot 3 once
        // and kept: the rebuilt map must reach their later versions.
        let (mut map, keys) = map_with_holes();
        let again = map.insert(troop());
        map.remove(again);
        let again = map.insert(troop());
        map.remove(again);
        map.remove(keys[3]);
        let order = free_slots(&map, &troop);
        let mut copy = reloaded(&map);

        restore(&mut copy, &order, &troop);

        assert_eq!(free_slots(&copy, &troop), order);
        for _ in 0..5 {
            assert_eq!(copy.insert(troop()), map.insert(troop()));
        }
    }

    #[test]
    fn a_world_restored_from_its_order_reuses_its_regiments_slots_as_before() {
        let (troops, _) = map_with_holes();
        let mut world = GameWorld {
            troops,
            ..GameWorld::default()
        };
        let order = SlotOrder::of(&world);
        assert_eq!(order.troops, free_slots(&world.troops, &troop));
        let mut copy = GameWorld {
            troops: reloaded(&world.troops),
            ..GameWorld::default()
        };

        order.restore(&mut copy);

        for _ in 0..3 {
            assert_eq!(copy.troops.insert(troop()), world.troops.insert(troop()));
        }
    }

    #[test]
    fn a_list_that_names_other_slots_leaves_the_map_alone() {
        let (map, _) = map_with_holes();
        let mut copy = reloaded(&map);
        let before = free_slots(&copy, &troop);

        restore(&mut copy, &[(4 << 32) | 9], &troop);

        assert_eq!(free_slots(&copy, &troop), before);
    }
}

//! Machines and beacons (`EntityObjectBase.cs`, `Assembler.cs`, `Beacon.cs`).

use std::collections::HashMap;

use super::object::impl_data_object;
use super::{FRange, IdSet, ItemId, ModuleId, ObjectBase, QualityId, RecipeId};

/// Burner, fluid burner and heat sources add fuel (and burnt remains) to their recipe node;
/// electric ones add to the power totals; void is electric with no consumption.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergySource {
    Burner,
    FluidBurner,
    Electric,
    Heat,
    Void,
}

/// C# `EntityType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntityKind {
    Miner,
    OffshorePump,
    Assembler,
    Beacon,
    Boiler,
    Generator,
    BurnerGenerator,
    Reactor,
    Rocket,
    Error,
}

impl EntityKind {
    pub fn type_name(self, plural: bool) -> &'static str {
        let (one, many) = match self {
            Self::Assembler => ("Assembler", "Assemblers"),
            Self::Beacon => ("Beacon", "Beacons"),
            Self::Boiler => ("Boiler", "Boilers"),
            Self::BurnerGenerator | Self::Generator => ("Generator", "Generators"),
            Self::Miner => ("Miner", "Miners"),
            Self::OffshorePump => ("Offshore Pump", "Offshore Pumps"),
            Self::Reactor => ("Reactor", "Reactors"),
            Self::Rocket => ("Rocket", "Rockets"),
            Self::Error => ("", ""),
        };
        if plural { many } else { one }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AssemblerData {
    pub recipes: IdSet<RecipeId>,
    pub base_speed_bonus: f64,
    pub base_productivity_bonus: f64,
    pub base_consumption_bonus: f64,
    pub base_pollution_bonus: f64,
    pub base_quality_bonus: f64,
    pub allow_beacons: bool,
    pub allow_modules: bool,
}

const BEACON_PROFILE_LEN: usize = 1000;

#[derive(Debug, Clone)]
pub struct BeaconData {
    pub distribution_effectivity: f64,
    pub distribution_effectivity_quality_boost: f64,
    /// `profile[n]` is the per-beacon multiplier when `n` beacons affect a machine.
    pub profile: Vec<f64>,
}

impl Default for BeaconData {
    fn default() -> Self {
        let mut profile = vec![0.5; BEACON_PROFILE_LEN];
        profile[0] = 0.0;
        Self {
            distribution_effectivity: 0.5,
            distribution_effectivity_quality_boost: 0.0,
            profile,
        }
    }
}

impl BeaconData {
    /// A machine reached by 1 beacon is boosted but by 2 gets nothing (Space Exploration beacons
    /// overload), so each machine can have at most one beacon.
    pub fn one_per_machine(&self) -> bool {
        self.profile.get(1).is_some_and(|&one| one > 0.0) && self.profile.get(2) == Some(&0.0)
    }

    /// Average effectivity of each beacon for a possibly fractional beacon count: a count of
    /// 1.6 behaves like 60% of the machines having 2 beacons and 40% having 1.
    pub fn effectivity(&self, quality_level: i32, beacon_count: f64) -> f64 {
        if beacon_count <= 0.0 {
            return 0.0;
        }
        let beacon_count = beacon_count.min(999.0);
        let base_count = beacon_count.trunc() as usize;
        let remainder = beacon_count - base_count as f64;

        let total = |count: usize| count as f64 * self.effectivity_base(quality_level, count);
        let lower = total(base_count);
        // At the 999 cap the upper term is past the profile (C# throws); its weight is 0.
        let upper = if remainder > 0.0 { total(base_count + 1) } else { 0.0 };
        ((1.0 - remainder) * lower + remainder * upper) / beacon_count
    }

    fn effectivity_base(&self, quality_level: i32, beacon_count: usize) -> f64 {
        let multiplier = self.profile.get(beacon_count).or(self.profile.last());
        multiplier.copied().unwrap_or(0.0)
            * (self.distribution_effectivity + f64::from(quality_level) * self.distribution_effectivity_quality_boost)
    }
}

/// Which C# class the entity was: `AssemblerPrototype` or `BeaconPrototype`.
#[derive(Debug, Clone)]
pub enum EntityData {
    Assembler(AssemblerData),
    Beacon(BeaconData),
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub base: ObjectBase,
    pub kind: EntityKind,
    pub data: EntityData,
    pub energy_source: EnergySource,
    pub is_missing: bool,
    /// Forces availability; otherwise it follows from the associated items, see
    /// `DataCache::is_entity_available`.
    pub available_override: bool,

    pub modules: IdSet<ModuleId>,
    pub fuels: IdSet<ItemId>,
    pub associated_items: Vec<ItemId>,
    pub pollution: Vec<(String, f64)>,

    pub is_temperature_fluid_burner: bool,
    pub fluid_fuel_temperature_range: FRange,

    pub speeds: HashMap<QualityId, f64>,
    pub energy_consumptions: HashMap<QualityId, f64>,
    pub energy_productions: HashMap<QualityId, f64>,
    pub energy_drain: f64,
    pub consumption_effectivity: f64,

    pub module_slots: i32,
    /// Reactors.
    pub neighbour_bonus: f64,
    /// Steam generators.
    pub operation_temperature: f64,
}

impl Entity {
    /// A crafting-like machine of any kind but beacon.
    pub fn new(
        name: impl Into<String>,
        friendly_name: impl Into<String>,
        kind: EntityKind,
        energy_source: EnergySource,
    ) -> Self {
        Self::with_data(
            ObjectBase::new(name, friendly_name, "-"),
            kind,
            EntityData::Assembler(AssemblerData::default()),
            energy_source,
        )
    }

    pub fn new_beacon(name: impl Into<String>, friendly_name: impl Into<String>, energy_source: EnergySource) -> Self {
        Self::with_data(
            ObjectBase::new(name, friendly_name, "-"),
            EntityKind::Beacon,
            EntityData::Beacon(BeaconData::default()),
            energy_source,
        )
    }

    fn with_data(base: ObjectBase, kind: EntityKind, data: EntityData, energy_source: EnergySource) -> Self {
        Self {
            base,
            kind,
            data,
            energy_source,
            is_missing: false,
            available_override: false,
            modules: IdSet::default(),
            fuels: IdSet::default(),
            associated_items: Vec::new(),
            pollution: Vec::new(),
            is_temperature_fluid_burner: false,
            fluid_fuel_temperature_range: FRange::new(f64::MIN, f64::MAX),
            speeds: HashMap::new(),
            energy_consumptions: HashMap::new(),
            energy_productions: HashMap::new(),
            energy_drain: 0.0,
            consumption_effectivity: 1.0,
            module_slots: 0,
            neighbour_bonus: 0.0,
            operation_temperature: f64::MAX,
        }
    }

    pub fn assembler(&self) -> Option<&AssemblerData> {
        match &self.data {
            EntityData::Assembler(data) => Some(data),
            EntityData::Beacon(_) => None,
        }
    }

    pub fn assembler_mut(&mut self) -> Option<&mut AssemblerData> {
        match &mut self.data {
            EntityData::Assembler(data) => Some(data),
            EntityData::Beacon(_) => None,
        }
    }

    pub fn beacon(&self) -> Option<&BeaconData> {
        match &self.data {
            EntityData::Beacon(data) => Some(data),
            EntityData::Assembler(_) => None,
        }
    }

    pub fn beacon_mut(&mut self) -> Option<&mut BeaconData> {
        match &mut self.data {
            EntityData::Beacon(data) => Some(data),
            EntityData::Assembler(_) => None,
        }
    }

    pub fn is_burner(&self) -> bool {
        matches!(
            self.energy_source,
            EnergySource::Burner | EnergySource::FluidBurner | EnergySource::Heat
        )
    }

    /// Crafting speed; 1 when unknown or not positive.
    pub fn speed(&self, quality: QualityId) -> f64 {
        match self.speeds.get(&quality) {
            Some(&speed) if speed > 0.0 => speed,
            _ => 1.0,
        }
    }

    pub fn energy_production(&self, quality: QualityId) -> f64 {
        self.energy_productions.get(&quality).copied().unwrap_or(0.0)
    }
}

impl_data_object!(Entity);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beacon_effectivity_uses_quality_and_profile() {
        let mut beacon = BeaconData {
            distribution_effectivity: 1.5,
            distribution_effectivity_quality_boost: 0.2,
            ..BeaconData::default()
        };
        beacon.profile[1] = 1.0;
        beacon.profile[2] = 0.7;
        assert_eq!(beacon.effectivity(0, 0.0), 0.0);
        assert_eq!(beacon.effectivity(0, -1.0), 0.0);
        assert_eq!(beacon.effectivity(0, 1.0), 1.5);
        // 1.0 * (1.5 + 2 * 0.2)
        assert!((beacon.effectivity(2, 1.0) - 1.9).abs() < 1e-12);
        // (0.4 * 1 * 1.0 * 1.5 + 0.6 * 2 * 0.7 * 1.5) / 1.6
        assert!((beacon.effectivity(0, 1.6) - 1.162_5).abs() < 1e-12);
    }

    #[test]
    fn one_per_machine_beacons_give_nothing_at_two() {
        // Space Exploration: "profile": [1, 0].
        let mut se = BeaconData::default();
        se.profile[1] = 1.0;
        se.profile[2..].fill(0.0);
        assert!(se.one_per_machine());
        // Vanilla stacking.
        let mut vanilla = BeaconData::default();
        vanilla.profile[1] = 1.0;
        vanilla.profile[2] = 0.7;
        assert!(!vanilla.one_per_machine());
        // No effect at all is not a beacon that gives one per machine.
        let none = BeaconData {
            profile: vec![0.0; 3],
            ..BeaconData::default()
        };
        assert!(!none.one_per_machine());
    }

    #[test]
    fn beacon_defaults_and_cap() {
        let beacon = BeaconData::default();
        assert_eq!(beacon.profile.len(), 1000);
        assert_eq!(beacon.effectivity(0, 8.0), 0.25);
        // Fewer than one beacon: half have one beacon, so each counts 0.25.
        assert_eq!(beacon.effectivity(0, 0.5), 0.25);
        assert_eq!(beacon.effectivity(0, 999.0), 0.25);
        assert_eq!(beacon.effectivity(0, 5000.0), 0.25);
    }

    #[test]
    fn speed_and_production_defaults() {
        let mut entity = Entity::new("a", "A", EntityKind::Assembler, EnergySource::Electric);
        let q = QualityId(0);
        assert_eq!(entity.speed(q), 1.0);
        entity.speeds.insert(q, 0.0);
        assert_eq!(entity.speed(q), 1.0);
        entity.speeds.insert(q, 1.25);
        assert_eq!(entity.speed(q), 1.25);
        assert_eq!(entity.energy_production(q), 0.0);
        assert!(!entity.is_burner());
        assert_eq!(entity.consumption_effectivity, 1.0);
        assert_eq!(entity.operation_temperature, f64::MAX);
    }

    #[test]
    fn type_names() {
        assert_eq!(EntityKind::BurnerGenerator.type_name(true), "Generators");
        assert_eq!(EntityKind::OffshorePump.type_name(false), "Offshore Pump");
        assert_eq!(EntityKind::Error.type_name(false), "");
    }
}

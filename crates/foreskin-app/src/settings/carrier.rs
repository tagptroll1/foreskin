//! Vanilla belts and inserters, and how many of them a rate needs (the badges on item tabs).

use foreskin_data::model::DataCache;
use foreskin_graph::graph::RateUnit;
use foreskin_map::inserter::HandSizes;
use serde::{Deserialize, Serialize};

use super::store::Settings;

/// Items per second one belt carries on both lanes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeltTier {
    #[default]
    Yellow,
    Red,
    Blue,
    Turbo,
}

impl BeltTier {
    pub const ALL: [BeltTier; 4] = [Self::Yellow, Self::Red, Self::Blue, Self::Turbo];

    pub fn name(self) -> &'static str {
        match self {
            Self::Yellow => "Yellow belt",
            Self::Red => "Red belt",
            Self::Blue => "Blue belt",
            Self::Turbo => "Turbo belt",
        }
    }

    /// The belt item's internal name.
    pub fn item_name(self) -> &'static str {
        match self {
            Self::Yellow => "transport-belt",
            Self::Red => "fast-transport-belt",
            Self::Blue => "express-transport-belt",
            Self::Turbo => "turbo-transport-belt",
        }
    }

    pub fn items_per_second(self) -> f64 {
        match self {
            Self::Yellow => 15.0,
            Self::Red => 30.0,
            Self::Blue => 45.0,
            Self::Turbo => 60.0,
        }
    }

    pub fn from_item_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tier| tier.item_name() == name)
    }

    /// The tiers whose belt the preset has, slowest first.
    pub fn available(data: &DataCache) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|tier| data.items().contains_key(tier.item_name()))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InserterKind {
    #[default]
    Inserter,
    LongHanded,
    Fast,
    Bulk,
    Burner,
    /// Appended last so that old settings files still load.
    Stack,
}

impl InserterKind {
    pub const ALL: [InserterKind; 6] = [
        Self::Inserter,
        Self::LongHanded,
        Self::Fast,
        Self::Bulk,
        Self::Burner,
        Self::Stack,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Inserter => "Inserter",
            Self::LongHanded => "Long-handed inserter",
            Self::Fast => "Fast inserter",
            Self::Bulk => "Bulk inserter",
            Self::Burner => "Burner inserter",
            Self::Stack => "Stack inserter",
        }
    }

    pub fn item_name(self) -> &'static str {
        match self {
            Self::Inserter => "inserter",
            Self::LongHanded => "long-handed-inserter",
            Self::Fast => "fast-inserter",
            Self::Bulk => "bulk-inserter",
            Self::Burner => "burner-inserter",
            Self::Stack => "stack-inserter",
        }
    }

    /// Turns per tick, as the prototypes have it.
    pub fn rotation_speed(self) -> f64 {
        match self {
            Self::Inserter => 0.014,
            Self::LongHanded => 0.02,
            Self::Fast | Self::Bulk | Self::Stack => 0.04,
            Self::Burner => 0.013,
        }
    }

    pub fn from_item_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.item_name() == name)
    }

    /// The kinds whose inserter the preset has, in `ALL` order.
    pub fn available(data: &DataCache) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|kind| data.items().contains_key(kind.item_name()))
            .collect()
    }

    pub fn items_per_second(self, settings: &Settings) -> f64 {
        self.rate(hands(settings))
    }

    /// Bulk and stack inserters use the bulk hand size.
    pub fn rate(self, hands: HandSizes) -> f64 {
        let hand = if matches!(self, Self::Bulk | Self::Stack) {
            hands.bulk
        } else {
            hands.normal
        };
        foreskin_map::inserter::items_per_second(self.rotation_speed(), hand)
    }
}

pub type Hands = HandSizes;

/// The hand sizes of the settings.
pub fn hands(settings: &Settings) -> Hands {
    HandSizes {
        normal: settings.inserter_hand_size,
        bulk: settings.bulk_inserter_hand_size,
    }
}

/// How many carriers of `capacity` items per second a rate in `unit` needs; `None` for no rate.
pub fn carrier_count(rate: f64, unit: RateUnit, capacity: f64) -> Option<u32> {
    let per_second = rate / unit.multiplier();
    if !(per_second.is_finite() && per_second > 0.0 && capacity.is_finite() && capacity > 0.0) {
        return None;
    }
    // Rounding noise of the division must not add a carrier.
    let count = (per_second / capacity - 1e-9).ceil().max(1.0);
    Some(count.min(f64::from(u32::MAX)) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_round_up_with_a_minimum_of_one() {
        let yellow = BeltTier::Yellow.items_per_second();
        assert_eq!(carrier_count(15.0, RateUnit::Per1Sec, yellow), Some(1));
        assert_eq!(carrier_count(20.0, RateUnit::Per1Sec, yellow), Some(2));
        assert_eq!(carrier_count(30.0, RateUnit::Per1Sec, yellow), Some(2));
        assert_eq!(carrier_count(0.01, RateUnit::Per1Sec, yellow), Some(1));
        assert_eq!(
            carrier_count(100.0, RateUnit::Per1Sec, BeltTier::Turbo.items_per_second()),
            Some(2)
        );
    }

    #[test]
    fn no_rate_has_no_count() {
        assert_eq!(carrier_count(0.0, RateUnit::Per1Sec, 15.0), None);
        assert_eq!(carrier_count(-1.0, RateUnit::Per1Sec, 15.0), None);
        assert_eq!(carrier_count(f64::NAN, RateUnit::Per1Sec, 15.0), None);
        assert_eq!(carrier_count(5.0, RateUnit::Per1Sec, 0.0), None);
    }

    #[test]
    fn every_rate_unit_is_converted() {
        // 20 items per second in each unit.
        for unit in RateUnit::ALL {
            assert_eq!(carrier_count(20.0 * unit.multiplier(), unit, 15.0), Some(2), "{unit:?}");
            assert_eq!(carrier_count(15.0 * unit.multiplier(), unit, 15.0), Some(1), "{unit:?}");
        }
    }

    #[test]
    fn inserter_speeds_follow_the_hand_sizes() {
        let mut settings = Settings::default();
        assert!((InserterKind::Fast.items_per_second(&settings) - 2.5).abs() < 1e-9);
        assert!((InserterKind::Inserter.items_per_second(&settings) - 60.0 / 70.0).abs() < 1e-9);
        settings.bulk_inserter_hand_size = 4;
        settings.inserter_hand_size = 2;
        assert!((InserterKind::Bulk.items_per_second(&settings) - 10.0).abs() < 1e-9);
        assert!((InserterKind::Fast.items_per_second(&settings) - 5.0).abs() < 1e-9);
        assert_eq!(
            carrier_count(10.0, RateUnit::Per1Sec, InserterKind::Bulk.items_per_second(&settings)),
            Some(1)
        );
    }

    fn preset(name: &str) -> DataCache {
        use foreskin_data::load::{LoadOptions, Preset, load_preset};
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        load_preset(&Preset::new(name, dir), options, |_, _| {}).unwrap()
    }

    #[test]
    fn carriers_are_offered_by_what_the_preset_has() {
        let vanilla = preset("Factorio 2.0 Vanilla");
        let belts = BeltTier::available(&vanilla);
        assert_eq!(belts, [BeltTier::Yellow, BeltTier::Red, BeltTier::Blue]);
        let inserters = InserterKind::available(&vanilla);
        assert!(!inserters.contains(&InserterKind::Stack));
        assert_eq!(inserters.len(), 5);

        let space = preset("Factorio 2.0 Space Age");
        assert_eq!(BeltTier::available(&space), BeltTier::ALL);
        assert_eq!(InserterKind::available(&space), InserterKind::ALL);
    }

    #[test]
    fn names_map_back_to_carriers() {
        assert_eq!(BeltTier::from_item_name("fast-transport-belt"), Some(BeltTier::Red));
        assert_eq!(
            InserterKind::from_item_name("stack-inserter"),
            Some(InserterKind::Stack)
        );
        assert_eq!(InserterKind::from_item_name("nope"), None);
    }

    #[test]
    fn the_stack_inserter_is_as_fast_as_bulk_with_the_bulk_hand() {
        assert_eq!(InserterKind::Stack.rotation_speed(), 0.04);
        let settings = Settings {
            bulk_inserter_hand_size: 6,
            inserter_hand_size: 2,
            ..Settings::default()
        };
        let stack = InserterKind::Stack.items_per_second(&settings);
        assert!((stack - InserterKind::Bulk.items_per_second(&settings)).abs() < 1e-9);
        assert!((stack - 15.0).abs() < 1e-9);
    }

    #[test]
    fn belt_tiers_are_in_order() {
        let rates = BeltTier::ALL.map(BeltTier::items_per_second);
        assert_eq!(rates, [15.0, 30.0, 45.0, 60.0]);
    }
}

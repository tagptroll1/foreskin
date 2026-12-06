//! Rate units and value limits.

/// 10 million items per second.
pub const MAX_SET_FLOW: f64 = 1e7;
/// The most factories that can be set by hand; automatic values can go higher.
pub const MAX_FACTORIES: f64 = 1e6;
/// Planting tiles.
pub const MAX_TILES: f64 = 1e7;
/// Inventory slots of spoiling items.
pub const MAX_INVENTORY_SLOTS: f64 = 1e6;

/// The time span flow rates are shown for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RateUnit {
    #[default]
    Per1Sec,
    Per1Min,
    Per5Min,
    Per10Min,
    Per30Min,
    Per1Hour,
}

impl RateUnit {
    /// In the order of the C# enum, whose values are saved.
    pub const ALL: [RateUnit; 6] = [
        Self::Per1Sec,
        Self::Per1Min,
        Self::Per5Min,
        Self::Per10Min,
        Self::Per30Min,
        Self::Per1Hour,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Per1Sec => "1 sec",
            Self::Per1Min => "1 min",
            Self::Per5Min => "5 min",
            Self::Per10Min => "10 min",
            Self::Per30Min => "30 min",
            Self::Per1Hour => "1 hour",
        }
    }

    /// Seconds in the span: per-second rates are multiplied by it for display.
    pub fn multiplier(self) -> f64 {
        match self {
            Self::Per1Sec => 1.0,
            Self::Per1Min => 60.0,
            Self::Per5Min => 300.0,
            Self::Per10Min => 600.0,
            Self::Per30Min => 1800.0,
            Self::Per1Hour => 3600.0,
        }
    }
}

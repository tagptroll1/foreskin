//! Arm cycles, hand sizes and items per second.

use crate::snapshot::InserterPrototype;

/// The largest hand size a setting or an override may have.
pub const MAX_HAND_SIZE: u32 = 255;

/// The hand sizes the user set for the two kinds of inserter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandSizes {
    pub normal: u32,
    pub bulk: u32,
}

impl Default for HandSizes {
    fn default() -> Self {
        Self { normal: 1, bulk: 1 }
    }
}

/// Ticks of one chest to chest cycle: the arm swings out and back, each way taking
/// `floor(0.5 / rotation speed)` ticks. Matches the measured cycles of the wiki (burner 76,
/// inserter 70, fast 24); a long-handed inserter measures 48 where this says 50.
pub fn cycle_ticks(rotation_speed: f64) -> Option<u32> {
    if !(rotation_speed.is_finite() && rotation_speed > 0.0) {
        return None;
    }
    let half = (0.5 / rotation_speed).floor();
    // A speed of 0.5 turns per tick or more is as fast as a tick goes.
    Some(2 * (half as u32).max(1))
}

/// The items one swing carries: the override if there is one (0 is none, as in a save), else the
/// setting of the inserter's kind.
pub fn hand_size(prototype: &InserterPrototype, sizes: HandSizes, hand_override: Option<u32>) -> u32 {
    let setting = if prototype.bulk { sizes.bulk } else { sizes.normal };
    let chosen = hand_override.filter(|&size| size > 0).unwrap_or(setting);
    chosen.clamp(1, MAX_HAND_SIZE)
}

/// Items per second at the given rotation speed and hand size.
pub fn items_per_second(rotation_speed: f64, hand_size: u32) -> f64 {
    cycle_ticks(rotation_speed).map_or(0.0, |ticks| 60.0 / f64::from(ticks) * f64::from(hand_size))
}

/// A rate as shown for inserters: at most two decimals, no trailing zeros.
pub fn rate_text(rate: f64) -> String {
    let text = format!("{:.2}", (rate * 100.0).round() / 100.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The tooltip line of an inserter's maximum.
pub fn max_line(rate: f64) -> String {
    format!("Max ≈{}/s", rate_text(rate))
}

/// What an inserter of this prototype moves at most, per second.
pub fn max_rate(prototype: &InserterPrototype, sizes: HandSizes, hand_override: Option<u32>) -> f64 {
    items_per_second(prototype.rotation_speed, hand_size(prototype, sizes, hand_override))
}

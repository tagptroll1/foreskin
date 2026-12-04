//! The part every data object shares (`DataObjectBase.cs`).

use std::cmp::Ordering;

/// Opaque color (`System.Drawing.Color` without alpha).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb::new(0, 0, 0);
    pub const GRAY: Rgb = Rgb::new(128, 128, 128);
    pub const DARK_RED: Rgb = Rgb::new(139, 0, 0);
    /// `Color.DarkGray` (lighter than `Color.Gray`).
    pub const DARK_GRAY: Rgb = Rgb::new(169, 169, 169);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// File names in the bundled `graphics/` asset folder used by Foreman's own objects.
pub mod graphics {
    pub const EXTRA_GROUP: &str = "ExtraGroupIcon.png";
    pub const HEAT: &str = "HeatIcon.png";
    pub const BURNER_GENERATOR: &str = "BurnerGeneratorIcon.png";
    pub const PLAYER_ASSEMBLER: &str = "PlayerAssembler.png";
    pub const ROCKET_ASSEMBLER: &str = "RocketAssembler.png";
    pub const ELECTRICITY: &str = "ElectricityIcon.png";
    pub const NO_BEACON: &str = "NoBeacon.png";
}

/// Where an object's picture comes from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum Icon {
    #[default]
    Unknown,
    /// Icon name in the preset's FOIC cache.
    Cached(String),
    /// File in the bundled `graphics/` folder, see [`graphics`].
    Graphic(&'static str),
    /// Two icons drawn over each other at the size of `first` (`IconCache.CombineIcons`).
    /// With `diagonal_slice`, `first` shows above the bottom-left to top-right diagonal and
    /// `second` below it; without, `second` is drawn on top of the whole of `first`.
    Combined {
        first: Box<Icon>,
        second: Box<Icon>,
        diagonal_slice: bool,
    },
}

#[derive(Debug, Clone)]
pub struct ObjectBase {
    name: String,
    friendly_name: String,
    lower_friendly_name: String,
    /// Sections of the Factorio order string, as UTF-16 (C# compares `char`s).
    order: Vec<Vec<u16>>,
    pub enabled: bool,
    pub icon: Icon,
    pub average_color: Rgb,
}

impl ObjectBase {
    pub fn new(name: impl Into<String>, friendly_name: impl Into<String>, order: &str) -> Self {
        let friendly_name = friendly_name.into();
        Self {
            name: name.into(),
            // ToLowerInvariant maps one char to one char.
            lower_friendly_name: friendly_name
                .chars()
                .map(|c| c.to_lowercase().next().unwrap_or(c))
                .collect(),
            friendly_name,
            order: order
                .split(['[', ']'])
                .filter(|s| !s.is_empty())
                .map(|s| s.encode_utf16().collect())
                .collect(),
            enabled: true,
            icon: Icon::Unknown,
            average_color: Rgb::BLACK,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Localized name.
    pub fn friendly_name(&self) -> &str {
        &self.friendly_name
    }

    pub fn lower_friendly_name(&self) -> &str {
        &self.lower_friendly_name
    }

    pub fn set_icon_and_color(&mut self, icon: Icon, color: Rgb) {
        self.icon = icon;
        self.average_color = color;
    }

    /// Factorio-like ordering: bracketed sections are compared char by char; within a section
    /// the longer string goes first, and the object with fewer sections goes first.
    pub fn compare_order(&self, other: &ObjectBase) -> Ordering {
        for (a, b) in self.order.iter().zip(&other.order) {
            for (x, y) in a.iter().zip(b) {
                if x != y {
                    return x.cmp(y);
                }
            }
            if a.len() != b.len() {
                return b.len().cmp(&a.len());
            }
        }
        self.order.len().cmp(&other.order.len()).then_with(|| {
            self.lower_friendly_name
                .encode_utf16()
                .cmp(other.lower_friendly_name.encode_utf16())
        })
    }
}

/// Shared accessors of all data objects.
pub trait DataObject {
    fn base(&self) -> &ObjectBase;
    fn base_mut(&mut self) -> &mut ObjectBase;

    fn name(&self) -> &str {
        self.base().name()
    }

    fn friendly_name(&self) -> &str {
        self.base().friendly_name()
    }

    fn enabled(&self) -> bool {
        self.base().enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.base_mut().enabled = enabled;
    }
}

macro_rules! impl_data_object {
    ($type:ty) => {
        impl $crate::model::DataObject for $type {
            fn base(&self) -> &$crate::model::ObjectBase {
                &self.base
            }

            fn base_mut(&mut self) -> &mut $crate::model::ObjectBase {
                &mut self.base
            }
        }
    };
}
pub(crate) use impl_data_object;

#[cfg(test)]
mod tests {
    use super::*;

    fn cmp(a: (&str, &str), b: (&str, &str)) -> Ordering {
        ObjectBase::new("a", a.1, a.0).compare_order(&ObjectBase::new("b", b.1, b.0))
    }

    #[test]
    fn order_compares_chars_then_longer_section_first() {
        assert_eq!(cmp(("a", "x"), ("b", "x")), Ordering::Less);
        assert_eq!(cmp(("ab", "x"), ("a", "x")), Ordering::Less);
    }

    #[test]
    fn order_compares_section_count_then_friendly_name() {
        assert_eq!(cmp(("a[b]", "x"), ("a[b]-1", "x")), Ordering::Less);
        assert_eq!(cmp(("a[b]", "Zed"), ("a[b]", "abc")), Ordering::Greater);
        assert_eq!(cmp(("a", "Same"), ("a", "same")), Ordering::Equal);
    }
}

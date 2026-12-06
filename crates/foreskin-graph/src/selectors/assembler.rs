//! Which assembler a new recipe node starts with (`AssemblerSelector.cs`).

use foreskin_data::model::{DataCache, DataObject, EntityId, RecipeId};

use super::compare_f64;

/// The values are the saved setting `DefaultAssemblerOption`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AssemblerStyle {
    Worst,
    #[default]
    WorstNonBurner,
    WorstBurner,
    Best,
    BestNonBurner,
    BestBurner,
    MostModules,
}

impl AssemblerStyle {
    pub const ALL: [AssemblerStyle; 7] = [
        Self::Worst,
        Self::WorstNonBurner,
        Self::WorstBurner,
        Self::Best,
        Self::BestNonBurner,
        Self::BestBurner,
        Self::MostModules,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Worst => "Worst",
            Self::WorstNonBurner => "Worst Non-Burner",
            Self::WorstBurner => "Worst Burner",
            Self::Best => "Best",
            Self::BestNonBurner => "Best Non-Burner",
            Self::BestBurner => "Best Burner",
            Self::MostModules => "Most Modules",
        }
    }

    /// The style a settings value stands for; `None` if it is no style.
    pub fn from_option(option: i32) -> Option<Self> {
        usize::try_from(option).ok().and_then(|i| Self::ALL.get(i).copied())
    }

    /// The settings value of the style.
    pub fn option(self) -> i32 {
        Self::ALL.iter().position(|&s| s == self).map_or(0, |i| i as i32)
    }
}

/// The recipe's assemblers, best choice first: enabled before disabled, then those of the
/// style's energy kind, then available ones, then by speed (ties by module slots), highest
/// first for the "best" styles and lowest first for the "worst" ones. Equal ones keep the
/// recipe's order.
pub fn ordered_assemblers(data: &DataCache, recipe: RecipeId, style: AssemblerStyle) -> Vec<EntityId> {
    let default_quality = data.default_quality();
    let mut list: Vec<EntityId> = data[recipe].assemblers.iter().collect();
    let enabled = |a: EntityId| data[a].enabled();
    let available = |a: EntityId| data.is_entity_available(a);

    if style == AssemblerStyle::MostModules {
        let key = |a: EntityId| f64::from(data[a].module_slots) * 1_000_000.0 + data[a].speed(default_quality);
        list.sort_by(|&a, &b| {
            enabled(b)
                .cmp(&enabled(a))
                .then(available(b).cmp(&available(a)))
                .then_with(|| compare_f64(key(b), key(a)))
        });
        return list;
    }

    let (direction, include_non_burners, include_burners) = match style {
        AssemblerStyle::Worst => (-1.0, true, true),
        AssemblerStyle::WorstBurner => (-1.0, false, true),
        AssemblerStyle::WorstNonBurner => (-1.0, true, false),
        AssemblerStyle::Best => (1.0, true, true),
        AssemblerStyle::BestBurner => (1.0, false, true),
        AssemblerStyle::BestNonBurner | AssemblerStyle::MostModules => (1.0, true, false),
    };
    let included = |a: EntityId| {
        let burner = data[a].is_burner();
        (burner && include_burners) || (!burner && include_non_burners)
    };
    let key =
        |a: EntityId| direction * (data[a].speed(default_quality) * 1_000_000.0 + f64::from(data[a].module_slots));
    list.sort_by(|&a, &b| {
        enabled(b)
            .cmp(&enabled(a))
            .then(included(b).cmp(&included(a)))
            .then(available(b).cmp(&available(a)))
            .then_with(|| compare_f64(key(b), key(a)))
    });
    list
}

/// The first of [`ordered_assemblers`]; `None` for a recipe without assemblers (C# throws).
pub fn select_assembler(data: &DataCache, recipe: RecipeId, style: AssemblerStyle) -> Option<EntityId> {
    ordered_assemblers(data, recipe, style).first().copied()
}

#[cfg(test)]
mod tests {
    use foreskin_data::model::{EnergySource, Entity, EntityKind};

    use super::*;
    use crate::test_util::TestContext;

    struct Fixture {
        ctx: TestContext,
        recipe: RecipeId,
        slow: EntityId,
        fast: EntityId,
        slow_burner: EntityId,
        fast_burner: EntityId,
        modular: EntityId,
    }

    /// Five assemblers of one recipe, all available and enabled:
    /// `slow` 0.5 speed / 2 slots, `fast` 1.25 / 4, `slow-burner` 0.75 / 0, `fast-burner` 2 / 0,
    /// `modular` 1 / 8.
    fn fixture() -> Fixture {
        let mut ctx = TestContext::new();
        let recipe = ctx.recipe("r");
        let quality = ctx.quality;
        let mut make = |name: &str, source, speed: f64, slots: i32| {
            let mut entity = Entity::new(name, name, EntityKind::Assembler, source);
            entity.speeds.insert(quality, speed);
            entity.module_slots = slots;
            entity.available_override = true;
            let id = ctx.data.insert_entity(entity);
            ctx.data.link_recipe_assembler(recipe, id);
            id
        };
        let slow = make("slow", EnergySource::Electric, 0.5, 2);
        let fast = make("fast", EnergySource::Electric, 1.25, 4);
        let slow_burner = make("slow-burner", EnergySource::Burner, 0.75, 0);
        let fast_burner = make("fast-burner", EnergySource::Burner, 2.0, 0);
        let modular = make("modular", EnergySource::Electric, 1.0, 8);
        // The test assembler of `ctx.recipe` is listed first; it has speed 1 and 0 slots.
        Fixture {
            ctx,
            recipe,
            slow,
            fast,
            slow_burner,
            fast_burner,
            modular,
        }
    }

    fn names(f: &Fixture, style: AssemblerStyle) -> Vec<String> {
        ordered_assemblers(&f.ctx.data, f.recipe, style)
            .into_iter()
            .map(|a| f.ctx.data[a].name().to_string())
            .collect()
    }

    #[test]
    fn style_names_and_settings_values() {
        assert_eq!(AssemblerStyle::default(), AssemblerStyle::WorstNonBurner);
        assert_eq!(AssemblerStyle::from_option(1), Some(AssemblerStyle::WorstNonBurner));
        assert_eq!(AssemblerStyle::from_option(7), None);
        assert_eq!(AssemblerStyle::from_option(-1), None);
        assert_eq!(AssemblerStyle::MostModules.option(), 6);
        assert_eq!(AssemblerStyle::BestBurner.name(), "Best Burner");
    }

    #[test]
    fn worst_non_burner_picks_the_slowest_electric_one() {
        let mut f = fixture();
        let test_assembler = f.ctx.assembler("§§test:assembler");
        // Electric ones first by speed * 1e6 + slots ascending; the test assembler is
        // unavailable, so it ends that group; burners follow.
        assert_eq!(
            ordered_assemblers(&f.ctx.data, f.recipe, AssemblerStyle::WorstNonBurner),
            [f.slow, f.modular, f.fast, test_assembler, f.slow_burner, f.fast_burner]
        );
        assert_eq!(
            select_assembler(&f.ctx.data, f.recipe, AssemblerStyle::WorstNonBurner),
            Some(f.slow)
        );
    }

    #[test]
    fn best_styles_by_energy_kind() {
        let f = fixture();
        assert_eq!(names(&f, AssemblerStyle::BestNonBurner)[0], "fast");
        assert_eq!(names(&f, AssemblerStyle::BestBurner)[0], "fast-burner");
        assert_eq!(names(&f, AssemblerStyle::Best)[0], "fast-burner");
        assert_eq!(names(&f, AssemblerStyle::WorstBurner)[0], "slow-burner");
        assert_eq!(names(&f, AssemblerStyle::Worst)[0], "slow");
        // Burners are not in the first group of a non-burner style.
        assert_eq!(
            &names(&f, AssemblerStyle::BestNonBurner)[4..],
            ["fast-burner", "slow-burner"]
        );
        // Worst: the unavailable test assembler (speed 1) is behind all available ones.
        assert_eq!(
            names(&f, AssemblerStyle::Worst),
            [
                "slow",
                "slow-burner",
                "modular",
                "fast",
                "fast-burner",
                "§§test:assembler"
            ]
        );
    }

    #[test]
    fn most_modules_ignores_energy_kind() {
        let f = fixture();
        assert_eq!(names(&f, AssemblerStyle::MostModules)[..2], ["modular", "fast"]);
    }

    #[test]
    fn disabled_and_unavailable_assemblers_come_last() {
        let mut f = fixture();
        f.ctx.data[f.slow].set_enabled(false);
        f.ctx.data[f.fast].available_override = false;
        let order = names(&f, AssemblerStyle::BestNonBurner);
        // Disabled last; then the energy kind; `fast` is unavailable, so `modular` is first and
        // `fast` follows it in the group of unavailable electric ones.
        assert_eq!(
            order,
            [
                "modular",
                "fast",
                "§§test:assembler",
                "fast-burner",
                "slow-burner",
                "slow"
            ]
        );
    }

    #[test]
    fn recipe_without_assemblers_has_none() {
        let mut ctx = TestContext::new();
        let recipe = ctx
            .data
            .insert_recipe(foreskin_data::model::Recipe::new("x", "x", ctx.subgroup, "z"));
        assert_eq!(select_assembler(&ctx.data, recipe, AssemblerStyle::Best), None);
    }
}

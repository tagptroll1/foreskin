//! Which modules a new recipe node starts with (`ModuleSelector.cs`).

use foreskin_data::model::{DataCache, DataObject, EntityId, ModuleId, RecipeId};

use super::compare_f64;

/// The values are the saved setting `DefaultModuleOption`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModuleStyle {
    #[default]
    None,
    Speed,
    Productivity,
    ProductivityOnly,
    Efficiency,
    EfficiencyOnly,
}

impl ModuleStyle {
    pub const ALL: [ModuleStyle; 6] = [
        Self::None,
        Self::Speed,
        Self::Productivity,
        Self::ProductivityOnly,
        Self::Efficiency,
        Self::EfficiencyOnly,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Speed => "Speed",
            Self::Productivity => "Productivity",
            Self::ProductivityOnly => "Productivity Only",
            Self::Efficiency => "Efficiency",
            Self::EfficiencyOnly => "Efficiency Only",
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

/// The modules for an assembler making a recipe, at the default quality: none for no slots or
/// the style `None`.
///
/// Speed, productivity and productivity-only styles fill every slot with the best module
/// (the last of equally good ones). The efficiency styles reproduce what C# actually returns:
/// the permutations it builds share one working array, so whichever permutation it picks
/// reads that array's final state, which holds the last efficiency module (consumption below
/// zero, ordered by `consumption * 1000 + speed` with ties in module order) in slot 0 and
/// nothing else. See the quirk list in `docs/porting.md`.
pub fn select_modules(data: &DataCache, assembler: EntityId, recipe: RecipeId, style: ModuleStyle) -> Vec<ModuleId> {
    let entity = &data[assembler];
    if entity.module_slots == 0 {
        return Vec::new();
    }
    let level = data[data.default_quality()].level;
    let module = |m: ModuleId| &data[m];
    let candidates = || {
        entity
            .modules
            .iter()
            .filter(|&m| data[recipe].assembler_modules.contains(m))
            .filter(|&m| module(m).enabled())
    };
    // `OrderBy(key).LastOrDefault()`: the highest key, the last of equal ones.
    let best_by = |filter: &dyn Fn(ModuleId) -> bool, key: &dyn Fn(ModuleId) -> f64| {
        candidates().filter(|&m| filter(m)).reduce(|best, m| {
            if compare_f64(key(m), key(best)).is_ge() {
                m
            } else {
                best
            }
        })
    };

    let best = match style {
        ModuleStyle::None => None,
        ModuleStyle::Speed => best_by(&|_| true, &|m| {
            module(m).speed_bonus(level) * 1000.0 - module(m).consumption_bonus(level)
        }),
        ModuleStyle::Productivity => best_by(&|_| true, &|m| {
            module(m).productivity_bonus(level) * 1000.0 + module(m).speed_bonus(level)
        }),
        ModuleStyle::ProductivityOnly => best_by(&|m| module(m).productivity_bonus(level) != 0.0, &|m| {
            module(m).productivity_bonus(level) * 1000.0 + module(m).speed_bonus(level)
        }),
        ModuleStyle::Efficiency => {
            let efficient = candidates().filter(|&m| module(m).consumption_bonus(level) < 0.0);
            return last_efficiency_module(efficient, |m| {
                module(m).consumption_bonus(level) * 1000.0 + module(m).speed_bonus(level)
            });
        }
        ModuleStyle::EfficiencyOnly => {
            let efficient = candidates().filter(|&m| module(m).consumption_bonus(level) < 0.0);
            return last_efficiency_module(efficient, |m| {
                module(m).consumption_bonus(level) * 1000.0 - module(m).speed_bonus(level)
            });
        }
    };
    let slots = usize::try_from(entity.module_slots).unwrap_or(0);
    best.map_or_else(Vec::new, |m| vec![m; slots])
}

/// The efficiency modules (consumption bonus below zero) ordered descending by `key`, ties in
/// module order; the last one is the result of the efficiency styles (see [`select_modules`]).
fn last_efficiency_module(modules: impl Iterator<Item = ModuleId>, key: impl Fn(ModuleId) -> f64) -> Vec<ModuleId> {
    // A stable sort in descending order puts the lowest key last, ties in module order.
    let mut efficient: Vec<(ModuleId, f64)> = modules.map(|m| (m, key(m))).collect();
    efficient.sort_by(|a, b| compare_f64(b.1, a.1));
    efficient.last().map(|&(m, _)| m).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use foreskin_data::model::{EnergySource, Entity, EntityKind, Module};

    use super::*;
    use crate::test_util::TestContext;

    struct Fixture {
        ctx: TestContext,
        recipe: RecipeId,
        assembler: EntityId,
        speed1: ModuleId,
        speed2: ModuleId,
        prod1: ModuleId,
        eff1: ModuleId,
        eff2: ModuleId,
    }

    /// An assembler with 4 slots and these modules (speed / productivity / consumption):
    /// `speed1` .2/0/.5, `speed2` .3/0/.6, `prod1` -.05/.04/.4, `eff1` 0/0/-.3, `eff2` 0/0/-.4.
    fn fixture() -> Fixture {
        let mut ctx = TestContext::new();
        let recipe = ctx.recipe("r");
        let mut entity = Entity::new("asm", "asm", EntityKind::Assembler, EnergySource::Electric);
        entity.module_slots = 4;
        let assembler = ctx.data.insert_entity(entity);
        let mut make = |name: &str, speed: f64, productivity: f64, consumption: f64, tier: i32| {
            let mut module = Module::new(name, name);
            module.speed = speed;
            module.productivity = productivity;
            module.consumption = consumption;
            module.tier = tier;
            let id = ctx.data.insert_module(module);
            ctx.data[assembler].modules.insert(id);
            ctx.data[recipe].assembler_modules.insert(id);
            id
        };
        let speed1 = make("speed1", 0.2, 0.0, 0.5, 1);
        let speed2 = make("speed2", 0.3, 0.0, 0.6, 2);
        let prod1 = make("prod1", -0.05, 0.04, 0.4, 1);
        let eff1 = make("eff1", 0.0, 0.0, -0.3, 1);
        let eff2 = make("eff2", 0.0, 0.0, -0.4, 2);
        Fixture {
            ctx,
            recipe,
            assembler,
            speed1,
            speed2,
            prod1,
            eff1,
            eff2,
        }
    }

    fn select(f: &Fixture, style: ModuleStyle) -> Vec<ModuleId> {
        select_modules(&f.ctx.data, f.assembler, f.recipe, style)
    }

    #[test]
    fn style_names_and_settings_values() {
        assert_eq!(ModuleStyle::default(), ModuleStyle::None);
        assert_eq!(ModuleStyle::from_option(3), Some(ModuleStyle::ProductivityOnly));
        assert_eq!(ModuleStyle::from_option(6), None);
        assert_eq!(ModuleStyle::EfficiencyOnly.option(), 5);
        assert_eq!(ModuleStyle::ProductivityOnly.name(), "Productivity Only");
    }

    #[test]
    fn none_and_no_slots_give_no_modules() {
        let mut f = fixture();
        assert!(select(&f, ModuleStyle::None).is_empty());
        f.ctx.data[f.assembler].module_slots = 0;
        assert!(select(&f, ModuleStyle::Speed).is_empty());
    }

    #[test]
    fn speed_picks_most_speed_minus_consumption() {
        let f = fixture();
        // speed1: 200 - 0.5, speed2: 300 - 0.6, prod1: -50 - 0.4
        assert_eq!(select(&f, ModuleStyle::Speed), [f.speed2; 4]);
    }

    #[test]
    fn productivity_styles() {
        let mut f = fixture();
        // prod1: 40 + -0.05; speed2: 0 + 0.3
        assert_eq!(select(&f, ModuleStyle::Productivity), [f.prod1; 4]);
        assert_eq!(select(&f, ModuleStyle::ProductivityOnly), [f.prod1; 4]);
        // Without productivity modules "only" has no pick, the plain style falls back to speed.
        f.ctx.data[f.prod1].set_enabled(false);
        assert_eq!(select(&f, ModuleStyle::Productivity), [f.speed2; 4]);
        assert!(select(&f, ModuleStyle::ProductivityOnly).is_empty());
    }

    #[test]
    fn disabled_modules_and_modules_the_recipe_rejects_are_skipped() {
        let mut f = fixture();
        f.ctx.data[f.speed2].set_enabled(false);
        assert_eq!(select(&f, ModuleStyle::Speed), [f.speed1; 4]);
        let recipe = f.recipe;
        f.ctx.data[recipe].assembler_modules.remove(f.speed1);
        // Speed 0 minus consumption: the efficiency modules rank above prod1's -50.
        assert_eq!(select(&f, ModuleStyle::Speed), [f.eff2; 4]);
    }

    #[test]
    fn quality_scales_the_ranking_level() {
        let mut f = fixture();
        let quality = f.ctx.quality;
        // At level 2 a speed bonus of 0.3 is 0.48 and the consumption penalty stays.
        f.ctx.data[quality].level = 2;
        assert_eq!(select(&f, ModuleStyle::Speed), [f.speed2; 4]);
    }

    #[test]
    fn efficiency_styles_return_the_last_efficiency_module_once() {
        let f = fixture();
        // Efficiency modules by `consumption * 1000 + speed` descending: eff1 (-300), eff2
        // (-400); C# ends with the last of them in slot 0 and no other slot.
        assert_eq!(select(&f, ModuleStyle::Efficiency), [f.eff2]);
        // Efficiency only orders by `consumption * 1000 - speed`: the same here.
        assert_eq!(select(&f, ModuleStyle::EfficiencyOnly), [f.eff2]);
    }

    #[test]
    fn efficiency_without_efficiency_modules_is_empty() {
        let mut f = fixture();
        f.ctx.data[f.eff1].set_enabled(false);
        f.ctx.data[f.eff2].set_enabled(false);
        assert!(select(&f, ModuleStyle::Efficiency).is_empty());
        assert!(select(&f, ModuleStyle::EfficiencyOnly).is_empty());
    }
}

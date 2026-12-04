//! Foreman's own objects (`DataCacheBootstrap.cs`).

use super::{Arenas, DataCache, push};
use crate::model::{
    DataObject, EnergySource, Entity, EntityId, EntityKind, Group, GroupId, Icon, Item, ItemId, Product, Quality,
    QualityId, Recipe, RecipeId, Rgb, Subgroup, SubgroupId, Technology, TechnologyId, graphics,
};

/// Ids of the objects Foreman creates itself; they exist in every cache, loaded or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelperIds {
    pub starting_tech: TechnologyId,
    pub extra_group: GroupId,
    pub extraction_items: SubgroupId,
    pub extraction_fluids: SubgroupId,
    /// Offshore pump fluids.
    pub extraction_fluids_offshore: SubgroupId,
    pub energy_boiling: SubgroupId,
    pub energy_heat: SubgroupId,
    pub rocket_launches: SubgroupId,
    pub error_quality: QualityId,
    pub heat_item: ItemId,
    pub heat_recipe: RecipeId,
    pub burner_recipe: RecipeId,
    pub player_assembler: EntityId,
    pub rocket_assembler: EntityId,
    pub missing_subgroup: SubgroupId,
    pub missing_assembler: EntityId,
}

fn graphic<T: DataObject>(mut object: T, file: &'static str, color: Rgb) -> T {
    object.base_mut().set_icon_and_color(Icon::Graphic(file), color);
    object
}

pub(super) fn generate_helper_objects(arenas: &mut Arenas) -> HelperIds {
    let starting_tech = TechnologyId(push(
        &mut arenas.technologies,
        Technology::new("§§t:starting_tech", "Starting Technology"),
    ));

    let extra_group = GroupId(push(
        &mut arenas.groups,
        graphic(
            Group::new(
                "§§g:extra_group",
                "Resource Extraction\nPower Generation\nRocket Launches",
                "~~~z1",
            ),
            graphics::EXTRA_GROUP,
            Rgb::GRAY,
        ),
    ));

    let mut extra_subgroup = |name: &str, order: &str| {
        let mut subgroup = Subgroup::new(name, order);
        subgroup.group = Some(extra_group);
        let id = SubgroupId(push(&mut arenas.subgroups, subgroup));
        arenas.groups[extra_group.index()].subgroups.push(id);
        id
    };
    let extraction_items = extra_subgroup("§§sg:extraction_items", "1");
    let extraction_fluids = extra_subgroup("§§sg:extraction_fluids", "2");
    let extraction_fluids_offshore = extra_subgroup("§§sg:extraction_fluids_2", "3");
    let energy_boiling = extra_subgroup("§§sg:energy_boiling", "4");
    let energy_heat = extra_subgroup("§§sg:energy_heat", "5");
    let rocket_launches = extra_subgroup("§§sg:rocket_launches", "6");

    let error_quality = QualityId(push(
        &mut arenas.qualities,
        Quality::new("§§error_quality", "ERROR", "-"),
    ));

    let heat_subgroup = SubgroupId(push(&mut arenas.subgroups, Subgroup::new("-", "-")));
    let mut heat = graphic(
        Item::new("§§i:heat", "Heat (1MJ)", heat_subgroup, "-"),
        graphics::HEAT,
        Rgb::DARK_RED,
    );
    heat.fuel_value = 1_000_000.0;
    let heat_item = ItemId(push(&mut arenas.items, heat));
    arenas.subgroups[heat_subgroup.index()].items.push(heat_item);

    let mut energy_recipe = |recipe: Recipe, icon: &'static str| {
        let mut recipe = graphic(recipe, icon, Rgb::DARK_RED);
        recipe.time = 1.0;
        let id = RecipeId(push(&mut arenas.recipes, recipe));
        arenas.subgroups[energy_heat.index()].recipes.push(id);
        id
    };
    let heat_recipe = energy_recipe(
        Recipe::new("§§r:h:heat-generation", "Heat Generation", energy_heat, "1"),
        graphics::HEAT,
    );
    let burner_recipe = energy_recipe(
        Recipe::new("§§r:h:burner-electicity", "Burner Generator", energy_heat, "2"),
        graphics::BURNER_GENERATOR,
    );
    arenas.recipes[heat_recipe.index()].products.push(Product {
        item: heat_item,
        amount: 1.0,
        productivity_amount: 0.0,
        temperature: f64::NAN,
    });
    arenas.items[heat_item.index()].production_recipes.insert(heat_recipe);

    let player_assembler = EntityId(push(
        &mut arenas.entities,
        graphic(
            Entity::new(
                "§§a:player-assembler",
                "Player",
                EntityKind::Assembler,
                EnergySource::Void,
            ),
            graphics::PLAYER_ASSEMBLER,
            Rgb::GRAY,
        ),
    ));
    let rocket_assembler = EntityId(push(
        &mut arenas.entities,
        graphic(
            Entity::new("§§a:rocket-assembler", "Rocket", EntityKind::Rocket, EnergySource::Void),
            graphics::ROCKET_ASSEMBLER,
            Rgb::GRAY,
        ),
    ));

    let missing_group = GroupId(push(&mut arenas.groups, Group::new("§§MISSING-G", "MISSING", "")));
    let mut missing = Subgroup::new("§§MISSING-SG", "");
    missing.group = Some(missing_group);
    let missing_subgroup = SubgroupId(push(&mut arenas.subgroups, missing));

    let mut missing = Entity::new(
        "§§a:MISSING-A",
        "missing assembler",
        EntityKind::Assembler,
        EnergySource::Void,
    );
    missing.is_missing = true;
    let missing_assembler = EntityId(push(&mut arenas.entities, missing));

    HelperIds {
        starting_tech,
        extra_group,
        extraction_items,
        extraction_fluids,
        extraction_fluids_offshore,
        energy_boiling,
        energy_heat,
        rocket_launches,
        error_quality,
        heat_item,
        heat_recipe,
        burner_recipe,
        player_assembler,
        rocket_assembler,
        missing_subgroup,
        missing_assembler,
    }
}

impl DataCache {
    /// The helpers listed by name in an empty cache (the end of C# `ClearLoadedData`). The
    /// energy and rocket subgroups are not listed there either.
    pub(super) fn register_helper_objects(&mut self) {
        let h = self.helpers;
        let name = |object: &dyn DataObject| object.name().to_string();

        let key = name(&self[h.extra_group]);
        self.store.groups.insert(key, h.extra_group);
        for id in [h.extraction_items, h.extraction_fluids, h.extraction_fluids_offshore] {
            let key = name(&self[id]);
            self.store.subgroups.insert(key, id);
        }
        let key = name(&self[h.heat_item]);
        self.store.items.insert(key, h.heat_item);
        for id in [h.heat_recipe, h.burner_recipe] {
            let key = name(&self[id]);
            self.store.recipes.insert(key, id);
        }
        let key = name(&self[h.starting_tech]);
        self.store.technologies.insert(key, h.starting_tech);
    }
}

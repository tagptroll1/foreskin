//! `set_recipe_node`: the recipe editor's choices, checked against what the editor offers
//! (`foreskin_app::editors::recipe::options`).

use foreskin_app::editors::recipe::{MAX_BEACONS, MAX_EXTRA_PRODUCTIVITY, options};
use foreskin_data::model::{DataCache, EntityId, ItemId, ModuleId};
use foreskin_graph::nodes::{NodeId, RecipeNode};
use foreskin_graph::quality::{AssemblerQualityPair, BeaconQualityPair};
use foreskin_graph::selectors::FuelSelector;
use foreskin_graph::session::{ModuleTarget, Session, SessionError};

use super::edit::node_payload;
use crate::args::Args;
use crate::lookup;
use crate::server::{Server, ToolResult};

type Applied = Vec<&'static str>;
/// Sets one of the beacon numbers of a recipe node.
type BeaconSetter = fn(&mut RecipeNode, f64);

fn values<T: Copy>(choices: &[options::Choice<T>]) -> Vec<T> {
    choices.iter().map(|choice| choice.value).collect()
}

fn failed(error: SessionError) -> String {
    error.to_string()
}

fn edit(
    session: &mut Session,
    id: NodeId,
    change: impl FnOnce(&DataCache, &mut RecipeNode, &mut FuelSelector),
) -> Result<(), String> {
    session.edit_recipe(id, change).map_err(failed)
}

pub(super) fn set_recipe_node(server: &mut Server, args: Args) -> ToolResult {
    let session = server.graph_mut()?.document.session_mut();
    let id = lookup::node(session, args.required_i64("id")?)?;
    lookup::recipe_node(session, id)?;
    let mut applied = Applied::new();
    // In the editor's order: what comes later depends on the assembler and beacon.
    let result = assembler(session, id, args, &mut applied)
        .and_then(|()| fuel(session, id, args, &mut applied))
        .and_then(|()| modules(session, id, args, &mut applied))
        .and_then(|()| beacon(session, id, args, &mut applied))
        .and_then(|()| beacon_values(session, id, args, &mut applied))
        .and_then(|()| extra_productivity(session, id, args, &mut applied));
    match result {
        Ok(()) => node_payload(server, id),
        Err(error) if applied.is_empty() => Err(error),
        Err(error) => Err(format!("{error} (already applied: {})", applied.join(", "))),
    }
}

fn assembler(session: &mut Session, id: NodeId, args: Args, applied: &mut Applied) -> Result<(), String> {
    if !args.has("assembler") && !args.has("assembler_quality") {
        return Ok(());
    }
    let (data, node) = (session.data(), lookup::recipe_node(session, id)?);
    let quality = match args.str("assembler_quality")? {
        Some(name) => lookup::quality(data, Some(name))?,
        None => node.selected_assembler().quality,
    };
    let assembler: EntityId = match args.str("assembler")? {
        Some(name) => {
            let allowed = values(&options::assemblers(data, node, quality));
            lookup::choose(data, "Assembler", name, &allowed, lookup::entity_name)?
        }
        None => node.assembler(),
    };
    let pair = AssemblerQualityPair::new(assembler, quality);
    edit(session, id, |data, node, fuels| {
        node.change_assembler(data, pair, fuels);
    })?;
    applied.push("assembler");
    Ok(())
}

fn fuel(session: &mut Session, id: NodeId, args: Args, applied: &mut Applied) -> Result<(), String> {
    let Some(name) = args.str("fuel")? else {
        return Ok(());
    };
    let (data, node) = (session.data(), lookup::recipe_node(session, id)?);
    let allowed = values(&options::fuels(data, node));
    let fuel: ItemId = lookup::choose(data, "Fuel", name, &allowed, lookup::item_name)?;
    edit(session, id, |data, node, fuels| {
        node.change_fuel(data, Some(fuel), fuels);
    })?;
    applied.push("fuel");
    Ok(())
}

fn modules(session: &mut Session, id: NodeId, args: Args, applied: &mut Applied) -> Result<(), String> {
    let Some(list) = args.array("modules")? else {
        return Ok(());
    };
    let (data, node) = (session.data(), lookup::recipe_node(session, id)?);
    let allowed: Vec<ModuleId> = values(&options::assembler_module_options(data, node));
    let slots = data[node.assembler()].module_slots;
    let modules = lookup::modules(data, "modules", list, &allowed, slots)?;
    session
        .set_modules(id, ModuleTarget::Assembler, &modules, false)
        .map_err(failed)?;
    applied.push("modules");
    Ok(())
}

fn beacon(session: &mut Session, id: NodeId, args: Args, applied: &mut Applied) -> Result<(), String> {
    if args.is_null("beacon") {
        edit(session, id, |_, node, _| node.clear_beacon())?;
        applied.push("beacon");
        return Ok(());
    }
    if !args.has("beacon") && !args.has("beacon_quality") {
        return Ok(());
    }
    let (data, node) = (session.data(), lookup::recipe_node(session, id)?);
    let current = node.beacon();
    let quality = match args.str("beacon_quality")? {
        Some(name) => lookup::quality(data, Some(name))?,
        None => current.map_or(data.default_quality(), |beacon| beacon.quality),
    };
    let beacon = match (args.str("beacon")?, current) {
        (Some(name), _) => {
            let allowed = values(&options::beacons(data, node, quality));
            lookup::choose(data, "Beacon", name, &allowed, lookup::entity_name)?
        }
        (None, Some(current)) => current.beacon,
        (None, None) => return Err("No beacon is set: give 'beacon'.".into()),
    };
    let pair = BeaconQualityPair::new(beacon, quality);
    if current != Some(pair) {
        edit(session, id, |data, node, _| node.choose_beacon(data, Some(pair)))?;
    }
    applied.push("beacon");
    Ok(())
}

fn beacon_values(session: &mut Session, id: NodeId, args: Args, applied: &mut Applied) -> Result<(), String> {
    let setters: [(&'static str, BeaconSetter); 3] = [
        ("beacon_count", RecipeNode::set_beacon_count),
        ("beacons_per_assembler", RecipeNode::set_beacons_per_assembler),
        ("beacons_constant", RecipeNode::set_beacons_const),
    ];
    for (key, set) in setters {
        let Some(value) = args.f64(key)? else {
            continue;
        };
        if lookup::recipe_node(session, id)?.beacon().is_none() {
            return Err(format!("'{key}' needs a beacon: set 'beacon' too"));
        }
        if !(0.0..=MAX_BEACONS).contains(&value) {
            return Err(format!("'{key}' must be between 0 and {MAX_BEACONS}"));
        }
        edit(session, id, |_, node, _| set(node, value))?;
        applied.push(key);
    }
    let Some(list) = args.array("beacon_modules")? else {
        return Ok(());
    };
    let (data, node) = (session.data(), lookup::recipe_node(session, id)?);
    if node.beacon().is_none() {
        return Err("'beacon_modules' needs a beacon: set 'beacon' too".into());
    }
    let allowed = values(&options::beacon_module_options(data, node));
    let slots = options::beacon_slots(data, node);
    let modules = lookup::modules(data, "beacon_modules", list, &allowed, slots)?;
    session
        .set_modules(id, ModuleTarget::Beacon, &modules, false)
        .map_err(failed)?;
    applied.push("beacon_modules");
    Ok(())
}

fn extra_productivity(session: &mut Session, id: NodeId, args: Args, applied: &mut Applied) -> Result<(), String> {
    let Some(percent) = args.f64("extra_productivity")? else {
        return Ok(());
    };
    let node = lookup::recipe_node(session, id)?;
    if !options::shows_extra_productivity(session.graph(), session.data(), node) {
        return Err("Extra productivity does not apply to this assembler".into());
    }
    let max = MAX_EXTRA_PRODUCTIVITY;
    if !(0.0..=max).contains(&percent) {
        return Err(format!("'extra_productivity' must be 0 to {max} percent"));
    }
    let bonus = percent / 100.0;
    edit(session, id, |_, node, _| node.set_extra_productivity_bonus(bonus))?;
    applied.push("extra_productivity");
    Ok(())
}

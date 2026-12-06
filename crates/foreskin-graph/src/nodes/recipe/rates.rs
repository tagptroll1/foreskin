//! A recipe node's inputs and outputs and how much of each it takes or makes per unit of its
//! solver variable (one craft's worth per second of `actual_rate`).

use foreskin_data::model::{DataCache, DataObject, EntityKind, ItemId};

use super::RecipeNode;
use crate::quality::ItemQualityPair;

/// Items with an amount, in order of insertion.
fn add(items: &mut Vec<ItemQualityPair>, amounts: &mut Vec<f64>, item: ItemQualityPair, amount: f64) {
    items.push(item);
    amounts.push(amount);
}

fn amount_of<'a>(items: &[ItemQualityPair], amounts: &'a mut [f64], item: ItemQualityPair) -> Option<&'a mut f64> {
    let index = items.iter().position(|&i| i == item)?;
    Some(&mut amounts[index])
}

impl RecipeNode {
    /// Rebuilds the inputs and outputs from the recipe, assembler, fuel, productivity and
    /// quality settings. Links that no longer match are for the graph to drop.
    ///
    /// Inputs are the ingredients, plus the fuel (added to the ingredient's amount if it is
    /// one). Outputs are the products, each spread over quality steps by the quality
    /// multiplier, plus what the fuel leaves (likewise). Fluids always have the default
    /// quality.
    pub(crate) fn update_inputs_and_outputs(&mut self, data: &DataCache, rate_multiplier: f64) {
        let recipe = &data[self.recipe.recipe];
        let default_quality = data.default_quality();
        let recipe_quality = self.recipe.quality;
        let fuel_rate = || self.input_rate_for_fuel(data, rate_multiplier);

        let (mut inputs, mut input_rates) = (Vec::new(), Vec::new());
        for ingredient in &recipe.ingredients {
            let quality = if data[ingredient.item].is_fluid() {
                default_quality
            } else {
                recipe_quality
            };
            add(
                &mut inputs,
                &mut input_rates,
                ItemQualityPair::new(ingredient.item, quality),
                ingredient.amount,
            );
        }
        let mut fuel_in_inputs = None;
        if let Some(fuel) = self.fuel {
            let fuel = ItemQualityPair::new(fuel, default_quality);
            let rate = fuel_rate();
            match amount_of(&inputs, &mut input_rates, fuel) {
                Some(amount) => {
                    *amount += rate;
                    fuel_in_inputs = Some(true);
                }
                None => {
                    add(&mut inputs, &mut input_rates, fuel, rate);
                    fuel_in_inputs = Some(false);
                }
            }
        }

        let (mut outputs, mut output_rates) = (Vec::new(), Vec::new());
        let is_reactor = data[self.assembler.assembler].kind == EntityKind::Reactor;
        let productivity = self.productivity_bonus(data);
        for product in &recipe.products {
            if is_reactor {
                let amount = product.amount + data[self.assembler.assembler].neighbour_bonus * self.neighbour_count;
                add(
                    &mut outputs,
                    &mut output_rates,
                    ItemQualityPair::new(product.item, default_quality),
                    amount,
                );
                continue;
            }

            let amount = product.amount + product.productivity_amount * productivity;
            if data[product.item].is_fluid() {
                add(
                    &mut outputs,
                    &mut output_rates,
                    ItemQualityPair::new(product.item, default_quality),
                    amount,
                );
                continue;
            }
            self.add_quality_steps(data, product.item, amount, &mut outputs, &mut output_rates);
        }

        let mut fuel_remains_in_outputs = None;
        if let Some(remains) = self.fuel_remains(data) {
            let remains = ItemQualityPair::new(remains, default_quality);
            let rate = fuel_rate();
            match amount_of(&outputs, &mut output_rates, remains) {
                Some(amount) => {
                    *amount += rate;
                    fuel_remains_in_outputs = Some(true);
                }
                None => {
                    add(&mut outputs, &mut output_rates, remains, rate);
                    fuel_remains_in_outputs = Some(false);
                }
            }
        }

        self.inputs = inputs;
        self.input_rates = input_rates;
        self.outputs = outputs;
        self.output_rates = output_rates;
        // Without fuel (or remains) the flags keep their last value, as in C#.
        if let Some(value) = fuel_in_inputs {
            self.is_fuel_part_of_recipe_inputs = value;
        }
        if let Some(value) = fuel_remains_in_outputs {
            self.is_fuel_remains_part_of_recipe_outputs = value;
        }
    }

    /// A product of a normal item at the recipe's quality, and each next quality it can turn
    /// into within `max_quality_steps`: every step takes `min(chance, 1) * amount` from the
    /// step before, and the chance shrinks by that quality's `next_probability`. A step is the
    /// end if its chance is 0 or its quality is disabled or unavailable; a step left with
    /// nothing is dropped.
    fn add_quality_steps(
        &self,
        data: &DataCache,
        item: ItemId,
        amount: f64,
        outputs: &mut Vec<ItemQualityPair>,
        output_rates: &mut Vec<f64>,
    ) {
        let mut current = ItemQualityPair::new(item, self.recipe.quality);
        add(outputs, output_rates, current, amount);
        let mut step = 1;
        let mut chance = self.quality_multiplier(data);
        while step < self.max_quality_steps {
            let step_quality = &data[current.quality];
            let Some(next) = step_quality.next else { break };
            step += 1;
            let last = current;
            chance *= step_quality.next_probability;
            current = ItemQualityPair::new(item, next);
            if chance == 0.0 {
                break;
            }
            if !data[next].enabled() || !data[next].available {
                break;
            }

            let moved = chance.min(1.0) * amount;
            add(outputs, output_rates, current, moved);
            if let Some(rate) = amount_of(outputs, output_rates, last) {
                *rate -= moved;
                if *rate <= 0.0 {
                    let index = outputs.iter().position(|&o| o == last).unwrap_or_default();
                    outputs.remove(index);
                    output_rates.remove(index);
                }
            }
        }
    }

    /// Amount taken per unit of the variable; `None` for an item the node does not take.
    pub fn input_rate_for(&self, item: ItemQualityPair) -> Option<f64> {
        let index = self.inputs.iter().position(|&i| i == item)?;
        Some(self.input_rates[index])
    }

    /// Amount made per unit of the variable; `None` for an item the node does not make.
    pub fn output_rate_for(&self, item: ItemQualityPair) -> Option<f64> {
        let index = self.outputs.iter().position(|&o| o == item)?;
        Some(self.output_rates[index])
    }

    /// Fuel items per second of one unit: crafting time (at the assembler's speed) times the
    /// assembler's fuel consumption (at the fuel's value or the incoming temperature) times
    /// the consumption multiplier.
    pub fn input_rate_for_fuel(&self, data: &DataCache, rate_multiplier: f64) -> f64 {
        let assembler = &data[self.assembler.assembler];
        let temperature = if assembler.is_temperature_fluid_burner {
            self.fuel_temperatures.min
        } else {
            f64::NAN
        };
        let consumption =
            data.base_fuel_consumption_rate(self.assembler.assembler, self.fuel, self.assembler.quality, temperature);
        self.factory_rate(data, rate_multiplier) * consumption * self.consumption_multiplier(data)
    }

    /// Seconds one assembler needs per craft's worth of the variable: the recipe time over
    /// the assembler's speed with modules.
    pub fn factory_rate(&self, data: &DataCache, rate_multiplier: f64) -> f64 {
        data[self.recipe.recipe].time
            / (data[self.assembler.assembler].speed(self.assembler.quality)
                * self.speed_multiplier(data, rate_multiplier))
    }

    /// The smallest amount made of any output per unit.
    pub fn min_output_ratio(&self) -> f64 {
        self.output_rates.iter().fold(f64::MAX, |min, &rate| min.min(rate))
    }

    /// Number of assemblers at the solved rate (per second).
    pub fn actual_set_value(&self, data: &DataCache, rate_multiplier: f64, actual_rate_per_sec: f64) -> f64 {
        actual_rate_per_sec * data[self.recipe.recipe].time / self.assembler_speed(data, rate_multiplier)
    }

    /// The rate (per second) that `assemblers` assemblers make.
    pub fn desired_rate_per_sec(&self, data: &DataCache, rate_multiplier: f64, assemblers: f64) -> f64 {
        assemblers
            * data[self.assembler.assembler].speed(self.assembler.quality)
            * self.speed_multiplier(data, rate_multiplier)
            / data[self.recipe.recipe].time
    }

    /// Crafting speed of the assembler at its quality, times the speed multiplier.
    pub fn assembler_speed(&self, data: &DataCache, rate_multiplier: f64) -> f64 {
        data[self.assembler.assembler].speed(self.assembler.quality) * self.speed_multiplier(data, rate_multiplier)
    }
}

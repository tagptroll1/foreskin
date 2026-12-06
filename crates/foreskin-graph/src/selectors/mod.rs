//! Default choices for new recipe nodes (`Models/{AssemblerSelector,ModuleSelector,
//! FuelSelector}.cs`): which assembler, modules and fuel to start with. The assembler and
//! module styles are the settings `DefaultAssemblerOption` and `DefaultModuleOption`.

mod assembler;
mod fuel;
mod module;

use std::cmp::Ordering;

pub use assembler::{AssemblerStyle, ordered_assemblers, select_assembler};
pub use fuel::FuelSelector;
pub use module::{ModuleStyle, select_modules};

/// .NET `double.CompareTo`: equal values (including 0 and -0) compare equal, NaN sorts first.
fn compare_f64(a: f64, b: f64) -> Ordering {
    match a.partial_cmp(&b) {
        Some(order) => order,
        None => a.is_nan().cmp(&b.is_nan()).reverse(),
    }
}

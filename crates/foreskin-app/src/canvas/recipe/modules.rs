//! The modules of an assembler or beacon: icons, then dots, then counts per kind as they get
//! too many; and their tooltip.

use eframe::egui::Color32;
use foreskin_data::model::{DataCache, DataObject, Module};
use foreskin_graph::quality::ModuleQualityPair;

use crate::canvas::Scene;
use crate::canvas::layout::rect;

const SPEED: Color32 = Color32::from_rgb(0, 0, 139);
const PRODUCTIVITY: Color32 = Color32::from_rgb(139, 0, 0);
const EFFICIENCY: Color32 = Color32::from_rgb(0, 100, 0);
const QUALITY: Color32 = Color32::from_rgb(255, 215, 0);
const UNKNOWN: Color32 = Color32::BLACK;

fn marker(module: &Module) -> Color32 {
    if module.productivity > 0.0 {
        PRODUCTIVITY
    } else if module.quality > 0.0 {
        QUALITY
    } else if module.consumption < 0.0 {
        EFFICIENCY
    } else if module.speed > 0.0 {
        SPEED
    } else {
        UNKNOWN
    }
}

/// `S:`, `E:`, `P:`, `Q:` and `U:` with their colors. Each module counts once.
pub fn counts(data: &DataCache, modules: &[ModuleQualityPair]) -> [(String, Color32); 5] {
    let count = |kind: fn(&Module) -> bool| modules.iter().filter(|m| kind(&data[m.module])).count();
    let productivity = count(|m| m.productivity > 0.0);
    let quality = count(|m| m.quality > 0.0 && m.productivity <= 0.0);
    let efficiency = count(|m| m.consumption < 0.0 && m.productivity <= 0.0 && m.quality <= 0.0);
    let speed = count(|m| {
        let other = m.productivity > 0.0 || m.quality > 0.0 || m.consumption < 0.0;
        m.speed > 0.0 && !other
    });
    let unknown = modules.len() - productivity - efficiency - speed - quality;
    [
        (format!("S:{speed}"), SPEED),
        (format!("E:{efficiency}"), EFFICIENCY),
        (format!("P:{productivity}"), PRODUCTIVITY),
        (format!("Q:{quality}"), QUALITY),
        (format!("U:{unknown}"), UNKNOWN),
    ]
}

/// The module icons at `places`, in order.
pub fn icons(scene: &mut Scene, modules: &[ModuleQualityPair], places: &[(i32, i32)], origin: (i32, i32), size: i32) {
    for (module, &(x, y)) in modules.iter().zip(places) {
        let (icon, badge) = module.icon_layers(scene.data);
        let area = rect(origin.0 + x, origin.1 + y, size, size);
        let texture = scene.icon(icon);
        scene.brush.image(texture, area);
        if let Some(badge) = badge {
            let texture = scene.icon(badge);
            let half = size / 2;
            scene
                .brush
                .image(texture, rect(area.x + half, area.y + half, half, half));
        }
    }
}

/// One circle per module; `place` gives the top left corner of the `index`th.
pub fn dots(scene: &Scene, modules: &[ModuleQualityPair], size: i32, place: impl Fn(i32) -> (i32, i32)) {
    for (index, module) in modules.iter().enumerate() {
        let (x, y) = place(index as i32);
        let color = marker(&scene.data[module.module]);
        scene.brush.ring(rect(x, y, size, size), size as f32, color);
    }
}

/// `title` and a line per module and quality, with how many there are.
pub fn list(data: &DataCache, title: &str, modules: &[ModuleQualityPair]) -> String {
    let mut counted: Vec<(ModuleQualityPair, usize)> = Vec::new();
    for &module in modules {
        match counted.iter_mut().find(|(m, _)| *m == module) {
            Some((_, count)) => *count += 1,
            None => counted.push((module, 1)),
        }
    }
    counted.sort_by_cached_key(|(m, _)| {
        let quality = &data[m.quality];
        (
            data[m.module].friendly_name().to_string(),
            quality.level,
            quality.friendly_name().to_string(),
        )
    });
    let mut text = title.to_string();
    for (module, count) in counted {
        text.push_str(&format!("\n   {count} :{}", module.friendly_name(data)));
    }
    text
}

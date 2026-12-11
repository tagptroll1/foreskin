//! The order surfaces are listed in.

use crate::snapshot::{MapSnapshot, SurfaceId, Zone};

/// A line of the surface list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceEntry {
    pub id: SurfaceId,
    /// How far it is indented below the zone it belongs to.
    pub depth: u8,
}

struct Zoned<'a> {
    id: SurfaceId,
    zone: &'a Zone,
}

fn rank(kind: &str) -> u8 {
    match kind {
        "planet" => 0,
        "orbit" => 1,
        "moon" => 2,
        _ => 3,
    }
}

/// Space Exploration zones first, each planet followed by its orbit and its moons (with theirs);
/// then every other surface by label. A moon or orbit whose parent is not charted stands where
/// the parent would.
pub fn surface_order(snapshot: &MapSnapshot) -> Vec<SurfaceEntry> {
    let mut zoned = Vec::new();
    let mut others = Vec::new();
    for (index, surface) in snapshot.surfaces.iter().enumerate() {
        let id = SurfaceId(index as u32);
        match &surface.zone {
            Some(zone) => zoned.push(Zoned { id, zone }),
            None => others.push((surface.label.to_lowercase(), id.0)),
        }
    }
    others.sort();
    zoned.sort_by_key(|z| (rank(&z.zone.kind), &z.zone.name));

    let charted = |name: &str| zoned.iter().any(|other| other.zone.name == name);
    let mut roots: Vec<&Zoned<'_>> = zoned
        .iter()
        .filter(|z| !z.zone.parent_name.as_deref().is_some_and(charted))
        .collect();
    roots.sort_by_key(|z| {
        let belongs = matches!(z.zone.kind.as_str(), "moon" | "orbit");
        let group = z.zone.parent_name.as_ref().filter(|_| belongs).unwrap_or(&z.zone.name);
        (group, rank(&z.zone.kind), &z.zone.name)
    });

    let mut entries = Vec::new();
    for root in roots {
        add(&zoned, root, 0, &mut entries);
    }
    // Zones that are their own ancestors would otherwise be lost.
    for left in &zoned {
        add(&zoned, left, 0, &mut entries);
    }
    for (_, index) in others {
        let id = SurfaceId(index);
        entries.push(SurfaceEntry { id, depth: 0 });
    }
    entries
}

/// Lists a zone and what belongs to it, unless it is listed already.
fn add(zoned: &[Zoned<'_>], zone: &Zoned<'_>, depth: u8, entries: &mut Vec<SurfaceEntry>) {
    if entries.iter().any(|entry| entry.id == zone.id) {
        return;
    }
    entries.push(SurfaceEntry { id: zone.id, depth });
    // `zoned` is sorted: orbits before moons, each by name.
    for child in zoned {
        if child.zone.parent_name.as_deref() == Some(zone.zone.name.as_str()) {
            add(zoned, child, depth.saturating_add(1), entries);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{surface_with_chunks, with_surfaces};
    use super::*;
    use crate::snapshot::Surface;

    fn zone(label: &str, kind: &str, parent: &str) -> Surface {
        let mut surface = surface_with_chunks(&[(0, 0)]);
        surface.label = label.into();
        surface.zone = Some(Zone {
            name: label.into(),
            kind: kind.into(),
            index: 0,
            parent_index: None,
            parent_name: Some(parent.into()),
        });
        surface
    }

    fn plain(label: &str) -> Surface {
        let mut surface = surface_with_chunks(&[(0, 0)]);
        surface.label = label.into();
        surface
    }

    #[test]
    fn planets_lead_their_orbits_and_moons() {
        let snapshot = with_surfaces(vec![
            plain("zeta ship"),
            zone("Luna Orbit", "orbit", "Luna"),
            zone("Nauvis", "planet", "Calidus"),
            zone("Luna", "moon", "Nauvis"),
            zone("Aqua", "moon", "Nauvis"),
            zone("Calidus Orbit", "orbit", "Calidus"),
            // Its planet, Vesta, is not charted.
            zone("Pebble", "moon", "Vesta"),
            zone("Nauvis Orbit", "orbit", "Nauvis"),
            plain("Alpha ship"),
        ]);
        let listed: Vec<(&str, u8)> = surface_order(&snapshot)
            .into_iter()
            .map(|entry| (snapshot.surfaces[entry.id.0 as usize].label.as_str(), entry.depth))
            .collect();
        assert_eq!(
            listed,
            [
                ("Calidus Orbit", 0),
                ("Nauvis", 0),
                ("Nauvis Orbit", 1),
                ("Aqua", 1),
                ("Luna", 1),
                ("Luna Orbit", 2),
                ("Pebble", 0),
                ("Alpha ship", 0),
                ("zeta ship", 0),
            ]
        );
    }
}

//! Lookups into a snapshot. Chunks are the spatial index.

use super::{
    Chunk, Entity, EntityId, EntityPrototype, MapSnapshot, PrototypeId, Surface, SurfaceId, TileId, TilePrototype,
};
use crate::geometry::{CHUNK_SIZE, ChunkPosition, TilePosition, TileRect};

/// Surfaces around the same Space Exploration parent zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceGroup<'a> {
    /// `None` for surfaces without a parent zone.
    pub parent: Option<&'a str>,
    pub surfaces: Vec<SurfaceId>,
}

impl Chunk {
    /// The tile at a row-major index below 1024.
    pub fn tile_at_index(&self, index: usize) -> Option<TileId> {
        let mut left = index;
        for run in &self.tiles {
            let count = usize::from(run.count);
            if left < count {
                return Some(run.tile);
            }
            left -= count;
        }
        None
    }

    /// All 1024 tiles, row-major.
    pub fn decode_tiles(&self) -> Vec<TileId> {
        self.tiles
            .iter()
            .flat_map(|run| std::iter::repeat_n(run.tile, usize::from(run.count)))
            .collect()
    }
}

impl Surface {
    /// The charted chunk at a position.
    pub fn chunk(&self, position: ChunkPosition) -> Option<&Chunk> {
        let found = self
            .chunks
            .binary_search_by_key(&position.key(), |chunk| chunk.position.key());
        found.ok().map(|at| &self.chunks[at])
    }

    pub fn entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.get(id.0 as usize)
    }

    /// `None` where nothing is charted.
    pub fn tile_id(&self, position: TilePosition) -> Option<TileId> {
        self.chunk(position.chunk())?.tile_at_index(position.index_in_chunk())
    }

    /// Charted chunks from `min` to `max`, both included.
    pub fn chunks_between(&self, min: ChunkPosition, max: ChunkPosition) -> impl Iterator<Item = &Chunk> {
        let start = self
            .chunks
            .partition_point(|chunk| chunk.position.key() < (min.y, min.x));
        self.chunks[start..]
            .iter()
            .take_while(move |chunk| chunk.position.y <= max.y)
            .filter(move |chunk| chunk.position.x >= min.x && chunk.position.x <= max.x)
    }
}

impl MapSnapshot {
    /// The version of the `base` mod.
    pub fn game_version(&self) -> Option<&str> {
        self.mods.get("base").map(String::as_str)
    }

    pub fn surface(&self, id: SurfaceId) -> Option<&Surface> {
        self.surfaces.get(id.0 as usize)
    }

    /// Surfaces grouped by parent zone, in order of first appearance.
    pub fn surface_groups(&self) -> Vec<SurfaceGroup<'_>> {
        let mut groups: Vec<SurfaceGroup<'_>> = Vec::new();
        for (index, surface) in self.surfaces.iter().enumerate() {
            let parent = surface.zone.as_ref().and_then(|zone| zone.parent_name.as_deref());
            let id = SurfaceId(index as u32);
            match groups.iter_mut().find(|group| group.parent == parent) {
                Some(group) => group.surfaces.push(id),
                None => groups.push(SurfaceGroup {
                    parent,
                    surfaces: vec![id],
                }),
            }
        }
        groups
    }

    pub fn prototypes(&self) -> &[EntityPrototype] {
        &self.prototypes
    }

    pub fn prototype(&self, id: PrototypeId) -> Option<&EntityPrototype> {
        self.prototypes.get(id.0 as usize)
    }

    pub fn prototype_id(&self, name: &str) -> Option<PrototypeId> {
        let found = self.prototypes.binary_search_by(|p| p.name.as_str().cmp(name));
        found.ok().map(|at| PrototypeId(at as u32))
    }

    pub fn tile(&self, id: TileId) -> Option<&TilePrototype> {
        self.tiles.get(usize::from(id.0))
    }

    /// `None` where nothing is charted.
    pub fn tile_at(&self, surface: SurfaceId, position: TilePosition) -> Option<&TilePrototype> {
        self.tile(self.surface(surface)?.tile_id(position)?)
    }

    /// The entities whose footprint overlaps the rectangle, also those positioned outside it.
    pub fn entities_in(&self, surface: SurfaceId, rect: TileRect) -> Vec<(EntityId, &Entity)> {
        let Some(surface) = self.surface(surface).filter(|_| !rect.is_empty()) else {
            return Vec::new();
        };
        // No footprint reaches further than this from its position.
        let reach = self
            .prototypes
            .iter()
            .map(|p| p.tile_width.max(p.tile_height))
            .max()
            .unwrap_or(1)
            .min(CHUNK_SIZE as u32 * 4) as i32;
        let min = TilePosition::new(rect.min.x.saturating_sub(reach), rect.min.y.saturating_sub(reach));
        let max = TilePosition::new(rect.max.x.saturating_add(reach), rect.max.y.saturating_add(reach));

        let mut found = Vec::new();
        for chunk in surface.chunks_between(min.chunk(), max.chunk()) {
            for index in chunk.entities.clone() {
                let id = EntityId(index);
                if let Some(entity) = surface.entity(id)
                    && self.overlaps(entity, rect)
                {
                    found.push((id, entity));
                }
            }
        }
        found
    }

    fn overlaps(&self, entity: &Entity, rect: TileRect) -> bool {
        let (mut width, mut height) = self
            .prototype(entity.prototype)
            .map_or((1, 1), |p| (p.tile_width.max(1), p.tile_height.max(1)));
        if entity.direction.is_sideways() {
            std::mem::swap(&mut width, &mut height);
        }
        let (half_width, half_height) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
        let position = entity.position;
        position.x + half_width > f64::from(rect.min.x)
            && position.x - half_width < f64::from(rect.max.x)
            && position.y + half_height > f64::from(rect.min.y)
            && position.y - half_height < f64::from(rect.max.y)
    }
}

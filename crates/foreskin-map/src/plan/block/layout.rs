//! Where the machines of a new block stand: a grid.

use crate::geometry::TilePosition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSpec {
    pub columns: u32,
    /// One empty tile between machines.
    pub gap: bool,
}

/// `ceil(sqrt(count))` columns, as close to a square as the count allows.
pub fn default_columns(count: u32) -> u32 {
    let mut columns = 1;
    while columns * columns < count {
        columns += 1;
    }
    columns
}

/// The top left of each of `count` machines of `size`, from the grid's own top left, row by row.
pub fn grid(count: u32, spec: GridSpec, size: (u32, u32)) -> Vec<TilePosition> {
    let columns = spec.columns.max(1);
    let gap = u32::from(spec.gap);
    let (pitch_x, pitch_y) = (size.0.max(1) + gap, size.1.max(1) + gap);
    (0..count)
        .map(|index| {
            let (column, row) = (index % columns, index / columns);
            TilePosition::new(
                i32::try_from(column * pitch_x).unwrap_or(i32::MAX),
                i32::try_from(row * pitch_y).unwrap_or(i32::MAX),
            )
        })
        .collect()
}

/// Width and height in tiles of the whole grid.
pub fn grid_size(count: u32, spec: GridSpec, size: (u32, u32)) -> (u32, u32) {
    if count == 0 {
        return (0, 0);
    }
    let columns = spec.columns.max(1).min(count);
    let rows = count.div_ceil(columns);
    let gap = u32::from(spec.gap);
    let (width, height) = (size.0.max(1), size.1.max(1));
    (columns * width + (columns - 1) * gap, rows * height + (rows - 1) * gap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::testing::at;

    #[test]
    fn columns_default_to_the_square_root_rounded_up() {
        let columns: Vec<u32> = [1, 2, 4, 5, 6, 9, 10].iter().map(|&n| default_columns(n)).collect();
        assert_eq!(columns, [1, 2, 2, 3, 3, 3, 4]);
    }

    #[test]
    fn grid_of_machines_with_columns_and_gap() {
        let tight = GridSpec { columns: 3, gap: false };
        let spots = grid(5, tight, (2, 2));
        assert_eq!(spots, [at(0, 0), at(2, 0), at(4, 0), at(0, 2), at(2, 2)]);
        assert_eq!(grid_size(5, tight, (2, 2)), (6, 4));

        let apart = GridSpec { columns: 2, gap: true };
        assert_eq!(grid(3, apart, (3, 3)), [at(0, 0), at(4, 0), at(0, 4)]);
        assert_eq!(grid_size(3, apart, (3, 3)), (7, 7));
        // Fewer machines than columns, and no columns at all.
        assert_eq!(grid_size(2, tight, (2, 2)), (4, 2));
        assert_eq!(
            grid(2, GridSpec { columns: 0, gap: false }, (1, 1)),
            [at(0, 0), at(0, 1)]
        );
        assert!(grid(0, tight, (2, 2)).is_empty());
    }
}

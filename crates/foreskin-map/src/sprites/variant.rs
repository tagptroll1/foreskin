//! Which of an entity's pictures is drawn.

use serde::{Deserialize, Serialize};

use crate::geometry::Direction;

/// The four directions sprites exist for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

impl Facing {
    /// Clockwise from north.
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// The nearest of the four to a direction of sixteen.
    pub fn of(direction: Direction) -> Self {
        Self::ALL[usize::from((direction.0.wrapping_add(2) / 4) % 4)]
    }

    /// Position in [`Self::ALL`].
    pub fn index(self) -> u32 {
        self as u32
    }

    /// Quarter turns clockwise.
    pub fn turned(self, quarters: u32) -> Self {
        Self::ALL[((self.index() + quarters) % 4) as usize]
    }

    pub fn opposite(self) -> Self {
        self.turned(2)
    }

    /// One tile this way, `y` growing south.
    pub fn step(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::East => (1, 0),
            Self::South => (0, 1),
            Self::West => (-1, 0),
        }
    }

    /// The prototype key of this direction.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::North => "north",
            Self::East => "east",
            Self::South => "south",
            Self::West => "west",
        }
    }
}

/// The sides on which a pipe is connected.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Links(u8);

impl Links {
    pub const NONE: Self = Self(0);

    pub fn new(sides: &[Facing]) -> Self {
        Self(sides.iter().fold(0, |mask, side| mask | 1 << side.index()))
    }

    /// Every combination of sides.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..16).map(Self)
    }

    pub fn contains(self, side: Facing) -> bool {
        self.0 & (1 << side.index()) != 0
    }

    /// The key of `pipe.pictures` showing these connections. A corner or end is named after
    /// the sides it joins, a T after the side of its stem.
    pub fn picture_name(self) -> &'static str {
        // Bits: north 1, east 2, south 4, west 8.
        match self.0 {
            1 => "ending_up",
            2 => "ending_right",
            3 => "corner_up_right",
            4 => "ending_down",
            5 => "straight_vertical",
            6 => "corner_down_right",
            7 => "t_right",
            8 => "ending_left",
            9 => "corner_up_left",
            10 => "straight_horizontal",
            11 => "t_up",
            12 => "corner_down_left",
            13 => "t_left",
            14 => "t_down",
            15 => "cross",
            _ => "straight_vertical_single",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Variant {
    /// The picture of an entity turned this way (for inserters, the platform).
    Facing(Facing),
    /// A straight piece of belt running this way.
    BeltStraight(Facing),
    /// A corner: items arrive travelling `from` and leave travelling `to`.
    BeltCurve {
        from: Facing,
        to: Facing,
    },
    /// The cap of a belt nothing feeds. Drawn on the tile behind the belt.
    BeltStart(Facing),
    /// The cap of a belt that feeds nothing. Drawn on the tile ahead of the belt.
    BeltEnd(Facing),
    UndergroundIn(Facing),
    UndergroundOut(Facing),
    Pipe(Links),
    /// The lower half of an inserter's arm, pointing north.
    HandBase,
    /// An inserter's open hand, pointing north.
    HandOpen,
}

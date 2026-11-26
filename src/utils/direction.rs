//! Cardinal directions and helpers for grid movement and Godot transforms.
//!
//! Coordinates follow screen-space conventions: positive `x` points east,
//! and positive `y` points south.
//! [`Direction::O`](crate::utils::direction::Direction::O) represents
//! no movement.

// Standard Libraries
use std::fmt::{Debug, Formatter, Result};

// Godot Libraries
use godot::{
    builtin::{Vector2, Vector2i},
    classes::TileSetAtlasSource,
    global::deg_to_rad,
    prelude::{Export, GString, GodotConvert, Var},
};

/// A cardinal direction or no movement.
///
/// North decreases `y`; east increases `x`. The default is [`Self::N`].
/// Godot conversion represents variants through their string names.
#[derive(GodotConvert, Var, Export, Copy, Clone, PartialEq, Eq, Hash, Default)]
#[godot(via = GString)]
pub enum Direction {
    /// North: `(0, -1)`. The default direction.
    #[default]
    N,

    /// East: `(1, 0)`.
    E,

    /// South: `(0, 1)`.
    S,

    /// West: `(-1, 0)`.
    W,

    /// No movement: `(0, 0)`.
    O,
}

impl Direction {
    /// Returns the direction's unit grid offset, or `(0, 0)` for [`Self::O`].
    pub fn value(&self) -> (i32, i32) {
        match self {
            Direction::N => (0, -1),
            Direction::E => (1, 0),
            Direction::S => (0, 1),
            Direction::W => (-1, 0),
            Direction::O => (0, 0),
        }
    }

    /// Classifies an axis-aligned offset by its sign.
    ///
    /// Magnitude is ignored. Returns [`Self::O`] for the zero offset or an
    /// offset with both components nonzero.
    pub fn direction_of(x: i32, y: i32) -> Direction {
        if x > 0 && y == 0 {
            Direction::E
        } else if x < 0 && y == 0 {
            Direction::W
        } else if x == 0 && y > 0 {
            Direction::S
        } else if x == 0 && y < 0 {
            Direction::N
        } else {
            Direction::O
        }
    }

    /// Returns the next cardinal direction clockwise.
    ///
    /// Follows `N → E → S → W → N`. [`Self::O`] remains unchanged.
    pub fn next_clockwise(&self) -> Direction {
        match self {
            Direction::N => Direction::E,
            Direction::E => Direction::S,
            Direction::S => Direction::W,
            Direction::W => Direction::N,
            _ => Direction::O,
        }
    }

    /// Returns the opposite cardinal direction.
    ///
    /// Despite the method name, the current implementation rotates by 180
    /// degrees: `N ↔ S` and `E ↔ W`. [`Self::O`] remains unchanged.
    pub fn next_anti_clockwise(&self) -> Direction {
        match self {
            Direction::N => Direction::S,
            Direction::E => Direction::W,
            Direction::S => Direction::N,
            Direction::W => Direction::E,
            _ => Direction::O,
        }
    }

    /// Returns a clockwise rotation from north in radians.
    ///
    /// Despite the method name, the result is in radians rather than degrees.
    /// North and no movement produce `0`; east, south, and west each
    /// correspond to 90, 180, and 270 degrees.
    pub fn to_rotation_deg(&self) -> f32 {
        match self {
            Direction::E => deg_to_rad(90.0) as f32,
            Direction::S => deg_to_rad(180.0) as f32,
            Direction::W => deg_to_rad(270.0) as f32,
            _ => deg_to_rad(0.0) as f32,
        }
    }

    /// Returns Godot atlas transformation flags for rotation from north.
    ///
    /// East uses transpose and horizontal flip; south uses both flips;
    /// west uses transpose and vertical flip. North and no movement return `0`.
    pub fn to_tile_rotation(&self) -> i32 {
        match self {
            Direction::E => {
                TileSetAtlasSource::TRANSFORM_TRANSPOSE | TileSetAtlasSource::TRANSFORM_FLIP_H
            }
            Direction::S => {
                TileSetAtlasSource::TRANSFORM_FLIP_H | TileSetAtlasSource::TRANSFORM_FLIP_V
            }
            Direction::W => {
                TileSetAtlasSource::TRANSFORM_TRANSPOSE | TileSetAtlasSource::TRANSFORM_FLIP_V
            }
            _ => 0,
        }
    }
}

/// Formats the direction's variant name: `N`, `E`, `S`, `W`, or `O`.
impl Debug for Direction {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let out: String = match self {
            Self::N => String::from("N"),
            Self::E => String::from("E"),
            Self::S => String::from("S"),
            Self::W => String::from("W"),
            Self::O => String::from("O"),
        };

        write!(f, "{}", out)
    }
}

/// Adds a direction's grid offset to a position.
pub trait AddDVector {
    /// Returns a position translated by the supplied direction.
    fn add(&self, dir: &Direction) -> Vector2i;
}

/// Translates integer coordinates by a direction's unit offset.
///
/// # Panics
///
/// Coordinate arithmetic can panic on overflow when checks are enabled.
impl AddDVector for Vector2i {
    fn add(&self, dir: &Direction) -> Vector2i {
        let coord: (i32, i32) = dir.value();

        Vector2i::new(self.x + coord.0, self.y + coord.1)
    }
}

/// Stores integer coordinates, their floating-point representation,
/// and their classified direction.
///
/// Floating-point conversion may lose precision for large coordinates.
///
/// Use [`Self::new`] to construct a value from integer coordinates.
pub struct DVector {
    /// The direction classified from the coordinates.
    #[allow(dead_code)]
    dir: Direction,

    /// The horizontal coordinate.
    x: i32,

    /// The vertical coordinate.
    y: i32,

    /// The integer coordinate representation.
    coords_i: Vector2i,

    /// The floating-point coordinate representation.
    coords_f: Vector2,
}

impl DVector {
    /// Creates a value from integer coordinates.
    ///
    /// # Examples
    ///
    /// ```
    /// use metazelda_rs::utils::direction::DVector;
    ///
    /// let vector = DVector::new(3, -2);
    /// assert_eq!(vector.get_x(), 3);
    /// assert_eq!(vector.get_y(), -2);
    /// ```
    pub fn new(x: i32, y: i32) -> DVector {
        Self {
            dir: Direction::direction_of(x, y),
            x,
            y,
            coords_i: Vector2i::new(x, y),
            coords_f: Vector2::new(x as f32, y as f32),
        }
    }

    /// Returns the horizontal coordinate.
    pub fn get_x(&self) -> i32 {
        self.x
    }

    /// Returns the vertical coordinate.
    pub fn get_y(&self) -> i32 {
        self.y
    }

    /// Returns a reference to the stored integer vector.
    pub fn to_vector2i(&self) -> &Vector2i {
        &self.coords_i
    }

    /// Returns a reference to the stored floating-point vector.
    pub fn to_vector2(&self) -> &Vector2 {
        &self.coords_f
    }
}

/// Cardinal directions in clockwise order: north, east, south, west.
pub const CARDINALS: [Direction; 4] = [Direction::N, Direction::E, Direction::S, Direction::W];

/// Clockwise cardinal directions followed by no movement.
pub const CARDINALS_WITH_O: [Direction; 5] = [
    Direction::N,
    Direction::E,
    Direction::S,
    Direction::W,
    Direction::O,
];

/// Horizontal directions in west, east order.
pub const LEFT_RIGHT: [Direction; 2] = [Direction::W, Direction::E];

/// West, east, and no movement, in that order.
pub const LEFT_RIGHT_WITH_O: [Direction; 3] = [Direction::W, Direction::E, Direction::O];

/// Vertical directions in north, south order.
pub const UP_DOWN: [Direction; 2] = [Direction::N, Direction::S];

/// North, south, and no movement, in that order.
pub const UP_DOWN_WITH_O: [Direction; 3] = [Direction::N, Direction::S, Direction::O];

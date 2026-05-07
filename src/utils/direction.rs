// Standard Libraries
use std::fmt::{Debug, Formatter, Result};

// Godot Libraries
use godot::{
    builtin::{Vector2, Vector2i},
    classes::TileSetAtlasSource,
    global::deg_to_rad,
    prelude::{Export, GString, GodotConvert, Var},
};

#[derive(GodotConvert, Var, Export, Copy, Clone, PartialEq, Eq, Hash, Default)]
#[godot(via = GString)]
pub enum Direction {
    #[default]
    N,
    E,
    S,
    W,
    O,
}

impl Direction {
    pub fn value(&self) -> (i32, i32) {
        match self {
            Direction::N => (0, -1),
            Direction::E => (1, 0),
            Direction::S => (0, 1),
            Direction::W => (-1, 0),
            Direction::O => (0, 0),
        }
    }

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

    pub fn next_clockwise(&self) -> Direction {
        match self {
            Direction::N => Direction::E,
            Direction::E => Direction::S,
            Direction::S => Direction::W,
            Direction::W => Direction::N,
            _ => Direction::O,
        }
    }

    pub fn next_anti_clockwise(&self) -> Direction {
        match self {
            Direction::N => Direction::S,
            Direction::E => Direction::W,
            Direction::S => Direction::N,
            Direction::W => Direction::E,
            _ => Direction::O,
        }
    }

    pub fn to_rotation_deg(&self) -> f32 {
        match self {
            Direction::E => deg_to_rad(90.0) as f32,
            Direction::S => deg_to_rad(180.0) as f32,
            Direction::W => deg_to_rad(270.0) as f32,
            _ => deg_to_rad(0.0) as f32,
        }
    }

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

pub trait AddDVector {
    fn add(&self, dir: &Direction) -> Vector2i;
}

impl AddDVector for Vector2i {
    fn add(&self, dir: &Direction) -> Vector2i {
        let coord: (i32, i32) = dir.value();

        Vector2i::new(self.x + coord.0, self.y + coord.1)
    }
}

pub struct DVector {
    #[allow(dead_code)]
    dir: Direction,
    x: i32,
    y: i32,
    coords_i: Vector2i,
    coords_f: Vector2,
}

impl DVector {
    pub fn new(&self, x: i32, y: i32) -> DVector {
        Self {
            dir: Direction::direction_of(x, y),
            x,
            y,
            coords_i: Vector2i::new(x, y),
            coords_f: Vector2::new(x as f32, y as f32),
        }
    }

    pub fn get_x(&self) -> i32 {
        self.x
    }

    pub fn get_y(&self) -> i32 {
        self.y
    }

    pub fn to_vector2i(&self) -> &Vector2i {
        &self.coords_i
    }

    pub fn to_vector2(&self) -> &Vector2 {
        &self.coords_f
    }
}

// Optional: statische Arrays als Konstanten (wie deine CARDINALS)
pub const CARDINALS: [Direction; 4] = [Direction::N, Direction::E, Direction::S, Direction::W];
pub const CARDINALS_WITH_O: [Direction; 5] = [
    Direction::N,
    Direction::E,
    Direction::S,
    Direction::W,
    Direction::O,
];
pub const LEFT_RIGHT: [Direction; 2] = [Direction::W, Direction::E];
pub const LEFT_RIGHT_WITH_O: [Direction; 3] = [Direction::W, Direction::E, Direction::O];
pub const UP_DOWN: [Direction; 2] = [Direction::N, Direction::S];
pub const UP_DOWN_WITH_O: [Direction; 3] = [Direction::N, Direction::S, Direction::O];

// Godot Libraries
use godot::prelude::Vector2i;

// Standard Libraries
use std::collections::HashSet;

// External Crates
use rand::{rngs::SmallRng, seq::SliceRandom};

pub trait Vector2iExt {
    fn is_cardinal_neighbor_to(&self, other: &Self) -> bool;
    fn get_cardinal_neighbors(&self) -> Vec<Self>
    where
        Self: Sized;
    fn pick_free_cardinal_neighbor(
        anchor: Vector2i,
        occupied: &HashSet<Vector2i>,
        rng: &mut SmallRng,
    ) -> Option<Self>
    where
        Self: Sized;
}

impl Vector2iExt for Vector2i {
    fn is_cardinal_neighbor_to(&self, other: &Self) -> bool {
        self.x + 1 == other.x && self.y == other.y
            || self.x - 1 == other.x && self.y == other.y
            || self.x == other.x && self.y + 1 == other.y
            || self.x == other.x && self.y - 1 == other.y
    }

    fn get_cardinal_neighbors(&self) -> Vec<Self>
    where
        Self: Sized,
    {
        vec![
            Vector2i::new(self.x + 1, self.y),
            Vector2i::new(self.x - 1, self.y),
            Vector2i::new(self.x, self.y + 1),
            Vector2i::new(self.x, self.y - 1),
        ]
    }

    fn pick_free_cardinal_neighbor(
        anchor: Vector2i,
        occupied: &HashSet<Vector2i>,
        rng: &mut SmallRng,
    ) -> Option<Vector2i> {
        let mut neighbor = anchor.get_cardinal_neighbors();
        neighbor.shuffle(rng);
        neighbor.into_iter().find(|p| !occupied.contains(p))
    }
}

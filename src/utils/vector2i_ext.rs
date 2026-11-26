//! Cardinal adjacency and randomized selection of unoccupied grid neighbors.

// Godot Libraries
use godot::prelude::Vector2i;

// Standard Libraries
use std::collections::HashSet;

// External Crates
use rand::seq::SliceRandom;
use rand_pcg::Pcg64Mcg;

/// Operations for cardinal adjacency on an integer grid.
///
/// Cardinal neighbors differ by one unit along exactly one axis.
/// Diagonal positions are excluded.
pub trait Vector2iExt {
    /// Returns whether the positions are cardinal neighbors.
    fn is_cardinal_neighbor_to(&self, other: &Self) -> bool;

    /// Returns the four positions one cardinal step away.
    fn get_cardinal_neighbors(&self) -> Vec<Self>
    where
        Self: Sized;

    /// Selects an unoccupied cardinal neighbor of `anchor`.
    ///
    /// Uses `rng` to choose among available neighbors without changing
    /// `occupied`. Returns `None` when every neighbor is occupied.
    fn pick_free_cardinal_neighbor(
        anchor: Vector2i,
        occupied: &HashSet<Vector2i>,
        rng: &mut Pcg64Mcg,
    ) -> Option<Self>
    where
        Self: Sized;
}

/// Implements cardinal adjacency using unit coordinate offsets.
///
/// # Panics
///
/// Neighbor-coordinate arithmetic can panic on overflow when checks are enabled.
impl Vector2iExt for Vector2i {
    /// Checks unit offsets along either coordinate axis.
    fn is_cardinal_neighbor_to(&self, other: &Self) -> bool {
        self.x + 1 == other.x && self.y == other.y
            || self.x - 1 == other.x && self.y == other.y
            || self.x == other.x && self.y + 1 == other.y
            || self.x == other.x && self.y - 1 == other.y
    }

    /// Returns neighbors in east, west, south, north order.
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

    /// Shuffles the four neighbors and returns the first unoccupied position.
    ///
    /// Advances the random state even when every neighbor is occupied.
    /// The selected position is not inserted into `occupied`.
    fn pick_free_cardinal_neighbor(
        anchor: Vector2i,
        occupied: &HashSet<Vector2i>,
        rng: &mut Pcg64Mcg,
    ) -> Option<Vector2i> {
        let mut neighbor = anchor.get_cardinal_neighbors();
        neighbor.shuffle(rng);
        neighbor.into_iter().find(|p| !occupied.contains(p))
    }
}

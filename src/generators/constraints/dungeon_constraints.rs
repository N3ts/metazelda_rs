// Godot Libraries
use godot::prelude::Vector2i;
use rand::rngs::SmallRng;

// Standard Libraries
use std::cell::RefCell;
use std::rc::Rc;

// Project Modules
use super::*;

pub trait DungeonConstraints<D>
where
    D: Dungeon,
{
    fn get_max_rooms(&self) -> usize;
    fn get_max_keys(&self) -> usize;
    fn get_max_switches(&self) -> usize;
    fn initial_rooms(&self) -> Vec<usize>;
    fn get_adjacent_rooms(&mut self, id: usize, key_level: i32) -> Vec<(f64, usize)>;
    fn edge_graphify_probability(&self, id: usize, next_id: usize) -> f64;
    fn get_coords(&self, id: usize) -> Vec<Vector2i>;
    fn is_acceptable(&self, dungeon: &Rc<RefCell<D>>) -> bool;
    fn room_can_fit_item(&self, id: usize, key: &Symbol) -> bool;
    fn from_self(&self) -> Box<dyn DungeonConstraints<D>>;
    /// Creates a DungeonConstraints object from another, randomizing its fields using the given
    /// base value
    fn randomized_from_self(
        &self,
        rng: &mut SmallRng,
        base: usize,
    ) -> Box<dyn DungeonConstraints<D>>;
}

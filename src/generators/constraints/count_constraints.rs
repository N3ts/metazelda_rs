#![allow(warnings)]

// Godot Libraries
use godot::{
    obj::NewGd,
    prelude::{Base, Gd, GodotClass, Resource, Vector2i},
};

// Project Modules
use crate::utils::direction::*;

// Standard Libraries
use std::{cell::RefCell, rc::Rc};

// External Crates
use indexmap::IndexMap;
use rand::{rngs::SmallRng, Rng};

// Project Modules
use super::{dungeon_constraints::DungeonConstraints, Dungeon, Symbol};
use crate::utils::new_usize::*;

const MIN_SPACES: usize = 3;
const MIN_KEYS: usize = 0;
const MIN_SWITCHES: usize = 0;

pub struct CountConstraints {
    max_spaces: usize,
    max_keys: usize,
    max_switches: usize,
    edge_graphify_probability: f64,
    grid_coords: IndexMap<usize, Vector2i>,
    room_ids: IndexMap<Vector2i, usize>,
    first_room_id: usize,
}

impl CountConstraints {
    pub fn new(
        max_spaces: usize,
        mut max_keys: usize,
        max_switches: usize,
        edge_graphify_probability: f64,
    ) -> Self {
        // Likeliness of failing increases with $[lim(max_keys) max_spaces/max_keys in (0, 1]]
        // and max_spaces being greater in general. Rule of thumb:
        // If $[max_keys >= max_spaces / 2] the generation will definitely fail!
        let half_spaces: usize = (max_spaces / 2).max(MIN_SPACES);
        if max_keys >= half_spaces {
            max_keys = (half_spaces - 1).max(MIN_KEYS);
        }
        edge_graphify_probability.clamp(0.0, 1.0);

        let mut out = Self {
            max_spaces,
            max_keys,
            max_switches,
            edge_graphify_probability,
            grid_coords: IndexMap::new(),
            room_ids: IndexMap::new(),
            first_room_id: 0,
        };

        let first: Vector2i = Vector2i::new(0, 0);
        let id = out.get_room_id(first);
        out.first_room_id = id;

        out
    }

    pub fn get_room_id(&mut self, pos: Vector2i) -> usize {
        if let Some(id) = self.room_ids.get(&pos) {
            assert!(self.grid_coords.get(id).unwrap() == &pos);

            *id
        } else {
            let id: usize = self.grid_coords.new_usize();

            self.grid_coords.insert_full(id, pos);
            self.room_ids.insert_full(pos, id);

            id
        }
    }

    pub fn get_room_coords(&self, id: usize) -> Vector2i {
        let coords = self.grid_coords.get(&id);
        assert!(coords.is_some());

        *coords.unwrap()
    }

    pub fn set_max_spaces(&mut self, max_spaces: usize) {
        self.max_spaces = max_spaces;
    }

    pub fn set_max_keys(&mut self, max_keys: usize) {
        self.max_keys = max_keys;
    }

    pub fn set_max_switches(&mut self, max_switches: usize) {
        self.max_switches = max_switches;
    }

    pub fn valid_room_coords(&self, coord: &Vector2i) -> bool {
        coord.y <= 0
    }
}

impl<D: Dungeon> DungeonConstraints<D> for CountConstraints {
    fn get_max_rooms(&self) -> usize {
        self.max_spaces
    }

    fn get_max_keys(&self) -> usize {
        self.max_keys
    }

    fn get_max_switches(&self) -> usize {
        self.max_switches
    }

    fn initial_rooms(&self) -> Vec<usize> {
        vec![self.first_room_id]
    }

    fn get_adjacent_rooms(&mut self, id: usize, key_level: i32) -> Vec<(f64, usize)> {
        let coord: Vector2i = self.grid_coords[id];
        let mut ids: Vec<(f64, usize)> = Vec::new();

        for d in CARDINALS {
            let neighbor: Vector2i = coord.add(&d);

            if self.valid_room_coords(&neighbor) {
                ids.push((1.0, self.get_room_id(neighbor)));
            }
        }

        ids
    }

    fn edge_graphify_probability(&self, id: usize, next_id: usize) -> f64 {
        self.edge_graphify_probability
    }

    fn get_coords(&self, id: usize) -> Vec<Vector2i> {
        vec![self.get_room_coords(id)]
    }

    fn is_acceptable(&self, dungeon: &Rc<RefCell<D>>) -> bool {
        true
    }

    fn room_can_fit_item(&self, id: usize, key: &Symbol) -> bool {
        true
    }

    fn from_self(&self) -> Box<dyn DungeonConstraints<D>> {
        Box::new(Self {
            max_spaces: self.max_spaces,
            max_keys: self.max_keys,
            max_switches: self.max_switches,
            edge_graphify_probability: self.edge_graphify_probability,
            grid_coords: self.grid_coords.clone(),
            room_ids: self.room_ids.clone(),
            first_room_id: self.first_room_id,
        })
    }

    fn randomized_from_self(
        &self,
        rng: &mut SmallRng,
        base: usize,
    ) -> Box<dyn DungeonConstraints<D>> {
        let base = base.max(1);

        let max_spaces = randomize_value(rng, self.max_spaces, MIN_SPACES, base);
        let max_keys = randomize_value(rng, self.max_keys, MIN_KEYS, base);
        let max_switches = randomize_value(rng, self.max_switches, MIN_SWITCHES, base);
        let edge_graphify_probability = rng.random_range(
            (self.edge_graphify_probability / base as f64)..=self.edge_graphify_probability,
        );

        Box::new(Self::new(
            max_spaces,
            max_keys,
            max_switches,
            edge_graphify_probability,
        ))
    }
}

fn randomize_value(rng: &mut SmallRng, max: usize, min: usize, base: usize) -> usize {
    if max == 0 {
        return 0;
    }
    assert!(
        max >= min,
        "Maximum {max} must be either 0 or minimum value {min}"
    );

    let lower = (max / base).max(min);
    let upper = lower.saturating_add(1).min(max).max(lower);

    rng.random_range(lower..=upper)
}

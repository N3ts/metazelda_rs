//! Count-based generation constraints on a cardinal grid.
//!
//! [`CountConstraints`] assigns one coordinate to each potential room,
//! starting at the origin. Adjacency queries discover neighboring locations
//! in the region `y <= 0`.

// Godot Libraries
use godot::prelude::Vector2i;

// Project Modules
use crate::utils::direction::*;

// Standard Libraries
use std::{cell::RefCell, rc::Rc};

// External Crates
use indexmap::IndexMap;
use rand::RngExt;
use rand_pcg::Pcg64Mcg;

// Project Modules
#[cfg(test)]
mod tests;

use super::{dungeon_constraints::DungeonConstraints, Dungeon, Symbol};
use crate::utils::new_usize::*;

/// Generation constraints configured by counts and a connection probability.
///
/// Each potential room occupies one grid coordinate. The entrance candidate
/// is at `(0, 0)`. Adjacent candidates are cardinal neighbors whose `y`
/// coordinate is nonpositive.
///
/// Coordinates and room IDs are registered together. Registering a location
/// does not add a room to a dungeon, and the number of registered locations
/// is not limited by the configured room count.
///
/// These constraints impose no item-placement restrictions or final
/// acceptance checks. The generator remains responsible for placing items
/// and validating the dungeon.
///
/// # Count settings
///
/// Construction reduces the requested key count when it is at least
/// `max_spaces / 2`, using integer division. Setters assign values directly
/// without repeating that adjustment.
///
/// The generator determines which count combinations it supports.
/// In particular, storing a switch count does not guarantee that a generator
/// supports that many switches.
///
/// # Connection probability
///
/// The constructor clamps the supplied probability to `[0.0, 1.0]`.
/// Supply a finite value to ensure it represents a valid probability.
///
/// # Examples
///
/// ```
/// use godot::prelude::Vector2i;
/// use metazelda_rs::generators::constraints::CountConstraints;
///
/// let mut constraints = CountConstraints::new(30, 3, 0, 0.2);
///
/// let id = constraints.get_room_id(Vector2i::new(1, -1));
/// assert_eq!(
///     constraints.get_room_coords(id),
///     Vector2i::new(1, -1),
/// );
///
/// // Repeated queries for a coordinate return the same ID.
/// assert_eq!(constraints.get_room_id(Vector2i::new(1, -1)), id);
///
/// assert!(constraints.valid_room_coords(&Vector2i::new(0, -1)));
/// assert!(!constraints.valid_room_coords(&Vector2i::new(0, 1)));
/// ```
pub struct CountConstraints {
    /// The configured room count.
    max_spaces: usize,

    /// The configured progression key count.
    max_keys: usize,

    /// The configured switch count.
    max_switches: usize,

    /// The probability supplied for additional connections, clamped at construction.
    edge_graphify_probability: f64,

    /// Registered coordinates indexed by potential room ID.
    grid_coords: IndexMap<usize, Vector2i>,

    /// Potential room IDs indexed by registered coordinates.
    room_ids: IndexMap<Vector2i, usize>,

    /// The ID registered for the entrance location at the origin.
    first_room_id: usize,
}

impl CountConstraints {
    /// Creates count-based constraints and registers the origin as an entrance candidate.
    ///
    /// `max_spaces` configures the room count, `max_keys` the progression key
    /// count, and `max_switches` the switch count.
    /// `edge_graphify_probability` controls probability checks for additional
    /// connections and is clamped to `[0.0, 1.0]`.
    ///
    /// Let `half_spaces = (max_spaces / 2)`. If `max_keys >= half_spaces`,
    /// the stored key count becomes `half_spaces - 1`.
    ///
    /// Supply at least two rooms and a finite probability.
    /// These requirements alone do not guarantee successful generation.
    ///
    /// # Panics
    ///
    /// With overflow checks enabled, panics when `max_spaces` is `0` or `1`
    /// because the key-count adjustment subtracts from zero.
    pub fn new(
        max_spaces: usize,
        mut max_keys: usize,
        max_switches: usize,
        mut edge_graphify_probability: f64,
    ) -> Self {
        // Likeliness of failing increases with $[lim(max_keys) max_spaces/max_keys in (0, 1]]
        // and max_spaces being greater in general. Rule of thumb:
        // If $[max_keys >= max_spaces / 2] the generation will definitely fail!
        let half_spaces: usize = max_spaces / 2;
        if max_keys >= half_spaces {
            max_keys = (half_spaces - 1).max(0);
        }
        edge_graphify_probability = edge_graphify_probability.clamp(0.0, 1.0);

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

    /// Returns the ID associated with `pos`, registering it if necessary.
    ///
    /// Existing coordinates retain their IDs. New coordinates receive an unused
    /// ID, and both lookup maps are updated.
    ///
    /// Does not check [`Self::valid_room_coords`]. Locations outside the
    /// permitted adjacency region can therefore be registered explicitly.
    ///
    /// # Panics
    ///
    /// Panics if an existing coordinate-to-ID entry is inconsistent with the
    /// ID-to-coordinate map.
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

    /// Returns the coordinate registered for `id`.
    ///
    /// # Panics
    ///
    /// Panics if the ID has not been registered.
    pub fn get_room_coords(&self, id: usize) -> Vector2i {
        let coords = self.grid_coords.get(&id);
        assert!(coords.is_some());

        *coords.unwrap()
    }

    /// Replaces the configured room count.
    ///
    /// Does not adjust the key count, validate the new count, or change
    /// registered room mappings.
    pub fn set_max_spaces(&mut self, max_spaces: usize) {
        self.max_spaces = max_spaces;
    }

    /// Replaces the configured key count without applying the constructor's adjustment.
    ///
    /// Does not validate whether the count is compatible with the room count
    /// or the generator.
    pub fn set_max_keys(&mut self, max_keys: usize) {
        self.max_keys = max_keys;
    }

    /// Replaces the configured switch count.
    ///
    /// The generator determines how many switches it supports.
    pub fn set_max_switches(&mut self, max_switches: usize) {
        self.max_switches = max_switches;
    }

    /// Returns whether a coordinate belongs to the permitted adjacency region.
    ///
    /// Accepts coordinates where `y <= 0`, without restricting `x`.
    /// Does not check whether the location is registered or occupied.
    pub fn valid_room_coords(&self, coord: &Vector2i) -> bool {
        coord.y <= 0
    }
}

/// Supplies count settings and cardinal-grid placement rules.
///
/// Adjacency candidates have equal weights. Key levels do not restrict
/// adjacency, and all item placements and final acceptance checks are approved.
///
/// This implementation can be used with any [`Dungeon`] representation.
impl<D: Dungeon> DungeonConstraints<D> for CountConstraints {
    /// Returns the configured room count.
    fn get_max_rooms(&self) -> usize {
        self.max_spaces
    }

    /// Returns the stored key count, including any constructor adjustment.
    fn get_max_keys(&self) -> usize {
        self.max_keys
    }

    /// Returns the configured switch count.
    fn get_max_switches(&self) -> usize {
        self.max_switches
    }

    /// Returns the single entrance candidate registered at the origin.
    fn initial_rooms(&self) -> Vec<usize> {
        vec![self.first_room_id]
    }

    /// Returns permitted cardinal neighbors with equal selection weights of `1.0`.
    ///
    /// Registers previously unknown neighbor coordinates before returning
    /// their IDs. Candidates are returned in north, east, south, west order,
    /// omitting coordinates where `y > 0`.
    ///
    /// The `key_level` argument is ignored.
    ///
    /// # Panics
    ///
    /// Panics if `id` is unregistered. Neighbor-coordinate arithmetic can
    /// panic on integer overflow when overflow checks are enabled.
    fn get_adjacent_rooms(&mut self, id: usize, _key_level: i32) -> Vec<(f64, usize)> {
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

    /// Returns the stored connection probability for every pair of room IDs.
    ///
    /// Does not inspect or validate either ID.
    fn edge_graphify_probability(&self, _id: usize, _next_id: usize) -> f64 {
        self.edge_graphify_probability
    }

    /// Returns a single-element vector containing the registered coordinate.
    ///
    /// # Panics
    ///
    /// Panics if `id` has not been registered.
    fn get_coords(&self, id: usize) -> Vec<Vector2i> {
        vec![self.get_room_coords(id)]
    }

    /// Returns `true` without inspecting the dungeon.
    ///
    /// Adds no final acceptance requirements.
    fn is_acceptable(&self, _dungeon: &Rc<RefCell<D>>) -> bool {
        true
    }

    /// Returns `true` for every room ID and symbol.
    ///
    /// Does not validate the ID, inspect room contents, or restrict placement.
    fn room_can_fit_item(&self, _id: usize, _key: &Symbol) -> bool {
        true
    }

    /// Copies all settings and registered room mappings into a new constraints object.
    ///
    /// Changes to either object's settings or mappings do not affect the other.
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

    /// Creates constraints with independently randomized counts and probability.
    ///
    /// Each count is sampled from the inclusive range
    /// `[(current / base), current]`, using integer division.
    /// The probability is sampled from the inclusive range
    /// `[(current_probability / base), current_probability]`.
    ///
    /// Pass a positive `base`. A value of `1` preserves the sampled settings;
    /// larger values permit lower settings.
    ///
    /// The sampled values are passed through [`CountConstraints::new`],
    /// so the constructor may further reduce the sampled key count.
    /// Registered room mappings are reset to the entrance at the origin.
    /// The original constraints remain unchanged.
    ///
    /// # Panics
    ///
    /// Panics if `base` is zero or a floating-point sampling range is invalid.
    /// With overflow checks enabled, also panics if the sampled room count
    /// is less than two.
    fn randomized_from_self(
        &self,
        rng: &mut Pcg64Mcg,
        base: usize,
    ) -> Box<dyn DungeonConstraints<D>> {
        let max_spaces = rng.random_range((self.max_spaces / base)..=self.max_spaces);
        let max_keys = rng.random_range((self.max_keys / base)..=self.max_keys);
        let max_switches = rng.random_range((self.max_switches / base)..=self.max_switches);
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

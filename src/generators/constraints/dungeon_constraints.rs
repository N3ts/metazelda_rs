//! The interface for supplying spatial and placement rules to dungeon generators.
//!
//! [`DungeonConstraints`] describes potential rooms, their coordinates,
//! permitted connections, and placement restrictions. Generators consult
//! these rules while constructing a dungeon and evaluating its output.

// Godot Libraries
use godot::prelude::Vector2i;
use rand_pcg::Pcg64Mcg;

// Standard Libraries
use std::cell::RefCell;
use std::rc::Rc;

// Project Modules
use super::*;

/// Supplies configuration and placement rules for generating a dungeon.
///
/// The type parameter `D` identifies the dungeon representation accepted
/// by the final acceptance check.
///
/// # Potential rooms
///
/// Room IDs identify potential locations, including rooms that have not
/// been added to a dungeon. IDs returned as entrance or adjacency candidates
/// must have corresponding coordinates available through [`Self::get_coords`].
///
/// Implementations may discover and register potential rooms while answering
/// adjacency queries. An ID must continue to identify the same location
/// throughout generation.
///
/// # Generation rules
///
/// Counts describe the requested scope of generation. The generator determines
/// how those settings are used and which combinations it supports.
///
/// Adjacency describes where connections may be placed. Item-placement rules
/// describe whether a particular room can accommodate a symbol. The final
/// acceptance check evaluates requirements that depend on the assembled dungeon.
///
/// Providing constraints does not guarantee that a generator can produce
/// an acceptable dungeon.
pub trait DungeonConstraints<D>
where
    D: Dungeon,
{
    /// Returns the configured maximum number of rooms.
    ///
    /// A generator may use this as its target room count. Supported minimum
    /// values and whether fewer rooms are permitted depend on the generator.
    fn get_max_rooms(&self) -> usize;

    /// Returns the configured maximum number of progression keys.
    ///
    /// A generator may require exactly this many keys. Supported counts
    /// depend on the available rooms and the generation algorithm.
    fn get_max_keys(&self) -> usize;

    /// Returns the configured maximum number of switches.
    ///
    /// Returns `0` to disable switch placement. The generator determines
    /// how positive values are interpreted and how many switches it supports.
    fn get_max_switches(&self) -> usize;

    /// Returns potential room IDs that may serve as the entrance.
    ///
    /// Supply at least one candidate when generation requires an entrance.
    /// Every returned ID must have coordinates available through
    /// [`Self::get_coords`].
    fn initial_rooms(&self) -> Vec<usize>;

    /// Returns weighted candidates for rooms adjacent to `id`.
    ///
    /// Each tuple contains a selection weight followed by a potential room ID:
    /// `(weight, room_id)`. Weights express relative preference rather than
    /// normalized probabilities.
    ///
    /// Return finite, nonnegative weights. A nonempty candidate list intended
    /// for weighted selection must contain at least one positive weight.
    ///
    /// `key_level` is the progression level being considered. Implementations
    /// may use it to restrict available neighbors. A value of `i32::MAX`
    /// requests adjacency without a finite key-level restriction.
    ///
    /// Candidates may already exist in the dungeon; the generator determines
    /// whether they are suitable for expansion or additional connections.
    /// Every returned ID must have coordinates available through
    /// [`Self::get_coords`].
    ///
    /// Mutable access allows implementations to update internal state while
    /// resolving adjacency, such as stored room mappings or reference handles.
    fn get_adjacent_rooms(&mut self, id: usize, key_level: i32) -> Vec<(f64, usize)>;

    /// Returns the probability used when considering an additional connection
    /// between `id` and `next_id`.
    ///
    /// Return a finite value within `[0.0, 1.0]`. A value of `0.0` disables
    /// connections governed by this probability; `1.0` always passes the
    /// probability check.
    ///
    /// Other placement and progression rules may still prevent a connection.
    /// The generator implementation determines which candidate connections use
    /// this check.
    fn edge_graphify_probability(&self, id: usize, next_id: usize) -> f64;

    /// Returns the grid coordinates occupied by the potential room `id`.
    ///
    /// Return at least one coordinate. Multiple coordinates describe a room
    /// occupying more than one grid cell.
    ///
    /// Coordinates must be available for IDs supplied by
    /// [`Self::initial_rooms`] and [`Self::get_adjacent_rooms`].
    fn get_coords(&self, id: usize) -> Vec<Vector2i>;

    /// Returns whether the assembled dungeon satisfies these acceptance rules.
    ///
    /// Use this check for requirements that depend on the completed layout
    /// rather than an individual placement decision.
    ///
    /// Returning `true` approves the dungeon under these rules. A generator
    /// may perform additional validation before reporting success.
    ///
    /// Implementations should inspect the dungeon without modifying it.
    fn is_acceptable(&self, dungeon: &Rc<RefCell<D>>) -> bool;

    /// Returns whether potential room `id` can accommodate the supplied symbol.
    ///
    /// This checks placement suitability without placing the symbol.
    /// The generator is responsible for checking existing room contents
    /// and other progression requirements.
    fn room_can_fit_item(&self, id: usize, symbol: &Symbol) -> bool;

    /// Creates an owned copy of these constraints behind the trait interface.
    ///
    /// The copy should preserve the configuration and registered room mappings.
    /// Subsequent changes to either constraints object should not alter the
    /// other's configuration or mappings.
    fn from_self(&self) -> Box<dyn DungeonConstraints<D>>;

    /// Creates a randomized variation of these constraints.
    ///
    /// Uses `rng` as the source of randomness and `base` as an
    /// implementation-defined randomization parameter.
    ///
    /// Implementations define which settings vary, their allowed ranges,
    /// whether room mappings are preserved, and which `base` values are valid.
    /// The original constraints remain unchanged.
    fn randomized_from_self(
        &self,
        rng: &mut Pcg64Mcg,
        base: usize,
    ) -> Box<dyn DungeonConstraints<D>>;
}

//! Rules and configuration supplied to dungeon generators.
//!
//! [`DungeonConstraints`](crate::generators::constraints::DungeonConstraints)
//! describes the room locations and placement rules available to a generator.
//! Its methods provide:
//!
//! - Room, key, and switch counts.
//! - Candidate entrance rooms and weighted adjacency choices.
//! - Grid coordinates associated with room IDs.
//! - Item-placement restrictions and dungeon acceptance criteria.
//! - Probabilities for adding connections between neighboring rooms.
//!
//! Constraints describe potential rooms, including locations not yet present
//! in the generated dungeon. The generator uses these rules to select rooms,
//! place progression elements, and evaluate its output.
//!
//! [`CountConstraints`](crate::generators::constraints::CountConstraints)
//! provides a cardinal-grid implementation configured through room, key,
//! and switch counts and a connection probability.
//! Implement [`DungeonConstraints`](crate::generators::constraints::DungeonConstraints)
//! to supply different spatial or placement rules.
//!
//! The interpretation of individual settings depends on the generator using
//! them. Constraints alone do not guarantee that generation will succeed.

mod count_constraints;
mod dungeon_constraints;

use crate::dungeon::{Dungeon, Symbol};

pub use count_constraints::CountConstraints;
pub use dungeon_constraints::DungeonConstraints;

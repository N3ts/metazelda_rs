//! Procedural dungeon generation and its configuration interfaces.
//!
//! [`DungeonGenerator`](crate::generators::DungeonGenerator) defines the
//! generation lifecycle: generating a dungeon, obtaining shared access
//! to it, and taking ownership of the result.
//!
//! Generators work with a [`Dungeon`](crate::dungeon::Dungeon)
//! implementation to store and connect rooms. The
//! [`DungeonConstraints`](crate::generators::constraints::DungeonConstraints)
//! interface supplies generation rules, including room candidates, spatial
//! coordinates, item-placement restrictions, and acceptance criteria.
//!
//! # Standard generator
//!
//! [`MZDungeonGenerator`](crate::generators::implementations::MZDungeonGenerator)
//! builds a dungeon with ordered key progression, a boss, an optional goal,
//! and optional switch-controlled connections. It also assigns room
//! intensity values and can add connections beyond the initial generation
//! tree.
//!
//! [`CountConstraints`](crate::generators::constraints::CountConstraints)
//! provides a starting configuration based on room, key, and switch counts
//! on a cardinal grid.
//!
//! # Errors
//!
//! Generation and result-access operations return
//! [`DungeonGeneratorError`](crate::generators::error::DungeonGeneratorError).
//! The [`error`](crate::generators::error) module also exposes errors
//! describing failures in individual generation stages.
//!
//! # Extending generation
//!
//! Implement [`DungeonGenerator`](crate::generators::DungeonGenerator) to
//! provide another generation algorithm. Implement
//! [`DungeonConstraints`](crate::generators::constraints::DungeonConstraints)
//! to customize the rules supplied to generators that support that interface.

// Standard Library
use std::fmt::{Debug, Formatter};

/// Error types for generation and access to generated dungeons.
pub mod error;

/// Interfaces and implementations for configuring dungeon generation.
///
/// Constraints describe available room locations, adjacency, item placement,
/// generation counts, and acceptance rules.
pub mod constraints;
mod dungeon_generator;
mod mz_dungeon_generator;

/// Concrete dungeon generation algorithms.
pub mod implementations {
    pub use super::mz_dungeon_generator::MZDungeonGenerator;
}
pub use dungeon_generator::DungeonGenerator;

/// Default retry and intensity parameters used by the standard generator.
pub mod constants {
    pub use super::mz_dungeon_generator::{
        INTENSITY_EASE_OFF, INTENSITY_GROWTH_JITTER, MAX_RETRIES,
    };
}

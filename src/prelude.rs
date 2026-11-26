//! Convenient imports for dungeon generation and dungeon data types.
//!
//! Import this module's contents to bring the dungeon and generator traits,
//! their standard implementations, and the core room and progression types
//! into scope:
//!
//! ```
//! use metazelda_rs::prelude::*;
//!
//! let dungeon = MZDungeon::new();
//! assert_eq!(dungeon.room_count(), 0);
//! ```
//!
//! Constraints, constants, errors, Godot resources, and random-number
//! utilities are grouped into submodules. Import their contents separately
//! when needed:
//!
//! ```
//! use metazelda_rs::prelude::*;
//! use metazelda_rs::prelude::generator_constraints::CountConstraints;
//! use metazelda_rs::prelude::constants::symbols::START;
//!
//! let constraints = CountConstraints::new(30, 3, 0, 0.2);
//! let entrance = Symbol::new(START);
//!
//! assert!(entrance.is_start());
//! ```
//!
//! A glob import of this module brings the submodule names into scope,
//! but does not recursively import their contents.

// Project Modules
pub use crate::dungeon::{
    implementations::MZDungeon,
    Dungeon, Edge, Room, Symbol, {Condition, SwitchState},
};

pub use crate::generators::{implementations::MZDungeonGenerator, DungeonGenerator};

// Re-exports

/// Generation constraint interfaces and the standard count-based implementation.
pub mod generator_constraints {
    pub use crate::generators::constraints::{CountConstraints, DungeonConstraints};
}

/// Symbol identifiers, direction collections, and standard generator parameters.
pub mod constants {
    /// Numeric identifiers for special rooms, the switch, and switch requirements.
    ///
    /// Progression keys use nonnegative values rather than named constants.
    pub mod symbols {
        pub use crate::dungeon::{BOSS, GOAL, START, SWITCH, SWITCH_OFF, SWITCH_ON};
    }

    /// Ordered direction collections for cardinal, horizontal, and vertical movement.
    ///
    /// Collections ending in `_WITH_O` also include the no-movement direction.
    pub mod cardinals {
        pub use crate::utils::direction::{
            CARDINALS, CARDINALS_WITH_O, LEFT_RIGHT, LEFT_RIGHT_WITH_O, UP_DOWN, UP_DOWN_WITH_O,
        };
    }

    /// Default retry and intensity parameters for the standard dungeon generator.
    pub mod mz_generator {
        pub use crate::generators::constants::{
            INTENSITY_EASE_OFF, INTENSITY_GROWTH_JITTER, MAX_RETRIES,
        };
    }
}

/// Common generator errors and errors from individual generation stages.
#[allow(unused_imports)]
pub mod errors {
    pub use crate::generators::error::{mz_error::*, *};
}

/// Godot resource representations of dungeon data.
///
/// Conversion methods create snapshots of the Rust data. Creating these
/// resources requires an initialized Godot engine.
pub mod class_resources {
    pub use crate::dungeon::{
        implementations::MZDungeonRes, ConditionRes, EdgeRes, RoomRes, SymbolRes,
    };
}

/// Seeded random-number generation and slice-shuffling utilities.
///
/// Re-exports `Pcg64Mcg` from `rand_pcg` and `SeedableRng`, `Rng`,
/// `RngExt`, and `SliceRandom` from `rand`.
/// Use `SeedableRng` to initialize a generator from a seed and
/// `SliceRandom` to shuffle slices. Import `RngExt` for `random` and `random_range`.
pub mod rng {
    pub use rand::{seq::SliceRandom, Rng, RngExt, SeedableRng};
    pub use rand_pcg::Pcg64Mcg;
}

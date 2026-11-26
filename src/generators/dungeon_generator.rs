//! The common interface for generating and retrieving dungeons.
//!
//! [`DungeonGenerator`] separates generation from access to its result.
//! Callers can obtain shared access to an available dungeon or take
//! ownership of it.

// Standard Libraries
use std::cell::RefCell;
use std::rc::Rc;

// Project Modules
use super::{error::DungeonGeneratorError, Debug};
use crate::dungeon::Dungeon;

/// An interface for generating a dungeon and retrieving its result.
///
/// The type parameter `D` specifies the dungeon representation produced
/// by the generator.
///
/// # Lifecycle
///
/// Call [`generate`](Self::generate) to attempt generation. After successful
/// generation, retrieve the result through either:
///
/// - [`get_dungeon`](Self::get_dungeon), which provides shared access.
/// - [`consume_dungeon`](Self::consume_dungeon), which transfers ownership.
///
/// Configuration, repeated generation, and the availability of output after
/// failed generation attempts depend on the implementation. An available dungeon
/// should not be treated as successfully generated unless generation succeeded.
///
/// # Shared ownership
///
/// Shared access uses [`Rc<RefCell<D>>`]. Cloning the returned `Rc` shares
/// the same dungeon rather than copying it. Changes through one reference
/// are visible through the others.
///
/// Release active `RefCell` borrows before requesting operations that need
/// conflicting access. Outstanding strong references may prevent the generator
/// from transferring ownership of its dungeon.
pub trait DungeonGenerator<D>: Debug
where
    D: Dungeon,
{
    /// Attempts to generate a dungeon using the generator's configuration.
    ///
    /// On success, makes the resulting dungeon available for retrieval.
    /// Implementations define whether repeated calls replace existing output
    /// and whether failed attempts retain, replace, or discard it.
    ///
    /// # Errors
    ///
    /// Returns an error if generation cannot complete according to the
    /// implementation's rules.
    fn generate(&mut self) -> Result<(), DungeonGeneratorError>;

    /// Returns shared access to an available dungeon.
    ///
    /// Does not transfer ownership away from the generator.
    /// The returned reference permits changes to the shared dungeon through
    /// its `RefCell`.
    ///
    /// Availability alone does not establish that the most recent generation
    /// attempt succeeded.
    ///
    /// # Errors
    ///
    /// Returns an error if no dungeon is available.
    fn get_dungeon(&self) -> Result<Rc<RefCell<D>>, DungeonGeneratorError>;

    /// Takes ownership of an available dungeon.
    ///
    /// On success, removes the dungeon from the generator and returns it
    /// as an owned value. This consumes the stored result, not the generator
    /// itself.
    ///
    /// Release strong dungeon references obtained through
    /// [`Self::get_dungeon`] before requesting ownership.
    /// Implementations define whether the dungeon remains available when
    /// ownership transfer fails.
    ///
    /// # Errors
    ///
    /// Returns an error if no dungeon is available or ownership cannot
    /// be transferred, for example because other strong references remain.
    fn consume_dungeon(&mut self) -> Result<D, DungeonGeneratorError>;
}

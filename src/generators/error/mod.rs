//! Errors reported by dungeon generation and result-access operations.
//!
//! [`DungeonGeneratorError`](crate::generators::error::DungeonGeneratorError)
//! provides a common error type for generators.
//! It represents unavailable output, failed ownership transfer, and errors
//! wrapped from individual generator implementations.
//!
//! [`MZGeneratorError`](crate::generators::error::MZGeneratorError)
//! describes failures in the standard generator.
//! Other implementations can expose their own errors through
//! [`ConcreteDungeonGeneratorError`](crate::generators::error::ConcreteDungeonGeneratorError)
//! and [`DungeonGeneratorError::Upstream`](crate::generators::error::DungeonGeneratorError::Upstream).

/// Errors describing failures in the standard dungeon generator.
pub mod mz_error;

// Standard Libraries
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter, Result};

// Project Modules
pub use mz_error::*;

/// An owned, dynamically dispatched error from a generator implementation.
///
/// The contained error provides a name, a display message, and standard
/// error behavior. It cannot contain borrowed data with a non-static lifetime.
pub type DynDungeonGeneratorError = Box<dyn ConcreteDungeonGeneratorError + 'static>;

/// An error supplied by a generator implementation.
///
/// Implement this trait to wrap a custom error in
/// [`DungeonGeneratorError::Upstream`].
/// [`Display`] supplies the error message, while [`Self::get_error_name`]
/// supplies the name used to identify it in the wrapper's formatted output.
///
/// # Examples
///
/// ```
/// use std::fmt;
///
/// use metazelda_rs::generators::error::{
///     ConcreteDungeonGeneratorError, DungeonGeneratorError,
/// };
///
/// #[derive(Debug)]
/// struct LinearDungeonError;
///
/// impl fmt::Display for LinearDungeonError {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "Failed to generate linear dungeon!")
///     }
/// }
///
/// impl std::error::Error for LinearDungeonError {}
///
/// impl ConcreteDungeonGeneratorError for LinearDungeonError {
///     fn get_error_name(&self) -> String {
///         "LinearDungeonError".into()
///     }
/// }
///
/// let error = DungeonGeneratorError::Upstream(Box::new(LinearDungeonError));
///
/// assert_eq!(
///     error.to_string(),
///     "LinearDungeonError – Failed to generate linear dungeon!",
/// );
/// ```
pub trait ConcreteDungeonGeneratorError: Error + Debug + Display {
    /// Returns the name identifying this error in formatted wrapper output.
    ///
    /// The name should distinguish the error type or category from its
    /// descriptive message.
    fn get_error_name(&self) -> String;
}

/// A common error type for dungeon generation and access to its output.
///
/// Generator-specific errors are wrapped by [`Self::MZ`] or
/// [`Self::Upstream`]. Their underlying errors are available through
/// [`Error::source`].
///
/// Errors concerning availability or ownership transfer have no underlying
/// source. The availability of dungeon output after an error depends on
/// the generator implementation.
#[derive(Debug)]
pub enum DungeonGeneratorError {
    /// No dungeon is available for the requested operation.
    NoDungeonAvailable,

    /// Ownership of the stored dungeon could not be transferred because
    /// other strong references remain.
    ConsumationFailed,

    /// An error reported by the standard dungeon generator.
    MZ(MZGeneratorError),

    /// An error supplied by another generator implementation.
    Upstream(DynDungeonGeneratorError),
}

/// Formats an availability, ownership, or generator-specific error message.
///
/// Standard-generator errors are prefixed with `MZGenerator Error`.
/// Custom errors are prefixed with their
/// [`ConcreteDungeonGeneratorError::get_error_name`] value.
impl Display for DungeonGeneratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDungeonAvailable => write!(f, "No dungeon available!"),
            Self::ConsumationFailed => write!(
                f,
                "Failed to consume dungeon value. Strong count needs to be one"
            ),

            Self::MZ(e) => write!(f, "MZGenerator Error – {e}"),
            Self::Upstream(e) => write!(f, "{} – {e}", e.get_error_name()),
        }
    }
}

/// Exposes wrapped generator errors through the standard error chain.
///
/// [`DungeonGeneratorError::MZ`] and [`DungeonGeneratorError::Upstream`]
/// return their contained errors as sources. The other variants return `None`.
impl Error for DungeonGeneratorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::MZ(e) => Some(e),
            Self::Upstream(e) => Some(e.as_ref()),
            _ => None,
        }
    }
}

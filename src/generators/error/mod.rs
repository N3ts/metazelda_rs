pub mod mz_error;

// Standard Libraries
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter, Result};

// Project Modules
pub use mz_error::*;

pub type DynDungeonGeneratorError = Box<dyn ConcreteDungeonGeneratorError + 'static>;

pub trait ConcreteDungeonGeneratorError: Error + Debug + Display {
    fn get_error_name(&self) -> String;
}

// Generic Error Typer
#[derive(Debug)]
pub enum DungeonGeneratorError {
    NoDungeonAvailable,
    ConsumationFailed,
    MZ(MZGeneratorError),
    Upstream(DynDungeonGeneratorError),
}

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

impl Error for DungeonGeneratorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::MZ(e) => Some(e),
            Self::Upstream(e) => Some(e.as_ref()),
            _ => None,
        }
    }
}

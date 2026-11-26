//! Errors describing failures in the standard dungeon generator.
//!
//! [`MZGeneratorError`] groups errors from room placement, progression,
//! weighted selection, and final validation. Stage-specific enums provide
//! additional details.
//!
//! Conversion implementations wrap these errors in [`MZGeneratorError`]
//! and [`DungeonGeneratorError`] without changing their contents.

// Godot Libraries
use rand::seq::WeightError;

// Standard Libraries
use super::DungeonGeneratorError;

// Project Crates
use super::{Debug, Display, Formatter, Result};

/// An error from standard dungeon generation or access to its stored output.
///
/// Stage-specific variants contain details about the operation that failed.
/// Generation may retry these failures before returning an error to the caller.
///
/// Contained errors are available by matching variants. This type does not
/// expose them through [`std::error::Error::source`].
///
/// # Examples
///
/// ```
/// use metazelda_rs::generators::error::{
///     DungeonGeneratorError, MZGeneratorError, PlacingRoomsFailed,
/// };
///
/// let error: MZGeneratorError =
///     PlacingRoomsFailed::NopotentialParentFound.into();
///
/// assert!(matches!(
///     error,
///     MZGeneratorError::PlacingRoomsFailed(
///         PlacingRoomsFailed::NopotentialParentFound
///     )
/// ));
///
/// let wrapped: DungeonGeneratorError = error.into();
/// assert!(matches!(wrapped, DungeonGeneratorError::MZ(_)));
/// ```
#[derive(Debug)]
pub enum MZGeneratorError {
    /// No dungeon is available for the requested operation, or generation
    /// has exhausted its retry limit.
    ///
    /// This variant does not establish that the generator's stored output
    /// is empty; a failed attempt may leave partial output.
    NoDungeonAvailable,

    /// No unoccupied adjacent room could be selected for expansion.
    NoFreeEdgeAvailable,

    /// A weighted distribution could not be constructed from candidate weights.
    EdgeSelectionFailed(WeightError),

    /// No entrance candidates were supplied.
    ///
    /// Currently not returned by the standard generator: an empty entrance
    /// candidate list triggers an assertion instead.
    NoEntriesFound,

    /// The entrance room could not be retrieved after insertion.
    InitEntranceFailed {
        /// The ID selected for the entrance.
        id: usize,
    },

    /// Room placement could not continue.
    PlacingRoomsFailed(PlacingRoomsFailed),

    /// No suitable boss and optional goal placement could be selected.
    PlacingBossGoalRoomsFailed(PlacingBossGoalRoomsFailed),

    /// The switch or its controlled connections could not be placed.
    PlacingSwitchesFailed(PlacingSwitchesFailed),

    /// No eligible room was available for a progression key.
    PlacingKeysFailed {
        /// The zero-based key value being placed.
        ///
        /// Placement candidates belong to this key level so that the key
        /// can be obtained before entering the next level.
        key_level: usize,

        /// The number of rooms considered at that level before eligibility checks.
        room_count: usize,
    },

    /// The generated key count differs from the configured count.
    KeyCountNotEqualToMaxKeys {
        /// The number of generated key progression stages beyond the initial level.
        key_count: usize,

        /// The key count requested by the constraints.
        max_keys: usize,
    },

    /// Final acceptance or reverse-connection validation failed.
    AcceptabilityCheckFailed(AcceptabilityCheckFailed),
}

/// Formats the failure with stage-specific context and available details.
impl Display for MZGeneratorError {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::NoDungeonAvailable => write!(f, "No dungeon available!"),
            Self::NoFreeEdgeAvailable => write!(f, "No free edge available!"),
            Self::EdgeSelectionFailed(e) => write!(
                f,
                "Selecting a free Edge Failed due to weight distribution failure: {}",
                e
            ),
            Self::NoEntriesFound => write!(f, "No entries for initial rooms found!"),
            Self::InitEntranceFailed { id } => {
                write!(f, "Entrance could not be Initialized! id: {}", id)
            }
            Self::PlacingRoomsFailed(e) => write!(f, "Failed to place rooms: {}", e),
            Self::PlacingBossGoalRoomsFailed(e) => {
                write!(f, "Failed to place boss or goal rooms: {}", e)
            }
            Self::PlacingSwitchesFailed(e) => {
                write!(f, "Failed to place switches and switch locks: {}", e)
            }
            Self::PlacingKeysFailed {
                key_level,
                room_count,
            } => {
                write!(
                    f,
                    "Failed to place key at level: {}; room count: {}",
                    key_level, room_count
                )
            }
            Self::KeyCountNotEqualToMaxKeys {
                key_count,
                max_keys,
            } => write!(
                f,
                "Key count != maximum amount of keys. key_count: {}; max_keys: {}",
                key_count, max_keys
            ),
            Self::AcceptabilityCheckFailed(e) => write!(
                f,
                "Dungeon failed own acceptability check, for given parameters: {}",
                e
            ),
        }
    }
}

/// Implements the standard error interface without exposing contained errors
/// through `source()`.
impl std::error::Error for MZGeneratorError {}

/// Wraps a standard-generator error in [`DungeonGeneratorError::MZ`].
impl From<MZGeneratorError> for DungeonGeneratorError {
    fn from(e: MZGeneratorError) -> Self {
        DungeonGeneratorError::MZ(e)
    }
}

/// Wraps a weighted-selection error in [`MZGeneratorError::EdgeSelectionFailed`].
impl From<WeightError> for MZGeneratorError {
    fn from(e: WeightError) -> Self {
        MZGeneratorError::EdgeSelectionFailed(e)
    }
}

/// A failure while growing the dungeon's room layout.
#[derive(Debug)]
pub enum PlacingRoomsFailed {
    /// Adjusting the target number of rooms per lock reduced it to zero.
    ///
    /// The room-placement strategy cannot continue with that target.
    RoomsPerLockZero,

    /// No existing room had an available adjacent location for expansion.
    NopotentialParentFound,
}

/// Formats the reason room placement could not continue.
///
/// The message for `RoomsPerLockZero` suggests disabling boss locking,
/// although the variant itself only establishes that the target reached zero.
impl Display for PlacingRoomsFailed {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::RoomsPerLockZero => {
                write!(f, "Have you forgotten to disable boss-locking?")
            }
            Self::NopotentialParentFound => {
                write!(f, "No viable parent rooms were found for another room!")
            }
        }
    }
}

/// Implements the standard error interface with no underlying source.
impl std::error::Error for PlacingRoomsFailed {}

/// Wraps a room-placement failure in [`MZGeneratorError::PlacingRoomsFailed`].
impl From<PlacingRoomsFailed> for MZGeneratorError {
    fn from(e: PlacingRoomsFailed) -> Self {
        MZGeneratorError::PlacingRoomsFailed(e)
    }
}

/// A failure while selecting rooms for the boss and optional goal.
#[derive(Debug)]
pub enum PlacingBossGoalRoomsFailed {
    /// No room satisfied the placement requirements.
    ///
    /// With goal generation enabled, selection requires a suitable goal
    /// room and its boss-room parent. Otherwise, selection requires a
    /// suitable boss room.
    NoPotentialGoalRoomFound,
    NoPotentialBossRoomFound,
    RoomHasNoParent,
}

/// Formats the boss or goal placement failure.
///
/// The current message refers to a goal room even when separate goal
/// generation is disabled.
impl Display for PlacingBossGoalRoomsFailed {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::NoPotentialGoalRoomFound => {
                write!(f, "No potential goal room was found in the dungeon!")
            }
            Self::NoPotentialBossRoomFound => {
                write!(f, "No potential boss room was found in the dungeon!")
            }
            Self::RoomHasNoParent => {
                write!(f, "Room has no parent!")
            }
        }
    }
}

/// Implements the standard error interface with no underlying source.
impl std::error::Error for PlacingBossGoalRoomsFailed {}

/// Wraps a boss or goal placement failure in
/// [`MZGeneratorError::PlacingBossGoalRoomsFailed`].
impl From<PlacingBossGoalRoomsFailed> for MZGeneratorError {
    fn from(e: PlacingBossGoalRoomsFailed) -> Self {
        MZGeneratorError::PlacingBossGoalRoomsFailed(e)
    }
}

/// A failure while placing a switch and switch-controlled connections.
#[derive(Debug)]
pub enum PlacingSwitchesFailed {
    /// No suitable branching room was found on the parent-chain route
    /// from the goal or boss toward the entrance.
    ///
    /// The standard generator returns this error immediately when no branch
    /// root is found, rather than completing the remaining local attempts.
    NoBranchRootSet {
        /// The one-based local attempt number.
        attempt: usize,

        /// The configured local attempt limit for switch placement.
        attempts: usize,
    },

    /// The local switch-placement attempt limit was exhausted.
    UsedUpAttempts {
        /// The number of local attempts permitted.
        attempts: usize,
    },
}

/// Formats the switch-placement failure and its local attempt information.
///
/// The current message for `NoBranchRootSet` refers to a goal room,
/// although the failure concerns selection of a branching room.
impl Display for PlacingSwitchesFailed {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::NoBranchRootSet { attempt, attempts } => {
                write!(
                    f,
                    "No potential goal room was found in the dungeon! Attempt: {}/{}",
                    attempt, attempts
                )
            }
            Self::UsedUpAttempts { attempts } => write!(
                f,
                "Used up all {} attempts to place a switch and it's locks",
                attempts
            ),
        }
    }
}

/// Implements the standard error interface with no underlying source.
impl std::error::Error for PlacingSwitchesFailed {}

/// Wraps a switch-placement failure in [`MZGeneratorError::PlacingSwitchesFailed`].
impl From<PlacingSwitchesFailed> for MZGeneratorError {
    fn from(e: PlacingSwitchesFailed) -> Self {
        MZGeneratorError::PlacingSwitchesFailed(e)
    }
}

/// A failure during final constraint or reverse-connection checks.
///
/// These checks do not independently solve the dungeon's key-and-switch
/// progression.
#[derive(Debug)]
pub enum AcceptabilityCheckFailed {
    /// The constraints rejected the assembled dungeon.
    ///
    /// The optional string supplies additional diagnostic information.
    /// The standard generator currently supplies `None`.
    ConstraintCheckFailed(Option<String>),

    /// A directed connection has no corresponding reverse connection.
    MissingBackEdge {
        /// The source room of the existing forward connection.
        room_id: usize,

        /// The destination room that lacks a connection back to the source.
        neighbor_id: usize,
    },
}

/// Formats the rejected constraint check or missing reverse connection.
///
/// Includes the optional constraint message when supplied.
impl Display for AcceptabilityCheckFailed {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::ConstraintCheckFailed(msg) => match msg {
                Some(m) => write!(f, "Failed the check for the dungeons constraints!\n{}", m),
                None => write!(f, "Failed the check for the dungeons constraints!"),
            },
            Self::MissingBackEdge {
                room_id,
                neighbor_id,
            } => write!(
                f,
                "Missing back edge from:{} <-> to:{}",
                room_id, neighbor_id
            ),
        }
    }
}

/// Implements the standard error interface with no underlying source.
impl std::error::Error for AcceptabilityCheckFailed {}

/// Wraps an acceptance failure in [`MZGeneratorError::AcceptabilityCheckFailed`].
impl From<AcceptabilityCheckFailed> for MZGeneratorError {
    fn from(e: AcceptabilityCheckFailed) -> Self {
        MZGeneratorError::AcceptabilityCheckFailed(e)
    }
}

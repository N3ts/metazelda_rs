// Godot Libraries
use rand::seq::WeightError;

// Standard Libraries
use super::DungeonGeneratorError;

// Project Crates
use super::{Debug, Display, Formatter, Result};

/// Error Type for MZDungeonGenerator
#[derive(Debug)]
pub enum MZGeneratorError {
    NoDungeonAvailable,
    NoFreeEdgeAvailable,
    EdgeSelectionFailed(WeightError),
    NoEntriesFound,
    InitEntranceFailed { id: usize },
    PlacingRoomsFailed(PlacingRoomsFailed),
    PlacingBossGoalRoomsFailed(PlacingBossGoalRoomsFailed),
    PlacingSwitchesFailed(PlacingSwitchesFailed),
    PlacingKeysFailed { key_level: usize, room_count: usize },
    KeyCountNotEqualToMaxKeys { key_count: usize, max_keys: usize },
    AcceptabilityCheckFailed(AcceptabilityCheckFailed),
}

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

impl std::error::Error for MZGeneratorError {}

impl From<MZGeneratorError> for DungeonGeneratorError {
    fn from(e: MZGeneratorError) -> Self {
        DungeonGeneratorError::MZ(e)
    }
}

impl From<WeightError> for MZGeneratorError {
    fn from(e: WeightError) -> Self {
        MZGeneratorError::EdgeSelectionFailed(e)
    }
}

/// Error implementation for failinf to place rooms in a dungeon:
#[derive(Debug)]
pub enum PlacingRoomsFailed {
    RoomsPerLockZero,
    NopotentialParentFound,
}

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

impl std::error::Error for PlacingRoomsFailed {}

impl From<PlacingRoomsFailed> for MZGeneratorError {
    fn from(e: PlacingRoomsFailed) -> Self {
        MZGeneratorError::PlacingRoomsFailed(e)
    }
}

/// Error implementation for failin to place boss or goal rooms in a dungeon:
#[derive(Debug)]
pub enum PlacingBossGoalRoomsFailed {
    NoPotentialGoalRoomFound,
    NoPotentialBossRoomFound,
    RoomHasNoParent,
}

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

impl std::error::Error for PlacingBossGoalRoomsFailed {}

impl From<PlacingBossGoalRoomsFailed> for MZGeneratorError {
    fn from(e: PlacingBossGoalRoomsFailed) -> Self {
        MZGeneratorError::PlacingBossGoalRoomsFailed(e)
    }
}

/// Error implementation for failin to switches and their lock in a dungeon:
#[derive(Debug)]
pub enum PlacingSwitchesFailed {
    NoBranchRootSet { attempt: usize, attempts: usize },
    UsedUpAttempts { attempts: usize },
}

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

impl std::error::Error for PlacingSwitchesFailed {}

impl From<PlacingSwitchesFailed> for MZGeneratorError {
    fn from(e: PlacingSwitchesFailed) -> Self {
        MZGeneratorError::PlacingSwitchesFailed(e)
    }
}

/// Error implementation for failing the acceptability check for the dungeon parameters
#[derive(Debug)]
pub enum AcceptabilityCheckFailed {
    ConstraintCheckFailed(Option<String>),
    MissingBackEdge { room_id: usize, neighbor_id: usize },
}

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

impl std::error::Error for AcceptabilityCheckFailed {}

impl From<AcceptabilityCheckFailed> for MZGeneratorError {
    fn from(e: AcceptabilityCheckFailed) -> Self {
        MZGeneratorError::AcceptabilityCheckFailed(e)
    }
}

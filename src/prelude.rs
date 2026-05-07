// Project Modules
pub use crate::dungeon::{
    implementations::MZDungeon,
    Dungeon, Edge, Room, Symbol, {Condition, SwitchState},
};

pub use crate::generators::{implementations::MZDungeonGenerator, DungeonGenerator};

// Re-exports
pub mod generator_constraints {
    pub use crate::generators::constraints::{CountConstraints, DungeonConstraints};
}

pub mod constants {
    pub mod symbols {
        pub use crate::dungeon::{BOSS, GOAL, START, SWITCH, SWITCH_OFF, SWITCH_ON};
    }

    pub mod cardinals {
        pub use crate::utils::direction::{
            CARDINALS, CARDINALS_WITH_O, LEFT_RIGHT, LEFT_RIGHT_WITH_O, UP_DOWN, UP_DOWN_WITH_O,
        };
    }

    pub mod mz_generator {
        pub use crate::generators::constants::{
            INTENSITY_EASE_OFF, INTENSITY_GROWTH_JITTER, MAX_RETRIES,
        };
    }
}

#[allow(unused_imports)]
pub mod errors {
    pub use crate::generators::error::{mz_error::*, *};
}

pub mod class_resources {
    pub use crate::dungeon::{
        implementations::MZDungeonRes, ConditionRes, EdgeRes, RoomRes, SymbolRes,
    };
}

pub mod rng {
    pub use rand::{rngs::SmallRng, seq::SliceRandom, Rng, SeedableRng};
}

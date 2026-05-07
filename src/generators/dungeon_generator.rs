// Standard Libraries
use std::cell::RefCell;
use std::rc::Rc;

// Project Modules
use super::{Debug, error::DungeonGeneratorError};
use crate::dungeon::Dungeon;

pub trait DungeonGenerator<D>: Debug
where
    D: Dungeon,
{
    fn generate(&mut self) -> Result<(), DungeonGeneratorError>;
    fn get_dungeon(&self) -> Result<Rc<RefCell<D>>, DungeonGeneratorError>;
    fn consume_dungeon(&mut self) -> Result<D, DungeonGeneratorError>;
}

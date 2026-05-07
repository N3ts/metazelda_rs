// Standard Libraries
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt::{Debug, Display, Formatter, Result};
use std::rc::{Rc, Weak};

// Godot Crates
use godot::prelude::Rect2i;

// Project Modules
mod condition;
mod edge;
mod mz_dungeon;
mod room;
mod symbol;

pub use condition::*;
pub use edge::*;
pub use room::*;
pub use symbol::*;

pub mod implementations {
    pub use super::mz_dungeon::*;
}

pub trait Dungeon {
    fn new() -> Self
    where
        Self: Sized;
    fn get_rooms_strong(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;
    fn get_rooms(&self) -> Box<dyn Iterator<Item = Weak<RefCell<Room>>> + '_>;
    fn get_leaf_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;
    fn get_item_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;
    fn get_key_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;
    fn get_key_rooms_mapped(&self) -> HashMap<i32, Rc<RefCell<Room>>>;
    fn room_count(&self) -> usize;
    fn get_highest_key_value(&self) -> i32;
    fn get_room(&self, id: usize) -> Option<Rc<RefCell<Room>>>;
    fn add_room(&mut self, room: Rc<RefCell<Room>>);
    fn remove_room(
        &mut self,
        id: usize,
    ) -> (
        Option<Rc<RefCell<Room>>>,
        Vec<Rc<RefCell<Room>>>,
        Option<Symbol>,
    );
    fn get_item_count(&self) -> i32;
    fn link_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);
    fn unlink_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);
    fn link(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);
    fn unlink(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);
    fn link_one_way_conditionally(
        &mut self,
        room1: &Rc<RefCell<Room>>,
        room2: &Rc<RefCell<Room>>,
        cond: &Option<Symbol>,
    );
    fn link_conditionally(
        &mut self,
        room1: &Rc<RefCell<Room>>,
        room2: &Rc<RefCell<Room>>,
        cond: &Option<Symbol>,
    );
    fn rooms_are_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool
    where
        Self: Sized;
    fn rooms_are_double_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool
    where
        Self: Sized;
    fn find_start(&self) -> Option<Rc<RefCell<Room>>>;
    fn find_boss(&self) -> Option<Rc<RefCell<Room>>>;
    fn find_goal(&self) -> Option<Rc<RefCell<Room>>>;
    fn find_switch(&self) -> Option<Rc<RefCell<Room>>>;
    fn get_extent_bounds(&mut self) -> Rect2i;
    fn get_manhattan_diameter(&mut self) -> i32;
    fn order_rooms_by_item(a: &Rc<RefCell<Room>>, b: &Rc<RefCell<Room>>) -> Ordering {
        let (item_a, item_b): (Option<Symbol>, Option<Symbol>) =
            (a.borrow().get_item(), b.borrow().get_item());

        match (item_a, item_b) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(sa), Some(sb)) => sa.get_value().cmp(&sb.get_value()),
        }
    }
}

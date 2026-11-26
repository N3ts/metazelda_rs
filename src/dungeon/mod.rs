//! Dungeon data types and the interface for storing and connecting rooms.
//!
//! [`Room`](crate::dungeon::Room) represents a room's spatial data, contents,
//! access requirements, generation hierarchy, and outgoing
//! [`Edge`](crate::dungeon::Edge) connections.
//! [`Symbol`](crate::dungeon::Symbol) identifies keys and special markers,
//! while [`Condition`](crate::dungeon::Condition) describes access
//! requirements.
//!
//! [`Dungeon`](crate::dungeon::Dungeon) defines operations for managing
//! rooms, their connections, and spatial measurements.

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

#[cfg(test)]
mod tests;

pub use condition::*;
pub use edge::*;
pub use room::*;
pub use symbol::*;

/// Concrete dungeon implementations and their Godot resource representations.
pub mod implementations {
    pub use super::mz_dungeon::*;
}

/// An interface for storing, querying, and connecting dungeon rooms.
///
/// Rooms are identified by unique IDs and shared through
/// [`Rc<RefCell<Room>>`]. Strong references keep rooms alive and permit
/// shared access to their data. Weak references allow access without
/// extending a room's lifetime.
///
/// Parent-child relationships describe the generation hierarchy.
/// Traversal connections are represented separately by directed edges.
/// Connection operations do not modify the generation hierarchy.
///
/// # Room identity
///
/// Each stored room must have a unique ID that remains consistent with
/// references to it. Callers should not change a stored room's ID without
/// updating the dungeon and any connections referring to that ID.
///
/// # Borrowing
///
/// Operations may borrow room data through `RefCell`. Callers must release
/// conflicting borrows before invoking operations that access the same rooms.
///
/// Iterator order and selection among multiple matching rooms are unspecified
/// unless an implementation documents otherwise.
///
/// # Examples
///
/// ```
/// use std::cell::RefCell;
/// use std::rc::Rc;
///
/// use godot::prelude::Vector2i;
/// use metazelda_rs::dungeon::{Condition, Dungeon, Room};
/// use metazelda_rs::dungeon::implementations::MZDungeon;
///
/// let mut dungeon = MZDungeon::new();
///
/// let first = Rc::new(RefCell::new(Room::new_from_coords(
///     0, Vector2i::new(0, 0), None, None, Condition::new(),
/// )));
/// let second = Rc::new(RefCell::new(Room::new_from_coords(
///     1, Vector2i::new(1, 0), None, None, Condition::new(),
/// )));
///
/// dungeon.add_room(first.clone());
/// dungeon.add_room(second.clone());
/// dungeon.link(&first, &second);
///
/// assert_eq!(dungeon.room_count(), 2);
/// assert!(MZDungeon::rooms_are_double_linked(&first, &second));
/// ```
pub trait Dungeon {
    /// Creates an empty dungeon.
    fn new() -> Self
    where
        Self: Sized;

    /// Returns an iterator borrowing strong references to all stored rooms.
    fn get_rooms_strong(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;

    /// Returns an iterator yielding weak references to all stored rooms.
    fn get_rooms(&self) -> Box<dyn Iterator<Item = Weak<RefCell<Room>>> + '_>;

    /// Returns an iterator over rooms without children in the generation hierarchy.
    fn get_leaf_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;

    /// Returns an iterator over rooms containing an item or special marker.
    fn get_item_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;

    /// Returns an iterator over rooms containing key symbols.
    fn get_key_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_>;

    /// Maps key symbol values to shared references to their containing rooms.
    fn get_key_rooms_mapped(&self) -> HashMap<i32, Rc<RefCell<Room>>>;

    /// Returns the number of stored rooms.
    fn room_count(&self) -> usize;

    /// Returns the highest key symbol value among room contents.
    fn get_highest_key_value(&self) -> i32;

    /// Returns a shared reference to the room identified by `id`.
    ///
    /// Returns `None` if the dungeon contains no room with that ID.
    fn get_room(&self, id: usize) -> Option<Rc<RefCell<Room>>>;

    /// Stores a shared reference to a room.
    fn add_room(&mut self, room: Rc<RefCell<Room>>);

    /// Removes a room from the dungeon and detaches its relationships
    /// with the remaining rooms.
    ///
    /// Returns its former parent, former children, and item, in that order.
    /// Returns `(None, Vec::new(), None)` if the ID is absent.
    fn remove_room(
        &mut self,
        id: usize,
    ) -> (
        Option<Rc<RefCell<Room>>>,
        Vec<Rc<RefCell<Room>>>,
        Option<Symbol>,
    );

    /// Returns the number of rooms containing an item or special marker.
    fn get_item_count(&self) -> i32;

    /// Creates or updates a directed connection from `room1` to `room2`
    /// without a symbol requirement.
    ///
    /// Both rooms should belong to this dungeon.
    fn link_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);

    /// Removes the directed connection from `room1` to `room2`, if present.
    ///
    /// Both rooms should belong to this dungeon.
    fn unlink_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);

    /// Creates or updates connections in both directions without symbol requirements.
    ///
    /// Both rooms should belong to this dungeon.
    fn link(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);

    /// Removes connections in both directions, if present.
    ///
    /// Both rooms should belong to this dungeon.
    fn unlink(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>);

    /// Creates or updates a directed connection from `room1` to `room2`
    /// with the supplied symbol requirement.
    ///
    /// Both rooms should belong to this dungeon. `cond` represents a key
    /// or switch-state requirement; `None` means no symbol requirement.
    fn link_one_way_conditionally(
        &mut self,
        room1: &Rc<RefCell<Room>>,
        room2: &Rc<RefCell<Room>>,
        cond: &Option<Symbol>,
    );

    /// Creates or updates connections in both directions with the same
    /// symbol requirement.
    ///
    /// Both rooms should belong to this dungeon. `cond` represents a key
    /// or switch-state requirement; `None` means no symbol requirement.
    fn link_conditionally(
        &mut self,
        room1: &Rc<RefCell<Room>>,
        room2: &Rc<RefCell<Room>>,
        cond: &Option<Symbol>,
    );

    /// Returns whether a direct connection exists in at least one direction.
    fn rooms_are_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool
    where
        Self: Sized;

    /// Returns whether direct connections exist in both directions.
    fn rooms_are_double_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool
    where
        Self: Sized;

    /// Returns a shared reference to a room marked as the entrance.
    ///
    /// Returns `None` if no matching room exists.
    fn find_start(&self) -> Option<Rc<RefCell<Room>>>;

    /// Returns a shared reference to a room marked as the boss.
    ///
    /// Returns `None` if no matching room exists.
    fn find_boss(&self) -> Option<Rc<RefCell<Room>>>;

    /// Returns a shared reference to a room marked as the goal.
    ///
    /// Returns `None` if no matching room exists.
    fn find_goal(&self) -> Option<Rc<RefCell<Room>>>;

    /// Returns a shared reference to a room containing the switch.
    ///
    /// Returns `None` if no matching room exists.
    fn find_switch(&self) -> Option<Rc<RefCell<Room>>>;

    /// Returns an axis-aligned rectangle enclosing all occupied room coordinates.
    fn get_extent_bounds(&mut self) -> Rect2i;

    /// Returns the greatest Manhattan distance between any two room centers.
    fn get_manhattan_diameter(&mut self) -> i32;

    /// Compares rooms by their items or special markers.
    ///
    /// The default implementation places rooms without items before rooms
    /// with items. Two rooms without items compare equal. Rooms with items
    /// are compared by ascending symbol value, including negative special
    /// values.
    ///
    /// # Panics
    ///
    /// The default implementation panics if either room is mutably borrowed.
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

//! The standard dungeon implementation and its Godot resource representation.
//!
//! [`MZDungeon`] stores shared rooms in an ordered map and implements
//! [`Dungeon`]. [`MZDungeonRes`] converts its data into a Godot resource.

// Standard Libraries
use std::collections::{BTreeMap, HashMap, HashSet};

// Godot Crates
use godot::{
    obj::NewGd,
    prelude::{Array, Base, Gd, GodotClass, Resource},
};

// Project Modules
use super::{room::*, symbol::*, Debug, Dungeon, Formatter, Rc, RefCell, Result, Weak};
use crate::utils::rect2i_ext::*;

/// The standard dungeon implementation, storing rooms in an ordered map.
///
/// Rooms are shared through [`Rc<RefCell<Room>>`]. Room iterators traverse
/// ascending internal map keys. Searches for special rooms return the first
/// match in that order.
///
/// # Room identifiers
///
/// Public room IDs use `usize`, but map keys use `i32`. IDs are cast without
/// range validation. Use unique IDs within `0..=i32::MAX` to avoid truncation
/// and collisions.
///
/// Changing a stored room's ID does not update its map key or connections
/// referring to it.
///
/// # Cached values
///
/// The dungeon records an item count, bounds, and Manhattan diameter.
/// Adding rooms updates these values incrementally. Removing a room marks
/// spatial measurements for recalculation when next requested.
///
/// Changes made directly through shared room references are not tracked.
/// Changing room contents can leave the item count stale, and moving rooms
/// can leave spatial measurements stale.
///
/// # Current spatial limitations
///
/// Incremental bounds start from an empty rectangle at the origin and can
/// therefore include the origin even when no room occupies it.
///
/// Diameter updates and full recalculation both use transformed room centers.
/// The first room initializes the extrema independently of its ID or position,
/// and full recalculation rebuilds them from the remaining rooms.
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
/// let room = Rc::new(RefCell::new(Room::new_from_coords(
///     4, Vector2i::new(0, 0), None, None, Condition::new(),
/// )));
/// dungeon.add_room(room);
///
/// // Cloning the dungeon copies its rooms rather than sharing them.
/// let copy = dungeon.clone();
/// let original_room = dungeon.get_room(4).unwrap();
/// let copied_room = copy.get_room(4).unwrap();
///
/// assert!(!Rc::ptr_eq(&original_room, &copied_room));
/// assert_eq!(copied_room.borrow().get_id(), 4);
/// ```
pub struct MZDungeon {
    /// Rooms indexed by their IDs cast to `i32`.
    rooms: BTreeMap<i32, Rc<RefCell<Room>>>,

    /// Recorded number of rooms containing an item or special marker.
    item_count: i32,

    /// Cached axis-aligned bounds of occupied grid cells.
    bounds: Rect2i,

    /// Minimum and maximum transformed `u = x + y` values, stored as `(min, max)`.
    min_max_u: Vector2i,

    /// Minimum and maximum transformed `v = x - y` values, stored as `(min, max)`.
    min_max_v: Vector2i,

    /// Cached greatest Manhattan distance between room centers.
    manhattan_diameter: i32,

    /// Whether spatial measurements require full recalculation.
    is_dirty: bool,
}

impl MZDungeon {
    /// Removes and returns a room from the map without detaching its relationships.
    ///
    /// Decrements the recorded item count if the room currently contains an item
    /// or special marker, and marks spatial measurements for recalculation.
    ///
    /// Parent-child references and traversal connections remain unchanged.
    /// Use [`Dungeon::remove_room`] when the room should also be detached from
    /// the remaining dungeon.
    ///
    /// Returns `None` if the internal map key is absent.
    ///
    /// # Panics
    ///
    /// Panics if the removed room is mutably borrowed when its contents are checked.
    pub fn remove_from_map(&mut self, id: &i32) -> Option<Rc<RefCell<Room>>> {
        if let Some(removed) = self.rooms.remove(id) {
            if !removed.borrow().is_itemless() {
                self.item_count -= 1;
            }
            self.is_dirty = true;

            Some(removed)
        } else {
            None
        }
    }

    /// Returns a set containing the first occupied coordinate of each room.
    ///
    /// For rooms occupying multiple coordinates, only `coords()[0]` is included.
    /// Duplicate coordinates appear once in the returned set.
    ///
    /// # Panics
    ///
    /// Panics if a room is mutably borrowed or has no coordinates.
    pub fn get_all_room_coords(&self) -> HashSet<Vector2i> {
        let rooms: Vec<&Rc<RefCell<Room>>> = self.get_rooms_strong().collect();
        let mut coords: HashSet<Vector2i> = HashSet::with_capacity(rooms.len());

        // only need top left coord
        for room in rooms {
            let c: Vector2i = room.borrow().coords()[0];
            coords.insert(c);
        }

        coords
    }

    /// Returns one greater than the highest room ID, using saturating addition.
    ///
    /// Returns `1` for an empty dungeon. Existing gaps are not reused.
    /// If the highest ID is `usize::MAX`, returns that same value.
    ///
    /// The result is not checked against the internal map's `i32` key range.
    ///
    /// # Panics
    ///
    /// Panics if a room is mutably borrowed when its ID is read.
    pub fn get_next_id(&self) -> usize {
        let mut current: usize = 0;

        for room in self.rooms.values() {
            let id: usize = room.borrow().get_id();
            if id >= current {
                current = id;
            }
        }
        current = current.saturating_add(1);

        current
    }
}

/// Implements dungeon operations using ordered room storage.
///
/// Linking and unlinking require the supplied room references themselves
/// to be stored in the dungeon. Matching room IDs alone are insufficient.
///
/// Operations and iterator filters borrow room data through `RefCell` and
/// can panic if an existing borrow conflicts with the required access.
impl Dungeon for MZDungeon {
    /// Creates an empty dungeon with zeroed counts and spatial caches.
    fn new() -> Self {
        Self {
            rooms: BTreeMap::new(),
            item_count: 0,
            bounds: Rect2i::new(Vector2i::new(0, 0), Vector2i::new(0, 0)),
            min_max_u: Vector2i::new(0, 0),
            min_max_v: Vector2i::new(0, 0),
            manhattan_diameter: 0,
            is_dirty: false,
        }
    }

    /// Returns the recorded item count without inspecting current room contents.
    ///
    /// Direct changes through [`Room::set_item`] or [`Room::remove_item`]
    /// do not update this count.
    fn get_item_count(&self) -> i32 {
        self.item_count
    }

    /// Iterates over strong room references in ascending internal map-key order.
    fn get_rooms_strong(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(self.rooms.values())
    }

    /// Yields weak room references in ascending internal map-key order.
    fn get_rooms(&self) -> Box<dyn Iterator<Item = Weak<RefCell<Room>>> + '_> {
        Box::new(self.rooms.values().map(Rc::downgrade))
    }

    /// Iterates over rooms without hierarchy children, preserving map order.
    fn get_leaf_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(
            self.rooms
                .values()
                .filter(|r| r.borrow().children().is_empty()),
        )
    }

    /// Iterates over rooms with items or special markers, preserving map order.
    fn get_item_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(
            self.rooms
                .values()
                .filter(|r| r.borrow().get_item().is_some()),
        )
    }

    /// Iterates over rooms with nonnegative key symbols, preserving map order.
    fn get_key_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(
            self.rooms
                .values()
                .filter(|r| r.borrow().get_item().is_some_and(|i| i.get_value() >= 0)),
        )
    }

    /// Maps key values to shared references to their containing rooms.
    ///
    /// If multiple rooms contain the same key value, retains the room with
    /// the lowest internal map key.
    fn get_key_rooms_mapped(&self) -> HashMap<i32, Rc<RefCell<Room>>> {
        let mut key_rooms: Vec<Rc<RefCell<Room>>> = self.get_key_rooms().cloned().collect();
        let mut map: HashMap<i32, Rc<RefCell<Room>>> = HashMap::with_capacity(key_rooms.len());

        while let Some(room) = key_rooms.pop() {
            let val: i32 = room.borrow().get_item().unwrap().get_value();

            map.insert(val, room);
        }

        map
    }

    /// Returns the number of entries in the room map.
    fn room_count(&self) -> usize {
        self.rooms.len()
    }

    /// Returns the highest key value found in current room contents.
    ///
    /// Returns `-1` if no room contains a key. Does not inspect edge requirements.
    fn get_highest_key_value(&self) -> i32 {
        let mut key_level = -1;

        for r in self.get_key_rooms() {
            if let Some(item) = r.borrow().get_item() {
                key_level = key_level.max(item.get_value());
            };
        }

        key_level
    }

    /// Looks up a room using `id` cast to the internal `i32` map key.
    fn get_room(&self, id: usize) -> Option<Rc<RefCell<Room>>> {
        self.rooms.get(&(id as i32)).cloned()
    }

    /// Stores a room using its current ID cast to `i32`.
    ///
    /// Updates spatial measurements incrementally unless they are already
    /// marked for recalculation. Increments the recorded item count if the
    /// incoming room contains an item or special marker.
    /// When adding to an empty dungeon with clean caches, initializes diameter
    /// extrema from the new room's transformed center and sets the diameter to zero.
    ///
    /// An existing entry with the same map key is replaced without detaching
    /// its relationships or correcting its contribution to cached values.
    /// Callers must provide unique IDs.
    fn add_room(&mut self, room: Rc<RefCell<Room>>) {
        let id: usize = room.borrow().get_id();

        if !self.is_dirty {
            self.bounds = Self::expand_bounds(&room.borrow(), self.bounds);
            self.manhattan_diameter = Self::expand_manhattan_diameter(
                &room.borrow(),
                &mut self.min_max_u,
                &mut self.min_max_v,
                self.rooms.is_empty(),
            )
        }
        if !room.borrow().is_itemless() {
            self.item_count += 1;
        }

        self.rooms.insert(id as i32, room);
    }

    /// Removes a room, detaches its hierarchy, and removes incoming connections.
    ///
    /// Returns its former parent, children, and item. Children remain stored
    /// and become parentless. Returns `(None, Vec::new(), None)` if absent.
    ///
    /// Outgoing connections from the removed room to its former parent and
    /// children are removed. Other outgoing connections may remain observable
    /// through external references to the removed room.
    ///
    /// Updates the recorded item count and marks spatial measurements for
    /// recalculation.
    ///
    /// # Panics
    ///
    /// Panics on conflicting room borrows or if a referenced parent or child
    /// is not stored in this dungeon.
    fn remove_room(
        &mut self,
        id: usize,
    ) -> (
        Option<Rc<RefCell<Room>>>,
        Vec<Rc<RefCell<Room>>>,
        Option<Symbol>,
    ) {
        let id_int: i32 = id as i32;
        let mut out = (None, Vec::with_capacity(0), None);

        let Some(room_rc) = self.rooms.get(&id_int).cloned() else {
            return out;
        };

        // Set return value
        out = {
            let mut room = room_rc.borrow_mut();
            let parent: Option<Rc<RefCell<Room>>> = room.get_parent();
            let children: Vec<Rc<RefCell<Room>>> = room.children().to_vec();
            let item: Option<Symbol> = room.get_item();

            (parent, children, item)
        };

        // Unlink and remove references for this parent
        if let Some(parent_rc) = out.0.as_ref() {
            self.unlink(parent_rc, &room_rc);

            let mut parent = parent_rc.borrow_mut();
            parent.remove_child(room_rc.borrow().get_id());
            room_rc.borrow_mut().set_parent(None);
        }

        // Remove references for this parents children
        for child in out.1.iter() {
            self.unlink(&room_rc, child);

            child.borrow_mut().set_parent(None);
            room_rc.borrow_mut().remove_child(child.borrow().get_id());
        }

        let _ = self.remove_from_map(&id_int);

        for room in self.rooms.values() {
            room.borrow_mut().remove_edge(id);
        }

        out
    }

    /// Creates or updates the forward connection without a symbol requirement.
    ///
    /// # Panics
    ///
    /// Panics if either reference is not stored in the dungeon or a required
    /// room borrow conflicts with an existing borrow.
    fn link_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        self.link_one_way_conditionally(room1, room2, &None);
    }

    /// Removes the forward connection, leaving the reverse connection unchanged.
    ///
    /// # Panics
    ///
    /// Panics if either reference is not stored in the dungeon or a required
    /// room borrow conflicts with an existing borrow.
    fn unlink_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        // Analog zur Sicherheitslogik aus link_one_way_conditionally(): beide Rooms müssen
        // im Dungeon enthalten sein.
        assert!(
            self.rooms.values().any(|r| Rc::ptr_eq(r, room1))
                && self.rooms.values().any(|r| Rc::ptr_eq(r, room2))
        );

        let id2: usize = room2.borrow().get_id();
        room1.borrow_mut().remove_edge(id2);
    }

    /// Creates or updates both directions without symbol requirements.
    ///
    /// # Panics
    ///
    /// Panics if either reference is not stored in the dungeon or a required
    /// room borrow conflicts with an existing borrow.
    fn link(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        self.link_conditionally(room1, room2, &None);
    }

    /// Removes connections in both directions.
    ///
    /// # Panics
    ///
    /// Panics if either reference is not stored in the dungeon or a required
    /// room borrow conflicts with an existing borrow.
    fn unlink(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        self.unlink_one_way(room1, room2);
        self.unlink_one_way(room2, room1);
    }

    /// Creates or updates the forward connection with a copy of `cond`.
    ///
    /// # Panics
    ///
    /// Panics if either reference is not stored in the dungeon or a required
    /// room borrow conflicts with an existing borrow.
    fn link_one_way_conditionally(
        &mut self,
        room1: &Rc<RefCell<Room>>,
        room2: &Rc<RefCell<Room>>,
        cond: &Option<Symbol>,
    ) {
        assert!(
            self.rooms.values().any(|r| Rc::ptr_eq(r, room1))
                && self.rooms.values().any(|r| Rc::ptr_eq(r, room2))
        );

        let id2: usize = room2.borrow().get_id();
        room1.borrow_mut().set_edge(id2, cond.clone());
    }

    /// Creates or updates both directions with copies of `cond`.
    ///
    /// # Panics
    ///
    /// Panics if either reference is not stored in the dungeon or a required
    /// room borrow conflicts with an existing borrow.
    fn link_conditionally(
        &mut self,
        room1: &Rc<RefCell<Room>>,
        room2: &Rc<RefCell<Room>>,
        cond: &Option<Symbol>,
    ) {
        self.link_one_way_conditionally(room1, room2, cond);
        self.link_one_way_conditionally(room2, room1, cond);
    }

    // Todo: Assert that pointers of each room are equal to their respective entries in the
    // dungeons Map "rooms"

    /// Checks for an edge in either direction using the rooms' current IDs.
    ///
    /// Does not verify dungeon membership or evaluate requirements.
    ///
    /// # Panics
    ///
    /// Panics if either room is mutably borrowed.
    fn rooms_are_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool {
        let (r1, r2) = (room1.borrow(), room2.borrow());
        let (id1, id2): (usize, usize) = { (r1.get_id(), r2.get_id()) };

        r1.get_edge(id2).is_some() || r2.get_edge(id1).is_some()
    }

    /// Checks for edges in both directions using the rooms' current IDs.
    ///
    /// Does not verify dungeon membership or compare requirements.
    ///
    /// # Panics
    ///
    /// Panics if either room is mutably borrowed.
    fn rooms_are_double_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool {
        let (r1, r2) = (room1.borrow(), room2.borrow());
        let (id1, id2): (usize, usize) = { (r1.get_id(), r2.get_id()) };

        r1.get_edge(id2).is_some() && r2.get_edge(id1).is_some()
    }

    /// Returns the first entrance room in ascending internal map-key order.
    fn find_start(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_start())
            .cloned()
    }

    /// Returns the first boss room in ascending internal map-key order.
    fn find_boss(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_boss())
            .cloned()
    }

    /// Returns the first goal room in ascending internal map-key order.
    fn find_goal(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_goal())
            .cloned()
    }

    /// Returns the first switch room in ascending internal map-key order.
    fn find_switch(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_switch())
            .cloned()
    }

    /// Returns the cached diameter, recalculating spatial measurements if dirty.
    ///
    /// Uses transformed room centers for both incremental updates and full
    /// recalculation. Returns zero for an empty or single-room dungeon.
    /// Direct changes to room coordinates do not mark the cache dirty.
    fn get_manhattan_diameter(&mut self) -> i32 {
        self.clean();
        self.manhattan_diameter
    }

    /// Returns cached bounds, recalculating spatial measurements if dirty.
    ///
    /// Changes made directly to room coordinates do not mark the cache dirty.
    fn get_extent_bounds(&mut self) -> Rect2i {
        self.clean();
        self.bounds
    }
}

impl MZDungeon {
    /// Copies rooms and rebuilds hierarchy references between the copies.
    ///
    /// Preserves room IDs, edge targets, cached values, and the dirty flag.
    /// Expired parent references encountered in the original rooms are cleared.
    ///
    /// # Panics
    ///
    /// Panics on conflicting room borrows or if a referenced hierarchy room
    /// has no corresponding room in the copied dungeon.
    fn deep_clone(&self) -> Self {
        let mut room_clones: HashMap<usize, Rc<RefCell<Room>>> =
            HashMap::with_capacity(self.rooms.len());

        // Deep copy of each room without parent and children
        for orig_rc in self.rooms.values() {
            let orig = orig_rc.borrow();
            let clones: Rc<RefCell<Room>> = Rc::new(RefCell::new(orig.deep_clone_no_hierarchy()));

            room_clones.insert(orig.get_id(), clones);
        }

        // Relink rooms
        for orig_rc in self.rooms.values() {
            let (o_id, o_parent_id, o_child_ids) = {
                let mut orig = orig_rc.borrow_mut();
                let o_parent_id: Option<usize> =
                    orig.get_parent().as_ref().map(|p| p.borrow().get_id());
                let o_child_ids: Vec<usize> = orig
                    .children()
                    .iter()
                    .map(|c| c.borrow().get_id())
                    .collect();

                (orig.get_id(), o_parent_id, o_child_ids)
            };

            let copy_rc: Rc<RefCell<Room>> = room_clones[&o_id].clone();
            let mut copy_room = copy_rc.borrow_mut();

            copy_room.set_parent(o_parent_id.map(|pid| Rc::downgrade(&room_clones[&pid])));
            for cid in o_child_ids {
                copy_room.add_child(room_clones[&cid].clone());
            }
        }

        // Create tree map
        let mut copied_rooms: BTreeMap<i32, Rc<RefCell<Room>>> = BTreeMap::new();
        for (id, copy_rc) in room_clones {
            copied_rooms.insert(id as i32, copy_rc);
        }

        Self {
            rooms: copied_rooms,
            item_count: self.item_count,
            bounds: self.bounds,
            min_max_u: self.min_max_u,
            min_max_v: self.min_max_v,
            manhattan_diameter: self.manhattan_diameter,
            is_dirty: self.is_dirty,
        }
    }

    /// Recalculates bounds and diameter when spatial measurements are dirty.
    ///
    /// Rebuilds diameter extrema from the stored rooms and clears the dirty
    /// flag afterward. Does not refresh the item count.
    ///
    /// # Panics
    ///
    /// Panics if room borrows conflict. Diameter arithmetic can panic on
    /// integer overflow when overflow checks are enabled.
    fn clean(&mut self) {
        if self.is_dirty {
            self.bounds = Self::calc_bounds(&self.rooms);
            self.manhattan_diameter = Self::calc_manhattan_diameter(
                &self.rooms,
                &mut self.min_max_u,
                &mut self.min_max_v,
            );
            self.is_dirty = false;
        }
    }

    /// Expands existing bounds to include every grid cell occupied by `room`.
    ///
    /// Preserves the existing rectangle's extent, including any previously
    /// included empty space.
    fn expand_bounds(room: &Room, bounds: Rect2i) -> Rect2i {
        let mut left: i32 = bounds.left();
        let mut top: i32 = bounds.top();
        let mut right: i32 = bounds.right();
        let mut bottom: i32 = bounds.bottom();

        for coords in room.coords() {
            left = left.min(coords.x);
            top = top.min(coords.y);
            right = right.max(coords.x.saturating_add(1));
            bottom = bottom.max(coords.y.saturating_add(1));
        }

        Rect2i::from_extremes(left, top, right, bottom)
    }

    /// Calculates bounds enclosing all occupied grid cells.
    ///
    /// Returns an empty rectangle at the origin when no coordinates exist.
    ///
    /// # Panics
    ///
    /// Panics if a room is mutably borrowed. Bounds arithmetic can panic on
    /// integer overflow when overflow checks are enabled.
    fn calc_bounds(rooms: &BTreeMap<i32, Rc<RefCell<Room>>>) -> Rect2i {
        Rect2i::bounding_box(rooms.values().flat_map(|r| r.borrow().coords().clone()))
    }

    /// Updates transformed-center extrema and returns the Manhattan diameter.
    ///
    /// Uses `u = x + y` and `v = x - y` from [`Room::get_center_uv`].
    /// With `initialize_extrema` set, replaces both extrema pairs with the
    /// supplied room's values and returns zero. Initialization depends on
    /// whether this is the first sample, not on its ID or entrance marker.
    ///
    /// Otherwise, extends the existing extrema to include the room and returns
    /// the larger of the `u` and `v` spans. Existing extrema must describe the
    /// other rooms currently contributing to the diameter.
    ///
    /// # Panics
    ///
    /// Span subtraction can panic on integer overflow when checks are enabled.
    fn expand_manhattan_diameter(
        room: &Room,
        min_max_u: &mut Vector2i,
        min_max_v: &mut Vector2i,
        // First room passed from calc_manhattan_diameter(), not necessarily
        // start room!
        initialize_extrema: bool,
    ) -> i32 {
        let center_uv = room.get_center_uv();

        if initialize_extrema {
            *min_max_u = Vector2i::new(center_uv.x, center_uv.x);
            *min_max_v = Vector2i::new(center_uv.y, center_uv.y);
            return 0;
        }

        min_max_u.x = min_max_u.x.min(center_uv.x);
        min_max_u.y = min_max_u.y.max(center_uv.x);
        min_max_v.x = min_max_v.x.min(center_uv.y);
        min_max_v.y = min_max_v.y.max(center_uv.y);

        (min_max_u.y - min_max_u.x).max(min_max_v.y - min_max_v.x)
    }

    /// Calculates the greatest Manhattan distance between room centers.
    ///
    /// Rebuilds the supplied extrema using [`Self::expand_manhattan_diameter`].
    /// The first iterated room initializes both pairs, regardless of its ID
    /// or entrance marker. Subsequent rooms extend those extrema.
    /// Returns `0` for an empty or single-room collection.
    /// Both extrema pairs are reset to `(0, 0)` for an empty collection.
    ///
    /// # Panics
    ///
    /// Panics if a room is mutably borrowed. Arithmetic can panic on integer
    /// overflow when overflow checks are enabled.
    fn calc_manhattan_diameter(
        rooms: &BTreeMap<i32, Rc<RefCell<Room>>>,
        min_max_u: &mut Vector2i,
        min_max_v: &mut Vector2i,
    ) -> i32 {
        *min_max_u = Vector2i::new(0, 0);
        *min_max_v = Vector2i::new(0, 0);

        let mut diameter = 0;

        for (index, room) in rooms.values().enumerate() {
            diameter =
                Self::expand_manhattan_diameter(&room.borrow(), min_max_u, min_max_v, index == 0);
        }

        diameter
    }
}

/// Creates an independent copy of the rooms and their hierarchy.
///
/// Room data is copied into new `Rc<RefCell<Room>>` values. Parent and child
/// references point to copied rooms. Edge target IDs and cached values
/// are preserved.
///
/// # Panics
///
/// Panics on conflicting room borrows or hierarchy references to rooms
/// absent from the dungeon.
impl Clone for MZDungeon {
    fn clone(&self) -> Self {
        self.deep_clone()
    }
}

/// A Godot resource containing a snapshot of an [`MZDungeon`].
///
/// Rooms are represented by [`RoomRes`] resources. Relationships between
/// rooms use IDs rather than direct references to other room resources.
///
/// Exported properties are independent. Editing room resources does not
/// automatically update the resource's item count or bounds.
#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct MZDungeonRes {
    base: Base<Resource>,

    /// Room snapshots in ascending internal map-key order.
    #[export]
    pub rooms: Array<Gd<RoomRes>>,

    /// The dungeon's recorded item count at conversion time.
    ///
    /// May differ from current room contents if the source count was stale.
    #[export]
    pub item_count: i64,

    /// The dungeon's bounds reported at conversion time.
    #[export]
    pub bounds: Rect2i,
}

impl MZDungeonRes {
    /// Creates a Godot resource containing snapshots of the dungeon's rooms.
    ///
    /// Copies the recorded item count and obtains bounds through
    /// [`Dungeon::get_extent_bounds`], which may refresh spatial caches.
    /// Conversion does not repair stale item counts or detect direct room moves.
    ///
    /// Later changes to the dungeon do not update the resource.
    ///
    /// # Panics
    ///
    /// Requires an initialized Godot engine. Calling this method before
    /// Godot has initialized the extension can panic.
    ///
    /// Also panics on conflicting borrows of rooms or their hierarchy references.
    pub fn from_mz_dungeon(dungeon: &mut MZDungeon) -> Gd<Self> {
        let mut rooms: Array<Gd<RoomRes>> = Array::new();
        let mut resource = MZDungeonRes::new_gd();

        for room in dungeon.rooms.values() {
            rooms.push(&RoomRes::from_room(&room.borrow()));
        }

        {
            let mut d = resource.bind_mut();
            d.rooms = rooms;
            d.item_count = dungeon.get_item_count() as i64;
            d.bounds = dungeon.get_extent_bounds();
        }

        resource
    }
}

/// Formats the recorded item count, bounds, and room resources for diagnostics.
///
/// Formatting borrows room resources and their nested resources. It can panic
/// if a required resource is already mutably borrowed.
impl Debug for MZDungeonRes {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let mut rooms: String = String::from("");
        let bounds: String = format!(
            "\n\tPosition: {}\n\tSize: {}",
            self.bounds.position, self.bounds.size
        );

        for i in 0..self.rooms.len() {
            let room = self.rooms.at(i);
            rooms.push_str(&format!("\t {:?}\n", *room.bind()));
        }

        let format: String = format!(
            "Dungeon Data:\n  Item Count: {}\n  Bounds: {}\n  Rooms:\n{}",
            self.item_count, bounds, rooms
        );

        write!(f, "{}", format)
    }
}

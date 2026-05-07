// Standard Libraries
use std::collections::{BTreeMap, HashMap, HashSet};

// Godot Crates
use godot::{
    obj::NewGd,
    prelude::{Array, Base, Gd, GodotClass, Resource},
};

// Project Modules
use super::{Debug, Dungeon, Formatter, Rc, RefCell, Result, Weak, room::*, symbol::*};
use crate::utils::rect2i_ext::*;

pub struct MZDungeon {
    rooms: BTreeMap<i32, Rc<RefCell<Room>>>,
    item_count: i32,
    bounds: Rect2i,
    min_max_u: Vector2i,
    min_max_v: Vector2i,
    manhattan_diameter: i32,
    is_dirty: bool,
}

impl MZDungeon {
    // Removes a room from the dungeon map, but does not remove any edges or child relations of
    // this room.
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

impl Dungeon for MZDungeon {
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

    fn get_item_count(&self) -> i32 {
        self.item_count
    }

    fn get_rooms_strong(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(self.rooms.values())
    }

    fn get_rooms(&self) -> Box<dyn Iterator<Item = Weak<RefCell<Room>>> + '_> {
        Box::new(self.rooms.values().map(Rc::downgrade))
    }

    fn get_leaf_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(
            self.rooms
                .values()
                .filter(|r| r.borrow().children().is_empty()),
        )
    }

    fn get_item_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(
            self.rooms
                .values()
                .filter(|r| r.borrow().get_item().is_some()),
        )
    }

    fn get_key_rooms(&self) -> Box<dyn Iterator<Item = &Rc<RefCell<Room>>> + '_> {
        Box::new(
            self.rooms
                .values()
                .filter(|r| r.borrow().get_item().is_some_and(|i| i.get_value() >= 0)),
        )
    }

    /// Warning: This method assumes that each key value stored in a room is unique!
    fn get_key_rooms_mapped(&self) -> HashMap<i32, Rc<RefCell<Room>>> {
        let mut key_rooms: Vec<Rc<RefCell<Room>>> = self.get_key_rooms().cloned().collect();
        let mut map: HashMap<i32, Rc<RefCell<Room>>> = HashMap::with_capacity(key_rooms.len());

        while let Some(room) = key_rooms.pop() {
            let val: i32 = room.borrow().get_item().unwrap().get_value();

            map.insert(val, room);
        }

        map
    }

    fn room_count(&self) -> usize {
        self.rooms.len()
    }

    /// returns -1 if no conditional edge has been locked with a key
    fn get_highest_key_value(&self) -> i32 {
        let mut key_level = -1;

        for r in self.get_key_rooms() {
            if let Some(item) = r.borrow().get_item() {
                key_level = key_level.max(item.get_value());
            };
        }

        key_level
    }

    fn get_room(&self, id: usize) -> Option<Rc<RefCell<Room>>> {
        self.rooms.get(&(id as i32)).cloned()
    }

    fn add_room(&mut self, room: Rc<RefCell<Room>>) {
        let id: usize = room.borrow().get_id();

        if !self.is_dirty {
            self.bounds = Self::expand_bounds(&room.borrow(), self.bounds);
            self.manhattan_diameter = Self::expand_manhattan_diameter(
                &room.borrow(),
                &mut self.min_max_u,
                &mut self.min_max_v,
            )
        }
        if !room.borrow().is_itemless() {
            self.item_count += 1;
        }

        self.rooms.insert(id as i32, room);
    }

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
            self.unlink(&parent_rc, &room_rc);

            let mut parent = parent_rc.borrow_mut();
            parent.remove_child(room_rc.borrow().get_id());
            room_rc.borrow_mut().set_parent(None);
        }

        // Remove references for this parents children
        for child in out.1.iter() {
            self.unlink(&room_rc, &child);

            child.borrow_mut().set_parent(None);
            room_rc.borrow_mut().remove_child(child.borrow().get_id());
        }

        let _ = self.remove_from_map(&id_int);

        for room in self.rooms.values() {
            room.borrow_mut().remove_edge(id);
        }

        out
    }

    fn link_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        self.link_one_way_conditionally(room1, room2, &None);
    }

    fn unlink_one_way(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        // Analog zur Sicherheitslogik aus link_one_way_conditionally(): beide Rooms müssen
        // im Dungeon enthalten sein.
        assert!(
            self.rooms.values().any(|r| Rc::ptr_eq(r, &room1))
                && self.rooms.values().any(|r| Rc::ptr_eq(r, &room2))
        );

        let id2: usize = room2.borrow().get_id();
        room1.borrow_mut().remove_edge(id2);
    }

    fn link(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        self.link_conditionally(room1, room2, &None);
    }

    fn unlink(&mut self, room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) {
        self.unlink_one_way(room1, room2);
        self.unlink_one_way(room2, room1);
    }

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
    fn rooms_are_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool {
        let (r1, r2) = (room1.borrow(), room2.borrow());
        let (id1, id2): (usize, usize) = { (r1.get_id(), r2.get_id()) };

        r1.get_edge(id2).is_some() || r2.get_edge(id1).is_some()
    }

    fn rooms_are_double_linked(room1: &Rc<RefCell<Room>>, room2: &Rc<RefCell<Room>>) -> bool {
        let (r1, r2) = (room1.borrow(), room2.borrow());
        let (id1, id2): (usize, usize) = { (r1.get_id(), r2.get_id()) };

        r1.get_edge(id2).is_some() && r2.get_edge(id1).is_some()
    }

    fn find_start(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_start())
            .cloned()
    }

    fn find_boss(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_boss())
            .cloned()
    }

    fn find_goal(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_goal())
            .cloned()
    }

    fn find_switch(&self) -> Option<Rc<RefCell<Room>>> {
        self.get_rooms_strong()
            .find(|r| r.borrow().is_switch())
            .cloned()
    }

    fn get_manhattan_diameter(&mut self) -> i32 {
        self.clean();
        self.manhattan_diameter
    }

    fn get_extent_bounds(&mut self) -> Rect2i {
        self.clean();
        self.bounds
    }
}

impl MZDungeon {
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

    fn clean(&mut self) {
        if self.is_dirty {
            self.bounds = Self::calc_bounds(&self.rooms);
            self.manhattan_diameter = Self::calc_manhattan_diameter(&self.rooms);
            self.is_dirty = false;
        }
    }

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

    fn calc_bounds(rooms: &BTreeMap<i32, Rc<RefCell<Room>>>) -> Rect2i {
        Rect2i::bounding_box(rooms.values().flat_map(|r| r.borrow().coords().clone()))
    }

    fn expand_manhattan_diameter(
        room: &Room,
        min_max_u: &mut Vector2i,
        min_max_v: &mut Vector2i,
    ) -> i32 {
        let center_uv = room.get_center();

        let min_u: i32 = min_max_u.x.min(center_uv.x);
        let max_u: i32 = min_max_u.y.max(center_uv.x);
        let min_v: i32 = min_max_v.x.min(center_uv.y);
        let max_v: i32 = min_max_v.y.max(center_uv.y);

        *min_max_u = Vector2i::new(min_u, max_u);
        *min_max_v = Vector2i::new(min_v, max_v);

        (max_u - min_u).max(max_v - min_v)
    }

    fn calc_manhattan_diameter(rooms: &BTreeMap<i32, Rc<RefCell<Room>>>) -> i32 {
        if rooms.len() < 2 {
            return 0;
        }

        let mut min_u: i32 = i32::MAX;
        let mut max_u: i32 = i32::MIN;
        let mut min_v: i32 = i32::MAX;
        let mut max_v: i32 = i32::MIN;

        for room in rooms.values() {
            let center_uv = room.borrow().get_center_uv();
            let u = center_uv.x;
            let v = center_uv.y;

            min_u = min_u.min(u);
            max_u = max_u.max(u);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }

        (max_u - min_u).max(max_v - min_v)
    }
}

impl Clone for MZDungeon {
    fn clone(&self) -> Self {
        self.deep_clone()
    }
}

#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct MZDungeonRes {
    base: Base<Resource>,
    #[export]
    pub rooms: Array<Gd<RoomRes>>,
    #[export]
    pub item_count: i64,
    #[export]
    pub bounds: Rect2i,
}

impl MZDungeonRes {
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

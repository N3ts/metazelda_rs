//! Dungeon rooms, their spatial data, and their relationships.
//!
//! [`Room`] stores a room's coordinates, contents, access requirements,
//! intensity, generation hierarchy, and outgoing connections.
//! [`RoomRes`] provides a Godot resource representation of that data.

// Godot Crates
use godot::{
    obj::NewGd,
    prelude::{Array, Base, Gd, GodotClass, Resource, Vector2i},
};

// Project Modules
use super::{
    condition::*, edge::*, symbol::*, Debug, Display, Formatter, Rc, RefCell, Result, Weak,
};

/// A dungeon room with spatial data, contents, and connections.
///
/// A room can occupy one or more grid coordinates. Its center is the
/// arithmetic mean of those coordinates, using integer division that
/// truncates toward zero.
///
/// The optional item represents a key or a special marker such as the
/// entrance, boss, goal, or switch. The precondition describes the key
/// level and switch state required to access the room.
///
/// # Relationships
///
/// Parent and child references describe the generation tree. Outgoing
/// [`Edge`] values describe traversal connections, including additional
/// connections that create loops.
///
/// These relationships are stored separately. Changing a parent, child,
/// or edge does not automatically update the other relationships.
///
/// Children are held through strong [`Rc`] references. The parent is held
/// through a [`Weak`] reference so that the normal parent-child structure
/// does not create an ownership cycle. Callers must preserve an acyclic
/// hierarchy when modifying these references.
///
/// # Intensity
///
/// Intensity is a pacing value assigned by the generator. When normalization
/// receives finite, nonnegative values with a positive maximum, ordinary room
/// intensities are scaled approximately within [0.0, 0.99].
///
/// The standard generator then assigns `1.0` to the boss and `0.0` to the goal.
/// A zero normalization maximum can produce `NaN` for other rooms.
/// [`Self::set_intensity`] does not validate or enforce any range.
///
/// # Formatting
///
/// Formatting a room with [`Display`] shows its ID and coordinates.
///
/// # Examples
///
/// ```
/// use godot::prelude::Vector2i;
/// use metazelda_rs::dungeon::{Condition, Room, Symbol};
///
/// let mut room = Room::new_from_coords(
///     7,
///     Vector2i::new(2, -1),
///     None,
///     Some(Symbol::new(0)),
///     Condition::new(),
/// );
///
/// assert_eq!(room.get_id(), 7);
/// assert_eq!(room.get_item().unwrap().get_name(), "A");
///
/// room.set_edge(8, None);
/// assert_eq!(room.link_count(), 1);
/// assert!(room.get_edge(8).is_some());
/// ```
pub struct Room {
    /// The room's identifier within a dungeon.
    id: usize,

    /// The grid coordinates occupied by the room.
    coords: Vec<Vector2i>,

    /// The integer arithmetic mean of the occupied coordinates.
    center: Vector2i,

    /// The transformed center `(x + y, x - y)` used for Manhattan measurements.
    center_uv: Vector2i,

    /// The room's item or special marker, if any.
    item: Option<Symbol>,

    /// The key level and switch state required to access the room.
    precond: Condition,

    /// The room's pacing value.
    intensity: f64,

    /// A weak reference to the parent in the generation hierarchy.
    parent: Option<Weak<RefCell<Room>>>,

    /// Strong references to children in the generation hierarchy.
    children: Vec<Rc<RefCell<Room>>>,

    /// Outgoing traversal connections.
    edges: Vec<Edge>,
}

impl Room {
    /// Creates a room occupying the supplied grid coordinates.
    ///
    /// Computes the center and transformed center from `coords`.
    /// Intensity starts at `0.0`; children and outgoing connections start empty.
    ///
    /// The supplied parent reference is stored without adding this room to
    /// the parent's children. The room is not automatically added to a dungeon.
    ///
    /// # Panics
    ///
    /// Panics if `coords` is empty. Coordinate arithmetic can also panic on
    /// integer overflow when overflow checks are enabled.
    pub fn new(
        id: usize,
        coords: Vec<Vector2i>,
        parent: Option<Weak<RefCell<Room>>>,
        item: Option<Symbol>,
        precond: Condition,
    ) -> Self {
        let (center, center_uv) = Self::determine_center_and_uvs(&coords);

        Self {
            id,
            coords,
            center,
            center_uv,
            item,
            precond,
            intensity: 0.0,
            parent,
            children: Vec::with_capacity(3),
            edges: Vec::new(),
        }
    }

    /// Creates a room occupying a single grid coordinate.
    ///
    /// Otherwise behaves like [`Self::new`].
    ///
    /// # Panics
    ///
    /// Center calculations can panic on integer overflow when overflow checks
    /// are enabled.
    pub fn new_from_coords(
        id: usize,
        coord: Vector2i,
        parent: Option<Weak<RefCell<Room>>>,
        item: Option<Symbol>,
        precond: Condition,
    ) -> Self {
        let coords_set = vec![coord];

        Self::new(id, coords_set, parent, item, precond)
    }

    /// Returns the room's identifier.
    pub fn get_id(&self) -> usize {
        self.id
    }

    /// Replaces the room's identifier.
    ///
    /// Does not update a dungeon's room map or edges referring to the old ID.
    /// The caller is responsible for keeping those references consistent.
    pub fn set_id(&mut self, id: usize) {
        self.id = id;
    }

    /// Returns the room's intensity value.
    pub fn get_intensity(&self) -> f64 {
        self.intensity
    }

    /// Replaces the room's intensity value without validating or normalizing it.
    pub fn set_intensity(&mut self, intensity: f64) {
        self.intensity = intensity;
    }

    /// Returns an owned copy of the room's item or special marker.
    pub fn get_item(&self) -> Option<Symbol> {
        self.item.clone()
    }

    /// Replaces the room's item or special marker.
    ///
    /// Pass `None` to clear it. Does not update the containing dungeon's
    /// cached item count.
    pub fn set_item(&mut self, item: Option<Symbol>) {
        self.item = item;
    }

    /// Removes the room's item or special marker.
    ///
    /// Does not update the containing dungeon's cached item count.
    pub fn remove_item(&mut self) {
        self.item = None;
    }

    /// Returns owned copies of all outgoing connections.
    ///
    /// Changing the returned edges does not change this room's connections.
    pub fn get_edges(&self) -> Vec<Edge> {
        self.edges.clone()
    }

    /// Returns an owned copy of the outgoing connection to `target_room_id`.
    ///
    /// Returns `None` if no such connection exists.
    pub fn get_edge(&self, target_room_id: usize) -> Option<Edge> {
        for edge in self.edges.iter() {
            if edge.get_target_room_id() == target_room_id {
                return Some(edge.clone());
            }
        }

        None
    }

    /// Removes and returns all outgoing connections.
    ///
    /// Reverse connections in other rooms and hierarchy references are unchanged.
    pub fn remove_edges(&mut self) -> Vec<Edge> {
        self.edges.drain(0..self.edges.len()).collect()
    }

    /// Returns copies of outgoing connections targeting this room's children.
    ///
    /// Children without a matching outgoing connection are omitted.
    ///
    /// # Panics
    ///
    /// Panics if a child is mutably borrowed when its ID is read.
    pub fn get_child_edges(&self) -> Vec<Edge> {
        let children: Vec<Rc<RefCell<Room>>> = self.children().to_vec();
        let edges: Vec<Edge> = self.get_edges();
        let mut c_edges: Vec<Edge> = Vec::new();

        for child in children {
            let c_id: usize = child.borrow().get_id();
            if let Some(c_edge) = edges
                .iter()
                .find(|e| e.get_target_room_id() == c_id)
                .cloned()
            {
                c_edges.push(c_edge);
            }
        }

        c_edges
    }

    /// Creates or updates an outgoing connection and returns a copy of it.
    ///
    /// If a connection to `target_room_id` already exists, replaces its symbol
    /// requirement. Otherwise, adds a new connection.
    ///
    /// Does not validate the target, create a reverse connection, or change
    /// parent-child relationships.
    pub fn set_edge(&mut self, target_room_id: usize, symbol: Option<Symbol>) -> Edge {
        let edge: Option<&mut Edge> = self
            .edges
            .iter_mut()
            .find(|edge| edge.get_target_room_id() == target_room_id);

        match edge {
            Some(e) => {
                e.set_symbol(symbol);

                e.clone()
            }
            None => {
                let edge: Edge = Edge::new(target_room_id, symbol);
                self.edges.push(edge.clone());

                edge
            }
        }
    }

    /// Removes outgoing connections to `target_room_id`.
    ///
    /// Does nothing if no matching connection exists. Reverse connections and
    /// parent-child relationships are unchanged.
    pub fn remove_edge(&mut self, target_room_id: usize) {
        self.edges
            .retain(|e| e.get_target_room_id() != target_room_id);
    }

    /// Returns the number of outgoing connections.
    ///
    /// This may differ from the number of children in the generation hierarchy.
    pub fn link_count(&self) -> usize {
        self.edges.len()
    }

    /// Returns whether a room with `pot_ancestor`'s ID occurs in the parent chain.
    ///
    /// Starts with this room's parent and compares room IDs rather than pointer
    /// identity. Expired parent references encountered during traversal are cleared.
    ///
    /// Assumes that the parent hierarchy is acyclic.
    ///
    /// # Panics
    ///
    /// Panics if an ancestor cannot be borrowed as required during traversal.
    pub fn has_as_ancestor(&mut self, pot_ancestor: &Room) -> bool {
        let mut current: Option<Rc<RefCell<Room>>> = self.get_parent();
        let pot_ancestor_id: usize = pot_ancestor.get_id();

        while let Some(ancestor) = current.take() {
            if ancestor.borrow().get_id() == pot_ancestor_id {
                return true;
            }
            current = ancestor.borrow_mut().get_parent();
        }

        false
    }

    /// Returns whether the room's item identifies the dungeon entrance.
    pub fn is_start(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_start()
    }

    /// Returns whether the room's item identifies the dungeon goal.
    pub fn is_goal(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_goal()
    }

    /// Returns whether the room's item identifies the boss room.
    pub fn is_boss(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_boss()
    }

    /// Returns whether the room contains the switch item.
    pub fn is_switch(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_switch()
    }

    /// Returns whether the room has no item or special marker.
    pub fn is_itemless(&self) -> bool {
        self.item.is_none()
    }

    /// Returns a copy of the room's access requirements.
    pub fn get_precond(&self) -> Condition {
        self.precond
    }

    /// Replaces the room's access requirements.
    ///
    /// Does not change edge requirements or propagate the condition to descendants.
    pub fn set_precond(&mut self, precond: Condition) {
        self.precond = precond;
    }

    /// Returns whether the parent reference points to an existing room.
    ///
    /// If the weak reference has expired, clears it and returns `false`.
    pub fn has_parent(&mut self) -> bool {
        match &self.parent {
            Some(p) => match p.upgrade() {
                Some(_) => true,
                None => {
                    self.set_parent(None);
                    false
                }
            },
            None => false,
        }
    }

    /// Returns a strong reference to the parent, if it still exists.
    ///
    /// If the weak reference has expired, clears it and returns `None`.
    pub fn get_parent(&mut self) -> Option<Rc<RefCell<Room>>> {
        match &self.parent {
            Some(p) => match p.upgrade() {
                Some(rc) => Some(rc.clone()),
                None => {
                    self.set_parent(None);
                    None
                }
            },
            None => None,
        }
    }

    /// Replaces the parent reference.
    ///
    /// Pass `None` to detach this room from its recorded parent.
    /// Does not update either parent's children or any traversal connections.
    /// The caller must preserve an acyclic hierarchy.
    pub fn set_parent(&mut self, parent: Option<Weak<RefCell<Room>>>) {
        self.parent = parent
    }

    /// Returns the child references in the generation hierarchy.
    ///
    /// These references share ownership of the child rooms. Interior mutability
    /// allows the child rooms to be changed through their `RefCell` values.
    pub fn children(&self) -> &[Rc<RefCell<Room>>] {
        &self.children
    }

    /// Appends a strong reference to a child.
    ///
    /// Does not check for duplicates or cycles, set the child's parent,
    /// or create traversal connections.
    pub fn add_child(&mut self, child: Rc<RefCell<Room>>) {
        self.children.push(child);
    }

    /// Removes all child references whose room ID equals `child_id`.
    ///
    /// Does not clear the removed children's parent references or remove
    /// traversal connections.
    ///
    /// # Panics
    ///
    /// Panics if a child is mutably borrowed when its ID is read.
    pub fn remove_child(&mut self, child_id: usize) {
        self.children.retain(|c| c.borrow().get_id() != child_id);
    }

    /// Computes the integer center and its transform `(x + y, x - y)`.
    ///
    /// The center is the arithmetic mean of the coordinates, with integer
    /// division truncating toward zero.
    ///
    /// # Panics
    ///
    /// Panics if `coords` is empty. Arithmetic can panic on integer overflow
    /// when overflow checks are enabled.
    fn determine_center_and_uvs(coords: &[Vector2i]) -> (Vector2i, Vector2i) {
        let mut x: i32 = 0;
        let mut y: i32 = 0;
        let c_len: i32 = coords.len() as i32;
        for c in coords {
            x += c.x;
            y += c.y;
        }
        x /= c_len;
        y /= c_len;

        let center = Vector2i::new(x, y);
        let center_uv = Vector2i::new(x + y, x - y);

        (center, center_uv)
    }

    /// Returns the grid coordinates occupied by the room.
    pub fn coords(&self) -> &Vec<Vector2i> {
        &self.coords
    }

    /// Translates every occupied coordinate and recomputes both center values.
    ///
    /// Does not update spatial caches in the containing dungeon.
    ///
    /// # Panics
    ///
    /// Coordinate arithmetic can panic on integer overflow when overflow
    /// checks are enabled.
    pub fn offset_coords_by(&mut self, offset: Vector2i) {
        for i in 0..self.coords.len() {
            self.coords[i] += offset;
        }

        let (center, uvs): (Vector2i, Vector2i) = Self::determine_center_and_uvs(&self.coords);
        self.center = center;
        self.center_uv = uvs;
    }

    /// Returns the integer arithmetic mean of the occupied coordinates.
    ///
    /// Integer division truncates toward zero. For irregular room footprints,
    /// the center is not necessarily one of the occupied coordinates.
    pub fn get_center(&self) -> Vector2i {
        self.center
    }

    /// Returns the transformed center `(x + y, x - y)`.
    ///
    /// These coordinates support calculating Manhattan distances and diameters.
    /// They are unrelated to texture UV coordinates.
    pub fn get_center_uv(&self) -> Vector2i {
        self.center_uv
    }

    /// Returns the Manhattan distance between this room's center and `to`'s center.
    ///
    /// Computes `|dx| + |dy|`. This is a spatial distance, not the number of
    /// connections on a path between the rooms.
    ///
    /// # Panics
    ///
    /// Distance arithmetic can panic on integer overflow when overflow
    /// checks are enabled.
    pub fn manhattan_distance(&self, to: &Room) -> i32 {
        let from: Vector2i = self.get_center();
        let to: Vector2i = to.get_center();

        i32::abs(to.x - from.x) + i32::abs(to.y - from.y)
    }

    /// Divides the center-to-center Manhattan distance by `manhattan_diameter`.
    ///
    /// Returns `0.0` when the supplied diameter is zero.
    /// The result is not clamped to `[0.0, 1.0]`; the caller must supply a
    /// suitable positive diameter for that interpretation.
    ///
    /// # Panics
    ///
    /// The underlying Manhattan distance calculation can panic on integer
    /// overflow when overflow checks are enabled.
    pub fn normalized_manhattan_distance(&self, to: &Room, manhattan_diameter: i32) -> f64 {
        if manhattan_diameter == 0 {
            return 0.0;
        }

        let dist: f64 = self.manhattan_distance(to) as f64;
        let out: f64 = dist / manhattan_diameter as f64;
        assert!(
            !out.is_nan(),
            "Normalized manhattan distance is NaN! – dist: {}, diameter: {}",
            dist,
            manhattan_diameter
        );

        out
    }

    /// Returns the highest key symbol value among outgoing connection requirements.
    ///
    /// Returns `-1` if no nonnegative key symbol is present. Special symbols,
    /// including switch-state requirements, do not increase the result.
    ///
    /// Despite the method name, this returns a zero-based symbol value:
    /// key A produces `0`, whereas its corresponding condition key level is `1`.
    pub fn get_highest_key_level_in_edges(&self) -> i32 {
        let mut key_level: i32 = -1;

        for edge in self.get_edges() {
            if let Some(symbol) = edge.get_symbol() {
                key_level = key_level.max(symbol.get_value());
            }
        }

        key_level
    }

    /// Copies the room's data without its parent or child references.
    ///
    /// Coordinates, contents, access requirements, intensity, and outgoing
    /// connections are copied. The ID and edge target IDs are preserved.
    ///
    /// The returned room has no parent and no children. Dungeon cloning uses
    /// this operation before rebuilding the hierarchy between copied rooms.
    pub fn deep_clone_no_hierarchy(&self) -> Self {
        Self {
            id: self.get_id(),
            coords: self.coords.clone(),
            center: self.center,
            center_uv: self.center_uv,
            item: self.item.clone(),
            precond: self.precond,
            intensity: self.intensity,
            parent: None,
            children: Vec::new(),
            edges: self.edges.clone(),
        }
    }
}

/// Formats the room's ID and occupied coordinates as a multiline description.
impl Display for Room {
    fn fmt(&self, f: &mut Formatter) -> Result {
        let mut out: String = String::from("");

        for i in self.coords.iter() {
            out.push_str(&format!("{i}\n"));
        }

        write!(f, "Room: ID {}, Coordinates -\n{}", self.id, out)
    }
}

/// A Godot resource containing a snapshot of a [`Room`].
///
/// Parent and child relationships are represented by IDs rather than
/// references to other room resources. Contents, access requirements,
/// and outgoing connections are represented by nested resources.
///
/// Editing the resource does not update the original room. Exported
/// properties are independent; changing coordinates does not automatically
/// recompute the center.
#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct RoomRes {
    base: Base<Resource>,

    /// The room's identifier, stored as a Godot integer.
    #[export]
    pub id: i64,

    /// The grid coordinates occupied by the room.
    #[export]
    pub coords: Array<Vector2i>,

    /// The room's integer center at conversion time.
    #[export]
    pub center: Vector2i,

    /// The room's item or special marker, if any.
    #[export]
    pub item: Option<Gd<SymbolRes>>,

    /// The room's access requirements.
    ///
    /// Conversion from a room always supplies this resource, even when
    /// the condition imposes no restrictions.
    #[export]
    pub precond: Option<Gd<ConditionRes>>,

    /// The room's intensity value at conversion time.
    #[export]
    pub intensity: f64,

    /// The parent's ID, or `-1` if no parent exists or its reference has expired.
    #[export]
    pub parent_id: i64,

    /// The IDs of children in the generation hierarchy.
    #[export]
    pub children_ids: Array<i64>,

    /// Snapshots of the room's outgoing traversal connections.
    #[export]
    pub edges: Array<Gd<EdgeRes>>,
}

impl RoomRes {
    /// Creates a Godot resource by copying a room's data.
    ///
    /// Creates nested resources for the item, condition, and outgoing edges.
    /// Parent and child rooms are represented only by their IDs.
    ///
    /// An expired parent reference produces `parent_id == -1` without clearing
    /// the original reference. IDs are cast from `usize` to `i64` without
    /// range validation.
    ///
    /// # Panics
    ///
    /// Requires an initialized Godot engine. Calling this method before
    /// Godot has initialized the extension can panic.
    ///
    /// Also panics if a parent or child is mutably borrowed when its ID is read.
    pub fn from_room(room: &Room) -> Gd<Self> {
        let mut coords: Array<Vector2i> = Array::new();
        let mut children_ids: Array<i64> = Array::new();
        let mut edges: Array<Gd<EdgeRes>> = Array::new();
        let precond: Option<Gd<ConditionRes>> = Some(ConditionRes::from_condition(&room.precond));
        let parent_id: i64 = room
            .parent
            .as_ref()
            .and_then(|w| w.upgrade())
            .map(|rc| rc.borrow().id as i64)
            .unwrap_or_else(|| -1);

        for coord in &room.coords {
            coords.push(*coord);
        }

        for child in &room.children {
            children_ids.push(child.borrow().id as i64);
        }

        for edge in &room.edges {
            edges.push(&EdgeRes::from_edge(edge));
        }

        let mut resource = RoomRes::new_gd();
        {
            let mut rb = resource.bind_mut();
            rb.id = room.get_id() as i64;
            rb.coords = coords;
            rb.center = room.get_center();
            rb.item = room.get_item().as_ref().map(SymbolRes::from_symbol);
            rb.precond = precond;
            rb.intensity = room.get_intensity();
            rb.parent_id = parent_id;
            rb.children_ids = children_ids;
            rb.edges = edges;
        }

        resource
    }
}

/// Formats a multiline diagnostic description of the room resource.
///
/// Includes coordinates, contents, access requirements, intensity,
/// hierarchy IDs, and outgoing connections.
///
/// Formatting borrows nested resources and can panic if one of them
/// is already mutably borrowed.
impl Debug for RoomRes {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let mut coords: String = String::from("");
        let mut children_ids: String = String::from("");
        let mut edges: String = String::from("");

        for coord in self.coords.iter_shared() {
            coords.push_str(&format!("{:?}; ", coord));
        }

        let item: String = if let Some(i) = &self.item {
            format!("{:?}", i.bind())
        } else {
            String::from("")
        };

        let precond: String = if let Some(p) = &self.precond {
            format!("{:?}", *p.bind())
        } else {
            String::from("")
        };

        for child in self.children_ids.iter_shared() {
            children_ids.push_str(&format!("{},", child))
        }

        for edge in self.edges.iter_shared() {
            edges.push_str(&format!("\t  {:?}", *edge.bind()))
        }

        let out: String = format!(
            "Room ID: {}\n\t  Coords: {}\n\t  Center: {}\n\t  Item: {}\n\t  Precond: {}\n\t  Intensity: {}\n\t  Parent ID: {}\n\t  Children IDs: {}\n\t  Edges: {}",
            self.id,
            coords,
            self.center,
            item,
            precond,
            self.intensity,
            self.parent_id,
            children_ids,
            edges
        );

        write!(f, "{}", out)
    }
}

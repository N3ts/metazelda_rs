// Godot Crates
use godot::{
    obj::NewGd,
    prelude::{Array, Base, Gd, GodotClass, Resource, Vector2i},
};

// Project Modules
use super::{
    Debug, Display, Formatter, Rc, RefCell, Result, Weak, condition::*, edge::*, symbol::*,
};

pub struct Room {
    id: usize,
    coords: Vec<Vector2i>,
    center: Vector2i,
    center_uv: Vector2i,
    item: Option<Symbol>,
    precond: Condition,
    intensity: f64,
    parent: Option<Weak<RefCell<Room>>>,
    children: Vec<Rc<RefCell<Room>>>,
    edges: Vec<Edge>,
}

impl Room {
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

    pub fn get_id(&self) -> usize {
        self.id
    }

    pub fn set_id(&mut self, id: usize) {
        self.id = id;
    }

    pub fn get_intensity(&self) -> f64 {
        self.intensity
    }

    pub fn set_intensity(&mut self, intensity: f64) {
        self.intensity = intensity;
    }

    pub fn get_item(&self) -> Option<Symbol> {
        self.item.clone()
    }

    pub fn set_item(&mut self, item: Option<Symbol>) {
        self.item = item;
    }

    pub fn remove_item(&mut self) {
        self.item = None;
    }

    pub fn get_edges(&self) -> Vec<Edge> {
        self.edges.clone()
    }

    pub fn get_edge(&self, target_room_id: usize) -> Option<Edge> {
        for edge in self.edges.iter() {
            if edge.get_target_room_id() == target_room_id {
                return Some(edge.clone());
            }
        }

        None
    }

    pub fn remove_edges(&mut self) -> Vec<Edge> {
        self.edges.drain(0..self.edges.len()).collect()
    }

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

    pub fn remove_edge(&mut self, target_room_id: usize) {
        self.edges
            .retain(|e| e.get_target_room_id() != target_room_id);
    }

    pub fn link_count(&self) -> usize {
        self.edges.len()
    }

    /// Checks whether given Room from is in the parent hierachy of self.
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

    pub fn is_start(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_start()
    }

    pub fn is_goal(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_goal()
    }

    pub fn is_boss(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_boss()
    }

    pub fn is_switch(&self) -> bool {
        self.item.is_some() && self.item.as_ref().unwrap().is_switch()
    }

    pub fn is_itemless(&self) -> bool {
        self.item.is_none()
    }

    pub fn get_precond(&self) -> Condition {
        self.precond
    }

    pub fn set_precond(&mut self, precond: Condition) {
        self.precond = precond;
    }

    /// Checks if room has a parent. Mutates self, as it replaces the parent with None, if the
    /// reference is determined as stale!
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

    // Teilgraphen können mit None abgespalten werden!
    pub fn set_parent(&mut self, parent: Option<Weak<RefCell<Room>>>) {
        self.parent = parent
    }

    pub fn children(&self) -> &[Rc<RefCell<Room>>] {
        &self.children
    }

    pub fn add_child(&mut self, child: Rc<RefCell<Room>>) {
        self.children.push(child);
    }

    pub fn remove_child(&mut self, child_id: usize) {
        self.children.retain(|c| c.borrow().get_id() != child_id);
    }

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

    pub fn coords(&self) -> &Vec<Vector2i> {
        &self.coords
    }

    /// Permanently offsets the Rooms position by the given vector
    pub fn offset_coords_by(&mut self, offset: Vector2i) {
        for i in 0..self.coords.len() {
            self.coords[i] += offset;
        }

        let (center, uvs): (Vector2i, Vector2i) = Self::determine_center_and_uvs(&self.coords);
        self.center = center;
        self.center_uv = uvs;
    }

    pub fn get_center(&self) -> Vector2i {
        self.center
    }

    pub fn get_center_uv(&self) -> Vector2i {
        self.center_uv
    }

    pub fn manhattan_distance(&self, to: &Room) -> i32 {
        let from: Vector2i = self.get_center();
        let to: Vector2i = to.get_center();

        i32::abs(to.x - from.x) + i32::abs(to.y - from.y)
    }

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

    /// returns -1 if no conditional edge with a key level has been found
    pub fn get_highest_key_level_in_edges(&self) -> i32 {
        let mut key_level: i32 = -1;

        for edge in self.get_edges() {
            if let Some(symbol) = edge.get_symbol() {
                key_level = key_level.max(symbol.get_value());
            }
        }

        key_level
    }

    /// Clones Room without parent an children. Necessary for deep Dungeon clone, which recreates
    /// adjacency references.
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

impl Display for Room {
    fn fmt(&self, f: &mut Formatter) -> Result {
        let mut out: String = String::from("");

        for i in self.coords.iter() {
            out.push_str(&format!("{i}\n"));
        }

        write!(f, "Room: ID {}, Coordinates -\n{}", self.id, out)
    }
}

#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct RoomRes {
    base: Base<Resource>,
    #[export]
    pub id: i64,
    #[export]
    pub coords: Array<Vector2i>,
    #[export]
    pub center: Vector2i,
    #[export]
    pub item: Option<Gd<SymbolRes>>,
    #[export]
    pub precond: Option<Gd<ConditionRes>>,
    #[export]
    pub intensity: f64,
    #[export]
    pub parent_id: i64,
    #[export]
    pub children_ids: Array<i64>,
    #[export]
    pub edges: Array<Gd<EdgeRes>>,
}

impl RoomRes {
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

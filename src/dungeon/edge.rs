// Godot Libraries
use godot::{
    obj::NewGd,
    prelude::{Base, Gd, GodotClass, Resource},
};
// Project Modules
use super::{Debug, Formatter, Result, symbol::*};

#[derive(Eq, PartialEq, Clone)]
pub struct Edge {
    target_room_id: usize,
    symbol: Option<Symbol>,
}

impl Edge {
    pub fn new(target_room_id: usize, symbol: Option<Symbol>) -> Edge {
        Self {
            target_room_id,
            symbol,
        }
    }

    pub fn new_no_symbol(target_room_id: usize) -> Edge {
        Self::new(target_room_id, None)
    }

    pub fn has_symbol(&self) -> bool {
        self.symbol.is_some()
    }

    pub fn get_symbol(&self) -> Option<Symbol> {
        self.symbol.clone()
    }

    pub fn set_symbol(&mut self, symbol: Option<Symbol>) {
        self.symbol = symbol;
    }

    pub fn get_target_room_id(&self) -> usize {
        self.target_room_id
    }
}

#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct EdgeRes {
    base: Base<Resource>,
    #[export]
    target_room_id: i64,
    #[export]
    symbol: Option<Gd<SymbolRes>>,
}

impl EdgeRes {
    pub fn from_edge(edge: &Edge) -> Gd<Self> {
        let mut resource = EdgeRes::new_gd();
        {
            let mut r = resource.bind_mut();
            r.target_room_id = edge.get_target_room_id() as i64;
            r.symbol = edge.get_symbol().as_ref().map(SymbolRes::from_symbol);
        }

        resource
    }
}

impl Debug for EdgeRes {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let symbol: String = {
            match &self.symbol {
                Some(s) => format!("{:?}", *s.bind()),
                None => String::from("None"),
            }
        };

        write!(
            f,
            "\n\t\tTarget room: {}, Symbol {}",
            self.target_room_id, symbol
        )
    }
}

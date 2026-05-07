// Godot Libraries
use godot::{
    obj::NewGd,
    prelude::{Base, GString, Gd, GodotClass, Resource},
};

// Crate Modules
use super::{Debug, Display, Formatter, Result};

pub const START: i32 = -1;
pub const GOAL: i32 = -2;
pub const BOSS: i32 = -3;
pub const SWITCH_ON: i32 = -4;
pub const SWITCH_OFF: i32 = -5;
pub const SWITCH: i32 = -6;

#[derive(Eq, PartialEq, Clone, Hash)]
pub struct Symbol {
    value: i32,
    name: String,
}

impl Symbol {
    pub fn new(value: i32) -> Symbol {
        let name: String = {
            if value == START {
                "Start".into()
            } else if value == GOAL {
                "Goal".into()
            } else if value == BOSS {
                "Boss".into()
            } else if value == SWITCH_ON {
                "ON".into()
            } else if value == SWITCH_OFF {
                "OFF".into()
            } else if value == SWITCH {
                "SW".into()
            } else {
                Self::val_to_string(value)
            }
        };

        Self { value, name }
    }

    fn val_to_string(value: i32) -> String {
        if (0..26).contains(&value) {
            ((b'A' + value as u8) as char).into()
        } else {
            format!("{}", value)
        }
    }

    pub fn get_value(&self) -> i32 {
        self.value
    }

    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    pub fn is_start(&self) -> bool {
        self.value == START
    }

    pub fn is_goal(&self) -> bool {
        self.value == GOAL
    }

    pub fn is_boss(&self) -> bool {
        self.value == BOSS
    }

    pub fn is_switch(&self) -> bool {
        self.value == SWITCH
    }

    pub fn is_switch_state(&self) -> bool {
        self.value == SWITCH_ON || self.value == SWITCH_OFF
    }
}

impl Display for Symbol {
    fn fmt(&self, f: &mut Formatter) -> Result {
        write!(f, "{}", self.name)
    }
}

#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct SymbolRes {
    base: Base<Resource>,
    #[export]
    pub value: i64,
    #[export]
    pub name: GString,
}

impl SymbolRes {
    pub fn from_symbol(symbol: &Symbol) -> Gd<Self> {
        let mut resource = SymbolRes::new_gd();
        {
            let mut r = resource.bind_mut();
            r.value = symbol.get_value() as i64;
            r.name = GString::from(&symbol.get_name());
        }

        resource
    }
}

impl Debug for SymbolRes {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "Value: {}, Name: {}", self.value, self.name)
    }
}

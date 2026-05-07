// Godot Crates
use godot::{
    obj::NewGd,
    prelude::{Base, Gd, GodotClass, Resource},
};

// Standard Library
use std::cmp::max;

// Project Modules
use super::{
    Debug, Display, Formatter, Result,
    symbol::{SWITCH_OFF, SWITCH_ON, Symbol},
};

#[derive(Copy, Clone, PartialEq, Eq, Default)]
pub enum SwitchState {
    #[default]
    Either,
    Off,
    On,
}

impl SwitchState {
    pub fn to_symbol(&self) -> Option<Symbol> {
        match self {
            Self::On => Some(Symbol::new(SWITCH_ON)),
            Self::Off => Some(Symbol::new(SWITCH_OFF)),
            _ => None,
        }
    }

    pub fn invert(&self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
            _ => *self,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Condition {
    key_level: i32,
    switch_state: SwitchState,
}

impl Condition {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_from_symbol(symbol: Symbol) -> Self {
        match symbol.get_value() {
            SWITCH_OFF => Self {
                key_level: 0,
                switch_state: SwitchState::Off,
            },
            SWITCH_ON => Self {
                key_level: 0,
                switch_state: SwitchState::On,
            },
            _ => Self {
                key_level: symbol.get_value() + 1,
                switch_state: SwitchState::Either,
            },
        }
    }

    pub fn new_from_switch_state(switch_state: SwitchState) -> Self {
        Self {
            key_level: 0,
            switch_state,
        }
    }

    fn add_symbol(&mut self, symbol: Symbol) {
        if symbol.get_value() == SWITCH_OFF {
            self.switch_state = SwitchState::Off;
        } else if symbol.get_value() == SWITCH_ON {
            self.switch_state = SwitchState::On;
        } else {
            // Keys are meant to collected in Order (A=0, B=1, C=2). C cannot be acquired before B.
            // Therefore key-conditions are designed to expect a certain amount of keys in
            // posession of the Player. This is why the Value gets incremented by one, e.g
            // (B=1 => minimum of 2 keys in possession => 1 + 1 = 2)
            self.key_level = max(self.key_level, symbol.get_value() + 1)
        }
    }

    fn add_condition(&mut self, condition: Condition) {
        if self.switch_state == SwitchState::Either {
            self.switch_state = condition.switch_state;
        } else {
            assert!(self.switch_state == condition.switch_state);
        }
        self.key_level = max(self.key_level, condition.key_level)
    }

    pub fn and_symbol(self, symbol: Symbol) -> Self {
        let mut result: Condition = self;
        result.add_symbol(symbol);

        result
    }

    pub fn and_other(self, other: Condition) -> Self {
        // Todo: Some(other)???
        // if other.is_none() => this
        let mut result = self;
        result.add_condition(other);

        result
    }

    pub fn implies_condition(&self, other: Condition) -> bool {
        self.key_level >= other.key_level
            && (self.switch_state == other.switch_state
                || other.switch_state == SwitchState::Either)
    }

    pub fn implies_symbol(&self, symbol: Symbol) -> bool {
        self.implies_condition(Condition::new_from_symbol(symbol))
    }

    /// Determine if both coniditions were to be equal, if only one symbol were to be added to both
    pub fn single_symbol_difference(&self, other: Condition) -> Option<Symbol> {
        if *self == other {
            return None;
        }

        // Same switch state, has to imply, that the key level would have to be non-equal
        if self.switch_state == other.switch_state {
            // -1 because the Key level (number of keys required) is greater than the keys value
            // e.g.: Key A with with value 0 implies key level 1 (owning at leas one key).
            let key_level: i32 = max(self.key_level, other.key_level);
            Some(Symbol::new(key_level - 1))
        } else {
            // Else the key level has to differentiate between the two
            if self.key_level != other.key_level {
                return None;
            }

            // The switch state of both Conditions cannot differentiate at this point!
            assert!(self.switch_state != other.switch_state);
            // If both key levels and switch state differentiate, the conditions would need more
            // than one symbol added onto them, to be considered equal; but only one symbol
            // difference is required!
            if self.switch_state != SwitchState::Either && other.switch_state != SwitchState::Either
            {
                return None;
            }

            // At this point both conditions cannot have the switch state set to either
            let non_either = if self.switch_state != SwitchState::Either {
                self.switch_state
            } else {
                other.switch_state
            };

            // Set the difference to either 'on' or 'off'
            let state = if non_either == SwitchState::On {
                SWITCH_ON
            } else {
                SWITCH_OFF
            };

            Some(Symbol::new(state))
        }
    }

    pub fn get_key_level(&self) -> i32 {
        self.key_level
    }

    pub fn get_switch_state(&self) -> SwitchState {
        self.switch_state
    }
}

impl Default for Condition {
    fn default() -> Self {
        Self {
            key_level: 0,
            switch_state: SwitchState::Either,
        }
    }
}

impl Display for Condition {
    fn fmt(&self, f: &mut Formatter) -> Result {
        let mut out: String = "".into();

        if self.key_level != 0 {
            out = format!("{}{}", out, Symbol::new(self.key_level - 1));
        }

        if self.switch_state != SwitchState::Either {
            if !out.is_empty() {
                out = format!("{}, ", out);
            }

            if let Some(item) = self.switch_state.to_symbol() {
                out = format!("{}{}", out, item);
            } else {
                out = format!("{}{}", out, "-".to_owned());
            }
        }

        write!(f, "{}", out)
    }
}

#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct ConditionRes {
    base: Base<Resource>,
    #[export]
    key_level: i64,
    #[export]
    switch_state: i64,
}

impl ConditionRes {
    fn switch_state_to_str(&self) -> String {
        match self.switch_state {
            1 => String::from("Off"),
            2 => String::from("On"),
            _ => String::from("Either"),
        }
    }

    pub fn from_condition(condition: &Condition) -> Gd<Self> {
        let mut resource = ConditionRes::new_gd();
        {
            let mut r = resource.bind_mut();
            r.key_level = condition.get_key_level() as i64;
            r.switch_state = match condition.get_switch_state() {
                SwitchState::Either => 0,
                SwitchState::Off => 1,
                SwitchState::On => 2,
            };
        }

        resource
    }

    pub fn to_condition(&self) -> Condition {
        let switch_state = match self.switch_state {
            1 => SwitchState::Off,
            2 => SwitchState::On,
            _ => SwitchState::Either,
        };

        Condition {
            key_level: self.key_level as i32,
            switch_state,
        }
    }
}
impl Debug for ConditionRes {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(
            f,
            "\n\t\tKey Level: {}\n\t\tSwitch State: {}",
            self.key_level,
            self.switch_state_to_str()
        )
    }
}

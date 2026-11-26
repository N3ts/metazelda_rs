//! Symbols identifying dungeon items, special rooms, and connection requirements.
//!
//! Nonnegative values represent keys in progression order. The negative
//! constants identify special rooms, the switch, and required switch states.
//! [`SymbolRes`] provides a Godot resource representation of a symbol.

// Godot Libraries
use godot::{
    obj::NewGd,
    prelude::{Base, GString, Gd, GodotClass, Resource},
};

// Crate Modules
use super::{Debug, Display, Formatter, Result};

/// Identifies the dungeon entrance.
pub const START: i32 = -1;

/// Identifies the dungeon goal.
pub const GOAL: i32 = -2;

/// Identifies the boss room.
pub const BOSS: i32 = -3;

/// Requires the switch to be on.
pub const SWITCH_ON: i32 = -4;

/// Requires the switch to be off.
pub const SWITCH_OFF: i32 = -5;

/// Identifies the switch placed in a room.
pub const SWITCH: i32 = -6;

/// An identifier for a key, special room, switch, or switch-state requirement.
///
/// Nonnegative values identify keys in progression order: `0` is key A,
/// `1` is key B, and so on. Negative values defined by this module identify
/// special symbols.
///
/// Symbols can mark room contents or label connection requirements.
/// For example, [`SWITCH`] identifies the switch itself, while
/// [`SWITCH_ON`] and [`SWITCH_OFF`] describe states required by connections.
///
/// Formatting a symbol with [`Display`] produces its name.
///
/// # Examples
///
/// ```
/// use metazelda_rs::dungeon::{Symbol, START};
///
/// let key = Symbol::new(0);
/// assert_eq!(key.get_name(), "A");
/// assert_eq!(key.get_value(), 0);
///
/// let entrance = Symbol::new(START);
/// assert!(entrance.is_start());
/// assert_eq!(entrance.to_string(), "Start");
/// ```
#[derive(Eq, PartialEq, Clone, Hash)]
pub struct Symbol {
    /// The numeric identifier represented by this symbol.
    value: i32,

    /// The display name derived from the identifier at construction.
    name: String,
}

impl Symbol {
    /// Creates a symbol and derives its display name from `value`.
    ///
    /// Key values `0..=25` are named `A` through `Z`. The special constants
    /// produce the names `Start`, `Goal`, `Boss`, `ON`, `OFF`, and `SW`.
    /// All other values use their decimal representation.
    ///
    /// This constructor accepts any `i32`; it does not reject unrecognized
    /// negative values.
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

    /// Converts a value to a key name or decimal representation.
    ///
    /// Values `0..=25` become `A` through `Z`; other values become decimal text.
    fn val_to_string(value: i32) -> String {
        if (0..26).contains(&value) {
            ((b'A' + value as u8) as char).into()
        } else {
            format!("{}", value)
        }
    }

    /// Returns the numeric identifier.
    pub fn get_value(&self) -> i32 {
        self.value
    }

    /// Returns an owned copy of the display name.
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// Returns whether this symbol identifies the dungeon entrance.
    pub fn is_start(&self) -> bool {
        self.value == START
    }

    /// Returns whether this symbol identifies the dungeon goal.
    pub fn is_goal(&self) -> bool {
        self.value == GOAL
    }

    /// Returns whether this symbol identifies the boss room.
    pub fn is_boss(&self) -> bool {
        self.value == BOSS
    }

    /// Returns whether this symbol identifies the switch itself.
    ///
    /// Switch-state requirements are identified by [`Self::is_switch_state`].
    pub fn is_switch(&self) -> bool {
        self.value == SWITCH
    }

    /// Returns whether this symbol requires the switch to be on or off.
    ///
    /// This returns `false` for the switch item identified by [`SWITCH`].
    pub fn is_switch_state(&self) -> bool {
        self.value == SWITCH_ON || self.value == SWITCH_OFF
    }
}

/// Formats the symbol's display name, such as `A`, `Start`, or `ON`.
impl Display for Symbol {
    fn fmt(&self, f: &mut Formatter) -> Result {
        write!(f, "{}", self.name)
    }
}

/// A Godot resource containing a snapshot of a [`Symbol`].
///
/// The exported properties store the symbol's numeric identifier and name.
/// Editing either property does not automatically update the other.
#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct SymbolRes {
    base: Base<Resource>,

    /// The symbol's numeric identifier, stored as a Godot integer.
    #[export]
    pub value: i64,

    /// The symbol's display name.
    #[export]
    pub name: GString,
}

impl SymbolRes {
    /// Creates a Godot resource by copying a symbol's identifier and name.
    ///
    /// Later changes to the resource do not affect the original symbol.
    ///
    /// # Panics
    ///
    /// Requires an initialized Godot engine. Calling this method before
    /// Godot has initialized the extension can panic.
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

/// Formats the resource's numeric identifier and display name for diagnostics.
impl Debug for SymbolRes {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "Value: {}, Name: {}", self.value, self.name)
    }
}

//! Access requirements expressed as a key level and switch state.
//!
//! [`Condition`] models progression through ordered keys and an optional
//! switch-state requirement. [`ConditionRes`] provides a Godot resource
//! representation of those requirements.

// Godot Crates
use godot::{
    obj::NewGd,
    prelude::{Base, Gd, GodotClass, Resource},
};

// Standard Library
use std::cmp::max;

// Project Modules
use super::{
    symbol::{Symbol, SWITCH_OFF, SWITCH_ON},
    Debug, Display, Formatter, Result,
};

/// The switch state required by a condition.
///
/// [`Either`](Self::Either) means that the condition does not restrict
/// the switch state.
#[derive(Copy, Clone, PartialEq, Eq, Default)]
pub enum SwitchState {
    /// Accepts either switch state. This is the default.
    #[default]
    Either,

    /// Requires the switch to be off.
    Off,

    /// Requires the switch to be on.
    On,
}

impl SwitchState {
    /// Returns the corresponding switch-state symbol.
    ///
    /// Returns `None` for [`Either`](Self::Either), because it imposes no
    /// switch-state requirement.
    pub fn to_symbol(&self) -> Option<Symbol> {
        match self {
            Self::On => Some(Symbol::new(SWITCH_ON)),
            Self::Off => Some(Symbol::new(SWITCH_OFF)),
            _ => None,
        }
    }

    /// Exchanges [`On`](Self::On) and [`Off`](Self::Off).
    ///
    /// [`Either`](Self::Either) remains unchanged.
    pub fn invert(&self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
            _ => *self,
        }
    }
}

/// Access requirements consisting of a key level and switch state.
///
/// Keys are assumed to be collected in order: A, then B, then C.
/// The key level therefore records progression rather than an arbitrary
/// collection of independently acquired keys:
///
/// - Level `0` requires no keys.
/// - Level `1` requires key A.
/// - Level `2` requires progression through key B, including key A.
///
/// The switch requirement is independent of the key level.
/// [`SwitchState::Either`] imposes no switch restriction.
///
/// The default condition requires no keys and accepts either switch state.
///
/// Formatting a condition with [`Display`] produces the highest required
/// key name followed by the switch requirement, separated by a comma.
/// An unrestricted condition produces an empty string.
///
/// # Examples
///
/// ```
/// use metazelda_rs::dungeon::{Condition, SwitchState, Symbol};
///
/// let unrestricted = Condition::new();
/// let requires_b = Condition::new_from_symbol(Symbol::new(1));
///
/// assert_eq!(requires_b.get_key_level(), 2);
/// assert!(requires_b.implies_condition(unrestricted));
/// assert!(!unrestricted.implies_condition(requires_b));
///
/// let requires_b_and_on = requires_b.and_other(
///     Condition::new_from_switch_state(SwitchState::On),
/// );
/// assert_eq!(requires_b_and_on.to_string(), "B, ON");
/// ```
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Condition {
    /// The required progression level; `0` means no keys are required.
    key_level: i32,

    /// The required switch state, or `Either` for no restriction.
    switch_state: SwitchState,
}

impl Condition {
    /// Creates a condition requiring no keys and accepting either switch state.
    ///
    /// Equivalent to [`Self::default`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a condition requiring a key or switch state.
    ///
    /// [`SWITCH_ON`] and [`SWITCH_OFF`] create the corresponding switch
    /// requirement with key level `0`. Every other symbol creates a key
    /// requirement with level `symbol.get_value() + 1` and no switch restriction.
    ///
    /// Pass a nonnegative key symbol or a switch-state symbol. Other special
    /// symbols are not meaningful access requirements and are not rejected.
    ///
    /// # Panics
    ///
    /// Computing the key level can panic on integer overflow when overflow
    /// checks are enabled.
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

    /// Creates a condition with the given switch requirement and no required keys.
    pub fn new_from_switch_state(switch_state: SwitchState) -> Self {
        Self {
            key_level: 0,
            switch_state,
        }
    }

    /// Raises the key level or replaces the switch requirement in place.
    ///
    /// Uses the same symbol interpretation as [`Self::and_symbol`].
    ///
    /// # Panics
    ///
    /// Computing a key symbol's level can panic on integer overflow when
    /// overflow checks are enabled.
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

    /// Combines another condition's requirements into this condition in place.
    ///
    /// Keeps the greater key level and adopts the other switch requirement
    /// if this condition's switch requirement is `Either`.
    ///
    /// # Panics
    ///
    /// Panics if this condition requires `On` or `Off` and the other
    /// condition's switch requirement differs, including `Either`.
    fn add_condition(&mut self, condition: Condition) {
        if self.switch_state == SwitchState::Either {
            self.switch_state = condition.switch_state;
        } else {
            assert!(self.switch_state == condition.switch_state);
        }
        self.key_level = max(self.key_level, condition.key_level)
    }

    /// Returns this condition with an additional key or switch requirement.
    ///
    /// A key symbol raises the key level when necessary and preserves the switch
    /// requirement. A switch-state symbol replaces the existing switch requirement,
    /// including an opposing requirement.
    ///
    /// Pass a nonnegative key symbol or a switch-state symbol.
    ///
    /// # Panics
    ///
    /// Computing a key symbol's level can panic on integer overflow when
    /// overflow checks are enabled.
    pub fn and_symbol(self, symbol: Symbol) -> Self {
        let mut result: Condition = self;
        result.add_symbol(symbol);

        result
    }

    /// Combines key requirements and compatible switch requirements.
    ///
    /// The resulting key level is the greater of the two levels.
    /// If this condition accepts either switch state, it adopts `other`'s
    /// switch requirement.
    ///
    /// # Panics
    ///
    /// Panics if this condition requires `On` or `Off` and `other` does not
    /// require that same state. This includes `other` using `Either`.
    ///
    /// Consequently, combining conditions is not interchangeable in argument
    /// order when one switch requirement is `Either`.
    pub fn and_other(self, other: Condition) -> Self {
        // Todo: Some(other)???
        // if other.is_none() => this
        let mut result = self;
        result.add_condition(other);

        result
    }

    /// Returns whether satisfying this condition also satisfies `other`.
    ///
    /// This condition must have at least `other`'s key level. Its switch
    /// requirement must match `other`'s, unless `other` accepts either state.
    ///
    /// This compares requirements; it does not inspect a player's inventory
    /// or traverse the dungeon.
    pub fn implies_condition(&self, other: Condition) -> bool {
        self.key_level >= other.key_level
            && (self.switch_state == other.switch_state
                || other.switch_state == SwitchState::Either)
    }

    /// Returns whether this condition implies the requirement represented by a symbol.
    ///
    /// Equivalent to converting the symbol with [`Self::new_from_symbol`]
    /// and passing the result to [`Self::implies_condition`].
    ///
    /// Pass a nonnegative key symbol or a switch-state symbol.
    ///
    /// # Panics
    ///
    /// Symbol conversion can panic on integer overflow when overflow checks
    /// are enabled.
    pub fn implies_symbol(&self, symbol: Symbol) -> bool {
        self.implies_condition(Condition::new_from_symbol(symbol))
    }

    /// Returns the single key or switch-state requirement separating two conditions.
    ///
    /// If only the key levels differ, returns the key corresponding to the
    /// higher level. The levels need not be consecutive.
    ///
    /// If the key levels match and one switch requirement is `Either`,
    /// returns the other condition's switch-state symbol.
    ///
    /// Returns `None` when the conditions are equal, both components differ,
    /// or the switch requirements are opposing states (`On` and `Off`).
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

    /// Returns the required key progression level.
    ///
    /// Level `0` requires no keys; level `n` requires progression through
    /// the key whose symbol value is `n - 1`.
    pub fn get_key_level(&self) -> i32 {
        self.key_level
    }

    /// Returns the switch requirement.
    pub fn get_switch_state(&self) -> SwitchState {
        self.switch_state
    }
}

/// Creates a condition requiring no keys and accepting either switch state.
impl Default for Condition {
    fn default() -> Self {
        Self {
            key_level: 0,
            switch_state: SwitchState::Either,
        }
    }
}

/// Formats the highest required key name and any required switch state.
///
/// When both requirements are present, separates them with a comma and space,
/// for example `B, ON`. An unrestricted condition produces an empty string.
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

/// A Godot resource containing a snapshot of a [`Condition`].
///
/// The exported properties store the required key level and an integer
/// representation of the switch requirement.
#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct ConditionRes {
    base: Base<Resource>,

    /// The required key progression level, stored as a Godot integer.
    #[export]
    key_level: i64,

    /// The switch requirement: `0` for either state, `1` for off, and `2` for on.
    ///
    /// Other values are interpreted as either state during conversion.
    #[export]
    switch_state: i64,
}

impl ConditionRes {
    /// Returns the exported switch requirement's diagnostic name.
    ///
    /// Maps `1` to `Off`, `2` to `On`, and all other values to `Either`.
    fn switch_state_to_str(&self) -> String {
        match self.switch_state {
            1 => String::from("Off"),
            2 => String::from("On"),
            _ => String::from("Either"),
        }
    }

    /// Creates a Godot resource by copying a condition's requirements.
    ///
    /// Later changes to the resource do not affect the original condition.
    ///
    /// # Panics
    ///
    /// Requires an initialized Godot engine. Calling this method before
    /// Godot has initialized the extension can panic.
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

    /// Creates a condition from the resource's current property values.
    ///
    /// Switch values `1` and `2` become `Off` and `On`; all other values
    /// become `Either`.
    ///
    /// The key level is cast from `i64` to `i32` without validation.
    /// Values outside the `i32` range are truncated, and negative levels
    /// are preserved.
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

/// Formats the resource's key level and switch requirement for diagnostics.
///
/// Switch values `1` and `2` are shown as `Off` and `On`; other values
/// are shown as `Either`.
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

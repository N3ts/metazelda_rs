//! Directed connections between dungeon rooms and their optional requirements.
//!
//! [`Edge`] stores a target room ID and an optional symbol representing a
//! key or switch-state requirement. [`EdgeRes`] provides a Godot resource
//! representation of that data.

// Godot Libraries
use godot::{
    obj::NewGd,
    prelude::{Base, Gd, GodotClass, Resource},
};
// Project Modules
use super::{symbol::*, Debug, Formatter, Result};

/// A directed connection to another dungeon room.
///
/// The source room stores this edge; the edge identifies only the target
/// room. A bidirectional connection requires a separate edge in each room.
///
/// An optional [`Symbol`] describes the requirement for traversing the
/// connection. In generated dungeons, this is a key or switch-state symbol.
/// `None` means that the connection has no symbol requirement.
///
/// An edge stores data only: it does not check player inventory, evaluate
/// switch states, or verify that its target exists in a dungeon.
///
/// # Examples
///
/// ```
/// use metazelda_rs::dungeon::{Edge, Symbol};
///
/// // A connection to room 7 requiring key A.
/// let mut edge = Edge::new(7, Some(Symbol::new(0)));
///
/// assert_eq!(edge.get_target_room_id(), 7);
/// assert!(edge.has_symbol());
/// assert_eq!(edge.get_symbol().unwrap().get_name(), "A");
///
/// // Remove the requirement while preserving the destination.
/// edge.set_symbol(None);
/// assert!(!edge.has_symbol());
/// ```
#[derive(Eq, PartialEq, Clone)]
pub struct Edge {
    /// The ID of the destination room.
    target_room_id: usize,

    /// The traversal requirement, or `None` for no symbol requirement.
    symbol: Option<Symbol>,
}

impl Edge {
    /// Creates a directed connection with an optional traversal requirement.
    ///
    /// Use a key or switch-state symbol for a conditional connection, or
    /// `None` for a connection without a symbol requirement.
    ///
    /// This constructor does not validate the target ID or symbol, add the
    /// edge to a room, or create a reverse connection.
    pub fn new(target_room_id: usize, symbol: Option<Symbol>) -> Edge {
        Self {
            target_room_id,
            symbol,
        }
    }

    /// Creates a directed connection without a symbol requirement.
    ///
    /// Equivalent to calling [`Self::new`] with `None`.
    pub fn new_no_symbol(target_room_id: usize) -> Edge {
        Self::new(target_room_id, None)
    }

    /// Returns whether this connection has a symbol requirement.
    ///
    /// This checks for the presence of a symbol, not whether a player
    /// satisfies the requirement.
    pub fn has_symbol(&self) -> bool {
        self.symbol.is_some()
    }

    /// Returns an owned copy of the connection's requirement.
    ///
    /// Returns `None` if no symbol requirement is set. Changing the returned
    /// value does not change this edge.
    pub fn get_symbol(&self) -> Option<Symbol> {
        self.symbol.clone()
    }

    /// Replaces the connection's requirement.
    ///
    /// Pass `None` to remove the requirement. This changes only this edge;
    /// any reverse connection must be updated separately.
    pub fn set_symbol(&mut self, symbol: Option<Symbol>) {
        self.symbol = symbol;
    }

    /// Returns the destination room's ID.
    pub fn get_target_room_id(&self) -> usize {
        self.target_room_id
    }
}

/// A Godot resource containing a snapshot of an [`Edge`].
///
/// The exported properties store the destination room ID and optional
/// symbol requirement. The resource does not hold a reference to the
/// destination room.
///
/// Editing this resource does not update the original edge.
#[derive(GodotClass)]
#[class(init, base = Resource)]
pub struct EdgeRes {
    base: Base<Resource>,

    /// The destination room's ID, stored as a Godot integer.
    #[export]
    target_room_id: i64,

    /// The symbol requirement, or `None` for no symbol requirement.
    #[export]
    symbol: Option<Gd<SymbolRes>>,
}

impl EdgeRes {
    /// Creates a Godot resource by copying an edge's data.
    ///
    /// If the edge has a symbol requirement, a new [`SymbolRes`] is
    /// created for it. The destination ID is cast from `usize` to `i64`
    /// without range validation.
    ///
    /// # Panics
    ///
    /// Requires an initialized Godot engine. Calling this method before
    /// Godot has initialized the extension can panic.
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

/// Formats the destination room ID and optional symbol resource for diagnostics.
///
/// An absent symbol is shown as `None`.
/// Formatting borrows the symbol resource, if present, and can panic if
/// that resource is already mutably borrowed.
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

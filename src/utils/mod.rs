//! Supporting utilities for dungeon generation and spatial calculations.
//!
//! Includes diagnostic controls, cardinal directions, ID allocation,
//! and extensions for Godot vectors and rectangles.

/// Configurable diagnostic output through Godot.
pub mod debug;

/// Cardinal directions, direction collections, and vector conversions.
pub mod direction;

/// Sequential ID dispensing.
pub mod id_handling;

/// Selection of unused integer keys.
pub mod new_usize;

/// Floating-point rectangle scaling.
pub mod rect2_ext;

/// Integer rectangle construction, measurements, and transformations.
pub mod rect2i_ext;

/// Cardinal adjacency and free-neighbor selection.
pub mod vector2i_ext;

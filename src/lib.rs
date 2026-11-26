//! Procedural generation of Zelda-style dungeon layouts and progression.
//!
//! # About
//! `metazelda_rs` is a Rust port of Tom Coxon's MetaZelda, intended for use
//! with Godot through the `godot` Rust bindings.
//!
//! The library generates a graph of rooms with spatial coordinates,
//! connections, keys, locks, an entrance, a boss, and an optional goal.
//! It can also place a switch and connections requiring particular switch
//! states. Each room receives an intensity value that a game can use to
//! guide encounter difficulty or pacing.
//!
//! Games consuming this library are responsible for turning this data into
//! scenes, geometry, encounters, and gameplay.
//!
//! ## Dungeon structure
//!
//! A [`Room`](crate::dungeon::Room) stores its coordinates, an optional
//! item or special marker, access conditions, and outgoing connections.
//! Each [`Edge`](crate::dungeon::Edge) identifies a target room and may
//! require a key or switch state.
//!
//! Keys follow an ordered progression: A, then B, then C, and so on.
//! A [`Condition`](crate::dungeon::Condition) expresses the required key
//! level and switch state.
//!
//! Rooms also retain parent and child relationships describing the
//! generation tree. Additional connections can create loops without
//! changing that hierarchy.
//!
//! ## Generating a dungeon
//!
//! Configure the available space and progression rules through a
//! [`DungeonConstraints`](crate::generators::constraints::DungeonConstraints)
//! implementation, then pass those constraints and a random seed to
//! [`MZDungeonGenerator`](crate::generators::implementations::MZDungeonGenerator).
//!
//! The included
//! [`CountConstraints`](crate::generators::constraints::CountConstraints)
//! places rooms on a cardinal grid with one coordinate per room,
//! starting at the origin and allowing positions where `y <= 0`.
//!
//! ```no_run
//! use metazelda_rs::prelude::*;
//! use metazelda_rs::prelude::generator_constraints::CountConstraints;
//!
//! fn example_function() -> Result<(), Box<dyn std::error::Error>> {
//!     let constraints = CountConstraints::new(
//!         30,   // Room count.
//!         3,    // Key count.
//!         0,    // Disable switches.
//!         0.2,  // Probability used when adding extra connections.
//!     );
//!
//!     let mut generator = MZDungeonGenerator::<MZDungeon, CountConstraints>::new(
//!         42, // Random seed.
//!         Box::new(constraints),
//!         false, // Print generation progress.
//!         false, // Print retry warnings.
//!         false, // Print verbose diagnostics.
//!     );
//!
//!     generator.generate()?;
//!
//!     // Take ownership of the generated dungeon.
//!     let dungeon = generator.consume_dungeon()?;
//!     assert_eq!(dungeon.room_count(), 30);
//!     
//!     Ok(())
//! }
//! ```
//!
//! Generation can fail when a layout cannot satisfy the configured constraints.
//! The generator retries failed attempts before returning an error.
//!
//! ## Generation process
//!
//! The standard generator:
//!
//! 1. Creates the entrance and grows a tree of rooms with key-gated regions.
//! 2. Selects boss and optional goal rooms.
//! 3. Optionally places a switch and switch-gated connections.
//! 4. Assigns room intensity values and places keys.
//! 5. Adds connections between neighboring rooms where access conditions permit.
//! 6. Checks acceptance rules and the existence of reverse connections.
//!
//! These checks do not include an independent solver for the complete
//! key-and-switch progression.
//!
//! ## Godot integration
//!
//! First set up a Rust GDExtension for your Godot 4 project using the
//! [gdext book](https://godot-rust.github.io/book/). It explains the Rust
//! extension crate, extension entry point, and `.gdextension` configuration
//! used to load the compiled library into Godot. See the
//! [gdext API documentation](https://godot-rust.github.io/docs/gdext/master/godot/)
//! for the binding types and macros; those pages track the development version,
//! so consult the documentation for your installed version when needed.
//!
//! Add this library to the Rust extension crate's `Cargo.toml` dependencies:
//!
//! ```toml
//! [dependencies]
//! godot = "0.4.5"
//! metazelda_rs = { git = "https://github.com/N3ts/metazelda_rs" }
//! ```
//!
//! Alternatively, use `metazelda_rs = { path = "../metazelda_rs" }` for a
//! local checkout, adjusting the path relative to the extension's `Cargo.toml`.
//! Use a compatible `godot` dependency in both crates so that their Godot
//! types can be used together.
//!
//! The [`prelude::class_resources`] module
//! exposes Godot `Resource` counterparts for the dungeon data types.
//! Conversion methods create snapshots containing exported properties,
//! with room relationships represented by IDs.
//!
//! In your extension's Rust source, use the generator as shown above and
//! convert its output when you need a Godot resource:
//!
//! ```no_run
//! use godot::prelude::Gd;
//! use metazelda_rs::prelude::MZDungeon;
//! use metazelda_rs::prelude::class_resources::MZDungeonRes;
//!
//! fn to_godot_resource(mut dungeon: MZDungeon) -> Gd<MZDungeonRes> {
//!     MZDungeonRes::from_mz_dungeon(&mut dungeon)
//! }
//! ```
//!
//! Resource conversion creates Godot objects and requires an initialized
//! Godot engine. Call it from your extension code after Godot has loaded
//! the extension, for example from a node's `ready` method.
//!
//! To make generation available to GDScript, define a method on one of your
//! extension's Godot classes and expose it using `#[godot_api]` and `#[func]`.
//! That method can generate a dungeon and return its `MZDungeonRes` resource.
//!
//! ## Extending the library
//!
//! Implement the
//! [`DungeonConstraints`](crate::generators::constraints::DungeonConstraints)
//! trait to customize adjacency, room coordinates, item placement, and acceptance
//! rules. The [`Dungeon`](crate::dungeon::Dungeon) and
//! [`DungeonGenerator`](crate::generators::DungeonGenerator) traits provide
//! interfaces for alternative dungeon and generator implementations.

// Project Modules

/// Dungeon data types, access conditions, and room-management interfaces.
pub mod dungeon;

/// Dungeon generation interfaces, algorithms, constraints, and errors.
pub mod generators;

/// Convenient imports for commonly used types and grouped re-exports.
pub mod prelude;

/// Diagnostic, direction, ID-allocation, and spatial utilities.
pub mod utils;

// Re-exports

/// Random-number generation and slice-shuffling utilities re-exported from `rand`
/// and `rand_pcg`.
///
/// Includes `Pcg64Mcg` from `rand_pcg` and `SeedableRng`, `Rng`,
/// `RngExt`, and `SliceRandom` from `rand`.
/// Use `SeedableRng` to initialize a generator from a seed and
/// `SliceRandom` to shuffle slices. Import `RngExt` for `random` and `random_range`.
pub mod rng {
    pub use rand::{seq::SliceRandom, Rng, RngExt, SeedableRng};
    pub use rand_pcg::Pcg64Mcg;
}

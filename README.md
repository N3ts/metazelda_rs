# `metazelda_rs`
`metazelda_rs` is a Rust port of Tom Coxon’s [`metazelda`](https://github.com/tcoxon/metazelda) for generating data structures representing Zelda-style dungeon layouts and progression. It generates room graphs with spatial coordinates, connections, keys, locks, boss rooms, optional goals, and switch conditions. You can turn the generated data into dungeon scenes for your own game. This library is intended for use with the Godot game Engine through [gdext](https://godot-rust.github.io/).

## Project Status
This is a pre-release of version 0.1.3 of `metazelda_rs`; a reimplementation of Tom Coxon's `metazelda`. This project is still a work in progress and is therefore not production ready. Expect potential bugs or panics regarding mutable borrows of `RefCell` objects. 

The current state of this reimplementation only offers the standard dungeon generator so far. There is still a lot of fixing up to do, and any other original features still have to be implemented.

## Background
This project was created as practice for me to learn how to create graph structures using `Rc<RefCell<T>>`, without creating any memory bugs related to circular references. Even though I am currently dealing with other personal projects, I decided to pre-release it just to get it out there. It will have to sit on the back burner for a while, but I will get back to this. 

## Godot Integration
### Dependencies
Once you configured your Godot Project with `gdext` ([Tutorial](https://godot-rust.github.io/book/intro/hello-world.html)), include `metazelda_rs` in your project's `Cargo.toml`:
```
[dependencies]
metazelda_rs = { version = "0.1.3", git = "https://github.com/N3ts/metazelda_rs", branch = "pre-releases"}
```
### Execution
Include the necessary modules and datatypes (check documentation on which modules are available), and execute the generator. To use the generated dungeon in Godot, convert it into a `MZDungeonRes` resource. The resource stores a snapshot of the dungeon data, with room relationships represented by IDs. Check the [documentation](#documentation) for more details.

``` rust
use std::error::Error;
use godot::prelude::Gd;
use metazelda_rs::prelude::{
    *,
    generator_constraints::CountConstraints, 
    class_resources::MZDungeonRes,
};

fn generate_example_dungeon() -> Result<Gd<MZDungeonRes>, Box<dyn Error>> {
    let constraints = CountConstraints::new(
        30,   // Room count.
        3,    // Key count.
        0,    // Disable switches.
        0.2,  // Probability of adding extra connections.
    );
    
    let mut generator = MZDungeonGenerator::<MZDungeon, CountConstraints>::new(
        42, // Random seed.
        Box::new(constraints),
        false, // Print generation progress.
        false, // Print retry warnings.
        false, // Verbose output.
    );

    // Execute Dungeon generation.
    generator.generate()?;
    
    // Take ownership of the generated dungeon.
    let mut dungeon = generator.consume_dungeon()?;
    assert_eq!(dungeon.room_count(), 30);
    
    // Convert dungeon to Godot resource type
    let resource = MZDungeonRes::from_mz_dungeon(&mut dungeon);

    Ok(resource)
}

```

Conversion creates Godot objects and requires an initialized Godot engine. Call it from your extension after Godot has loaded the extension, for example from a node's `ready` method.

## Data Structures
> [!NOTE]
> The following UML diagrams are simplified for a brief overview of the relevant data structures and don't always represent exact function- and parameter types. Check the [documentation](#documentation) for more information!

### Dungeon
A dungeon is a graph made of rooms connected by edges. The `Dungeon` trait defines the interface for managing this graph; the standard implementation, `MZDungeon`, stores rooms in a map indexed by room ID. See the following simplified UML diagram for an overview of the data structure:

![Simplified UML Diagram – Dungeon Graph](uml/Dungeon.svg)

- `Dungeon` defines the interface for adding, finding, and removing rooms, managing connections, and querying dungeon properties. `MZDungeon` is the standard implementation: it stores shared room references in an ordered map indexed by room ID and tracks properties such as the spatial bounds.
- `Room` stores its ID, occupied grid coordinates, an optional item or special marker, access conditions, and an intensity value for encounter pacing.
- `Edge` describes an outgoing connection by its destination room ID and an optional key or switch-state requirement. A connection that can be traversed in both directions needs an edge in each room.
- `Symbol` represents keys and special markers such as the entrance, boss, goal, switch, and switch states. A room's symbol describes its contents or role; an edge's symbol describes its traversal requirement.
- `Condition` describes the key level and switch state required to access a room. Keys follow an ordered progression: A, then B, then C, and so on.

Rooms also have parent and child relationships representing the generation tree. These are separate from traversal edges: extra connections can create loops in the dungeon graph without changing the tree. Rooms are shared through `Rc<RefCell<Room>>`; children use strong references, while parents use weak references to avoid ownership cycles in the tree.

These structures describe the generated layout and progression rules. Your game uses them to build rooms, place encounters and items, and enforce access requirements during play.

### Dungeon Generator
The following is a simplified overview of the dungeon generator and its relevant components:

![Simplified UML Diagram – Dungeon Generator](uml/DungeonGenerator.svg)

- `DungeonGenerator<D>` defines the generation lifecycle for a dungeon type implementing `Dungeon`; these operations also return errors when generation or result retrieval fails: 
    - `generate()` attempts generation
    - `get_dungeon()` provides shared access to the result 
    - `consume_dungeon()` transfers ownership of the stored dungeon to the caller  
- `MZDungeonGenerator<D, C>` is the standard implementation. It combines a random seed with constraints to build a dungeon containing ordered key progression, a boss, an optional goal, optional switch-controlled connections, and room intensity values. The dungeon type `D` stores the result, while the constraints type `C` supplies the generation rules.
- `DungeonConstraints<D>` defines those rules: room, key, and switch counts; candidate entrance locations; room coordinates and adjacency; item-placement restrictions; and acceptance criteria for the completed dungeon.
- `CountConstraints` is an included and simplified constraints implementation. It configures room, key, and switch counts and the probability of additional connections, placing rooms on a cardinal grid starting at the origin with `y <= 0`.
- `Dungeon` and `MZDungeon` represent the output of generation, as described above. The generator constructs and connects their rooms according to the supplied constraints.

Use `MZDungeonGenerator` with `CountConstraints` to generate a standard layout, or provide your own `DungeonConstraints` implementation to customize its generation rules. You can also implement `DungeonGenerator` to provide a different generation algorithm.

### Godot Ressources

The resource types expose dungeon data as Godot `Resource` objects, held in Rust through `Gd<T>`. Their exported properties let your extension pass generated data to GDScript and make it available in Godot's Inspector, where your game can use it to construct scenes and gameplay.

- `MZDungeonRes` contains the dungeon's room resources and spatial bounds.
- `RoomRes` contains a room's coordinates, item, access conditions, intensity, hierarchy IDs, and outgoing connections.
- `EdgeRes` contains a connection's destination room ID and optional traversal requirement.
- `SymbolRes` contains a key or special marker's numeric identifier and display name.
- `ConditionRes` contains the required key progression level and switch state.

Conversion creates a snapshot rather than a live link to the original Rust dungeon. Changes to either representation do not automatically update the other. Room relationships use IDs instead of direct room references; these resources store data, while your game implements the corresponding visuals and behavior.

## Reproducible generation

Generation currently uses `rand_pcg::Pcg64Mcg`, a deterministic, portable, 64-bit PCG generator  – therefore no 32-bit support (yet?). Recreating a generator with the same seed, constraints and settings should reproduce its output within the same build. Repeated calls on one generator advance its random state rather than restarting it.

## Documentation

Inside the repository root, run the following command to build the API documentation and open it in your browser:

```sh
cargo doc --no-deps --open
```

The generated documentation is stored in `target/doc/metazelda_rs/index.html`.

## Origin and licensing

This repository contains a Rust port of the original Java project by the name of [`metazelda`](https://github.com/tcoxon/metazelda) by Tom Coxon. The port is based on commit 6914806c623bd3266a693b81a55af0b18cafb863.

The upstream license notice is reproduced in [`LICENSE.upstream`](LICENSE.upstream) as-is. This port is licensed under the BSD 3-Clause License as well; see [`LICENSE`](LICENSE) for details. For more details on the upstream license, see [COPYRIGHT](COPYRIGHT). For any other license notices, see [`THIRD_PARTY_LICENSES.html`](THIRD_PARTY_LICENSES.html).

This project is not endorsed by Tom Coxon or the original contributors.

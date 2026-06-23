# README

This is a pre-release of version 0.1.1 of `metazeldda_rs`; a reimplementation of Tom Coxon's `metazelda`.

This project and its README are still a work in progress and are therefore not production ready. Expect potential bugs or panics regarding mutable borrows of `RefCell` objects. Some re-exports may also be faulty, though so far there hasn't been any trouble accessing types that were intended to be accessible.
`metazeldda_rs` is intended for use in the Godot game engine using [gdext](https://godot-rust.github.io/).

This project was created as practice for me to learn how to create graph structures using `Rc<RefCell<T>>`, without creating any memory bugs related to circular references. Even though I am currently dealing with other personal projects, I decided to pre-release it just to get it out there. It will have to sit on the back burner for a while, but I will get back to this. 

The current state of this reimplementation only offers the standard dungeon generator so far. There is still a lot of fixing up to do, and the other features still have to be implemented.

## Todo:
- Overview of the project in the README
    - `Resource` objects are available for in-engine; what are they for? 
        - (Every object in the `dungeon` module should have a corresponding `Resource`-type)
    - How do `Dungeon` related objects work? 
    - How do any of the important algorithms work? 
- Signals were dismissed at some point in development and may be reimplemented
- Still have to write decent documentation and link everything related to each other 
    - Types 
    - Function
    - Constants
    - etc.
- Implement other features from the original version 3 branch
- And more...

## Origin and licensing

This repository contains a Rust port of the original Java project by the name of [`metazelda`](https://github.com/tcoxon/metazelda) by Tom Coxon. The port is based on commit 6914806c623bd3266a693b81a55af0b18cafb863.

The upstream license notice is reproduced in [`LICENSE.upstream`](https://github.com/N3ts/metazelda_rs/blob/main/LICENSE.upstream) as-is. This port is licensed under the BSD 3-Clause License as well; see [`LICENSE`](https://github.com/N3ts/metazelda_rs/blob/main/LICENSE) for details. For more details on the upstream license, see [COPYRIGHT](https://github.com/N3ts/metazelda_rs/blob/main/COPYRIGHT). For any other license notices, see [`THIRD_PARTY_LICENSES.html`](https://github.com/N3ts/metazelda_rs/blob/main/THIRD_PARTY_LICENSES.html).

This project is not endorsed by Tom Coxon or the original contributors.

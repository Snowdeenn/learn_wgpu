#![allow(dead_code, unused_imports)]

// Fixtures name this module `collections`, matching the real crate hierarchy
// while keeping memory and validation private in the library itself.
#[path = "../../src/collections/memory/mod.rs"]
pub mod memory;
#[path = "../../src/collections/validation/mod.rs"]
pub mod validation;

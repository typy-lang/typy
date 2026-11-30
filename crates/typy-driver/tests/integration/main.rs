//! The integration tests of `typy-driver`, one module per area, built as one test program so the
//! crate links its tests once.

mod any_values;
mod casts;
mod codes;
mod generators;
mod golden;
mod lazy_imports;
mod pipeline;
mod self_values;
mod size;
mod unpacking;

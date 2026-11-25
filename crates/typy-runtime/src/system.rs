//! The functions of the private module `_typy`, through which the standard library modules
//! written in Python reach the operating system (ADR-0007, LIB-30): its clocks, `sleep`, the
//! calendar of the C library, its randomness, and SHA-512.

mod calendar;
mod clock;
mod entropy;
mod sha512;

#[cfg(test)]
mod tests;

//! The functions of the private module `_typy`, through which the standard library modules
//! written in Python reach the operating system (ADR-0007, LIB-30): its clocks, `sleep`, the
//! calendar of the C library, its randomness, SHA-512, and the file system and environment
//! `os.path` reads.

mod calendar;
mod clock;
mod entries;
mod entropy;
mod file_system;
mod sha512;

#[cfg(test)]
mod tests;

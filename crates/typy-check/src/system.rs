//! The functions of the private module `_typy`, through which a standard library module
//! written in Python reaches the operating system (ADR-0007, LIB-30). Only a module of the
//! standard library imports it; a program that does is refused as for any module TyPy does
//! not give (LIB-08).

use crate::types::Type;

/// A function of `_typy`, which the runtime gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemFunction {
    /// `clock(which: int) -> float`: the seconds of the wall clock (0), the monotonic clock
    /// (1), the process's CPU time (2) or the thread's (3).
    Clock,
    /// `clock_ns(which: int) -> int`: the same in nanoseconds.
    ClockNs,
    /// `sleep(seconds: float) -> None`.
    Sleep,
    /// `broken_down(seconds: float, local: bool) -> list[int]`: the ten fields of a time,
    /// in local time or in UTC.
    BrokenDown,
    /// `zone_of(seconds: float, local: bool) -> str`: the name of the time zone at that
    /// time, local or UTC.
    ZoneOf,
    /// `mktime(fields: list[int]) -> float`: the seconds of a local time.
    Mktime,
    /// `strftime(format: str, fields: list[int], zone: str, offset: int) -> str`.
    Strftime,
    /// `zone_info() -> list[int]`: `timezone`, `altzone` and `daylight`.
    ZoneInfo,
    /// `zone_names() -> list[str]`: `tzname`.
    ZoneNames,
    /// `urandom(count: int) -> bytes`: random bytes of the system.
    Urandom,
    /// `sha512(data: bytes) -> bytes`: the digest of the data.
    Sha512,
}

/// Each function of `_typy` by its name.
const FUNCTIONS: [(&str, SystemFunction); 11] = [
    ("clock", SystemFunction::Clock),
    ("clock_ns", SystemFunction::ClockNs),
    ("sleep", SystemFunction::Sleep),
    ("broken_down", SystemFunction::BrokenDown),
    ("zone_of", SystemFunction::ZoneOf),
    ("mktime", SystemFunction::Mktime),
    ("strftime", SystemFunction::Strftime),
    ("zone_info", SystemFunction::ZoneInfo),
    ("zone_names", SystemFunction::ZoneNames),
    ("urandom", SystemFunction::Urandom),
    ("sha512", SystemFunction::Sha512),
];

impl SystemFunction {
    /// Returns the function of `_typy` named `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        FUNCTIONS
            .iter()
            .find(|(each, _)| *each == name)
            .map(|(_, function)| *function)
    }

    /// Returns the function's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        FUNCTIONS
            .iter()
            .find(|(_, function)| *function == self)
            .map_or("", |(name, _)| name)
    }

    /// Returns the types of the function's parameters, each given by position, and its
    /// result type.
    #[must_use]
    pub fn signature(self) -> (Vec<Type>, Type) {
        let ints = || Type::List(Box::new(Type::Int));
        match self {
            Self::Clock => (vec![Type::Int], Type::Float),
            Self::ClockNs => (vec![Type::Int], Type::Int),
            Self::Sleep => (vec![Type::Float], Type::NoneType),
            Self::BrokenDown => (vec![Type::Float, Type::Bool], ints()),
            Self::ZoneOf => (vec![Type::Float, Type::Bool], Type::Str),
            Self::Mktime => (vec![ints()], Type::Float),
            Self::Strftime => (vec![Type::Str, ints(), Type::Str, Type::Int], Type::Str),
            Self::ZoneInfo => (Vec::new(), ints()),
            Self::ZoneNames => (Vec::new(), Type::List(Box::new(Type::Str))),
            Self::Urandom => (vec![Type::Int], Type::Bytes),
            Self::Sha512 => (vec![Type::Bytes], Type::Bytes),
        }
    }
}

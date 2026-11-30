//! The functions of the private module `_typy`, through which a standard library module
//! written in Python reaches the operating system (ADR-0007, LIB-30). Only a module of the
//! standard library imports it; a program that does is refused as for any module TyPy does
//! not give (LIB-08).

use crate::exception::{BuiltinException, ExceptionClass};
use crate::types::{Type, TypeObjectOf};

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
    /// `stat(path: str, follow: bool) -> list[int]`: `st_mode`, `st_ino`, `st_dev`,
    /// `st_nlink`, `st_uid`, `st_gid`, `st_size` and the seconds and nanoseconds of the
    /// access, modification and change times, through a last symbolic link when `follow`
    /// is true; or the error number alone (LIB-35).
    Stat,
    /// `fstat(descriptor: int, named: bool) -> list[int]`: the same of an open descriptor;
    /// with `named` an error raises `OSError` naming the descriptor, as `os.stat` does.
    Fstat,
    /// `getcwd() -> bytes`: the working directory, raising `OSError` as `os.getcwd` does.
    Getcwd,
    /// `readlink(path: str) -> bytes`: the target of a symbolic link, raising `OSError`.
    Readlink,
    /// `strerror(errno: int) -> str`: the text of an error number.
    Strerror,
    /// `getenv(name: str) -> list[bytes]`: the value of an environment variable, or nothing.
    Getenv,
    /// `home(user: str) -> list[bytes]`: the home directory of a user, of the process's own
    /// for an empty name, or nothing.
    Home,
    /// `listdir(path: str) -> list[bytes]`: the names of a directory's entries, raising
    /// `OSError` as `os.listdir` does.
    Listdir,
    /// `mkdir(path: str, mode: int) -> int`: makes a directory; the error number or 0.
    Mkdir,
    /// `rmdir(path: str) -> int`: removes an empty directory; the error number or 0.
    Rmdir,
    /// `unlink(path: str) -> int`: removes a file or a link; the error number or 0.
    Unlink,
    /// `rename(source: str, target: str) -> int`: renames an entry; the error number or 0.
    Rename,
    /// `touch(path: str, mode: int, exist_ok: bool) -> int`: sets an existing file's times or
    /// creates it, as `Path.touch` does; the error number or 0.
    Touch,
    /// `copy(value: object) -> object`: a shallow copy, as `copy.copy` makes it (LIB-33).
    Copy,
    /// `deepcopy(value: object, memo: dict[int, Any] | None) -> object`: a deep copy through
    /// the memo, as `copy.deepcopy` makes it (LIB-33).
    Deepcopy,
    /// `warning(category: type[Warning], text: str) -> Warning`: a warning of the category
    /// with the one argument `text`, as calling a class without an `__init__` of its own
    /// makes it (LIB-38).
    Warning,
}

/// Each function of `_typy` by its name.
const FUNCTIONS: [(&str, SystemFunction); 27] = [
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
    ("stat", SystemFunction::Stat),
    ("fstat", SystemFunction::Fstat),
    ("getcwd", SystemFunction::Getcwd),
    ("readlink", SystemFunction::Readlink),
    ("strerror", SystemFunction::Strerror),
    ("getenv", SystemFunction::Getenv),
    ("home", SystemFunction::Home),
    ("listdir", SystemFunction::Listdir),
    ("mkdir", SystemFunction::Mkdir),
    ("rmdir", SystemFunction::Rmdir),
    ("unlink", SystemFunction::Unlink),
    ("rename", SystemFunction::Rename),
    ("touch", SystemFunction::Touch),
    ("copy", SystemFunction::Copy),
    ("deepcopy", SystemFunction::Deepcopy),
    ("warning", SystemFunction::Warning),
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
            Self::Stat => (vec![Type::Str, Type::Bool], ints()),
            Self::Fstat => (vec![Type::Int, Type::Bool], ints()),
            Self::Getcwd => (Vec::new(), Type::Bytes),
            Self::Readlink => (vec![Type::Str], Type::Bytes),
            Self::Strerror => (vec![Type::Int], Type::Str),
            Self::Getenv | Self::Home | Self::Listdir => {
                (vec![Type::Str], Type::List(Box::new(Type::Bytes)))
            }
            Self::Mkdir => (vec![Type::Str, Type::Int], Type::Int),
            Self::Rmdir | Self::Unlink => (vec![Type::Str], Type::Int),
            Self::Rename => (vec![Type::Str, Type::Str], Type::Int),
            Self::Touch => (vec![Type::Str, Type::Int, Type::Bool], Type::Int),
            Self::Copy => (vec![Type::Object], Type::Object),
            Self::Deepcopy => {
                let memo = Type::Dict(Box::new(Type::Int), Box::new(Type::Any));
                (
                    vec![Type::Object, Type::Optional(Box::new(memo))],
                    Type::Object,
                )
            }
            Self::Warning => {
                let warning = ExceptionClass::Builtin(BuiltinException::Warning);
                let category =
                    Type::TypeObject(Some(Box::new(TypeObjectOf::Exception(warning.clone()))));
                (vec![category, Type::Str], Type::Exception(warning))
            }
        }
    }
}

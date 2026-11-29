//! The sanitizers a build links with (CLI-35, ADR-0169).

/// A sanitizer `--sanitize` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sanitizer {
    /// AddressSanitizer, which reports invalid memory use and, through LeakSanitizer, leaks.
    Address,
}

impl Sanitizer {
    /// Returns the name `--sanitize` takes, which `cc -fsanitize=` takes too.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Address => "address",
        }
    }

    /// Returns the sanitizer `name` names, or `None` for another name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        (name == Self::Address.name()).then_some(Self::Address)
    }

    /// Returns the directory under `<prefix>/lib` of the runtime built with the sanitizer.
    #[must_use]
    pub const fn runtime_directory(self) -> &'static str {
        match self {
            Self::Address => "typy-asan",
        }
    }
}

#[cfg(test)]
mod tests;

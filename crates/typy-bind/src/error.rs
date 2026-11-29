//! The errors that stop `typy bind` before it reads a declaration.

use std::fmt;

/// Why a header cannot be bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindError {
    /// A header cannot be read.
    Header {
        /// The header, as the request names it.
        header: String,
        /// What the system said.
        reason: String,
    },
    /// The C compiler that preprocesses the header is not installed.
    CompilerNotFound {
        /// The program `typy bind` looked for.
        compiler: String,
    },
    /// The C preprocessor could not run, or refused the header, as it does for a missing
    /// file or an `#include` it cannot find.
    Preprocessor {
        /// The C compiler `typy bind` ran.
        compiler: String,
        /// The command it ran, with its arguments.
        command: String,
        /// What went wrong, as a phrase: "failed with exit status 1".
        reason: String,
        /// What the preprocessor wrote to standard error.
        stderr: String,
    },
}

impl fmt::Display for BindError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Header { header, reason } => {
                write!(formatter, "`{header}` cannot be read: {reason}")
            }
            Self::CompilerNotFound { compiler } => {
                write!(
                    formatter,
                    "the C toolchain program `{compiler}` was not found"
                )
            }
            Self::Preprocessor {
                compiler, reason, ..
            } => write!(formatter, "the C preprocessor `{compiler} -E` {reason}"),
        }
    }
}

impl std::error::Error for BindError {}

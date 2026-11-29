//! Finds the runtime archive of a target and checks that it comes from this TyPy version.

use camino::{Utf8Path, Utf8PathBuf};
use typy_codegen::TargetTriple;
use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics};

use crate::{BuildMode, Sanitizer};

const MARKER: &[u8] = b"typy-runtime-version:";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const FILE_NAME: &str = "libtypy_runtime.a";

/// A runtime archive whose version matches the compiler's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeArchive {
    path: Utf8PathBuf,
}

fn refused(message: String) -> Diagnostics {
    Diagnostics::from(
        Diagnostic::without_location(DiagnosticCode::error(703), message).with_help(
            "reinstall TyPy; in a TyPy checkout, `make runtime` builds and stages the archive",
        ),
    )
}

impl RuntimeArchive {
    /// Returns the archive installed with the compiler at `executable`, for `triple` and a build
    /// in `mode`: `<prefix>/lib/typy/<triple>/libtypy_runtime.a` for `<prefix>/bin/typy`, or
    /// `lib/typy-small/` for `--release-small` (ADR-0100).
    pub fn beside(
        executable: &Utf8Path,
        triple: TargetTriple,
        mode: BuildMode,
    ) -> Result<Self, Diagnostics> {
        Self::open(&Self::path_beside(executable, triple, mode))
    }

    /// Returns where the archive for `triple` and `mode` is for the compiler at `executable`,
    /// `<prefix>/lib/typy/<triple>/` or `<prefix>/lib/typy-small/<triple>/`, without opening
    /// it, for `typy print paths` (CLI-25).
    #[must_use]
    pub fn path_beside(
        executable: &Utf8Path,
        triple: TargetTriple,
        mode: BuildMode,
    ) -> Utf8PathBuf {
        installed(executable, mode.runtime_directory(), triple)
    }

    /// Opens the archive of the runtime built with `sanitizer` for `triple`, which a build
    /// that `--sanitize` names links, `<prefix>/lib/typy-asan/<triple>/` for AddressSanitizer
    /// (CLI-35, ADR-0169); missing, or from another version, it is E0703.
    pub fn sanitized(
        executable: &Utf8Path,
        triple: TargetTriple,
        sanitizer: Sanitizer,
    ) -> Result<Self, Diagnostics> {
        Self::open(&installed(
            executable,
            sanitizer.runtime_directory(),
            triple,
        ))
    }

    /// Returns the archive at `path`, after checking that its version is the compiler's.
    pub fn open(path: &Utf8Path) -> Result<Self, Diagnostics> {
        checked(path)?;
        Ok(Self {
            path: path.to_owned(),
        })
    }

    /// Returns the runtime as LLVM bitcode, `libtypy_runtime.bc` beside the archive, for
    /// `-C inline-runtime=yes` (CLI-31). Bitcode encodes its strings, so the archive's
    /// version, which one build of the runtime writes beside it, stands for the bitcode's.
    pub fn bitcode(&self) -> Result<Utf8PathBuf, Diagnostics> {
        let path = self.path.with_extension("bc");
        if !path.is_file() {
            return Err(refused(format!(
                "the runtime bitcode {path} is missing, which `-C inline-runtime=yes` links"
            )));
        }
        Ok(path)
    }

    /// Returns the archive's path.
    #[must_use]
    pub fn path(&self) -> &Utf8Path {
        &self.path
    }
}

/// Checks that the runtime archive at `path` holds the compiler's version.
/// Returns the archive in `<prefix>/lib/<directory>/<triple>/` for the compiler at
/// `executable`, `<prefix>/bin/typy`.
fn installed(executable: &Utf8Path, directory: &str, triple: TargetTriple) -> Utf8PathBuf {
    let prefix = executable
        .parent()
        .and_then(Utf8Path::parent)
        .unwrap_or_else(|| Utf8Path::new("."));
    prefix
        .join("lib")
        .join(directory)
        .join(triple.as_str())
        .join(FILE_NAME)
}

fn checked(path: &Utf8Path) -> Result<(), Diagnostics> {
    {
        let bytes = std::fs::read(path)
            .map_err(|error| refused(format!("cannot read the runtime archive {path}: {error}")))?;
        let Some(start) = bytes
            .windows(MARKER.len())
            .position(|window| window == MARKER)
        else {
            return Err(refused(format!("{path} is not a TyPy runtime archive")));
        };
        let rest = &bytes[start + MARKER.len()..];
        let end = rest
            .iter()
            .position(|byte| *byte == b'\n')
            .unwrap_or(rest.len());
        let found = String::from_utf8_lossy(&rest[..end]);
        if found != VERSION {
            return Err(refused(format!(
                "the runtime archive {path} is from TyPy {found}, not {VERSION}"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

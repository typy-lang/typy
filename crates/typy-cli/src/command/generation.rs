//! Resolves what the code generation flags choose: `native` to this machine's processor and
//! features, any other processor checked against LLVM's list for the target, and a sanitizer
//! checked against the build (CLI-20, CLI-21, CLI-30, CLI-35).

use typy_build::{BuildMode, Sanitizer};
use typy_codegen::{Target, TargetTriple};

use crate::arguments::Choice;

/// How a build generates code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Generation {
    /// The build mode, from the optimisation level.
    pub(super) mode: BuildMode,
    /// The processor, `None` for the target's baseline.
    pub(super) processor: Option<String>,
    /// The features beside the processor's, as LLVM writes them.
    pub(super) features: String,
    /// Whether the runtime is linked as LLVM bitcode, which the optimiser inlines (CLI-31).
    pub(super) inline_runtime: bool,
    /// How much DWARF debug information the build writes (CLI-34).
    pub(super) debug_info: typy_codegen::DebugInfo,
    /// The sanitizer the build links with (CLI-35).
    pub(super) sanitizer: Option<Sanitizer>,
}

/// Returns how a build for `triple`, of a library when `library` is true, generates code; a
/// processor that is not the host's for `native`, or that LLVM does not know for the target,
/// is wrong usage, and so is a sanitizer the build cannot link.
pub(super) fn resolve(
    choice: Choice,
    triple: TargetTriple,
    library: bool,
) -> Result<Generation, String> {
    let host = Target::host().triple;
    if let Some(sanitizer) = choice.sanitizer {
        sanitized(sanitizer, &choice, triple, library)?;
    }
    let (processor, features) = match choice.processor.as_deref() {
        None => (None, choice.features),
        Some("native") => {
            if triple != host {
                return Err(format!(
                    "`native` is the processor of this machine, which builds for {host}, not \
                     {triple}"
                ));
            }
            (
                Some(typy_codegen::host_processor()),
                joined(&typy_codegen::host_features(), &choice.features),
            )
        }
        Some(name) => {
            if name != triple.cpu()
                && !super::print::known_processors(triple)?
                    .iter()
                    .any(|known| known == name)
            {
                return Err(format!(
                    "`{name}` is not a processor of {triple}; `typy print target-cpus --target \
                     {triple}` lists them"
                ));
            }
            (Some(name.to_owned()), choice.features)
        }
    };
    Ok(Generation {
        mode: choice.mode,
        processor,
        features,
        inline_runtime: choice.inline_runtime,
        debug_info: choice.debug_info,
        sanitizer: choice.sanitizer,
    })
}

/// Checks that a build for `triple` can link the runtime built with `sanitizer`: one for
/// this machine's Linux target with the GNU C library, of an executable, with the runtime's
/// archive (ADR-0169).
fn sanitized(
    sanitizer: Sanitizer,
    choice: &Choice,
    triple: TargetTriple,
    library: bool,
) -> Result<(), String> {
    let flag = format!("--sanitize {}", sanitizer.name());
    let host = Target::host().triple;
    if !matches!(
        host,
        TargetTriple::X86_64LinuxGnu | TargetTriple::Aarch64LinuxGnu
    ) {
        return Err(format!(
            "{flag} builds on Linux with the GNU C library, and this machine is {host}"
        ));
    }
    if triple != host {
        return Err(format!(
            "{flag} builds for this machine's target, {host}, whose runtime it has, not {triple}"
        ));
    }
    if library {
        return Err(format!(
            "{flag} builds an executable; a library would need its host to load the sanitizer \
             first"
        ));
    }
    if choice.inline_runtime {
        return Err(format!(
            "{flag} and -C inline-runtime=yes cannot be given together: the runtime's bitcode \
             is not built with the sanitizer"
        ));
    }
    Ok(())
}

/// Returns two feature lists as one, the second's features after, so they win.
fn joined(first: &str, second: &str) -> String {
    match (first.is_empty(), second.is_empty()) {
        (_, true) => first.to_owned(),
        (true, false) => second.to_owned(),
        (false, false) => format!("{first},{second}"),
    }
}

#[cfg(test)]
mod tests;

//! What a build asks of code generation beyond its target: how hard to optimise, for which
//! processor, and what debug information to write (CLI-20, CLI-21, CLI-30, CLI-34, ADR-0104).

use crate::debug_info::DebugInfo;
use crate::optimization::Optimization;

/// The options of code generation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct CodegenOptions {
    /// How hard LLVM optimises.
    pub optimization: Optimization,
    /// The processor to generate code for; `None` for the target's baseline, which every
    /// machine of the target runs (NFR-06).
    pub processor: Option<String>,
    /// The features to turn on or off beside the processor's, as LLVM writes them, such as
    /// `+avx2,-sse4a`; empty for the processor's own.
    pub features: String,
    /// The runtime as LLVM bitcode, linked into the program's module so the optimiser inlines
    /// it, or `None` to link the runtime archive (CLI-31, ADR-0167).
    pub runtime_bitcode: Option<std::path::PathBuf>,
    /// How much DWARF debug information the object holds (CLI-34, ADR-0168).
    pub debug_info: DebugInfo,
    /// The directory the program's source paths are relative to, which debug information
    /// records so a debugger finds the sources.
    pub source_directory: std::path::PathBuf,
}

impl CodegenOptions {
    /// Returns the options of `optimization` for the baseline processor.
    #[must_use]
    pub fn new(optimization: Optimization) -> Self {
        Self {
            optimization,
            ..Self::default()
        }
    }
}

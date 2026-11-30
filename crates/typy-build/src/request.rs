//! What one build asks for: the main module, the mode, the target, the stage to stop at and
//! the output path.

use std::fmt;

use camino::{Utf8Path, Utf8PathBuf};
use typy_codegen::{CodegenOptions, DebugInfo, Target};
use typy_source::MainSource;

use crate::emit_stage::EmitStage;
use crate::library_kind::LibraryKind;
use crate::mode::BuildMode;
use crate::sanitizer::Sanitizer;

/// Why a build request cannot be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestError {
    /// The main file does not end in `.py`.
    NotPython(Utf8PathBuf),
}

impl fmt::Display for RequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPython(path) => write!(formatter, "{path} is not a `.py` file"),
        }
    }
}

impl std::error::Error for RequestError {}

/// What one build asks for. The main file's existence is checked when it is loaded (E0105).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildRequest {
    main: MainSource,
    mode: BuildMode,
    target: Target,
    /// The stages to write instead of an executable, in pipeline order, each once (CLI-29).
    emit: Vec<EmitStage>,
    output: Option<Utf8PathBuf>,
    library: Option<LibraryKind>,
    /// The processor code is generated for; `None` for the target's baseline (CLI-21).
    processor: Option<String>,
    /// The features beside the processor's, as LLVM writes them (CLI-30).
    features: String,
    /// Whether the runtime is linked as LLVM bitcode, which the optimiser inlines (CLI-31).
    inline_runtime: bool,
    /// How much DWARF debug information the build writes (CLI-34).
    debug_info: DebugInfo,
    /// The sanitizer the build links with, or `None` (CLI-35).
    sanitizer: Option<Sanitizer>,
}

impl BuildRequest {
    /// Returns a debug build of the main file `main` for the host, writing an executable.
    pub fn new(main: impl Into<Utf8PathBuf>) -> Result<Self, RequestError> {
        Self::of_main(MainSource::File(main.into()))
    }

    /// Returns a debug build for the host of the program whose main module `main` gives,
    /// writing an executable (CLI-28).
    pub fn of_main(main: MainSource) -> Result<Self, RequestError> {
        if let MainSource::File(path) = &main
            && path.extension() != Some("py")
        {
            return Err(RequestError::NotPython(path.clone()));
        }
        Ok(Self {
            main,
            mode: BuildMode::DEBUG,
            target: Target::host(),
            emit: Vec::new(),
            output: None,
            library: None,
            processor: None,
            features: String::new(),
            inline_runtime: false,
            debug_info: DebugInfo::None,
            sanitizer: None,
        })
    }

    /// Sets the build mode.
    #[must_use]
    pub const fn with_mode(mut self, mode: BuildMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the target.
    #[must_use]
    pub const fn with_target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    /// Writes the output of `stage` instead of an executable, beside the stages asked for
    /// before (CLI-04, CLI-29).
    #[must_use]
    pub fn with_emit(mut self, stage: EmitStage) -> Self {
        if let Err(index) = self.emit.binary_search(&stage) {
            self.emit.insert(index, stage);
        }
        self
    }

    /// Sets the output path.
    #[must_use]
    pub fn with_output(mut self, output: impl Into<Utf8PathBuf>) -> Self {
        self.output = Some(output.into());
        self
    }

    /// Builds the main file as a C library of `kind` instead of an executable (CLI-09).
    #[must_use]
    pub const fn with_library(mut self, kind: LibraryKind) -> Self {
        self.library = Some(kind);
        self
    }

    /// Generates code for `processor`, or the target's baseline for `None`, with `features`
    /// turned on or off beside the processor's (CLI-21, CLI-30).
    #[must_use]
    pub fn with_processor(mut self, processor: Option<String>, features: String) -> Self {
        self.processor = processor;
        self.features = features;
        self
    }

    /// Links the runtime into the program as LLVM bitcode when `inline` is true, so the
    /// optimiser inlines it (CLI-31).
    #[must_use]
    pub const fn with_inline_runtime(mut self, inline: bool) -> Self {
        self.inline_runtime = inline;
        self
    }

    /// Returns whether the runtime is linked into the program as LLVM bitcode (CLI-31).
    #[must_use]
    pub const fn inline_runtime(&self) -> bool {
        self.inline_runtime
    }

    /// Writes DWARF debug information at `level` (CLI-34).
    #[must_use]
    pub const fn with_debug_info(mut self, level: DebugInfo) -> Self {
        self.debug_info = level;
        self
    }

    /// Returns how much DWARF debug information the build writes (CLI-34).
    #[must_use]
    pub const fn debug_info(&self) -> DebugInfo {
        self.debug_info
    }

    /// Links the runtime built with `sanitizer`, and the sanitizer's library (CLI-35).
    #[must_use]
    pub const fn with_sanitizer(mut self, sanitizer: Option<Sanitizer>) -> Self {
        self.sanitizer = sanitizer;
        self
    }

    /// Returns the sanitizer the build links with, or `None` (CLI-35).
    #[must_use]
    pub const fn sanitizer(&self) -> Option<Sanitizer> {
        self.sanitizer
    }

    /// Returns whether the link leaves out the debug information: for a build that optimises
    /// and asks for none, as `--release` does (CLI-05, CLI-34).
    #[must_use]
    pub fn strips_debug_info(&self) -> bool {
        !self.mode.is_debug() && self.debug_info == DebugInfo::None
    }

    /// Returns what the build asks of code generation: the mode's optimisation, the processor,
    /// its features and the debug information; the pipeline adds the runtime's bitcode when it
    /// is inlined, and the directory of the sources.
    #[must_use]
    pub fn codegen_options(&self) -> CodegenOptions {
        CodegenOptions {
            optimization: self.mode.optimization(),
            processor: self.processor.clone(),
            features: self.features.clone(),
            runtime_bitcode: None,
            debug_info: self.debug_info,
            source_directory: std::path::PathBuf::new(),
        }
    }

    /// Returns the kind of C library the build writes, or `None` for an executable.
    #[must_use]
    pub const fn library(&self) -> Option<LibraryKind> {
        self.library
    }

    /// Returns where the main module comes from.
    #[must_use]
    pub const fn main(&self) -> &MainSource {
        &self.main
    }

    /// Returns the main file's directory, where a library goes by default; empty for a main
    /// module that is not a file.
    #[must_use]
    pub fn directory(&self) -> &Utf8Path {
        match &self.main {
            MainSource::File(path) => path.parent().unwrap_or(Utf8Path::new("")),
            MainSource::Module(_) | MainSource::Code(_) => Utf8Path::new(""),
        }
    }

    /// Returns the build mode.
    #[must_use]
    pub const fn mode(&self) -> BuildMode {
        self.mode
    }

    /// Returns the target.
    #[must_use]
    pub const fn target(&self) -> Target {
        self.target
    }

    /// Returns the stages whose output the build writes, in pipeline order; none for an
    /// executable.
    #[must_use]
    pub fn emit(&self) -> &[EmitStage] {
        &self.emit
    }

    /// Returns the output path given, if any.
    #[must_use]
    pub fn output(&self) -> Option<&Utf8Path> {
        self.output.as_deref()
    }

    /// Returns where the executable goes: the output path, or the main file without `.py`,
    /// or the program's name for a main module that is not a file. A library's files are
    /// named by `LibraryLayout`, after its module's version.
    #[must_use]
    pub fn output_path(&self) -> Utf8PathBuf {
        self.output.clone().unwrap_or_else(|| match &self.main {
            MainSource::File(path) => path.with_extension(""),
            MainSource::Module(_) | MainSource::Code(_) => {
                Utf8PathBuf::from(self.main.program_name())
            }
        })
    }
}

#[cfg(test)]
mod tests;

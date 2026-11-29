//! Finds, reads and parses the modules of a TyPy program (the Source context).
#![forbid(unsafe_code)]

mod built_in_import;
mod int_literal;
mod lazy;
mod line_index;
mod loader;
mod main_source;
mod module;
mod parse;
mod project;
mod settings;
mod settings_file;
mod source_file;
mod stdlib_names;
pub mod syntax;
mod version;

pub use built_in_import::WARNINGS;
pub use lazy::{is_lazy, lazy_modules};
pub use line_index::LineIndex;
pub use loader::{
    ANNOTATION_MODULES, Import, absolute_name, is_embedded_path, name_added_in, stdlib_modules,
};
pub use main_source::{CODE_PATH, MainSource};
pub use module::{Module, ModuleName, ModuleNameError};
pub use parse::{MAX_DEPTH, Parsed, parse, parse_with_warnings};
pub use project::{LoadFailure, Project};
pub use settings::{
    Allocator, LibraryLink, Platform, ProjectSettings, PythonFloor, Release, TargetTools,
};
pub use settings_file::{SETTINGS_FILE, SettingOverrides, TARGET_TRIPLES};
pub use source_file::{MAX_SOURCE_BYTES, SourceFile};
pub use syntax::{SyntaxTree, dump};
pub use version::version_release;

//! Links the runtime into the program's module as LLVM bitcode for `-C inline-runtime=yes`
//! (CLI-31, ADR-0167): the optimiser then sees the runtime's code beside the program's and
//! inlines it. The runtime's functions become internal, so the optimiser drops those the
//! program never calls. Its other exports keep their linkage: `main`, which the C library's
//! start calls, and the personality routine the archive's `compiler_builtins` members name,
//! so the linker never takes the runtime from the archive a second time.

use std::path::Path;

use inkwell::context::Context;
use inkwell::module::{Linkage, Module};

use crate::error::CodegenError;

/// The prefix of the names of the runtime's functions and variables, which only the program
/// calls.
const RUNTIME_PREFIX: &str = "typy_rt_";

/// Links the runtime bitcode at `path` into `module`, and makes each function and variable of
/// the runtime it defines internal.
pub(crate) fn link_runtime<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    path: &Path,
) -> Result<(), CodegenError> {
    let runtime = Module::parse_bitcode_from_path(path, context).map_err(|error| {
        CodegenError(format!(
            "the runtime bitcode {} cannot be read: {error}",
            path.display()
        ))
    })?;
    runtime.set_triple(&module.get_triple());
    runtime.set_data_layout(&module.get_data_layout());
    let functions: Vec<String> = runtime
        .get_functions()
        .filter(|function| function.count_basic_blocks() > 0 && visible(function.get_linkage()))
        .filter_map(|function| runtime_name(function.get_name()))
        .collect();
    let globals: Vec<String> = runtime
        .get_globals()
        .filter(|global| global.get_initializer().is_some() && visible(global.get_linkage()))
        .filter_map(|global| runtime_name(global.get_name()))
        .collect();
    module.link_in_module(runtime).map_err(|error| {
        CodegenError(format!(
            "the runtime bitcode {} cannot be linked: {error}",
            path.display()
        ))
    })?;
    for function in functions
        .iter()
        .filter_map(|name| module.get_function(name))
    {
        function.set_linkage(Linkage::Internal);
    }
    for global in globals.iter().filter_map(|name| module.get_global(name)) {
        global.set_linkage(Linkage::Internal);
    }
    Ok(())
}

/// Returns `name` when it names one of the runtime's functions or variables.
fn runtime_name(name: &std::ffi::CStr) -> Option<String> {
    let name = name.to_string_lossy();
    name.starts_with(RUNTIME_PREFIX).then(|| name.into_owned())
}

/// Returns true for a linkage another module links against.
const fn visible(linkage: Linkage) -> bool {
    !matches!(
        linkage,
        Linkage::Internal | Linkage::Private | Linkage::Appending
    )
}

#[cfg(test)]
mod tests;

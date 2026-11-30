//! Writes the DWARF debug information of `-g` (CLI-34, ADR-0168): a compile unit in DWARF's
//! Python language, a subprogram for each function at the line of its definition, and the
//! Python line and column of each instruction; at the full level, each local variable under
//! its Python name.

mod declare;
mod types;

use std::collections::BTreeMap;

use inkwell::basic_block::BasicBlock;
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::debug_info::{
    AsDIScope, DIFile, DIFlags, DIFlagsConstants, DISubprogram, DWARFEmissionKind,
    DWARFSourceLanguage, DebugInfoBuilder, debug_metadata_version,
};
use inkwell::module::{FlagBehavior, Module};
use inkwell::targets::TargetData;
use inkwell::values::{FunctionValue, PointerValue};
use typy_diagnostics::{FileId, SourceLookup, Span};
use typy_tyir::{Slot, TyirFunction, TyirModule};

use crate::debug_info::DebugInfo;
use crate::error::CodegenError;
use crate::options::CodegenOptions;

/// The program that wrote the debug information, as its compile unit names it.
const PRODUCER: &str = concat!("typy ", env!("CARGO_PKG_VERSION"));

/// The DWARF version written for every target, which every debugger of the supported
/// platforms reads, and which the runtime's bitcode gives too.
const DWARF_VERSION: u64 = 4;

/// LLVM's module flag behaviour `Max`, which inkwell does not name. The runtime's bitcode
/// gives its DWARF version with it, and two modules link only when their behaviours agree
/// (CLI-31).
const MAX_BEHAVIOUR: u64 = 7;

/// The debug information of one LLVM module, made before its functions are emitted.
pub(crate) struct Dwarf<'ctx> {
    context: &'ctx Context,
    builder: DebugInfoBuilder<'ctx>,
    /// Each function's subprogram, its file and the line of its definition, by function ID.
    subprograms: Vec<(DISubprogram<'ctx>, DIFile<'ctx>, u32)>,
    /// The layout of the module's tuples, at the full level only.
    layout: Option<TargetData>,
}

impl<'ctx> Dwarf<'ctx> {
    /// Returns the debug information `options` asks for, with a subprogram attached to each
    /// of `functions`, the declared functions of `tyir`; `None` without `-g`.
    pub(crate) fn new(
        context: &'ctx Context,
        module: &Module<'ctx>,
        tyir: &TyirModule,
        functions: &[FunctionValue<'ctx>],
        options: &CodegenOptions,
        lookup: &dyn SourceLookup,
    ) -> Result<Option<Self>, CodegenError> {
        let kind = match options.debug_info {
            DebugInfo::None => return Ok(None),
            DebugInfo::LineTables => DWARFEmissionKind::LineTablesOnly,
            DebugInfo::Full => DWARFEmissionKind::Full,
        };
        let optimised = options.optimization != crate::Optimization::None;
        let directory = options.source_directory.to_string_lossy();
        let main =
            place(tyir.function(tyir.entry)).map_or("<unknown>", |span| lookup.path(span.file()));
        let (builder, unit) = module.create_debug_info_builder(
            true,
            DWARFSourceLanguage::Python,
            main,
            &directory,
            PRODUCER,
            optimised,
            "",
            0,
            "",
            kind,
            0,
            false,
            false,
            "",
            "",
        );
        let word = context.i32_type();
        module.add_basic_value_flag(
            "Debug Info Version",
            FlagBehavior::Warning,
            word.const_int(u64::from(debug_metadata_version()), false),
        );
        let version = context.metadata_node(&[
            word.const_int(MAX_BEHAVIOUR, false).into(),
            context.metadata_string("Dwarf Version").into(),
            word.const_int(DWARF_VERSION, false).into(),
        ]);
        module.add_global_metadata("llvm.module.flags", &version)?;
        let mut files: BTreeMap<FileId, DIFile<'ctx>> = BTreeMap::new();
        let routine = builder.create_subroutine_type(unit.get_file(), None, &[], DIFlags::PUBLIC);
        let subprograms = tyir
            .functions
            .iter()
            .zip(functions)
            .map(|(function, value)| {
                let (file, line) = place(function).map_or((unit.get_file(), 0), |span| {
                    let file = *files.entry(span.file()).or_insert_with(|| {
                        builder.create_file(lookup.path(span.file()), &directory)
                    });
                    (file, lookup.position(span.file(), span.start()).line)
                });
                let subprogram = builder.create_function(
                    file.as_debug_info_scope(),
                    &function.qualified_name,
                    None,
                    file,
                    line,
                    routine,
                    function.id != tyir.entry,
                    true,
                    line,
                    DIFlags::PROTOTYPED,
                    optimised,
                );
                value.set_subprogram(subprogram);
                (subprogram, file, line)
            })
            .collect();
        let layout = (options.debug_info == DebugInfo::Full)
            .then(|| TargetData::create(&module.get_data_layout().as_str().to_string_lossy()));
        Ok(Some(Self {
            context,
            builder,
            subprograms,
            layout,
        }))
    }

    /// Makes `builder` give what it builds the line of function `function`'s definition.
    pub(crate) fn start(&self, builder: &Builder<'ctx>, function: usize) {
        let (subprogram, _, line) = self.subprograms[function];
        builder.set_current_debug_location(self.builder.create_debug_location(
            self.context,
            line,
            0,
            subprogram.as_debug_info_scope(),
            None,
        ));
    }

    /// Makes `builder` give what it builds the line and column `span` starts at, in function
    /// `function`.
    pub(crate) fn locate(
        &self,
        builder: &Builder<'ctx>,
        function: usize,
        span: Span,
        lookup: &dyn SourceLookup,
    ) {
        let position = lookup.position(span.file(), span.start());
        builder.set_current_debug_location(self.builder.create_debug_location(
            self.context,
            position.line,
            position.column,
            self.subprograms[function].0.as_debug_info_scope(),
            None,
        ));
    }

    /// Declares each variable of `function` that has storage under its Python name, at the
    /// end of `block`, at the full level only. The compiler's own slots, whose names start
    /// with `$`, which no Python name does, are left out.
    pub(crate) fn declare_slots(
        &self,
        tyir: &TyirModule,
        function: &TyirFunction,
        slots: &[Option<PointerValue<'ctx>>],
        block: BasicBlock<'ctx>,
    ) -> Result<(), CodegenError> {
        let Some(layout) = &self.layout else {
            return Ok(());
        };
        let index = function.id.0 as usize;
        let (subprogram, file, line) = self.subprograms[index];
        let scope = subprogram.as_debug_info_scope();
        let location = self
            .builder
            .create_debug_location(self.context, line, 0, scope, None);
        let describe = types::Describe {
            context: self.context,
            builder: &self.builder,
            tyir,
            file,
            layout,
        };
        for (Slot { name, ty }, pointer) in function.slots.iter().zip(slots) {
            let (Some(pointer), false) = (pointer, name.starts_with('$')) else {
                continue;
            };
            let (described, operations) = describe.variable(*ty)?;
            let variable = self.builder.create_auto_variable(
                scope,
                name,
                file,
                line,
                described,
                true,
                DIFlags::ZERO,
                0,
            );
            declare::at_end(
                &self.builder,
                *pointer,
                variable,
                self.builder.create_expression(operations),
                location,
                block,
            );
        }
        Ok(())
    }

    /// Resolves the debug information, before the module is verified.
    pub(crate) fn finish(&self) {
        self.builder.finalize();
    }
}

/// Returns where `function` is defined, or where its first instruction comes from for one
/// the compiler makes without a definition.
fn place(function: &TyirFunction) -> Option<Span> {
    function.span.or_else(|| {
        function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .map(|instruction| instruction.span)
            .next()
    })
}

#[cfg(test)]
mod tests;

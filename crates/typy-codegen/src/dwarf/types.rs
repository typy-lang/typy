//! The DWARF types of TyIR values, through which a debugger shows a variable (ADR-0168).

use inkwell::AddressSpace;
use inkwell::context::Context;
use inkwell::debug_info::{AsDIScope, DIFile, DIFlags, DIFlagsConstants, DIType, DebugInfoBuilder};
use inkwell::targets::TargetData;
use typy_tyir::{OptionalBase, TupleTypeId, TyirModule, TyirType, TypeId};

use crate::abi::{storage_order, value_type};
use crate::error::CodegenError;

const DW_ATE_BOOLEAN: u32 = 0x02;
const DW_ATE_FLOAT: u32 = 0x04;
const DW_ATE_SIGNED: u32 = 0x05;
const DW_ATE_UNSIGNED: u32 = 0x07;

const DW_OP_DEREF: i64 = 0x06;
const DW_OP_CONSTU: i64 = 0x10;
const DW_OP_SHRA: i64 = 0x26;
const DW_OP_STACK_VALUE: i64 = 0x9f;

/// Reads an inline `int` from its slot as the number it holds: the word shifted right by one.
const INLINE_INT: [i64; 5] = [DW_OP_DEREF, DW_OP_CONSTU, 1, DW_OP_SHRA, DW_OP_STACK_VALUE];

/// The bits of a pointer on every supported target.
const POINTER_BITS: u64 = 64;

/// What describing a type needs: the debug information builder, the module's classes and
/// tuple types, the file of the function, and the layout of the target.
pub(super) struct Describe<'a, 'ctx> {
    pub(super) context: &'ctx Context,
    pub(super) builder: &'a DebugInfoBuilder<'ctx>,
    pub(super) tyir: &'a TyirModule,
    pub(super) file: DIFile<'ctx>,
    pub(super) layout: &'a TargetData,
}

impl<'ctx> Describe<'_, 'ctx> {
    /// Returns the type a variable of `ty` is shown as, and the operations that read it from
    /// its slot: an `int` shows the number an inline word holds.
    pub(super) fn variable(&self, ty: TyirType) -> Result<(DIType<'ctx>, Vec<i64>), CodegenError> {
        let operations = match ty {
            TyirType::Int | TyirType::Optional(OptionalBase::Int) => INLINE_INT.to_vec(),
            _ => Vec::new(),
        };
        Ok((self.held(ty)?, operations))
    }

    /// Returns the DWARF type of a value of `ty` as it is held: an `int` as its word, an
    /// object as a pointer to a structure of its type's name, and a tuple as a structure of
    /// its items `_0`, `_1` and on.
    fn held(&self, ty: TyirType) -> Result<DIType<'ctx>, CodegenError> {
        match ty {
            TyirType::Int | TyirType::Optional(OptionalBase::Int) => {
                self.basic("int", 64, DW_ATE_SIGNED)
            }
            TyirType::Float | TyirType::Optional(OptionalBase::Float) => {
                self.basic("float", 64, DW_ATE_FLOAT)
            }
            TyirType::Bool | TyirType::Optional(OptionalBase::Bool) => {
                self.basic("bool", 8, DW_ATE_BOOLEAN)
            }
            TyirType::Bits | TyirType::Unit => self.basic("bits", 64, DW_ATE_UNSIGNED),
            TyirType::Object(id) | TyirType::Optional(OptionalBase::Object(id)) => {
                Ok(self.object(id))
            }
            TyirType::Tuple(id) | TyirType::Optional(OptionalBase::Tuple(id)) => self.tuple(id),
        }
    }

    fn basic(&self, name: &str, bits: u64, encoding: u32) -> Result<DIType<'ctx>, CodegenError> {
        Ok(self
            .builder
            .create_basic_type(name, bits, encoding, DIFlags::ZERO)?
            .as_type())
    }

    /// Returns a pointer to a structure named as the type is: a class by its name, and a
    /// built-in type as TyIR writes it, such as `str` or `list`.
    fn object(&self, id: TypeId) -> DIType<'ctx> {
        let name = id.class_index().map_or_else(
            || TyirType::Object(id).to_string(),
            |index| self.tyir.classes[index as usize].name.clone(),
        );
        let object = self.builder.create_struct_type(
            self.file.as_debug_info_scope(),
            &name,
            self.file,
            0,
            0,
            0,
            DIFlags::FWD_DECL,
            None,
            &[],
            0,
            None,
            "",
        );
        self.builder
            .create_pointer_type(
                "",
                object.as_type(),
                POINTER_BITS,
                0,
                AddressSpace::default(),
            )
            .as_type()
    }

    /// Returns the structure of tuple `id`'s items, each named `_N` for its index, laid out
    /// in the order the target holds them.
    fn tuple(&self, id: TupleTypeId) -> Result<DIType<'ctx>, CodegenError> {
        let tuples = &self.tyir.tuple_types;
        let items = tuples
            .items(id)
            .ok_or_else(|| CodegenError(format!("tuple#{} is not a type of the module", id.0)))?;
        let held = value_type(self.context, tuples, TyirType::Tuple(id))
            .ok_or_else(|| CodegenError("a tuple has a type".to_owned()))?
            .into_struct_type();
        let stored = storage_order(tuples, items);
        let scope = self.file.as_debug_info_scope();
        let mut members = Vec::with_capacity(items.len());
        for ((position, index), field) in (0u32..).zip(stored).zip(held.get_field_types()) {
            members.push(
                self.builder
                    .create_member_type(
                        scope,
                        &format!("_{index}"),
                        self.file,
                        0,
                        self.layout.get_bit_size(&field),
                        0,
                        self.layout.offset_of_element(&held, position).unwrap_or(0) * 8,
                        DIFlags::ZERO,
                        self.held(items[index])?,
                    )
                    .as_type(),
            );
        }
        Ok(self
            .builder
            .create_struct_type(
                scope,
                "tuple",
                self.file,
                0,
                self.layout.get_bit_size(&held),
                0,
                DIFlags::ZERO,
                None,
                &members,
                0,
                None,
                "",
            )
            .as_type())
    }
}

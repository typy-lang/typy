//! Declares a variable through LLVM's C API (ADR-0168). inkwell 0.11 wraps the debug record
//! LLVM 23 returns as an instruction, which its own checks refuse, so this one call is made
//! without it.

use inkwell::basic_block::BasicBlock;
use inkwell::debug_info::{DIExpression, DILocalVariable, DILocation, DebugInfoBuilder};
use inkwell::values::{AsValueRef, PointerValue};

/// Inserts the record that says `variable` lives at `storage`, read through `expression`,
/// at the end of `block`.
#[allow(
    unsafe_code,
    reason = "inkwell 0.11 has no sound call that declares a variable on LLVM 23 (ADR-0168)"
)]
pub(super) fn at_end<'ctx>(
    builder: &DebugInfoBuilder<'ctx>,
    storage: PointerValue<'ctx>,
    variable: DILocalVariable<'ctx>,
    expression: DIExpression<'ctx>,
    location: DILocation<'ctx>,
    block: BasicBlock<'ctx>,
) {
    // SAFETY: each argument is a live object inkwell made in the one context of this module,
    // and LLVM owns the record it inserts, which is not used here.
    let _record = unsafe {
        llvm_sys::debuginfo::LLVMDIBuilderInsertDeclareRecordAtEnd(
            builder.as_mut_ptr(),
            storage.as_value_ref(),
            variable.as_mut_ptr(),
            expression.as_mut_ptr(),
            location.as_mut_ptr(),
            block.as_mut_ptr(),
        )
    };
}

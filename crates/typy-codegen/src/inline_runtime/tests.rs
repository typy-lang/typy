//! Tests of linking the runtime's bitcode into a program's module.

use inkwell::context::Context;
use inkwell::module::{Linkage, Module};

use super::link_runtime;

/// Writes the bitcode of a runtime that defines `typy_rt_add`, a variable, `main` and
/// `rust_eh_personality`, and returns its path.
fn runtime_bitcode(name: &str) -> std::path::PathBuf {
    let context = Context::create();
    let runtime = context.create_module("runtime");
    let word = context.i64_type();
    let add = runtime.add_function(
        "typy_rt_add",
        word.fn_type(&[word.into(), word.into()], false),
        None,
    );
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(add, ""));
    let sum = builder
        .build_int_add(
            add.get_nth_param(0).unwrap().into_int_value(),
            add.get_nth_param(1).unwrap().into_int_value(),
            "",
        )
        .unwrap();
    builder.build_return(Some(&sum)).unwrap();
    let state = runtime.add_global(word, None, "typy_rt_state");
    state.set_initializer(&word.const_zero());
    for name in ["main", "rust_eh_personality"] {
        let function = runtime.add_function(name, context.i32_type().fn_type(&[], false), None);
        builder.position_at_end(context.append_basic_block(function, ""));
        builder
            .build_return(Some(&context.i32_type().const_zero()))
            .unwrap();
    }
    let path = std::env::temp_dir().join(format!("typy-inline-{}-{name}.bc", std::process::id()));
    assert!(runtime.write_bitcode_to_path(&path));
    path
}

/// Returns a program that calls `typy_rt_add`, which the runtime defines.
fn program(context: &Context) -> Module<'_> {
    let module = context.create_module("program");
    let word = context.i64_type();
    let add = module.add_function(
        "typy_rt_add",
        word.fn_type(&[word.into(), word.into()], false),
        None,
    );
    let caller = module.add_function("__typy_main", word.fn_type(&[], false), None);
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(caller, ""));
    let one = word.const_int(1, false);
    let call = builder
        .build_call(add, &[one.into(), one.into()], "")
        .unwrap();
    builder
        .build_return(Some(&call.try_as_basic_value().basic().unwrap()))
        .unwrap();
    module
}

#[test]
fn the_runtime_s_functions_become_internal_and_its_other_exports_stay_external() {
    let path = runtime_bitcode("internal");
    let context = Context::create();
    let module = program(&context);
    link_runtime(&context, &module, &path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(module.verify().is_ok());
    let linkage = |name: &str| module.get_function(name).unwrap().get_linkage();
    assert_eq!(linkage("typy_rt_add"), Linkage::Internal);
    assert_eq!(linkage("main"), Linkage::External);
    assert_eq!(linkage("rust_eh_personality"), Linkage::External);
    assert_eq!(linkage("__typy_main"), Linkage::External);
    assert_eq!(
        module.get_global("typy_rt_state").unwrap().get_linkage(),
        Linkage::Internal
    );
}

#[test]
fn a_missing_or_clashing_runtime_is_an_error() {
    let context = Context::create();
    let module = program(&context);
    let missing = link_runtime(
        &context,
        &module,
        std::path::Path::new("/nowhere/runtime.bc"),
    );
    assert!(missing.unwrap_err().0.contains("cannot be read"));
    let path = runtime_bitcode("clash");
    let clashing = context.create_module("clashing");
    let main = clashing.add_function("main", context.i32_type().fn_type(&[], false), None);
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(main, ""));
    builder
        .build_return(Some(&context.i32_type().const_zero()))
        .unwrap();
    let clash = link_runtime(&context, &clashing, &path);
    let _ = std::fs::remove_file(&path);
    assert!(clash.unwrap_err().0.contains("cannot be linked"));
}

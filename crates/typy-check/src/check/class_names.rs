//! Rewrites the names the values of a class body read: a class variable an earlier statement of
//! the body gave a value is read where the class keeps it, as CPython looks a name up in the
//! class's namespace first while the body runs (CLS-11). A lambda's body and a comprehension,
//! past its first iterable, have scopes of their own that do not see the class's names, as in
//! CPython, so their names are left alone.

use std::collections::BTreeMap;

use typy_source::syntax::{Expr, FStringPart};

/// Replaces each name `expression` reads that `earlier` maps, a class variable given a value
/// before it, with the hidden variable that holds it.
pub(super) fn read_class_names(expression: &mut Expr, earlier: &BTreeMap<String, String>) {
    let mut read = |expression: &mut Expr| read_class_names(expression, earlier);
    match expression {
        Expr::Name { id, .. } => {
            if let Some(hidden) = earlier.get(id.as_str()) {
                hidden.clone_into(id);
            }
        }
        Expr::BoolOp { values, .. }
        | Expr::Tuple {
            elements: values, ..
        }
        | Expr::List {
            elements: values, ..
        }
        | Expr::Set {
            elements: values, ..
        } => values.iter_mut().for_each(read),
        Expr::BinOp { left, right, .. } => {
            read(left);
            read(right);
        }
        Expr::UnaryOp { operand, .. }
        | Expr::Starred { value: operand, .. }
        | Expr::YieldFrom { value: operand, .. }
        | Expr::Named { value: operand, .. }
        | Expr::Quoted {
            annotation: operand,
            ..
        }
        | Expr::Attribute { value: operand, .. } => read(operand),
        Expr::Yield { value, .. } => value.iter_mut().for_each(|value| read(value)),
        Expr::IfExp {
            test, body, orelse, ..
        } => {
            read(test);
            read(body);
            read(orelse);
        }
        // The defaults are read where the lambda is made, in the class body; its body runs in
        // a scope of its own.
        Expr::Lambda { parameters, .. } => {
            for default in parameters
                .iter_mut()
                .filter_map(|parameter| parameter.default.as_mut())
            {
                read(default);
            }
        }
        Expr::Compare {
            left, comparators, ..
        } => {
            read(left);
            comparators.iter_mut().for_each(read);
        }
        Expr::Call {
            function,
            arguments,
            keywords,
            ..
        } => {
            read(function);
            arguments.iter_mut().for_each(&mut read);
            for keyword in keywords {
                read(&mut keyword.value);
            }
        }
        Expr::Subscript { value, index, .. } => {
            read(value);
            read(index);
        }
        Expr::FString { parts, .. } => read_parts(parts, earlier),
        Expr::Dict { keys, values, .. } => {
            keys.iter_mut().flatten().for_each(&mut read);
            values.iter_mut().for_each(read);
        }
        // A comprehension reads its first iterable in the class body, and everything else in
        // its own scope.
        Expr::ListComp { generators, .. }
        | Expr::GeneratorExp { generators, .. }
        | Expr::SetComp { generators, .. }
        | Expr::DictComp { generators, .. } => {
            if let Some(first) = generators.first_mut() {
                read(&mut first.iter);
            }
        }
        Expr::Slice {
            lower, upper, step, ..
        } => {
            for bound in [lower, upper, step].into_iter().flatten() {
                read(bound);
            }
        }
        Expr::Constant { .. } | Expr::Other { .. } => {}
    }
}

/// Rewrites the names of the replacement fields of an f-string, and of their specifications.
fn read_parts(parts: &mut [FStringPart], earlier: &BTreeMap<String, String>) {
    for part in parts {
        if let FStringPart::Field(field) = part {
            read_class_names(&mut field.value, earlier);
            if let Some(spec) = field.spec.as_mut() {
                read_parts(spec, earlier);
            }
        }
    }
}

//! Lowers what a program does with its classes: making an instance, reading and assigning an
//! attribute, comparing instances by identity, and writing an instance as text (CLS-01,
//! CLS-08, ADR-0012).

use typy_check::{Argument, ClassId, FunctionId, TypedExpr};
use typy_diagnostics::Span;
use typy_tyir::{Operation, RuntimeFunction, TyirType, TypeId, ValueId};

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

impl FunctionLowerer<'_> {
    /// Lowers `Class(arguments)`: the arguments are evaluated, then the instance is made, then
    /// `__init__` runs on it, as CPython does.
    pub(crate) fn new_instance(
        &mut self,
        class: ClassId,
        init: Option<FunctionId>,
        arguments: &[Argument],
        span: Span,
    ) -> Lowered {
        if let Some(init) = init
            && Self::binds_when_run(arguments)
        {
            return self.new_instance_bound_when_run(class, init, arguments, span);
        }
        let evaluated = match init {
            Some(init) => self.evaluated_arguments(init, arguments, span),
            None => Vec::new(),
        };
        // An instance of a class derived from `dict` or `list` without `__init__` is filled
        // with what its built-in's constructor makes of the arguments (CLS-48).
        let contents = match (init, arguments.first()) {
            (None, Some(contents)) => Some(self.expression(&contents.value)),
            _ => None,
        };
        let ty = TyirType::Object(TypeId::class(class.0));
        let instance = self.made_instance(class, span);
        self.store_defaults(instance, class, span);
        if let Some(contents) = contents {
            self.fill_derived(instance, contents, class, span);
        }
        if let Some(init) = init {
            let mut values = self.packed_arguments(init, evaluated, span);
            values.insert(0, (0, Self::borrowed(instance.value, ty)));
            let done = self.call_function(init, values, TyirType::Unit, span);
            self.release(done, span);
        } else {
            for (_, _, lowered) in evaluated.into_iter().rev() {
                self.release(lowered, span);
            }
        }
        instance
    }

    /// Fills `instance`, of a class derived from `dict` or `list`, with `contents`, a dict or
    /// a list of the built-in's type, which is released (CLS-48).
    fn fill_derived(&mut self, instance: Lowered, contents: Lowered, class: ClassId, span: Span) {
        let built_in = contents.ty;
        let receiver = self.builder.push_value(
            Operation::Upcast {
                value: instance.value,
                ty: built_in,
            },
            built_in,
            span,
        );
        if matches!(
            self.program.class(class).builtin,
            Some(typy_check::Type::Dict(..))
        ) {
            self.dict_update(receiver, contents.value, span);
        } else {
            self.call_runtime(
                RuntimeFunction::ListExtend,
                vec![receiver, contents.value],
                span,
            );
        }
        self.release(contents, span);
    }

    /// Returns a new instance of `class`, every attribute zero: for a class derived from
    /// `dict` or `list`, an empty one of the built-in's item types that names the class
    /// (CLS-48, ADR-0143).
    fn made_instance(&mut self, class: ClassId, span: Span) -> Lowered {
        let ty = TyirType::Object(TypeId::class(class.0));
        let info = self.program.class(class);
        let derive = match info.builtin.clone() {
            Some(typy_check::Type::Dict(key, value)) => {
                let (key, value) = (self.lowered_type(&key), self.lowered_type(&value));
                Some((
                    self.new_dict(key, value, 0, span),
                    RuntimeFunction::DictDerive,
                ))
            }
            Some(typy_check::Type::List(item)) => {
                let item = self.lowered_type(&item);
                Some((
                    self.list_display(&[], item, span),
                    RuntimeFunction::ListDerive,
                ))
            }
            _ => None,
        };
        let Some((built_in, function)) = derive else {
            let value =
                self.builder
                    .push_value(Operation::NewInstance { class: class.0 }, ty, span);
            return self.produced(value, ty);
        };
        let name = info.name.clone();
        let of = self.type_object(&typy_check::TypeObjectOf::Instance(class, name), span);
        // The runtime grows the new object in place, so it hands its one reference on.
        self.untrack(built_in.value);
        let derived = self.call_runtime(function, vec![built_in.value, of.value], span);
        let value = self.builder.push_value(
            Operation::Downcast {
                value: derived.value,
                ty,
            },
            ty,
            span,
        );
        self.transfer(derived, value, ty)
    }

    /// Lowers `Class(arguments)` whose arguments bind when `__init__` is called: they are
    /// evaluated, the instance is made, then the call is checked and `__init__` runs, as
    /// CPython does (ADR-0073).
    fn new_instance_bound_when_run(
        &mut self,
        class: ClassId,
        init: FunctionId,
        arguments: &[Argument],
        span: Span,
    ) -> Lowered {
        let info = self.program.class(class);
        let called = format!("{}.{}", info.module, info.name);
        let unbound = self.unbound_arguments(init, arguments, (1, Some(&called)), span);
        let ty = TyirType::Object(TypeId::class(class.0));
        let instance = self.made_instance(class, span);
        self.store_defaults(instance, class, span);
        let receiver = Self::borrowed(instance.value, ty);
        let values = self.bind_when_run(init, unbound, (Some(receiver), false), span);
        let done = self.call_function(init, values, TyirType::Unit, span);
        self.release(done, span);
        instance
    }

    /// Stores each default of the class body in a new instance or exception, which holds it
    /// before `__init__` runs (ADR-0024).
    pub(crate) fn store_defaults(
        &mut self,
        object: Lowered,
        class: typy_check::ClassId,
        span: Span,
    ) {
        let program = self.program;
        let exception = program.class(class).exception.is_some().then_some(class.0);
        for (index, read) in &program.class(class).defaults {
            let default = self.expression(read);
            let stored = self.take_reference(default, span);
            self.builder.push(
                Operation::SetField {
                    object: object.value,
                    class: exception,
                    index: field_index(*index),
                    value: stored,
                },
                span,
            );
        }
    }

    /// Reads the attribute at `index` of an instance, borrowed from it; an attribute of an
    /// instance this expression made keeps a reference of its own.
    pub(crate) fn attribute(&mut self, object: &TypedExpr, index: usize, span: Span) -> Lowered {
        let class = exception_class_index(&object.ty);
        let object = self.expression(object);
        let ty = self.field_type(object.ty, class, index);
        let value = self.builder.push_value(
            Operation::Field {
                object: object.value,
                class,
                index: field_index(index),
            },
            ty,
            span,
        );
        if !object.owned {
            return Self::borrowed(value, ty);
        }
        let kept = if self.counted(ty) {
            self.builder.push(Operation::Increment(value), span);
            self.produced(value, ty)
        } else {
            Self::borrowed(value, ty)
        };
        self.release(object, span);
        kept
    }

    /// Stores a value in the attribute at `index` of an instance; the value is evaluated
    /// first, then the instance, as CPython does. The attribute takes over a reference and
    /// releases the value it held, which is zero, and so nothing, before `__init__` assigns it.
    pub(crate) fn assign_attribute(
        &mut self,
        object: &TypedExpr,
        index: usize,
        value: Lowered,
        span: Span,
    ) {
        let class = exception_class_index(&object.ty);
        let object = self.expression(object);
        self.store_field(object, class, index, value, span);
        self.release(object, span);
    }

    /// Stores a value in the attribute at `index` of an instance that is already evaluated.
    fn store_field(
        &mut self,
        object: Lowered,
        class: Option<u32>,
        index: usize,
        value: Lowered,
        span: Span,
    ) {
        let ty = self.field_type(object.ty, class, index);
        let stored = self.take_reference(value, span);
        let field = field_index(index);
        let old = self.counted(ty).then(|| {
            self.builder.push_value(
                Operation::Field {
                    object: object.value,
                    class,
                    index: field,
                },
                ty,
                span,
            )
        });
        self.builder.push(
            Operation::SetField {
                object: object.value,
                class,
                index: field,
                value: stored,
            },
            span,
        );
        if let Some(old) = old {
            self.builder.push(Operation::Decrement(old), span);
        }
    }

    /// Lowers `object.attribute op= value`: the instance is evaluated once, and the attribute
    /// is read, with a reference of its own, before the value is evaluated, as CPython does.
    pub(crate) fn augmented_attribute(
        &mut self,
        object: &TypedExpr,
        index: usize,
        combine: impl FnOnce(&mut Self, Lowered) -> Lowered,
        span: Span,
    ) {
        let class = exception_class_index(&object.ty);
        let object = self.expression(object);
        let ty = self.field_type(object.ty, class, index);
        let value = self.builder.push_value(
            Operation::Field {
                object: object.value,
                class,
                index: field_index(index),
            },
            ty,
            span,
        );
        let current = if self.counted(ty) {
            self.builder.push(Operation::Increment(value), span);
            self.produced(value, ty)
        } else {
            Self::borrowed(value, ty)
        };
        let result = combine(self, current);
        self.store_field(object, class, index, result, span);
        self.release(object, span);
    }

    /// Returns whether two objects, or optional objects, are one object.
    pub(crate) fn identical(&mut self, left: Lowered, right: Lowered, span: Span) -> ValueId {
        self.builder.push_value(
            Operation::Identical {
                left: left.value,
                right: right.value,
            },
            TyirType::Bool,
            span,
        )
    }

    /// Returns `left == right`, or `left != right` when `equal` is false, for instances of a
    /// class without `__eq__`, which are equal only to themselves (CLS-07).
    pub(crate) fn instance_equality(
        &mut self,
        equal: bool,
        left: Lowered,
        right: Lowered,
        span: Span,
    ) -> ValueId {
        let same = self.identical(left, right, span);
        if equal {
            return same;
        }
        self.builder
            .push_value(Operation::BoolNot(same), TyirType::Bool, span)
    }

    /// Returns `str(instance)`, or `repr(instance)` when `repr` is set: the class's `__str__`,
    /// then its `__repr__`, then CPython's default text (CLS-08). The instance is not
    /// released.
    pub(crate) fn instance_text(&mut self, lowered: Lowered, repr: bool, span: Span) -> Lowered {
        let TyirType::Object(id) = lowered.ty else {
            unreachable!("an instance is an object");
        };
        let class = self.program.class(ClassId(id.class_index().unwrap_or(0)));
        // The instance may be of a subclass that writes itself, so its class does; an instance
        // of a class derived from `dict` or `list` is written as the built-in when its class
        // writes nothing of its own (CLS-48).
        if self.program.has_subclass(class.id) || class.builtin.is_some() {
            let object = self.bits(Self::borrowed(lowered.value, lowered.ty), span);
            let function = if repr {
                RuntimeFunction::ObjectRepr
            } else {
                RuntimeFunction::ObjectStr
            };
            return self.call_runtime(function, vec![object], span);
        }
        let method = |name: &str| self.program.method(class.id, name);
        let method = if repr {
            method("__repr__")
        } else {
            method("__str__").or_else(|| method("__repr__"))
        };
        if let Some(method) = method {
            let instance = Self::borrowed(lowered.value, lowered.ty);
            return self.call_function(method, vec![(0, instance)], TyirType::STR, span);
        }
        let bits = self
            .builder
            .push_value(Operation::ToBits(lowered.value), TyirType::Bits, span);
        self.call_runtime(RuntimeFunction::InstanceText, vec![bits], span)
    }

    /// Returns the type of the attribute at `index` of an instance of type `ty`.
    fn field_type(&mut self, ty: TyirType, class: Option<u32>, index: usize) -> TyirType {
        let class = match (class, ty) {
            (Some(class), _) => class,
            (None, TyirType::Object(id)) => id.class_index().unwrap_or(0),
            (None, _) => unreachable!("only an instance has attributes"),
        };
        let program = self.program;
        let class = program.class(ClassId(class));
        self.lowered_type(&class.attributes[index].ty)
    }
}

/// Returns the class of an exception of a class of the program, whose attributes the field
/// operations reach past the exception's fixed part.
fn exception_class_index(ty: &typy_check::Type) -> Option<u32> {
    match ty {
        typy_check::Type::Exception(exception) => exception.class_id().map(|class| class.0),
        _ => None,
    }
}

/// Returns an attribute's position as TyIR numbers it.
fn field_index(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

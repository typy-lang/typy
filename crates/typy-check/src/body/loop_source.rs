//! Checks what a `for` loop goes over: a sequence, or `enumerate`, `zip` or `reversed` of
//! sequences (CST-03, LIB-02).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::builtin::Builtin;
use crate::typed::{LoopSource, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the builtin a call names, with its arguments, when no local or program function
    /// of that name hides it, as the call would resolve it. A call that unpacks with `*` or
    /// `**` is checked as a call, which refuses it (EXP-19).
    pub(super) fn called_builtin<'call>(
        &self,
        expression: &'call Expr,
    ) -> Option<(Builtin, &'call [Expr], &'call [Keyword])> {
        let Expr::Call {
            function,
            arguments,
            keywords,
            ..
        } = expression
        else {
            return None;
        };
        let Expr::Name { id, .. } = function.as_ref() else {
            return None;
        };
        if self.locals.contains_key(id)
            || self.program.function_ids.contains_key(id)
            || super::call_expression::unpacking(arguments, keywords).is_some()
        {
            return None;
        }
        Some((Builtin::named(id)?, arguments, keywords))
    }

    /// Checks the source of a `for` loop, or an argument of `enumerate` or `zip`, and returns
    /// it with the type of what each step gives.
    pub(super) fn loop_source(&mut self, iter: &Expr, user: &str) -> (LoopSource, Type) {
        let call = self.called_builtin(iter).filter(|(builtin, ..)| {
            matches!(
                builtin,
                Builtin::Enumerate | Builtin::Zip | Builtin::Reversed | Builtin::Range
            )
        });
        let Some((builtin, arguments, keywords)) = call else {
            // A union of fixed tuples is gone over as the list of its member's items.
            if let Some(items) = self.union_tuple_items(iter) {
                let item = self.iterated_item(&items, user);
                return (LoopSource::Items(items), item);
            }
            let sequence = self.sequence(iter);
            return self.sequence_source(sequence, user);
        };
        let span = iter.span();
        let source = match builtin {
            Builtin::Enumerate => self.enumerate(arguments, keywords, span),
            Builtin::Zip => self.zip(arguments, keywords),
            Builtin::Range => self.range(arguments, keywords, false, span),
            _ => self.reversed(arguments, keywords, span),
        };
        let ty = source.item_type();
        (source, ty)
    }

    /// Returns the source of a loop over the checked `sequence`, read as `sequence_of` reads
    /// it, with the type of what each step gives.
    pub(super) fn sequence_source(
        &mut self,
        sequence: TypedExpr,
        user: &str,
    ) -> (LoopSource, Type) {
        if sequence.ty.class_id().is_some() {
            return self.protocol_source(sequence, user);
        }
        // A `ctypes` array gives the value of each item, or an object over a structure item
        // (FFI-03).
        if let Type::CData(crate::ctypes::CData::Array(item, _)) = &sequence.ty {
            let item = item.result_type();
            return (LoopSource::Items(sequence), item);
        }
        let item = self.iterated_item(&sequence, user);
        (LoopSource::Items(sequence), item)
    }

    /// Checks iterating over an instance: its class's `__iter__` gives an instance of a class
    /// with `__next__`, whose result is each value (CST-08).
    pub(super) fn protocol_source(
        &mut self,
        iterable: TypedExpr,
        user: &str,
    ) -> (LoopSource, Type) {
        let class = iterable.ty.class_id().unwrap_or(crate::typed::ClassId(0));
        let not_iterable = |reason: String| {
            Diagnostic::new(
                DiagnosticCode::error(411),
                iterable.span,
                format!("{user} over {} {reason}", iterable.ty.with_article()),
            )
            .with_rule(RuleId::CST_08)
        };
        let Some(iter) = self.program.method(class, "__iter__") else {
            self.diagnostics
                .push(not_iterable("needs `__iter__` in its class".to_owned()));
            return (LoopSource::Items(iterable), Type::Error);
        };
        let iterator = self.program.signatures[iter.0 as usize].returns.clone();
        // `__iter__` may return an iterator of another kind, such as a generator, which the
        // loop then goes over as an `Iterator[T]` (TYP-20).
        if let Type::Iterator(item) | Type::Generator { yields: item, .. } = &iterator {
            let item = item.as_ref().clone();
            let owner = self.program.signatures[iter.0 as usize]
                .parameters
                .first()
                .map(|parameter| parameter.ty.clone());
            let span = iterable.span;
            let call = Self::typed(
                TypedExprKind::Call {
                    function: iter,
                    arguments: vec![crate::typed::Argument {
                        parameter: 0,
                        passed: crate::typed::Passed::Position,
                        value: Self::converted(iterable, owner.as_ref()),
                    }],
                    dispatch: true,
                },
                iterator.clone(),
                span,
            );
            return (LoopSource::Items(Self::as_iterator(call)), item);
        }
        let next = iterator
            .class_id()
            .and_then(|class| self.program.method(class, "__next__"));
        let Some(next) = next else {
            if !iterator.has_error() {
                self.diagnostics.push(not_iterable(format!(
                    "needs `__iter__` to return an instance of a class with `__next__`, and it \
                     returns {}",
                    iterator.with_article()
                )));
            }
            return (LoopSource::Items(iterable), Type::Error);
        };
        let item = self.program.signatures[next.0 as usize].returns.clone();
        let source = LoopSource::Protocol {
            iterable: Box::new(iterable),
            iter,
            next,
            iterator,
            item: item.clone(),
        };
        (source, item)
    }

    fn enumerate(&mut self, arguments: &[Expr], keywords: &[Keyword], span: Span) -> LoopSource {
        let keyword = self.only_keyword(Builtin::Enumerate, "start", keywords);
        let given = arguments.len() + usize::from(keyword.is_some());
        if arguments.is_empty() || given > 2 {
            return self.source_arity(Builtin::Enumerate, "1 or 2", given, arguments, span);
        }
        let (source, _) = self.loop_source(&arguments[0], "`enumerate`");
        let start = match arguments.get(1).or(keyword) {
            Some(start) => {
                let start = self.expression(start);
                self.expected(start, &Type::Int, "the start of `enumerate`")
            }
            None => TypedExpr {
                kind: TypedExprKind::Constant(TypedConstant::Int("0".to_owned())),
                ty: Type::Int,
                span,
            },
        };
        LoopSource::Enumerate {
            source: Box::new(source),
            start,
        }
    }

    fn zip(&mut self, arguments: &[Expr], keywords: &[Keyword]) -> LoopSource {
        let strict = self.only_keyword(Builtin::Zip, "strict", keywords);
        let sources = arguments
            .iter()
            .map(|argument| self.loop_source(argument, "`zip`").0)
            .collect();
        let strict = strict.map(|strict| {
            let strict = self.expression(strict);
            self.expected(strict, &Type::Bool, "`strict`")
        });
        LoopSource::Zip { sources, strict }
    }

    fn reversed(&mut self, arguments: &[Expr], keywords: &[Keyword], span: Span) -> LoopSource {
        self.only_keyword(Builtin::Reversed, "", keywords);
        if arguments.len() != 1 {
            return self.source_arity(Builtin::Reversed, "1", arguments.len(), arguments, span);
        }
        if let Some((Builtin::Range, range_arguments, range_keywords)) =
            self.called_builtin(&arguments[0])
        {
            return self.range(range_arguments, range_keywords, true, span);
        }
        let sequence = self.sequence(&arguments[0]);
        // An `Any` value is reversed as the type it holds reverses itself when the program
        // runs (TYP-25).
        let sequence = match sequence.kind {
            TypedExprKind::AnyIterator(value) => return Self::any_reversed(*value, span),
            kind => TypedExpr {
                kind,
                ty: sequence.ty,
                span: sequence.span,
            },
        };
        // A value of an abstract collection, held as one of several built-in types, is read
        // from its last item by the runtime's reversed iterator of the member it holds
        // (LIB-20).
        if let TypedExprKind::AsIterable(inner) = &sequence.kind
            && let Type::Union(members) = &inner.ty
        {
            let ordered = members.iter().all(|member| {
                matches!(
                    member,
                    Type::List(_)
                        | Type::TupleOf(_)
                        | Type::Str
                        | Type::Bytes
                        | Type::Bytearray
                        | Type::Range
                        | Type::Dict(..)
                        | Type::DictView(..)
                )
            });
            if !ordered {
                self.diagnostics.push(
                    Diagnostic::new(
                        DiagnosticCode::error(411),
                        sequence.span,
                        format!(
                            "`reversed` needs a sequence, and {} may hold a set, which has no \
                             order to reverse",
                            inner.ty.with_article()
                        ),
                    )
                    .with_rule(RuleId::LIB_02),
                );
            }
            let ty = match &sequence.ty {
                Type::Iterable(item) => Type::Iterator(item.clone()),
                _ => Type::Error,
            };
            let span = sequence.span;
            return LoopSource::Items(Self::typed(
                TypedExprKind::Reversed(Box::new(sequence)),
                ty,
                span,
            ));
        }
        // A set has no order, and a file or an iterator gives its items once, front first.
        if matches!(
            sequence.ty,
            Type::Set(_)
                | Type::TextFile
                | Type::BinaryFile(_)
                | Type::DescriptorFile(_)
                | Type::Iterator(_)
        ) {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(411),
                    sequence.span,
                    format!(
                        "`reversed` needs a sequence, and {} has no order to reverse",
                        sequence.ty.with_article()
                    ),
                )
                .with_rule(RuleId::LIB_02),
            );
            return LoopSource::Reversed(Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            ));
        }
        if sequence.ty.class_id().is_some() {
            return self.reversed_instance(&sequence, span);
        }
        self.iterated_item(&sequence, "`reversed`");
        LoopSource::Reversed(sequence)
    }

    /// Refuses `reversed` of a class instance: CPython reverses one through its class's
    /// `__reversed__`, which is planned, so `reversed` of a `deque`, which can be iterated
    /// front first, waits for it too (CLS-57).
    fn reversed_instance(&mut self, sequence: &TypedExpr, span: Span) -> LoopSource {
        self.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(201),
                sequence.span,
                format!(
                    "`reversed` of {}, which calls its class's `__reversed__`, is planned for \
                     TyPy 1.0 (CLS-57)",
                    sequence.ty.with_article()
                ),
            )
            .with_rule(RuleId::CLS_57),
        );
        LoopSource::Reversed(Self::typed(
            TypedExprKind::Constant(TypedConstant::None),
            Type::Error,
            span,
        ))
    }

    /// Checks `range(stop)`, `range(start, stop)` or `range(start, stop, step)`, each an `int`,
    /// or `reversed` of one.
    fn range(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        reversed: bool,
        span: Span,
    ) -> LoopSource {
        if !keywords.is_empty() {
            // `range` takes no keyword argument; each is reported, and the call has no value.
            self.only_keyword(Builtin::Range, "", keywords);
            for argument in arguments {
                self.expression(argument);
            }
            return LoopSource::Items(Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            ));
        }
        if !(1..=3).contains(&arguments.len()) {
            return self.source_arity(Builtin::Range, "1 to 3", arguments.len(), arguments, span);
        }
        let values: Vec<TypedExpr> = arguments
            .iter()
            .map(|argument| {
                let value = self.expression(argument);
                let value = self.enum_value(value);
                // An `Any` bound is read through `__index__` when the program runs (TYP-25).
                if value.ty == Type::Any {
                    return self.any_index(value, "range");
                }
                self.expect(&value, Type::Int, "an argument of `range`");
                value
            })
            .collect();
        let constant = |digits: &str| TypedExpr {
            kind: TypedExprKind::Constant(TypedConstant::Int(digits.to_owned())),
            ty: Type::Int,
            span,
        };
        let mut given = values.into_iter();
        let (first, end, increment) = match (given.next(), given.next(), given.next()) {
            (Some(end), None, _) => (constant("0"), end, constant("1")),
            (Some(first), Some(end), None) => (first, end, constant("1")),
            (Some(first), Some(end), Some(increment)) => (first, end, increment),
            (None, ..) => unreachable!("`range` has one to three arguments here"),
        };
        if [&first, &end, &increment]
            .iter()
            .any(|value| value.ty.has_error())
        {
            return LoopSource::Items(Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            ));
        }
        LoopSource::Range {
            start: Box::new(first),
            stop: Box::new(end),
            step: Box::new(increment),
            reversed,
        }
    }

    /// Checks a sequence a loop reads. A fixed tuple whose items have one type is read as a
    /// `tuple[T, ...]` (DAT-14).
    /// Returns `value` as an iterator of what it yields when it is a generator, which loops,
    /// `iter()` and `next()` step through the iterator protocol, the same object (ADR-0065).
    pub(super) fn as_iterator(value: TypedExpr) -> TypedExpr {
        let Type::Generator { yields, .. } = &value.ty else {
            return value;
        };
        let iterator = Type::Iterator(yields.clone());
        Self::converted(value, Some(&iterator))
    }

    pub(super) fn sequence(&mut self, expression: &Expr) -> TypedExpr {
        // A loop over an enum class reads the list of its members (CLS-44), and one over a
        // `frozendict` the dict it holds, which gives the same keys in the same order
        // (DAT-18).
        let value = Self::checked_for_iteration(self.tuple_expression(expression));
        let value = self.frozendict_items(value);
        Self::sequence_of(self.enum_members(value))
    }

    /// Returns the checked `value` as the sequence a loop reads, as `sequence` does.
    pub(super) fn sequence_of(value: TypedExpr) -> TypedExpr {
        // An instance of a class derived from `dict` or `list` is gone over as it (CLS-48).
        let value = Self::built_in_view(value);
        // An `Any` value is gone over through an iterator that gives each item as an object
        // (TYP-25).
        if value.ty == Type::Any {
            let span = value.span;
            return Self::typed(
                TypedExprKind::AnyIterator(Box::new(value)),
                Type::Iterator(Box::new(Type::Any)),
                span,
            );
        }
        // A narrowed attribute a call reset to `None` raises CPython's error (TYP-38).
        let value = Self::as_iterator(Self::checked_for_iteration(value));
        // A union of built-in iterables of one item type, such as a `Sequence[int]`, is gone
        // over through the runtime's iterator of the member it holds (LIB-20, ADR-0086).
        if let Type::Union(members) = &value.ty
            && members
                .iter()
                .all(|member| !matches!(member, Type::Tuple(_)))
            && let Some(item) = common_item(members)
        {
            let span = value.span;
            return Self::typed(
                TypedExprKind::AsIterable(Box::new(value)),
                Type::Iterable(Box::new(item)),
                span,
            );
        }
        let Type::Tuple(items) = &value.ty else {
            return value;
        };
        match items.split_first() {
            Some((first, rest)) if rest.iter().all(|item| item == first) => {
                let wanted = Type::TupleOf(Box::new(first.clone()));
                Self::converted(value, Some(&wanted))
            }
            _ => value,
        }
    }

    /// Returns the value of the one keyword argument `accepted`, after reporting any other.
    pub(super) fn only_keyword<'call>(
        &mut self,
        builtin: Builtin,
        accepted: &str,
        keywords: &'call [Keyword],
    ) -> Option<&'call Expr> {
        let mut value = None;
        for keyword in keywords {
            let name = keyword.name.as_ref().map(|name| name.name.as_str());
            if name == Some(accepted) && value.is_none() {
                value = Some(&keyword.value);
                continue;
            }
            let message = match name {
                Some(name) if name == accepted => format!("`{name}` is given twice"),
                Some(name) => format!("`{}` has no parameter named `{name}`", builtin.name()),
                None => format!("`{}` takes no `**` arguments", builtin.name()),
            };
            self.diagnostics.push(
                Diagnostic::new(DiagnosticCode::error(404), keyword.span, message)
                    .with_rule(RuleId::LIB_02),
            );
        }
        value
    }

    /// Reports a call with the wrong number of arguments, and checks them for their own errors.
    fn source_arity(
        &mut self,
        builtin: Builtin,
        expected: &str,
        given: usize,
        arguments: &[Expr],
        span: Span,
    ) -> LoopSource {
        for argument in arguments {
            self.expression(argument);
        }
        self.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                span,
                // `enumerate` and `range` both take one argument, so a refused call has none
                // or several.
                format!(
                    "`{}` takes {expected} arguments, and {given} are given",
                    builtin.name()
                ),
            )
            .with_rule(RuleId::LIB_02),
        );
        let error = TypedExpr {
            kind: TypedExprKind::Constant(TypedConstant::None),
            ty: Type::Error,
            span,
        };
        LoopSource::Items(error)
    }
}

/// Returns the type of the items every member of a union gives when it is iterated, when they
/// give one type.
fn common_item(members: &[Type]) -> Option<Type> {
    let (first, rest) = members.split_first()?;
    let item = first.iterable_item()?;
    rest.iter()
        .all(|member| {
            member
                .iterable_item()
                .is_some_and(|each| each.matches(&item))
        })
        .then_some(item)
}

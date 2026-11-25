//! Methods of the built-in collections an `Any` value holds: a call the value's type may
//! define is checked for each candidate type, and a list, a tuple, a dict or a set takes it
//! through the runtime, which converts each argument to the collection's item kind (TYP-25,
//! ADR-0126).

use typy_diagnostics::Span;
use typy_source::syntax::{Expr, Identifier, Keyword};

use super::BodyChecker;
use super::any_operation::Held;
use crate::typed::{CollectionOperation, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

/// The names of the methods of a list, a tuple, a dict or a set that the runtime calls for an
/// `Any` value; a name no candidate type defines raises CPython's `AttributeError` there.
pub(super) const COLLECTION_METHODS: [&str; 30] = [
    "add",
    "append",
    "clear",
    "copy",
    "count",
    "difference",
    "difference_update",
    "discard",
    "extend",
    "get",
    "index",
    "insert",
    "intersection",
    "intersection_update",
    "isdisjoint",
    "issubset",
    "issuperset",
    "items",
    "keys",
    "pop",
    "popitem",
    "remove",
    "reverse",
    "setdefault",
    "sort",
    "symmetric_difference",
    "symmetric_difference_update",
    "union",
    "update",
    "values",
];

impl BodyChecker<'_> {
    /// Returns `receiver.sort(key=..., reverse=...)` of a list an `Any` value holds: the
    /// method is looked up first, then the key and `reverse` are evaluated, each item's key
    /// is computed in order, and the runtime sorts the list by the keys, as CPython does. A
    /// key that raises leaves the list as it was. `None`, with the error, for a key or a
    /// `reverse` TyPy refuses.
    fn any_keyed_sort(
        &mut self,
        receiver: &Held,
        keywords: &[Keyword],
        span: Span,
    ) -> Option<TypedExpr> {
        let mut key = None;
        let mut reverse = None;
        for keyword in keywords {
            let is_key = keyword
                .name
                .as_ref()
                .is_some_and(|named| named.name == "key");
            if is_key {
                key = Some(self.any_sort_key(&keyword.value)?);
            } else {
                reverse = Some(self.sort_reverse(&keyword.value)?);
            }
        }
        let key = self.held(key?);
        let reverse = reverse.unwrap_or_else(|| {
            let none = Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::NoneType,
                span,
            );
            Self::converted(none, Some(&Type::Any))
        });
        let item = self.hidden_variable("item", Type::Any, span);
        if let Some(facts) = &mut self.assigned {
            facts.insert(super::flow::Fact::Assigned(item));
        }
        let call = Expr::Call {
            function: Box::new(key.name.clone()),
            arguments: vec![Expr::Name {
                id: self.program.symbols[item.0 as usize].name.clone(),
                span,
            }],
            keywords: Vec::new(),
            span,
        };
        let element = self.expression(&call);
        let key_type = element.ty.clone();
        let items = Self::typed(
            TypedExprKind::AnyIterator(Box::new(receiver.read())),
            Type::Iterator(Box::new(Type::Any)),
            span,
        );
        let keys = Self::typed(
            TypedExprKind::Comprehension {
                element: Box::new(element),
                value: None,
                generators: vec![crate::typed::Generator {
                    target: crate::typed::AssignTarget::Name(item),
                    source: crate::typed::LoopSource::Items(items),
                    conditions: Vec::new(),
                }],
            },
            Type::List(Box::new(key_type)),
            span,
        );
        let found = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::MethodFound,
                operands: vec![
                    Self::typed(
                        TypedExprKind::Constant(TypedConstant::Str("sort".to_owned())),
                        Type::Str,
                        span,
                    ),
                    receiver.read(),
                ],
            },
            Type::NoneType,
            span,
        );
        let sorted = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::SortKeyed,
                operands: vec![receiver.read(), reverse, keys],
            },
            Type::Any,
            span,
        );
        let then = Self::typed(
            TypedExprKind::Sequence {
                first: Box::new(key.store),
                then: Box::new(sorted),
            },
            Type::Any,
            span,
        );
        Some(Self::typed(
            TypedExprKind::Sequence {
                first: Box::new(found),
                then: Box::new(then),
            },
            Type::Any,
            span,
        ))
    }

    /// Returns the `key` of `sort` through an `Any` value: a function value of one parameter,
    /// which a `lambda` or a builtin takes as `Any`, whose results `<` orders. Each item is
    /// passed to it as an `Any` value, which converts to the parameter's type as any `Any`
    /// argument does (ADR-0125). Another value is E0404, and results that do not order are
    /// E0407.
    fn any_sort_key(&mut self, key: &Expr) -> Option<TypedExpr> {
        let value = self.lambda(
            key,
            super::lambda::Expected {
                parameters: Some(std::slice::from_ref(&Type::Any)),
                returns: None,
            },
        );
        if value.ty.has_error() {
            return None;
        }
        // A key held as `Any` is called through `Any` with each item (TYP-25).
        let value = if value.ty == Type::Any {
            let called = Type::Callable {
                parameters: vec![Type::Any],
                returns: Box::new(Type::Any),
            };
            self.converted_from_any(value, &called)
        } else {
            value
        };
        let Some((parameters, returns)) = value.ty.callable_parts() else {
            self.any_key_error(&value);
            return None;
        };
        if parameters.len() != 1 {
            self.any_key_error(&value);
            return None;
        }
        let returns = returns.clone();
        if !self.orders(&returns, &returns) {
            self.comparison_error(&returns, &returns, value.span);
            return None;
        }
        Some(value)
    }

    /// Reports a `key` of `sort` through an `Any` value that is not a function of one item.
    fn any_key_error(&mut self, value: &TypedExpr) {
        self.diagnostics.push(
            typy_diagnostics::Diagnostic::new(
                typy_diagnostics::DiagnosticCode::error(404),
                value.span,
                format!(
                    "the `key` of `sort` is called with each item, and this is {}",
                    value.ty.with_article()
                ),
            )
            .with_rule(typy_diagnostics::RuleId::FUN_05)
            .with_help("give a function of one parameter"),
        );
    }

    /// Returns `reverse` of `sort` through an `Any` value as an object, which the runtime
    /// reads by its truth, as CPython 3.12 and later do.
    fn sort_reverse(&mut self, value: &Expr) -> Option<TypedExpr> {
        let value = self.expression(value);
        if value.ty.has_error() {
            return None;
        }
        Some(Self::converted(value, Some(&Type::Any)))
    }

    /// Returns the call of the method `name` of the collection `receiver` holds, through the
    /// runtime: the method is looked up first, then the arguments are evaluated, each as an
    /// `Any` value, as CPython evaluates them. `None`, with the error, for a call TyPy does not
    /// pass through `Any`.
    pub(super) fn collection_method(
        &mut self,
        receiver: &Held,
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        let unpacked = arguments
            .iter()
            .any(|argument| matches!(argument, Expr::Starred { .. }))
            || keywords.iter().any(|keyword| keyword.name.is_none());
        // `key=None` is no key, which the runtime's `sort` takes as CPython does.
        let keyed = name.name == "sort"
            && keywords.iter().any(|keyword| {
                keyword
                    .name
                    .as_ref()
                    .is_some_and(|named| named.name == "key")
                    && !matches!(
                        keyword.value,
                        Expr::Constant {
                            value: typy_source::syntax::Constant::None,
                            ..
                        }
                    )
            });
        let sort_keywords = keywords.iter().all(|keyword| {
            keyword
                .name
                .as_ref()
                .is_some_and(|named| named.name == "key" || named.name == "reverse")
        });
        if keyed && !unpacked && arguments.is_empty() && sort_keywords {
            return self.any_keyed_sort(receiver, keywords, span);
        }
        // The runtime takes what `*` and `**` unpack itself, and raises CPython's error for a
        // `sort` with a key and other arguments, so the check of unpacking calls lets it stand.
        if unpacked {
            self.unpacking_calls.push(span);
        }
        let text = |value: &str| {
            Self::typed(
                TypedExprKind::Constant(TypedConstant::Str(value.to_owned())),
                Type::Str,
                span,
            )
        };
        let found = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::MethodFound,
                operands: vec![text(&name.name), receiver.read()],
            },
            Type::NoneType,
            span,
        );
        // The arguments are a list display and the keywords a dict display, which unpack
        // `*` and `**` as a call does.
        let listed = Expr::List {
            elements: arguments.to_vec(),
            span,
        };
        let listed = self.expression_expecting(&listed, Some(&Type::List(Box::new(Type::Any))));
        let (keys, values) = keywords
            .iter()
            .map(|keyword| {
                let key = keyword.name.as_ref().map(|name| Expr::Constant {
                    value: typy_source::syntax::Constant::Str(name.name.clone()),
                    span: name.span,
                });
                (key, keyword.value.clone())
            })
            .unzip();
        let named = Expr::Dict { keys, values, span };
        let open_dict = Type::Dict(Box::new(Type::Str), Box::new(Type::Any));
        let named = self.expression_expecting(&named, Some(&open_dict));
        let called = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Method,
                operands: vec![text(&name.name), receiver.read(), listed, named],
            },
            Type::Any,
            span,
        );
        Some(Self::typed(
            TypedExprKind::Sequence {
                first: Box::new(found),
                then: Box::new(called),
            },
            Type::Any,
            span,
        ))
    }
}

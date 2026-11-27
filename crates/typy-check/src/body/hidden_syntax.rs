//! Python syntax for the hidden functions the checker writes, such as the conversion of an
//! `Any` value to a declared container or the function a built-in held as `Any` runs
//! (TYP-25): each part at one span, the place in the program that needs the function.

use typy_diagnostics::Span;
use typy_source::syntax::{
    BinaryOperator, CompareOperator, Comprehension, Constant, Expr, Identifier, Keyword,
    ParameterKind, Stmt,
};

/// Writes the parts of a hidden function's body at one span.
#[derive(Clone, Copy)]
pub(super) struct Write {
    /// Where the program needs the function.
    pub(super) span: Span,
}

impl Write {
    /// Returns a read of the name `id`.
    pub(super) fn name(self, id: &str) -> Expr {
        Expr::Name {
            id: id.to_owned(),
            span: self.span,
        }
    }

    /// Returns `value.attribute`.
    pub(super) fn attribute(self, value: Expr, attribute: &str) -> Expr {
        Expr::Attribute {
            value: Box::new(value),
            attribute: self.identifier(attribute),
            span: self.span,
        }
    }

    /// Returns `function(arguments)`.
    pub(super) fn call(self, function: Expr, arguments: Vec<Expr>) -> Expr {
        self.call_with(function, arguments, Vec::new())
    }

    /// Returns `function(arguments, keywords)`.
    pub(super) fn call_with(
        self,
        function: Expr,
        arguments: Vec<Expr>,
        keywords: Vec<Keyword>,
    ) -> Expr {
        Expr::Call {
            function: Box::new(function),
            arguments,
            keywords,
            span: self.span,
        }
    }

    /// Returns the call of the name `id` with `arguments`.
    pub(super) fn call_name(self, id: &str, arguments: Vec<Expr>) -> Expr {
        self.call(self.name(id), arguments)
    }

    /// Returns the keyword argument `name=value`, or `**value` without a name.
    pub(super) fn keyword(self, name: Option<&str>, value: Expr) -> Keyword {
        Keyword {
            name: name.map(|name| self.identifier(name)),
            value,
            span: self.span,
        }
    }

    /// Returns the integer literal `value`.
    pub(super) fn int(self, value: usize) -> Expr {
        Expr::Constant {
            value: Constant::Int(value.to_string()),
            span: self.span,
        }
    }

    /// Returns the string literal `text`.
    pub(super) fn text(self, text: &str) -> Expr {
        Expr::Constant {
            value: Constant::Str(text.to_owned()),
            span: self.span,
        }
    }

    /// Returns `None`.
    pub(super) fn none(self) -> Expr {
        Expr::Constant {
            value: Constant::None,
            span: self.span,
        }
    }

    /// Returns `value[index]` of the expression `index`.
    pub(super) fn subscript(self, value: Expr, index: Expr) -> Expr {
        Expr::Subscript {
            value: Box::new(value),
            index: Box::new(index),
            span: self.span,
        }
    }

    /// Returns `target = value` of a target that is no name, such as `made[key]`.
    pub(super) fn store(self, target: Expr, value: Expr) -> Stmt {
        Stmt::Assign {
            targets: vec![target],
            value,
            span: self.span,
        }
    }

    /// Returns `value[index]`.
    pub(super) fn item(self, value: Expr, index: usize) -> Expr {
        Expr::Subscript {
            value: Box::new(value),
            index: Box::new(self.int(index)),
            span: self.span,
        }
    }

    /// Returns the tuple display of `items`.
    pub(super) fn tuple(self, items: Vec<Expr>) -> Expr {
        Expr::Tuple {
            elements: items,
            span: self.span,
        }
    }

    /// Returns `*value`.
    pub(super) fn starred(self, value: Expr) -> Expr {
        Expr::Starred {
            value: Box::new(value),
            span: self.span,
        }
    }

    /// Returns `left op right`.
    pub(super) fn compare(self, left: Expr, operator: CompareOperator, right: Expr) -> Expr {
        Expr::Compare {
            left: Box::new(left),
            operators: vec![operator],
            comparators: vec![right],
            span: self.span,
        }
    }

    /// Returns `left + right`.
    pub(super) fn add(self, left: Expr, right: Expr) -> Expr {
        Expr::BinOp {
            left: Box::new(left),
            operator: BinaryOperator::Add,
            right: Box::new(right),
            span: self.span,
        }
    }

    /// Returns `len(value)`; a hidden function reads the built-ins only, so `len` is the
    /// built-in.
    pub(super) fn length(self, value: Expr) -> Expr {
        self.call_name("len", vec![value])
    }

    /// Returns `isinstance(value, class)` of the built-in class named `class`.
    pub(super) fn is_instance(self, value: Expr, class: &str) -> Expr {
        self.call_name("isinstance", vec![value, self.name(class)])
    }

    /// Returns the comprehension `[element for target in iter]`, `{...}` for a set.
    pub(super) fn comprehension(self, element: Expr, target: Expr, iter: Expr, set: bool) -> Expr {
        let generators = vec![Comprehension {
            target,
            iter,
            ifs: Vec::new(),
            is_async: false,
            span: self.span,
        }];
        let element = Box::new(element);
        if set {
            Expr::SetComp {
                element,
                generators,
                span: self.span,
            }
        } else {
            Expr::ListComp {
                element,
                generators,
                span: self.span,
            }
        }
    }

    /// Returns `{key: value for target in iter}`.
    pub(super) fn dict_comprehension(
        self,
        (key, value): (Expr, Expr),
        target: Expr,
        iter: Expr,
    ) -> Expr {
        Expr::DictComp {
            key: Box::new(key),
            value: Box::new(value),
            generators: vec![Comprehension {
                target,
                iter,
                ifs: Vec::new(),
                is_async: false,
                span: self.span,
            }],
            span: self.span,
        }
    }

    /// Returns `lambda parameters: body`, each parameter given by position.
    pub(super) fn lambda(self, parameters: &[String], body: Expr) -> Expr {
        Expr::Lambda {
            parameters: parameters
                .iter()
                .map(|name| typy_source::syntax::Parameter {
                    name: self.identifier(name),
                    annotation: None,
                    default: None,
                    kind: ParameterKind::Normal,
                    span: self.span,
                })
                .collect(),
            body: Box::new(body),
            span: self.span,
        }
    }

    /// Returns `return value`.
    pub(super) fn returns(self, value: Expr) -> Stmt {
        Stmt::Return {
            value: Some(value),
            span: self.span,
        }
    }

    /// Returns `target = value`.
    pub(super) fn assign(self, target: &str, value: Expr) -> Stmt {
        Stmt::Assign {
            targets: vec![self.name(target)],
            value,
            span: self.span,
        }
    }

    /// Returns `if test: body`.
    pub(super) fn when(self, test: Expr, body: Vec<Stmt>) -> Stmt {
        Stmt::If {
            test,
            body,
            orelse: Vec::new(),
            span: self.span,
        }
    }

    /// Returns `for target in iter: body`.
    pub(super) fn each(self, target: &str, iter: Expr, body: Vec<Stmt>) -> Stmt {
        Stmt::For {
            target: self.name(target),
            iter,
            body,
            orelse: Vec::new(),
            span: self.span,
        }
    }

    /// Returns `raise TypeError(message)`, `message` an expression.
    pub(super) fn raise_type_error(self, message: Expr) -> Stmt {
        self.raise("TypeError", message)
    }

    /// Returns `raise class(message)` of the built-in exception class named `class`.
    pub(super) fn raise(self, class: &str, message: Expr) -> Stmt {
        Stmt::Raise {
            exception: Some(self.call_name(class, vec![message])),
            cause: None,
            span: self.span,
        }
    }

    pub(super) fn identifier(self, name: &str) -> Identifier {
        Identifier {
            name: name.to_owned(),
            span: self.span,
        }
    }
}

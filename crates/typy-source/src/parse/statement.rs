//! Converts Ruff's statements, parameters and import names.

use ruff_python_ast as ast;
use ruff_text_size::{Ranged, TextRange};

use super::Converter;
use super::operator::binary_operator;
use crate::syntax::{
    Alias, ExceptHandler, Identifier, NodeKind, Parameter, ParameterKind, Stmt, TypeParameter,
    TypeParameterKind, WithItem,
};

impl Converter<'_> {
    pub(super) fn statements(&self, statements: &[ast::Stmt]) -> Vec<Stmt> {
        statements
            .iter()
            .map(|statement| self.statement(statement))
            .collect()
    }

    pub(super) fn other_statement(&self, kind: NodeKind, range: TextRange) -> Stmt {
        Stmt::Other {
            kind,
            span: self.span(range),
        }
    }

    /// Converts a statement, one level deeper; past `MAX_DEPTH` it stands in `pass`, and
    /// parsing fails.
    pub(super) fn statement(&self, statement: &ast::Stmt) -> Stmt {
        let span = self.span(statement.range());
        self.deeper(statement.range(), || self.statement_kind(statement))
            .unwrap_or(Stmt::Pass { span })
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one arm per statement kind of Python's grammar"
    )]
    fn statement_kind(&self, statement: &ast::Stmt) -> Stmt {
        let span = self.span(statement.range());
        match statement {
            ast::Stmt::FunctionDef(node) if node.is_async => {
                self.other_statement(NodeKind::AsyncFunctionDef, node.range)
            }
            ast::Stmt::FunctionDef(node) => Stmt::FunctionDef {
                name: self.identifier(&node.name),
                parameters: self.parameters(&node.parameters),
                returns: node
                    .returns
                    .as_deref()
                    .map(|returns| self.annotation(returns)),
                body: self.statements(&node.body),
                decorators: node
                    .decorator_list
                    .iter()
                    .map(|decorator| self.expression(&decorator.expression))
                    .collect(),
                type_parameters: self.type_parameters(node.type_params.as_deref()),
                span,
            },
            ast::Stmt::ClassDef(node) => Stmt::ClassDef {
                name: self.identifier(&node.name),
                bases: node
                    .arguments
                    .as_deref()
                    .map(|arguments| {
                        arguments
                            .args
                            .iter()
                            .map(|base| self.expression(base))
                            .collect()
                    })
                    .unwrap_or_default(),
                keywords: node
                    .arguments
                    .as_deref()
                    .map(|arguments| {
                        arguments
                            .keywords
                            .iter()
                            .map(|keyword| super::super::syntax::Keyword {
                                name: keyword.arg.as_ref().map(|name| self.identifier(name)),
                                value: self.expression(&keyword.value),
                                span: self.span(keyword.range),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                body: self.statements(&node.body),
                decorators: node
                    .decorator_list
                    .iter()
                    .map(|decorator| self.expression(&decorator.expression))
                    .collect(),
                type_parameters: self.type_parameters(node.type_params.as_deref()),
                span,
            },
            ast::Stmt::Return(node) => Stmt::Return {
                value: node.value.as_deref().map(|value| self.expression(value)),
                span,
            },
            ast::Stmt::Delete(node) => Stmt::Delete {
                targets: node
                    .targets
                    .iter()
                    .map(|target| self.expression(target))
                    .collect(),
                span,
            },
            // The grammar makes the alias's name a name, so its text is the identifier.
            ast::Stmt::TypeAlias(node) => Stmt::TypeAlias {
                name: Identifier {
                    name: self.text[node.name.range()].to_owned(),
                    span: self.span(node.name.range()),
                },
                type_parameters: self.type_parameters(node.type_params.as_deref()),
                value: self.annotation(&node.value),
                span,
            },
            ast::Stmt::Assign(node) => Stmt::Assign {
                targets: node
                    .targets
                    .iter()
                    .map(|target| self.expression(target))
                    .collect(),
                value: self.expression(&node.value),
                span,
            },
            ast::Stmt::AugAssign(node) => Stmt::AugAssign {
                target: self.expression(&node.target),
                operator: binary_operator(node.op),
                value: self.expression(&node.value),
                span,
            },
            ast::Stmt::AnnAssign(node) => Stmt::AnnAssign {
                target: self.expression(&node.target),
                annotation: self.annotation(&node.annotation),
                value: node.value.as_deref().map(|value| self.expression(value)),
                simple: node.simple,
                span,
            },
            ast::Stmt::For(node) if node.is_async => {
                self.other_statement(NodeKind::AsyncFor, node.range)
            }
            ast::Stmt::For(node) => Stmt::For {
                target: self.expression(&node.target),
                iter: self.expression(&node.iter),
                body: self.statements(&node.body),
                orelse: self.statements(&node.orelse),
                span,
            },
            ast::Stmt::While(node) => Stmt::While {
                test: self.expression(&node.test),
                body: self.statements(&node.body),
                orelse: self.statements(&node.orelse),
                span,
            },
            ast::Stmt::If(node) => Stmt::If {
                test: self.expression(&node.test),
                body: self.statements(&node.body),
                orelse: self.elif_else(&node.elif_else_clauses),
                span,
            },
            ast::Stmt::With(node) if node.is_async => {
                self.other_statement(NodeKind::AsyncWith, node.range)
            }
            ast::Stmt::With(node) => Stmt::With {
                items: node
                    .items
                    .iter()
                    .map(|item| WithItem {
                        context: self.expression(&item.context_expr),
                        target: item
                            .optional_vars
                            .as_deref()
                            .map(|target| self.expression(target)),
                    })
                    .collect(),
                body: self.statements(&node.body),
                span,
            },
            ast::Stmt::Match(node) => Stmt::Match {
                subject: self.expression(&node.subject),
                cases: node
                    .cases
                    .iter()
                    .map(|case| self.match_case(case))
                    .collect(),
                span,
            },
            ast::Stmt::Raise(node) => Stmt::Raise {
                exception: node.exc.as_deref().map(|value| self.expression(value)),
                cause: node.cause.as_deref().map(|value| self.expression(value)),
                span,
            },
            ast::Stmt::Try(node) if node.is_star => {
                self.other_statement(NodeKind::TryStar, node.range)
            }
            ast::Stmt::Try(node) => Stmt::Try {
                body: self.statements(&node.body),
                handlers: node
                    .handlers
                    .iter()
                    .map(|handler| {
                        let ast::ExceptHandler::ExceptHandler(handler) = handler;
                        ExceptHandler {
                            class: handler.type_.as_deref().map(|class| self.expression(class)),
                            name: handler.name.as_ref().map(|name| self.identifier(name)),
                            body: self.statements(&handler.body),
                            span: self.span(handler.range),
                        }
                    })
                    .collect(),
                orelse: self.statements(&node.orelse),
                finalbody: self.statements(&node.finalbody),
                span,
            },
            ast::Stmt::Assert(node) => Stmt::Assert {
                test: self.expression(&node.test),
                message: node.msg.as_deref().map(|message| self.expression(message)),
                span,
            },
            ast::Stmt::Import(node) => Stmt::Import {
                names: node.names.iter().map(|alias| self.alias(alias)).collect(),
                is_lazy: node.is_lazy,
                span,
            },
            ast::Stmt::ImportFrom(node) => Stmt::ImportFrom {
                module: node.module.as_ref().map(|module| self.identifier(module)),
                names: node.names.iter().map(|alias| self.alias(alias)).collect(),
                level: node.level,
                is_lazy: node.is_lazy,
                span,
            },
            ast::Stmt::Global(node) => Stmt::Global {
                names: node
                    .names
                    .iter()
                    .map(|name| self.identifier(name))
                    .collect(),
                span,
            },
            ast::Stmt::Nonlocal(node) => Stmt::Nonlocal {
                names: node
                    .names
                    .iter()
                    .map(|name| self.identifier(name))
                    .collect(),
                span,
            },
            ast::Stmt::Expr(node) => Stmt::Expr {
                value: self.expression(&node.value),
                span,
            },
            ast::Stmt::Pass(_) => Stmt::Pass { span },
            ast::Stmt::Break(_) => Stmt::Break { span },
            ast::Stmt::Continue(_) => Stmt::Continue { span },
            ast::Stmt::IpyEscapeCommand(node) => {
                self.other_statement(NodeKind::IpyEscapeCommand, node.range)
            }
        }
    }

    /// Turns Ruff's flat list of `elif` and `else` clauses into nested `If` nodes, as CPython's `ast` has them.
    pub(super) fn elif_else(&self, clauses: &[ast::ElifElseClause]) -> Vec<Stmt> {
        let Some((first, rest)) = clauses.split_first() else {
            return Vec::new();
        };
        // Each `elif` nests one level deeper, as its `If` node does.
        self.deeper(first.range, || match &first.test {
            Some(test) => vec![Stmt::If {
                test: self.expression(test),
                body: self.statements(&first.body),
                orelse: self.elif_else(rest),
                span: self.span(first.range),
            }],
            None => self.statements(&first.body),
        })
        .unwrap_or_default()
    }

    pub(super) fn alias(&self, alias: &ast::Alias) -> Alias {
        Alias {
            name: self.identifier(&alias.name),
            as_name: alias.asname.as_ref().map(|name| self.identifier(name)),
        }
    }

    pub(super) fn parameters(&self, parameters: &ast::Parameters) -> Vec<Parameter> {
        let with_default = |kind| {
            move |parameter: &ast::ParameterWithDefault| Parameter {
                name: self.identifier(&parameter.parameter.name),
                annotation: parameter
                    .parameter
                    .annotation
                    .as_deref()
                    .map(|annotation| self.annotation(annotation)),
                default: parameter
                    .default
                    .as_deref()
                    .map(|default| self.expression(default)),
                kind,
                span: self.span(parameter.range),
            }
        };
        let variadic = |kind| {
            move |parameter: &ast::Parameter| Parameter {
                name: self.identifier(&parameter.name),
                annotation: parameter
                    .annotation
                    .as_deref()
                    .map(|annotation| self.annotation(annotation)),
                default: None,
                kind,
                span: self.span(parameter.range),
            }
        };
        let mut result: Vec<Parameter> = parameters
            .posonlyargs
            .iter()
            .map(with_default(ParameterKind::PositionalOnly))
            .collect();
        result.extend(
            parameters
                .args
                .iter()
                .map(with_default(ParameterKind::Normal)),
        );
        result.extend(
            parameters
                .vararg
                .as_deref()
                .into_iter()
                .map(variadic(ParameterKind::VarPositional)),
        );
        result.extend(
            parameters
                .kwonlyargs
                .iter()
                .map(with_default(ParameterKind::KeywordOnly)),
        );
        result.extend(
            parameters
                .kwarg
                .as_deref()
                .into_iter()
                .map(variadic(ParameterKind::VarKeyword)),
        );
        result
    }

    /// Converts a type parameter list, or none.
    fn type_parameters(&self, parameters: Option<&ast::TypeParams>) -> Vec<TypeParameter> {
        parameters.map_or_else(Vec::new, |parameters| {
            parameters
                .type_params
                .iter()
                .map(|parameter| match parameter {
                    ast::TypeParam::TypeVar(node) => TypeParameter {
                        name: self.identifier(&node.name),
                        kind: TypeParameterKind::Type,
                        bound: node.bound.as_deref().map(|bound| self.annotation(bound)),
                        default: node
                            .default
                            .as_deref()
                            .map(|default| self.annotation(default)),
                        span: self.span(node.range),
                    },
                    ast::TypeParam::TypeVarTuple(node) => TypeParameter {
                        name: self.identifier(&node.name),
                        kind: TypeParameterKind::TypeTuple,
                        bound: None,
                        default: node
                            .default
                            .as_deref()
                            .map(|default| self.annotation(default)),
                        span: self.span(node.range),
                    },
                    ast::TypeParam::ParamSpec(node) => TypeParameter {
                        name: self.identifier(&node.name),
                        kind: TypeParameterKind::Parameters,
                        bound: None,
                        default: node
                            .default
                            .as_deref()
                            .map(|default| self.annotation(default)),
                        span: self.span(node.range),
                    },
                })
                .collect()
        })
    }
}

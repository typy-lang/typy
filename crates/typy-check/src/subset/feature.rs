//! The feature table of release 0.1: what each construct the release does not compile is.

use typy_diagnostics::RuleId;
use typy_source::syntax::NodeKind;

/// Whether a construct comes in a later release or is not compiled at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Feature {
    /// Provided by a later release, under a requirement.
    Planned {
        what: &'static str,
        release: &'static str,
        rule: RuleId,
    },
    /// Not compiled with CPython's meaning (section 6.1 of the specification).
    Excluded { what: &'static str },
}

pub(super) const fn planned(what: &'static str, release: &'static str, rule: RuleId) -> Feature {
    Feature::Planned {
        what,
        release,
        rule,
    }
}

/// Classifies every node kind the syntax tree does not convert in detail; the match has no wildcard, so a new kind does not compile until it is classified.
pub(super) fn feature(kind: NodeKind) -> Feature {
    match kind {
        // The parser refuses `:=` to anything but a name, so only that error reaches here.
        NodeKind::NamedExpr => Feature::Excluded {
            what: "assignment expressions to anything but a name",
        },
        NodeKind::AsyncFunctionDef | NodeKind::AsyncFor | NodeKind::AsyncWith | NodeKind::Await => {
            planned("`async` and `await`", "1.2", RuleId::FUN_21)
        }
        NodeKind::TryStar => planned("`except*` clauses", "1.1", RuleId::EXC_21),
        // A template is an immutable object fixed when the expression runs (OI-38).
        NodeKind::TemplateStr => planned("template strings", "0.13", RuleId::LEX_12),
        NodeKind::IpyEscapeCommand => Feature::Excluded {
            what: "IPython escape commands",
        },
    }
}

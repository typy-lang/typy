//! `typy bind HEADER...` (FFI-07, ADR-0166): writes the module of `ctypes` declarations of C
//! headers, and reports each declaration it leaves out as W0701 at its line of its header.

use std::io::Write as _;

use camino::Utf8Path;
use typy_bind::{BindError, BindRequest, Bound};
use typy_diagnostics::{
    Diagnostic, DiagnosticCode, FileId, Position, RuleId, SourceLookup, Span, TextOffset,
    WarningLevel, WarningLevels,
};

use crate::exit_status::ExitStatus;
use crate::output::Reporter;

/// Binds the header of `request`, reports what it leaves out, and writes the module to
/// `output` or standard output, unless a warning is denied.
pub(super) fn bind(
    request: &BindRequest,
    output: Option<&Utf8Path>,
    levels: &WarningLevels,
    reporter: Reporter,
) -> ExitStatus {
    let bound = match typy_bind::bind(request) {
        Ok(bound) => bound,
        Err(error) => {
            reporter.diagnostics(&[failure(&error)], &Headers::default());
            return ExitStatus::ProgramErrors;
        }
    };
    let headers = Headers::read(request.headers());
    // Each declaration left out is its own warning, two of them on one line too.
    let shown: Vec<Diagnostic> = warnings(&bound, &headers)
        .into_iter()
        .filter_map(|diagnostic| match levels.level(diagnostic.code()) {
            WarningLevel::Warn => Some(diagnostic),
            WarningLevel::Allow => None,
            WarningLevel::Deny => Some(diagnostic.denied()),
        })
        .collect();
    let denied = shown
        .iter()
        .any(|diagnostic| diagnostic.severity() == typy_diagnostics::Severity::Error);
    reporter.diagnostics(&shown, &headers);
    if denied {
        return ExitStatus::ProgramErrors;
    }
    let written = match output {
        Some(path) => std::fs::write(path, &bound.module).map_err(|error| (path, error)),
        None => std::io::stdout()
            .lock()
            .write_all(bound.module.as_bytes())
            .map_err(|error| (Utf8Path::new("standard output"), error)),
    };
    match written {
        Ok(()) => ExitStatus::Success,
        Err((path, error)) => reporter.unwritable(path, &error),
    }
}

/// Returns the error that stopped the header from being bound: E0701 for a C compiler that
/// is not installed, E0704 for a preprocessor that failed, with what it wrote.
fn failure(error: &BindError) -> Diagnostic {
    match error {
        BindError::Header { .. } => {
            Diagnostic::without_location(DiagnosticCode::error(105), error.to_string())
                .with_help("check the header's path")
        }
        BindError::CompilerNotFound { compiler } => {
            Diagnostic::without_location(DiagnosticCode::error(701), error.to_string())
                .with_rule(RuleId::A_01)
                .with_help(format!(
                    "install `{compiler}`, which `typy bind` runs to preprocess the header and \
                     `typy build` to link"
                ))
        }
        BindError::Preprocessor {
            command, stderr, ..
        } => {
            let wrote = if stderr.is_empty() {
                String::new()
            } else {
                format!("; it wrote:\n{stderr}")
            };
            Diagnostic::without_location(DiagnosticCode::error(704), error.to_string())
                .with_rule(RuleId::FFI_07)
                .with_help(format!(
                    "the command was `{command}`{wrote}\ncheck the header's path, and give the \
                     directories of the headers it includes with `-I DIR`"
                ))
        }
    }
}

/// Returns W0701 for each declaration the module leaves out, at its line of its header.
fn warnings(bound: &Bound, headers: &Headers) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for skipped in &bound.skipped {
        let message = format!("{}, so the module leaves it out", skipped.message);
        let diagnostic = match headers.line_span(skipped.header, skipped.line) {
            Some(span) => Diagnostic::new(DiagnosticCode::warning(701), span, message),
            None => Diagnostic::without_location(DiagnosticCode::warning(701), message),
        };
        found.push(diagnostic.with_rule(RuleId::FFI_07));
    }
    found
}

/// The text of one header, which warnings point into.
#[derive(Default)]
struct Header {
    path: String,
    text: String,
    /// The offset each line starts at.
    starts: Vec<usize>,
}

/// The headers of a request, each the file of its position.
#[derive(Default)]
struct Headers(Vec<Header>);

impl Headers {
    /// Returns the headers at `paths`; one that cannot be read has no text, and its warnings
    /// no place.
    fn read(paths: &[camino::Utf8PathBuf]) -> Self {
        Self(
            paths
                .iter()
                .map(|path| {
                    let text = std::fs::read_to_string(path).unwrap_or_default();
                    let starts = std::iter::once(0)
                        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
                        .collect();
                    Header {
                        path: path.to_string(),
                        text,
                        starts,
                    }
                })
                .collect(),
        )
    }

    fn header(&self, file: FileId) -> Option<&Header> {
        self.0.get(usize::try_from(file.0).ok()?)
    }

    /// Returns the span of line `line`, from 1, of header `header`, without the spaces
    /// around it.
    fn line_span(&self, header: usize, line: u32) -> Option<Span> {
        let file = FileId(u32::try_from(header).ok()?);
        let text = self.line_text(file, line);
        if text.trim().is_empty() {
            return None;
        }
        let start = *self
            .header(file)?
            .starts
            .get(usize::try_from(line).ok()?.checked_sub(1)?)?;
        let leading = text.len() - text.trim_start().len();
        let begin = u32::try_from(start + leading).ok()?;
        let end = u32::try_from(start + text.trim_end().len()).ok()?;
        Span::new(file, TextOffset(begin), TextOffset(end))
    }
}

impl SourceLookup for Headers {
    fn path(&self, file: FileId) -> &str {
        self.header(file).map_or("", |header| header.path.as_str())
    }

    fn position(&self, file: FileId, offset: TextOffset) -> Position {
        let Some(header) = self.header(file) else {
            return Position { line: 1, column: 1 };
        };
        let offset = usize::try_from(offset.0).unwrap_or(0);
        let line = header.starts.partition_point(|start| *start <= offset);
        let start = header
            .starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let column = header
            .text
            .get(start..offset)
            .map_or(0, |part| part.chars().count());
        Position {
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column: u32::try_from(column + 1).unwrap_or(u32::MAX),
        }
    }

    fn line_text(&self, file: FileId, line: u32) -> &str {
        let Some(header) = self.header(file) else {
            return "";
        };
        let Some(index) = usize::try_from(line)
            .ok()
            .and_then(|line| line.checked_sub(1))
        else {
            return "";
        };
        let Some(start) = header.starts.get(index).copied() else {
            return "";
        };
        let end = header
            .starts
            .get(index + 1)
            .copied()
            .unwrap_or(header.text.len());
        header
            .text
            .get(start..end)
            .unwrap_or("")
            .trim_end_matches(['\n', '\r'])
    }
}

#[cfg(test)]
mod tests;

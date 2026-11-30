//! Judges TyPy on one test: builds and runs an accepted program, or checks a rejected one.

use std::process::Command;

use camino::{Utf8Path, Utf8PathBuf};
use typy_build::{BuildMode, BuildRequest, EmitStage, RuntimeArchive};
use typy_codegen::{Target, TargetTriple};
use typy_diagnostics::{Diagnostic, DiagnosticCode, SourceLookup};
use typy_driver::{Emission, Failure, Outcome, Pipeline};

use crate::observation::Observation;
use crate::test_case::TestCase;
use crate::verdict::Verdict;

/// Returns `CODE at LINE:COLUMN: message` for each diagnostic of a failure.
fn describe(failure: &Failure) -> Vec<String> {
    failure
        .diagnostics
        .iter()
        .map(|diagnostic| match place(diagnostic, &failure.sources) {
            Some((line, column)) => format!(
                "{} at {line}:{column}: {}",
                diagnostic.code(),
                diagnostic.message()
            ),
            None => format!("{}: {}", diagnostic.code(), diagnostic.message()),
        })
        .collect()
}

fn place(diagnostic: &Diagnostic, sources: &dyn SourceLookup) -> Option<(u32, u32)> {
    let span = diagnostic.span()?;
    let position = sources.position(span.file(), span.start());
    Some((position.line, position.column))
}

/// Returns the command that runs `executable`, built for `target`: the executable itself on a
/// host of the target's architecture, and otherwise the architecture's user-mode emulator
/// with the target's C library, as Debian's cross packages install it (NFR-16).
fn running(executable: &Utf8Path, target: TargetTriple) -> Command {
    if target.architecture() == Target::host().triple.architecture() {
        return Command::new(executable);
    }
    let mut command = Command::new(format!("qemu-{}", target.architecture()));
    command
        .args(["-L", &format!("/usr/{}", target.gnu_triple())])
        .arg(executable);
    command
}

/// Returns the key of the result of an accepted test: its target, the fingerprint of the stages
/// after LLVM IR, what CPython showed, and the program's LLVM IR before optimisation in debug
/// and in release mode; `None` when the compiler gives no IR, whose build reports why
/// (ADR-0177).
fn result_key(
    pipeline: &Pipeline,
    case: &TestCase,
    (expected, target): (&Observation, TargetTriple),
    fingerprint: &str,
) -> Option<String> {
    let mut parts: Vec<Vec<u8>> = vec![
        target.as_str().as_bytes().to_vec(),
        fingerprint.as_bytes().to_vec(),
        expected.to_string().into_bytes(),
    ];
    for mode in [BuildMode::DEBUG, BuildMode::RELEASE] {
        let request = BuildRequest::new(case.path.clone())
            .ok()?
            .with_mode(mode)
            .with_target(Target { triple: target })
            .with_emit(EmitStage::LlvmIrUnoptimised);
        let Ok(Outcome::Emitted(emitted)) = pipeline.run(&request).map(|success| success.outcome)
        else {
            return None;
        };
        for (_, emission) in emitted {
            parts.push(match emission {
                Emission::Text(text) => text.into_bytes(),
                Emission::Bytes(bytes) => bytes,
            });
        }
    }
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    Some(crate::result_cache::key(&parts))
}

/// Builds the program in debug and in release mode for `target`, runs each build and compares
/// it with what CPython showed; a pass is kept in the result cache `results`, and a program
/// whose key a pass was kept under is not built again (ADR-0177).
pub(crate) fn judge_accepted(
    pipeline: &Pipeline,
    case: &TestCase,
    expected: &Observation,
    target: TargetTriple,
    results: Option<(&Utf8Path, &str)>,
) -> Verdict {
    let cached = results.and_then(|(directory, fingerprint)| {
        result_key(pipeline, case, (expected, target), fingerprint).map(|key| (directory, key))
    });
    if let Some((directory, key)) = &cached
        && crate::result_cache::passed(directory, key)
    {
        return Verdict::Pass;
    }
    let verdict = judge_built(pipeline, case, expected, target);
    if let (Verdict::Pass, Some((directory, key))) = (&verdict, &cached) {
        crate::result_cache::record(directory, key);
    }
    verdict
}

/// Builds the program for `target` in debug and in release mode, runs each build, and compares
/// it with what the oracles showed (STD-02, NFR-16).
fn judge_built(
    pipeline: &Pipeline,
    case: &TestCase,
    expected: &Observation,
    target: TargetTriple,
) -> Verdict {
    let Ok(directory) = tempfile::tempdir() else {
        return Verdict::Invalid("cannot make a temporary directory".to_owned());
    };
    let Ok(directory_path) = Utf8PathBuf::from_path_buf(directory.path().to_owned()) else {
        return Verdict::Invalid("the temporary directory's path is not UTF-8".to_owned());
    };
    for mode in [BuildMode::DEBUG, BuildMode::RELEASE] {
        let request = match BuildRequest::new(case.path.clone()) {
            Ok(request) => request
                .with_mode(mode)
                .with_target(Target { triple: target })
                .with_output(directory_path.join(mode.name())),
            Err(error) => return Verdict::Invalid(error.to_string()),
        };
        let executable = request.output_path();
        if let Err(failure) = pipeline.run(&request) {
            return Verdict::Fail(format!(
                "TyPy rejected the program in {} mode: {}",
                mode.name(),
                describe(&failure).join("; ")
            ));
        }
        // Each build runs in an empty directory of its own, as each oracle run does.
        let Ok(working) = tempfile::tempdir() else {
            return Verdict::Invalid("cannot make a working directory".to_owned());
        };
        let observed =
            match Observation::of(running(&executable, target).current_dir(working.path())) {
                Ok(observed) => observed,
                Err(reason) => return Verdict::Fail(format!("the {} build {reason}", mode.name())),
            };
        if observed != *expected {
            return Verdict::Fail(format!(
                "the {} build shows {observed}; CPython shows {expected}",
                mode.name()
            ));
        }
    }
    Verdict::Pass
}

/// Builds the program's object file in debug mode, links it with the runtime built with
/// AddressSanitizer and with GCC's AddressSanitizer library, and compares the run with the
/// oracles. Every allocation and free is checked, leaks are reported at exit, and every memory
/// access of the runtime is checked; generated code is not instrumented (OI-16).
pub(crate) fn judge_sanitized(
    pipeline: &Pipeline,
    compiler: &Utf8Path,
    case: &TestCase,
    expected: &Observation,
) -> Verdict {
    let Some(archive) = instrumented_archive(compiler) else {
        return Verdict::Invalid(
            "the instrumented runtime archive is missing; run `make runtime`".to_owned(),
        );
    };
    let Ok(directory) = tempfile::tempdir() else {
        return Verdict::Invalid("cannot make a temporary directory".to_owned());
    };
    let Ok(root) = Utf8PathBuf::from_path_buf(directory.path().to_owned()) else {
        return Verdict::Invalid("the temporary directory's path is not UTF-8".to_owned());
    };
    let request = match BuildRequest::new(case.path.clone()) {
        Ok(request) => request.with_emit(EmitStage::Obj),
        Err(error) => return Verdict::Invalid(error.to_string()),
    };
    let emitted = match pipeline.run(&request).map(|success| success.outcome) {
        Ok(Outcome::Emitted(emitted)) => emitted,
        Ok(_) => Vec::new(),
        Err(failure) => {
            return Verdict::Fail(format!(
                "TyPy rejected the program: {}",
                describe(&failure).join("; ")
            ));
        }
    };
    let Some((_, Emission::Bytes(object))) = emitted.into_iter().next() else {
        return Verdict::Fail("no object file was emitted".to_owned());
    };
    let object_path = root.join("program.o");
    let executable = root.join("sanitized");
    if std::fs::write(&object_path, object).is_err() {
        return Verdict::Invalid("cannot write the object file".to_owned());
    }
    let linked = Observation::of(Command::new("cc").args([
        "-fsanitize=address",
        "-o",
        executable.as_str(),
        object_path.as_str(),
        // As the program's own link: the C maths library before the runtime archive.
        "-Wl,--push-state,--no-as-needed",
        "-lm",
        "-Wl,--pop-state",
        archive.as_str(),
        "-lm",
    ]));
    match linked {
        Ok(link) if link.status == Some(0) => {}
        Ok(link) => return Verdict::Invalid(format!("the sanitized link failed: {link}")),
        Err(reason) => return Verdict::Invalid(format!("the sanitized link {reason}")),
    }
    // A sanitizer report ends the program with status 86 and its summary as the last line.
    let Ok(working) = tempfile::tempdir() else {
        return Verdict::Invalid("cannot make a working directory".to_owned());
    };
    let observed = Observation::of(
        Command::new(&executable)
            .env("ASAN_OPTIONS", "detect_leaks=1:exitcode=86")
            .current_dir(working.path()),
    );
    match observed {
        Ok(observed) if observed == *expected => Verdict::Pass,
        Ok(observed) => Verdict::Fail(format!(
            "the sanitized build shows {observed}; CPython shows {expected}"
        )),
        Err(reason) => Verdict::Fail(format!("the sanitized build {reason}")),
    }
}

/// Returns the runtime archive built with AddressSanitizer, which `make runtime` stages in
/// `<prefix>/lib/typy-asan/<triple>/` beside the plain one, once its version is checked.
fn instrumented_archive(compiler: &Utf8Path) -> Option<Utf8PathBuf> {
    let prefix = compiler.parent()?.parent()?;
    let path = prefix
        .join("lib/typy-asan")
        .join(typy_codegen::Target::host().triple.as_str())
        .join("libtypy_runtime.a");
    RuntimeArchive::open(&path)
        .ok()
        .map(|archive| archive.path().to_owned())
}

/// Checks the program for `target` and passes when TyPy reports exactly `code` at
/// `line:column`.
pub(crate) fn judge_rejected(
    pipeline: &Pipeline,
    case: &TestCase,
    target: Target,
    code: DiagnosticCode,
    line: u32,
    column: u32,
) -> Verdict {
    let Err(failure) = pipeline.check(&typy_source::MainSource::File(case.path.clone()), target)
    else {
        return Verdict::Fail("TyPy accepted the program".to_owned());
    };
    let mut diagnostics = failure.diagnostics.iter();
    let only = diagnostics
        .next()
        .filter(|_| diagnostics.next().is_none())
        .filter(|diagnostic| {
            diagnostic.code() == code && place(diagnostic, &failure.sources) == Some((line, column))
        });
    match only {
        Some(_) => Verdict::Pass,
        None => Verdict::Fail(format!(
            "expected only {code} at {line}:{column}, got {}",
            describe(&failure).join("; ")
        )),
    }
}

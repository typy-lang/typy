//! Tests of `command::generation`.

use typy_build::{BuildMode, Sanitizer};
use typy_codegen::{DebugInfo, Optimization, Target, TargetTriple};

use super::{joined, resolve};
use crate::arguments::Choice;

#[test]
fn the_baseline_needs_no_processor_and_keeps_the_other_choices_given() {
    let choice = Choice {
        mode: BuildMode::of(Optimization::Aggressive),
        processor: None,
        features: "+avx2".to_owned(),
        inline_runtime: true,
        debug_info: DebugInfo::Full,
        sanitizer: None,
    };
    let resolved = resolve(choice, Target::host().triple, false).unwrap();
    assert_eq!(resolved.mode, BuildMode::of(Optimization::Aggressive));
    assert_eq!(
        (
            resolved.processor,
            resolved.features,
            resolved.inline_runtime
        ),
        (None, "+avx2".to_owned(), true)
    );
    assert_eq!(resolved.debug_info, DebugInfo::Full);
}

#[test]
fn cli_21_native_is_this_machine_and_only_for_its_target() {
    let host = Target::host().triple;
    let choice = |features: &str| Choice {
        processor: Some("native".to_owned()),
        features: features.to_owned(),
        ..Choice::default()
    };
    let resolved = resolve(choice("-avx"), host, false).unwrap();
    assert_eq!(resolved.processor, Some(typy_codegen::host_processor()));
    assert!(resolved.features.ends_with("-avx"), "{}", resolved.features);
    let other = TargetTriple::ALL
        .into_iter()
        .find(|triple| *triple != host)
        .unwrap();
    let error = resolve(choice(""), other, false).unwrap_err();
    assert!(
        error.starts_with("`native` is the processor of this machine"),
        "{error}"
    );
}

#[test]
fn the_baseline_named_needs_no_list() {
    let triple = Target::host().triple;
    let choice = Choice {
        processor: Some(triple.cpu().to_owned()),
        ..Choice::default()
    };
    assert_eq!(
        resolve(choice, triple, false).unwrap().processor.as_deref(),
        Some(triple.cpu())
    );
}

#[test]
fn feature_lists_join_with_the_later_last() {
    assert_eq!(joined("", ""), "");
    assert_eq!(joined("+a", ""), "+a");
    assert_eq!(joined("", "-b"), "-b");
    assert_eq!(joined("+a,+c", "-b"), "+a,+c,-b");
}

#[test]
fn cli_35_a_sanitizer_is_for_an_executable_of_this_linux_machine_with_its_archive() {
    let host = Target::host().triple;
    let sanitized = |inline_runtime: bool| Choice {
        sanitizer: Some(Sanitizer::Address),
        inline_runtime,
        ..Choice::default()
    };
    let linux = matches!(
        host,
        TargetTriple::X86_64LinuxGnu | TargetTriple::Aarch64LinuxGnu
    );
    let error = |result: Result<super::Generation, String>| result.unwrap_err();
    if !linux {
        let refused = error(resolve(sanitized(false), host, false));
        assert!(refused.contains("builds on Linux"), "{refused}");
        return;
    }
    let resolved = resolve(sanitized(false), host, false).unwrap();
    assert_eq!(resolved.sanitizer, Some(Sanitizer::Address));
    for (refused, expected) in [
        (
            error(resolve(
                sanitized(false),
                TargetTriple::X86_64LinuxMusl,
                false,
            )),
            "builds for this machine's target",
        ),
        (
            error(resolve(sanitized(false), host, true)),
            "builds an executable",
        ),
        (
            error(resolve(sanitized(true), host, false)),
            "-C inline-runtime=yes",
        ),
    ] {
        assert!(refused.contains(expected), "{refused}");
    }
}

//! Runs the C preprocessor over the headers, as the C compiler a build links with runs it,
//! and keeps the macros they define.

use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

use crate::BindError;

/// Returns the output of `compiler -E -dD` for a unit that includes each of `headers`, by its
/// absolute path, with the include directories and the macros the command line gives.
pub(crate) fn preprocess(
    compiler: &str,
    headers: &[String],
    (include, defines): (&[camino::Utf8PathBuf], &[String]),
) -> Result<String, BindError> {
    let mut arguments = vec!["-E".to_owned(), "-dD".to_owned()];
    arguments.extend(include.iter().map(|directory| format!("-I{directory}")));
    arguments.extend(defines.iter().map(|define| format!("-D{define}")));
    arguments.extend(["-x".to_owned(), "c".to_owned(), "-".to_owned()]);
    let command = format!("{compiler} {}", arguments.join(" "));
    let failed = |reason: String, stderr: String| BindError::Preprocessor {
        compiler: compiler.to_owned(),
        command: command.clone(),
        reason,
        stderr,
    };
    let mut unit = String::new();
    for header in headers {
        let quoted = header.replace('\\', "\\\\").replace('"', "\\\"");
        let _ = writeln!(unit, "#include \"{quoted}\"");
    }
    let child = Command::new(compiler)
        .args(&arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(BindError::CompilerNotFound {
                compiler: compiler.to_owned(),
            });
        }
        Err(error) => return Err(failed(format!("cannot run: {error}"), String::new())),
    };
    // A unit the preprocessor does not read whole makes it fail, which the status reports.
    let _ = child
        .stdin
        .take()
        .map(|mut input| input.write_all(unit.as_bytes()));
    let output = child
        .wait_with_output()
        .map_err(|error| failed(format!("cannot run: {error}"), String::new()))?;
    let stderr = String::from_utf8_lossy(&output.stderr)
        .trim_end()
        .to_owned();
    if !output.status.success() {
        return Err(failed(format!("failed with {}", output.status), stderr));
    }
    String::from_utf8(output.stdout)
        .map_err(|_| failed("wrote text that is not UTF-8".to_owned(), stderr))
}

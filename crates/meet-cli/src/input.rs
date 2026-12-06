//! Reading JSON arguments: inline, from a file, or from stdin.

use std::io::{IsTerminal, Read};

use crate::error::CliError;

/// Largest input read from a file or stdin (16 MiB).
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The text of a JSON argument:
/// - `-`: stdin (never waits on a terminal: that is an error);
/// - `@path`: the file at `path`;
/// - text starting with `{` or `[`: the JSON itself;
/// - anything else: a file path.
///
/// # Errors
/// Exit 3 when the file or stdin cannot be read.
pub fn read_text(source: &str, flag: &str) -> Result<String, CliError> {
    let s = source.trim_start();
    if s == "-" {
        let stdin = std::io::stdin();
        if stdin.is_terminal() {
            return Err(
                CliError::input(format!("{flag} - reads stdin, but stdin is a terminal"))
                    .hint(format!("pipe the JSON in: cat file.json | meet … {flag} -")),
            );
        }
        let mut text = String::new();
        stdin
            .lock()
            .take(MAX_BYTES)
            .read_to_string(&mut text)
            .map_err(|e| CliError::input(format!("{flag}: cannot read stdin: {e}")))?;
        return Ok(text);
    }
    if s.starts_with('{') || s.starts_with('[') {
        return Ok(source.to_owned());
    }
    let path = s.strip_prefix('@').unwrap_or(s);
    let file = std::fs::File::open(path).map_err(|e| {
        CliError::input(format!("{flag}: cannot read file \"{path}\": {e}"))
            .hint(format!("give inline JSON, @FILE or - (stdin) to {flag}"))
    })?;
    let mut text = String::new();
    file.take(MAX_BYTES)
        .read_to_string(&mut text)
        .map_err(|e| CliError::input(format!("{flag}: cannot read \"{path}\": {e}")))?;
    Ok(text)
}

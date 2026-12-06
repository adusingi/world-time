//! Printing: JSON for programs, text for people, colour only on a terminal.

use std::io::{IsTerminal, Write};

use serde::Serialize;

use crate::error::CliError;

/// How to print.
#[derive(Debug, Clone, Copy)]
pub struct Output {
    /// `--json`: results as JSON on stdout, errors as JSON on stderr.
    pub json: bool,
    /// ANSI colour on stdout: a terminal, no `--json`, no `NO_COLOR`.
    pub color: bool,
}

impl Output {
    /// The output mode for this process.
    pub fn detect(json: bool) -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        Self {
            json,
            color: !json && !no_color && std::io::stdout().is_terminal(),
        }
    }

    /// Print `value` as pretty JSON.
    ///
    /// # Errors
    /// Never in practice (our types serialize).
    pub fn json<T: Serialize + ?Sized>(value: &T) -> Result<(), CliError> {
        let text =
            serde_json::to_string_pretty(value).map_err(|e| CliError::internal(e.to_string()))?;
        line(&text);
        Ok(())
    }

    /// Print tool output, pretty, keys in the order the tool wrote them.
    ///
    /// # Errors
    /// Never in practice (the tool wrote valid JSON).
    pub fn raw(raw: &serde_json::value::RawValue) -> Result<(), CliError> {
        let mut text = Vec::new();
        let mut de = serde_json::Deserializer::from_str(raw.get());
        let mut ser = serde_json::Serializer::pretty(&mut text);
        serde_transcode::transcode(&mut de, &mut ser)
            .map_err(|e| CliError::internal(e.to_string()))?;
        line(&String::from_utf8_lossy(&text));
        Ok(())
    }

    /// Bold, when colour is on.
    pub fn bold(self, text: &str) -> String {
        self.paint("1", text)
    }

    /// Dim, when colour is on.
    pub fn dim(self, text: &str) -> String {
        self.paint("2", text)
    }

    /// Green, when colour is on.
    pub fn green(self, text: &str) -> String {
        self.paint("32", text)
    }

    /// Yellow, when colour is on.
    pub fn yellow(self, text: &str) -> String {
        self.paint("33", text)
    }

    fn paint(self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }

    /// Report `err` on stderr: JSON with `--json`, else text with the hint
    /// and candidates.
    pub fn error(self, err: &CliError) {
        let text = if self.json {
            #[derive(Serialize)]
            struct Body<'a> {
                error: &'a CliError,
            }
            serde_json::to_string_pretty(&Body { error: err }).unwrap_or_default()
        } else {
            let mut text = format!("error: {}", err.message);
            for c in &err.candidates {
                text.push_str(&format!("\n  - {c}"));
            }
            if let Some(hint) = &err.hint {
                text.push_str(&format!("\n  hint: {hint}"));
            }
            text
        };
        let _ = writeln!(std::io::stderr(), "{text}");
    }
}

/// Write one line to stdout; a closed pipe (`meet … | head`) is not an error.
pub fn line(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
}

/// Pad `text` to `width` characters (not bytes).
#[must_use]
pub fn pad(text: &str, width: usize) -> String {
    let n = text.chars().count();
    format!("{text}{}", " ".repeat(width.saturating_sub(n)))
}

/// A note for people on stderr, uncoloured (never with `--json`).
pub fn note(out: Output, text: &str) {
    if !out.json {
        let _ = writeln!(std::io::stderr(), "{text}");
    }
}

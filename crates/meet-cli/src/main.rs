//! `meet`: plan meetings across time zones from the terminal, offline.
//!
//! A view of the shared tool registry (`meet-tools`, map decision D7): the
//! friendly commands build tool inputs and run the same tools as the
//! meeting.mobayilo.com API, on this machine. See README.md.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod cli;
mod commands;
mod error;
mod help;
mod host;
mod input;
mod output;
mod places;

use std::process::ExitCode;

use clap::Parser;
use clap::error::ErrorKind;

use crate::cli::Cli;
use crate::error::{CliError, EXIT_OK, EXIT_USAGE};
use crate::output::Output;

fn main() -> ExitCode {
    let json = std::env::args().any(|a| a == "--json");
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => return ExitCode::from(clap_error(&e, json)),
    };
    let out = Output::detect(cli.global.json);
    match commands::run(cli) {
        Ok(()) => ExitCode::from(EXIT_OK),
        Err(err) => {
            out.error(&err);
            ExitCode::from(err.exit)
        }
    }
}

/// Help and version go to stdout with exit 0; usage errors to stderr with
/// exit 2 (as JSON with `--json`).
fn clap_error(e: &clap::Error, json: bool) -> u8 {
    if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
        let _ = e.print();
        return EXIT_OK;
    }
    if matches!(
        e.kind(),
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    ) {
        let _ = e.print();
        return EXIT_USAGE;
    }
    if json {
        let text = e.kind().as_str().unwrap_or("usage error").to_owned();
        let detail = e.to_string();
        let first = detail
            .lines()
            .next()
            .unwrap_or(&text)
            .trim_start_matches("error: ");
        let err = CliError::new(EXIT_USAGE, "usage_error", first)
            .hint("see meet --help, or meet <command> --help for examples");
        Output::detect(true).error(&err);
    } else {
        let _ = e.print();
    }
    EXIT_USAGE
}

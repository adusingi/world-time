//! `meet call` (any registry tool, JSON in and out) and `meet tools`.

use serde_json::{Value, json};

use super::{Ctx, tool};
use crate::cli::CallArgs;
use crate::error::{CliError, EXIT_INPUT};
use crate::input::read_text;
use crate::output::{Output, line};

pub fn run(ctx: &Ctx, args: &CallArgs) -> Result<(), CliError> {
    let def = tool(&args.tool)?;
    let text = read_text(&args.input, "--input")?;
    let input: Value = serde_json::from_str(&text).map_err(|e| {
        CliError::new(
            EXIT_INPUT,
            "invalid_json",
            format!("--input is not valid JSON: {e}"),
        )
        .hint(format!(
            "example: meet call {} --input '{}'",
            def.name,
            compact(def.example)
        ))
    })?;
    let data = ctx.run_tool(def, input)?;
    Output::raw(&data)
}

/// `meet tools`: names and descriptions, or everything as JSON.
pub fn list(ctx: &Ctx) -> Result<(), CliError> {
    if ctx.out.json {
        let tools: Vec<Value> = meet_tools::TOOLS
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "title": t.title,
                    "description": t.description,
                    "runs": if t.effects.read_only { "local" } else { "api" },
                    "example_input": t.example_input(),
                    "input_schema": t.input_schema(),
                    "output_schema": t.output_schema(),
                })
            })
            .collect();
        return Output::json(&tools);
    }
    for t in &meet_tools::TOOLS {
        line(&ctx.out.bold(t.name));
        line(&format!("  {}", t.description));
        line(&format!(
            "  meet call {} --input '{}'",
            t.name,
            compact(t.example)
        ));
        line("");
    }
    line("Input and output schemas: meet tools --json");
    Ok(())
}

/// The example input on one line.
fn compact(example: &str) -> String {
    serde_json::from_str::<Value>(example).map_or_else(|_| example.to_owned(), |v| v.to_string())
}

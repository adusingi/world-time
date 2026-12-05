//! The tool registry (map decision D7): every agent-facing tool is defined
//! once, here, and every interface is a view of it.
//!
//! - A tool is a type implementing [`Tool`]: name, agent-facing description,
//!   typed input and output (serde + `schemars`), REST binding and handler.
//! - [`TOOLS`] erases them into [`ToolDef`] values: one list that the REST
//!   router (`api.rs`) dispatches through and that the OpenAPI document
//!   (`openapi.rs`) is generated from. The UTCP manual, MCP `tools/list` /
//!   `tools/call` and the A2A card (ticket 04) are further views of [`TOOLS`]:
//!   they need only [`ToolDef::input_schema`], [`ToolDef::output_schema`] and
//!   [`ToolDef::call`].

mod def;

pub use def::{QueryParam, Rest, RestInput, Tool, ToolDef, ToolFuture};

use crate::tools::{ConvertTime, CreateShareLink, FindMeetingTimes, GetCurrentTime, SearchCities};

/// Every tool, in the order interfaces list them.
pub static TOOLS: [ToolDef; 5] = [
    ToolDef::of::<FindMeetingTimes>(),
    ToolDef::of::<ConvertTime>(),
    ToolDef::of::<SearchCities>(),
    ToolDef::of::<GetCurrentTime>(),
    ToolDef::of::<CreateShareLink>(),
];

/// The tool called `name`.
#[must_use]
pub fn tool(name: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn names_and_routes_are_unique_and_well_formed() {
        let names: HashSet<_> = TOOLS.iter().map(|t| t.name).collect();
        let paths: HashSet<_> = TOOLS.iter().map(|t| t.rest.path).collect();
        assert_eq!((names.len(), paths.len()), (TOOLS.len(), TOOLS.len()));
        for t in &TOOLS {
            assert!(
                t.name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
                "{}",
                t.name
            );
            assert!(t.rest.path.starts_with("/api/v1/"), "{}", t.rest.path);
            assert!(
                t.description.len() > 80,
                "{} needs a real description",
                t.name
            );
            assert!(tool(t.name).is_some());
        }
        assert!(tool("nope").is_none());
    }

    #[test]
    fn schemas_are_self_contained_objects() {
        for t in &TOOLS {
            let input = serde_json::to_value(t.input_schema()).unwrap_or_default();
            assert_eq!(input["type"], "object", "{}", t.name);
            assert_eq!(
                input["$schema"],
                "https://json-schema.org/draft/2020-12/schema"
            );
            let output = serde_json::to_value(t.output_schema()).unwrap_or_default();
            assert_eq!(output["type"], "object", "{}", t.name);
            // Every $ref points inside the same schema.
            let text = serde_json::to_string(&input).unwrap_or_default()
                + &serde_json::to_string(&output).unwrap_or_default();
            assert!(!text.contains("\"$ref\":\"#/components"), "{}", t.name);
        }
    }
}

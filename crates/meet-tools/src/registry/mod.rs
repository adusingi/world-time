//! The tool registry (map decision D7): every agent-facing tool is defined
//! once, here, and every interface is a view of it.
//!
//! - A tool is a type implementing [`Tool`]: name, agent-facing description,
//!   typed input and output (serde + `schemars`), REST binding and handler.
//! - [`TOOLS`] erases them into [`ToolDef`] values: one list that the
//!   Worker's REST router (`api.rs`) dispatches through and that its OpenAPI
//!   document (`openapi.rs`) is generated from. The Worker's UTCP manual, MCP
//!   `tools/list` / `tools/call` and A2A card, and the CLI's `meet call`,
//!   `meet tools` and `meet utcp-manual` are further views of [`TOOLS`]: they
//!   need only [`ToolDef::input_schema`], [`ToolDef::output_schema`] and
//!   [`ToolDef::call`].

mod def;

pub use def::{Effects, QueryParam, Rest, RestInput, Tool, ToolDef, ToolFuture, schema_settings};

use serde_json::Value;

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

/// Put a self-contained JSON Schema (`$schema` and `$defs` at its root)
/// inside a larger schema built by `wrap`, keeping its `$ref`s valid: the
/// `$defs` move to the root of the result, where `#/$defs/…` points.
#[must_use]
pub fn nest_schema(schema: &schemars::Schema, wrap: impl FnOnce(Value) -> Value) -> Value {
    let mut inner = schema.as_value().clone();
    let defs = inner.as_object_mut().and_then(|o| {
        o.remove("$schema");
        o.remove("$defs")
    });
    let mut outer = wrap(inner);
    if let (Some(defs), Some(obj)) = (defs, outer.as_object_mut()) {
        obj.insert("$defs".into(), defs);
    }
    outer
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
    fn examples_are_valid_inputs() {
        let host = crate::memory::MemoryHost::default();
        for t in &TOOLS {
            let input = t.example_input();
            assert!(input.is_object(), "{} example is not JSON", t.name);
            // Valid input: the call succeeds or fails for a non-input reason
            // (search_cities has no upstream in tests).
            if let Err(e) = pollster::block_on(t.call(&host, input.clone())) {
                assert!(e.status >= 500, "{}: {e:?}", t.name);
            }
            // A GET binding maps its query parameter examples to the same input.
            if let RestInput::Query { params, build } = t.rest.input {
                let query: String = url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(params.iter().map(|p| (p.name, p.example)))
                    .finish();
                let query = crate::Query::parse(&query);
                assert_eq!(build(&query).ok(), Some(input), "{}", t.name);
            }
            assert!(!t.tags.is_empty(), "{}", t.name);
        }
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
            // Optional fields are absent, never null: one `type` each.
            assert!(!text.contains("\"null\""), "{}", t.name);
            assert!(!text.contains("int32\"") && !text.contains("\"double\""));
        }
    }
}

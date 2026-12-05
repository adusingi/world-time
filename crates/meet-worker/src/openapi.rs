//! The OpenAPI 3.1 document of `/api/v1`, generated from the tool registry.

use schemars::SchemaGenerator;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value, json};

use crate::error::ErrorBody;
use crate::registry::{RestInput, TOOLS, ToolDef, schema_settings};

const DESCRIPTION: &str = "Time-zone tools for people and agents: find the best meeting \
    times across time zones, convert times, look up a city's time zone, get the current time, \
    and create share links to the meeting.mobayilo.com planner. Every response is an envelope: \
    {\"success\": true, \"data\": …} or {\"success\": false, \"error\": {\"code\", \"message\"}}. \
    Calls are rate limited per client (HTTP 429, code rate_limited).";

/// The OpenAPI 3.1 document, with `origin` as the server URL.
#[must_use]
pub fn openapi(origin: &str) -> Value {
    let settings = schema_settings(SchemaSettings::draft2020_12()).with(|s| {
        s.definitions_path = "/components/schemas".into();
        s.meta_schema = None;
    });
    let mut generator = SchemaGenerator::new(settings);
    let mut paths = Map::new();
    for tool in &TOOLS {
        let method = tool.rest.method.as_str().to_ascii_lowercase();
        let op = operation(tool, &mut generator);
        paths.insert(tool.rest.path.to_owned(), json!({ method: op }));
    }
    let error_body = generator.subschema_for::<ErrorBody>();
    let mut schemas = generator.take_definitions(true);
    schemas.insert(
        "ErrorEnvelope".into(),
        json!({
            "type": "object",
            "required": ["success", "error"],
            "properties": { "success": { "const": false }, "error": error_body },
        }),
    );
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "meeting.mobayilo.com API",
            "version": "1.0.0",
            "description": DESCRIPTION,
        },
        "servers": [{ "url": origin }],
        "paths": paths,
        "components": {
            "schemas": schemas,
            "responses": { "Error": error_response() },
        },
    })
}

fn operation(tool: &ToolDef, generator: &mut SchemaGenerator) -> Value {
    let output = tool.output_schema_in(generator);
    let mut op = json!({
        "operationId": tool.name,
        "summary": tool.title,
        "description": tool.description,
        "responses": {
            "200": {
                "description": "Success.",
                "content": { "application/json": { "schema": {
                    "type": "object",
                    "required": ["success", "data"],
                    "properties": { "success": { "const": true }, "data": output },
                } } },
            },
            "400": { "$ref": "#/components/responses/Error" },
            "429": { "$ref": "#/components/responses/Error" },
            "500": { "$ref": "#/components/responses/Error" },
            "502": { "$ref": "#/components/responses/Error" },
        },
    });
    match tool.rest.input {
        RestInput::JsonBody => {
            let input = tool.input_schema_in(generator);
            op["requestBody"] = json!({
                "required": true,
                "content": { "application/json": { "schema": input } },
            });
        }
        RestInput::Query { params, .. } => {
            let params: Vec<Value> = params
                .iter()
                .map(|p| {
                    json!({
                        "name": p.name,
                        "in": "query",
                        "required": p.required,
                        "description": p.description,
                        "schema": { "type": "string" },
                        "example": p.example,
                    })
                })
                .collect();
            op["parameters"] = Value::Array(params);
        }
    }
    op
}

fn error_response() -> Value {
    json!({
        "description": "Failure. error.code is stable: invalid_json, invalid_request, \
            unknown_time_zone, out_of_range, request_too_large, not_found, method_not_allowed, \
            payload_too_large, rate_limited, upstream_error or internal_error.",
        "content": { "application/json": { "schema": { "$ref": "#/components/schemas/ErrorEnvelope" } } },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_every_tool_with_resolvable_refs() {
        let doc = openapi("https://meeting.example");
        assert_eq!(doc["openapi"], "3.1.0");
        assert_eq!(doc["servers"][0]["url"], "https://meeting.example");
        for tool in &TOOLS {
            let method = tool.rest.method.as_str().to_ascii_lowercase();
            let op = &doc["paths"][tool.rest.path][&method];
            assert_eq!(op["operationId"], tool.name);
        }
        let body = &doc["paths"]["/api/v1/meeting-times"]["post"]["requestBody"];
        assert_eq!(
            body["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/FindMeetingTimesRequest"
        );
        let params = &doc["paths"]["/api/v1/convert"]["get"]["parameters"];
        assert_eq!(params.as_array().map(Vec::len), Some(3));
        // Every $ref resolves inside the document.
        let text = doc.to_string();
        for part in text.split("\"$ref\":\"#/").skip(1) {
            let pointer = part.split('"').next().unwrap_or_default();
            assert!(
                doc.pointer(&format!("/{pointer}")).is_some(),
                "dangling $ref #/{pointer}"
            );
        }
        assert!(
            !text.contains("$defs"),
            "OpenAPI refs must go to components"
        );
    }
}

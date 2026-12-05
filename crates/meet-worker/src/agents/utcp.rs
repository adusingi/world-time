//! The UTCP manual (`GET /utcp`), spec v1.x as the python-utcp and
//! typescript-utcp clients parse it (utcp 1.2 / utcp-http 1.1).
//!
//! Each tool's `tool_call_template` is `http` and points at its REST route
//! on the request's own origin, so a UTCP agent calls the REST API directly:
//!
//! - `GET` tools: the clients send every argument as a query parameter, so
//!   `inputs` lists the query parameters of the REST binding.
//! - `POST` tools: the clients send the argument named by `body_field`
//!   (`"body"`) as the JSON body, so `inputs` has one property, `body`,
//!   whose schema is the tool's input schema.
//!
//! Every template sends the static header `x-meeting-client: utcp` (the
//! clients' `headers` field), so usage metrics can tell UTCP calls from
//! plain REST calls; both reach the same `/api/v1` routes.
//!
//! `outputs` is the REST success envelope `{ "success": true, "data": … }`.
//! The TypeScript client rejects unknown keys and `null` values, so the
//! manual has only the fields both clients know and leaves out empty ones.

use serde_json::{Value, json};

use super::{nest_schema, query_schema};
use crate::http::Method;
use crate::metrics::{UTCP_HEADER, UTCP_HEADER_VALUE};
use crate::registry::{RestInput, TOOLS, ToolDef};

/// The UTCP specification version the manual follows.
pub const UTCP_VERSION: &str = "1.0.0";
/// The call-template argument that carries a `POST` body.
const BODY_FIELD: &str = "body";

/// The UTCP manual, with tool URLs on `origin`.
#[must_use]
pub fn utcp_manual(origin: &str) -> Value {
    let tools: Vec<Value> = TOOLS.iter().map(|t| tool(t, origin)).collect();
    json!({
        "utcp_version": UTCP_VERSION,
        "manual_version": super::SERVICE_VERSION,
        "tools": tools,
    })
}

fn tool(t: &ToolDef, origin: &str) -> Value {
    let mut template = json!({
        "call_template_type": "http",
        "name": "meeting_mobayilo",
        "url": format!("{origin}{}", t.rest.path),
        "http_method": t.rest.method.as_str(),
        "headers": { UTCP_HEADER: UTCP_HEADER_VALUE },
    });
    let inputs = match t.rest.input {
        RestInput::Query { params, .. } => query_schema(params),
        RestInput::JsonBody => {
            template["content_type"] = json!("application/json");
            template["body_field"] = json!(BODY_FIELD);
            nest_schema(&t.input_schema(), |input| {
                json!({
                    "type": "object",
                    "properties": { BODY_FIELD: input },
                    "required": [BODY_FIELD],
                    "additionalProperties": false,
                })
            })
        }
    };
    debug_assert!(matches!(t.rest.method, Method::Get | Method::Post));
    let outputs = nest_schema(&t.output_schema(), |data| {
        json!({
            "type": "object",
            "properties": { "success": { "const": true }, "data": data },
            "required": ["success", "data"],
        })
    });
    json!({
        "name": t.name,
        "description": t.description,
        "inputs": inputs,
        "outputs": outputs,
        "tags": t.tags,
        "tool_call_template": template,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_shape() {
        let m = utcp_manual("https://meeting.example");
        assert_eq!(m["utcp_version"], UTCP_VERSION);
        assert_eq!(m.as_object().map(|o| o.len()), Some(3), "strict top level");
        let tools = m["tools"].as_array().unwrap();
        assert_eq!(tools.len(), TOOLS.len());
        let find = &tools[0];
        assert_eq!(find["name"], "find_meeting_times");
        let tpl = &find["tool_call_template"];
        assert_eq!(tpl["url"], "https://meeting.example/api/v1/meeting-times");
        assert_eq!(
            (tpl["http_method"].as_str(), tpl["body_field"].as_str()),
            (Some("POST"), Some("body"))
        );
        assert_eq!(find["inputs"]["required"], json!(["body"]));
        assert!(find["inputs"]["$defs"]["Participant"].is_object());
        let cities = tools.iter().find(|t| t["name"] == "search_cities").unwrap();
        assert_eq!(cities["tool_call_template"]["http_method"], "GET");
        assert!(cities["tool_call_template"].get("body_field").is_none());
        assert_eq!(
            cities["tool_call_template"]["headers"]["x-meeting-client"],
            "utcp"
        );
        assert_eq!(cities["inputs"]["required"], json!(["q"]));
        assert_eq!(cities["outputs"]["properties"]["success"]["const"], true);
        // No nulls anywhere (the TypeScript client rejects them) and no `$`
        // in call templates (both clients substitute `$VAR`).
        assert!(!m.to_string().contains(":null"));
        for t in tools {
            assert!(!t["tool_call_template"].to_string().contains('$'));
        }
    }
}

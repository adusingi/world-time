//! No drift: UTCP, MCP `tools/list`, OpenAPI and the A2A card list exactly
//! the same tools, with the same input schemas once `$ref`s are resolved.

use serde_json::{Value, json};

use super::{agent_card, utcp_manual};
use crate::host::memory::MemoryHost;
use crate::http::{Method, Request};
use crate::openapi::openapi;
use crate::registry::{RestInput, TOOLS};

const ORIGIN: &str = "https://meeting.example";

/// `schema` with every `$ref` (into `root`) replaced by its target, and
/// without `$schema`, `$defs` and the root `title` (a root schema names its
/// type there), so schemas from different documents compare.
fn resolve(schema: &Value, root: &Value) -> Value {
    let mut v = resolve_refs(schema, root);
    if let Some(map) = v.as_object_mut() {
        map.remove("title");
    }
    v
}

fn resolve_refs(schema: &Value, root: &Value) -> Value {
    match schema {
        Value::Object(map) => {
            if let Some(Value::String(r)) = map.get("$ref") {
                let target = root
                    .pointer(r.trim_start_matches('#'))
                    .unwrap_or(&Value::Null);
                assert!(!target.is_null(), "dangling {r}");
                return resolve_refs(target, root);
            }
            map.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "$schema" | "$defs"))
                .map(|(k, v)| (k.clone(), resolve_refs(v, root)))
                .collect()
        }
        Value::Array(items) => items.iter().map(|v| resolve_refs(v, root)).collect(),
        other => other.clone(),
    }
}

fn mcp_tools() -> Vec<Value> {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
    let req = Request {
        body: body.into_bytes(),
        ..Request::new(Method::Post, format!("{ORIGIN}/mcp").parse().unwrap())
    };
    let res = pollster::block_on(crate::mcp::handle(&MemoryHost::default(), &req));
    let v: Value = serde_json::from_slice(&res.body).unwrap();
    v["result"]["tools"].as_array().unwrap().clone()
}

#[test]
fn every_view_lists_the_same_tools() {
    let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
    let mcp = mcp_tools();
    let utcp = utcp_manual(ORIGIN);
    let card = agent_card(ORIGIN);
    let doc = openapi(ORIGIN);
    let list = |items: &Value, key: &str| -> Vec<String> {
        let items = items.as_array().unwrap();
        items
            .iter()
            .map(|t| t[key].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(list(&Value::Array(mcp.clone()), "name"), names);
    assert_eq!(list(&utcp["tools"], "name"), names);
    assert_eq!(list(&card["skills"], "id"), names);
    let mut operations = Vec::new();
    for (_, item) in doc["paths"].as_object().unwrap() {
        for (_, op) in item.as_object().unwrap() {
            operations.push(op["operationId"].as_str().unwrap().to_owned());
        }
    }
    operations.sort();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(operations, sorted);
}

#[test]
fn every_view_has_the_same_input_schema() {
    let mcp = mcp_tools();
    let utcp = utcp_manual(ORIGIN);
    let doc = openapi(ORIGIN);
    for (i, t) in TOOLS.iter().enumerate() {
        let method = t.rest.method.as_str().to_ascii_lowercase();
        let op = &doc["paths"][t.rest.path][&method];
        let mcp_input = resolve(&mcp[i]["inputSchema"], &mcp[i]["inputSchema"]);
        assert_eq!(
            mcp_input,
            resolve(t.input_schema().as_value(), t.input_schema().as_value())
        );
        let inputs = &utcp["tools"][i]["inputs"];
        match t.rest.input {
            RestInput::JsonBody => {
                let body = &op["requestBody"]["content"]["application/json"]["schema"];
                assert_eq!(resolve(body, &doc), mcp_input, "{} OpenAPI", t.name);
                let utcp_body = resolve(&inputs["properties"]["body"], inputs);
                assert_eq!(utcp_body, mcp_input, "{} UTCP", t.name);
            }
            RestInput::Query { .. } => {
                // UTCP calls the GET route, so its inputs are the query
                // parameters: the same names, required flags and texts as OpenAPI.
                let params = op["parameters"].as_array().unwrap();
                let props = inputs["properties"].as_object().unwrap();
                assert_eq!(params.len(), props.len(), "{}", t.name);
                for p in params {
                    let name = p["name"].as_str().unwrap();
                    assert_eq!(props[name]["description"], p["description"], "{name}");
                    let required = inputs["required"].as_array().unwrap().contains(&p["name"]);
                    assert_eq!(json!(required), p["required"], "{name}");
                }
            }
        }
    }
}

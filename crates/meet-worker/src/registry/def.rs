//! The [`Tool`] trait and its type-erased form, [`ToolDef`].

use std::future::Future;
use std::pin::Pin;

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::error::ApiError;
use crate::host::Host;
use crate::http::{Method, Request};

/// A tool call in progress: a boxed, single-threaded future (Workers run on
/// one thread) of the output JSON, serialized once in struct field order.
pub type ToolFuture<'a> = Pin<Box<dyn Future<Output = Result<Box<RawValue>, ApiError>> + 'a>>;

/// One agent-facing tool, defined once.
///
/// Input and output are plain serde types with `schemars` schemas; their doc
/// comments are the field descriptions every interface shows to agents.
pub trait Tool {
    /// Snake-case tool name, for example `find_meeting_times`.
    const NAME: &'static str;
    /// Short human title.
    const TITLE: &'static str;
    /// What the tool does and when to use it, written for an agent.
    const DESCRIPTION: &'static str;
    /// How the REST API exposes the tool.
    const REST: Rest;
    /// The arguments.
    type Input: DeserializeOwned + JsonSchema;
    /// The result.
    type Output: Serialize + JsonSchema;

    /// Run the tool on validated, typed input.
    fn call(
        host: &dyn Host,
        input: Self::Input,
    ) -> impl Future<Output = Result<Self::Output, ApiError>>;
}

/// The REST binding of a tool.
#[derive(Debug, Clone, Copy)]
pub struct Rest {
    /// `GET` or `POST`.
    pub method: Method,
    /// The path, for example `/api/v1/meeting-times`.
    pub path: &'static str,
    /// Where the input comes from.
    pub input: RestInput,
}

/// Where a REST call's tool input comes from.
#[derive(Debug, Clone, Copy)]
pub enum RestInput {
    /// The JSON request body is the tool input.
    JsonBody,
    /// Query parameters, mapped to the tool's JSON input by `build`; the
    /// result is then validated exactly like a JSON body.
    Query {
        /// The parameters, for OpenAPI.
        params: &'static [QueryParam],
        /// Map the request's query string to the tool input JSON.
        build: fn(&Request) -> Result<Value, ApiError>,
    },
}

/// One query parameter of a `GET` binding.
#[derive(Debug, Clone, Copy)]
pub struct QueryParam {
    /// Parameter name.
    pub name: &'static str,
    /// What it means, for agents.
    pub description: &'static str,
    /// True when the call fails without it.
    pub required: bool,
    /// An example value.
    pub example: &'static str,
}

/// A tool with its types erased, so all tools fit in one list.
#[derive(Debug, Clone, Copy)]
pub struct ToolDef {
    /// See [`Tool::NAME`].
    pub name: &'static str,
    /// See [`Tool::TITLE`].
    pub title: &'static str,
    /// See [`Tool::DESCRIPTION`].
    pub description: &'static str,
    /// See [`Tool::REST`].
    pub rest: Rest,
    input: fn(&mut SchemaGenerator) -> Schema,
    output: fn(&mut SchemaGenerator) -> Schema,
    input_root: fn() -> Schema,
    output_root: fn() -> Schema,
    call: for<'a> fn(&'a dyn Host, Value) -> ToolFuture<'a>,
}

impl ToolDef {
    /// Erase tool `T`.
    #[must_use]
    pub const fn of<T: Tool>() -> Self {
        Self {
            name: T::NAME,
            title: T::TITLE,
            description: T::DESCRIPTION,
            rest: T::REST,
            input: SchemaGenerator::subschema_for::<T::Input>,
            output: SchemaGenerator::subschema_for::<T::Output>,
            input_root: root_schema::<T::Input>,
            output_root: root_schema::<T::Output>,
            call: call_erased::<T>,
        }
    }

    /// The input schema, self-contained (JSON Schema 2020-12, `$defs` inside).
    /// MCP `inputSchema` and the UTCP manual use this form.
    #[must_use]
    pub fn input_schema(&self) -> Schema {
        (self.input_root)()
    }

    /// The output schema, self-contained like [`ToolDef::input_schema`].
    #[must_use]
    pub fn output_schema(&self) -> Schema {
        (self.output_root)()
    }

    /// The input schema from a shared generator (a `$ref` into its
    /// definitions when the type is named). OpenAPI uses this form.
    pub fn input_schema_in(&self, generator: &mut SchemaGenerator) -> Schema {
        (self.input)(generator)
    }

    /// The output schema from a shared generator, see [`ToolDef::input_schema_in`].
    pub fn output_schema_in(&self, generator: &mut SchemaGenerator) -> Schema {
        (self.output)(generator)
    }

    /// Validate `input` against the tool's input type and run it.
    ///
    /// # Errors
    /// 400 `invalid_request` when `input` does not match the input type;
    /// otherwise whatever the tool returns.
    pub fn call<'a>(&self, host: &'a dyn Host, input: Value) -> ToolFuture<'a> {
        (self.call)(host, input)
    }
}

fn call_erased<T: Tool>(host: &dyn Host, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: T::Input = serde_json::from_value(input)
            .map_err(|e| ApiError::invalid(format!("Invalid input: {e}")))?;
        let output = T::call(host, input).await?;
        serde_json::value::to_raw_value(&output).map_err(|_| ApiError::internal())
    })
}

/// A standalone JSON Schema 2020-12 document for `T` (`$defs` inside).
fn root_schema<T: JsonSchema>() -> Schema {
    SchemaGenerator::new(SchemaSettings::draft2020_12()).into_root_schema_for::<T>()
}

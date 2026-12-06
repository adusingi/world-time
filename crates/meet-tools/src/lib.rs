//! The tool registry of meeting.mobayilo.com (map decision D7): every
//! agent-facing tool is defined once, here, and every interface is a view
//! of it.
//!
//! - [`registry`]: the [`Tool`](registry::Tool) trait, the type-erased
//!   [`ToolDef`](registry::ToolDef) and the list [`TOOLS`](registry::TOOLS).
//! - [`tools`]: the five tools.
//! - [`Host`]: what a tool needs from the platform (clock, short-link store,
//!   cached HTTP). The Worker (`crates/meet-worker`) implements it over the
//!   Workers runtime; the CLI (`crates/meet-cli`) over the local machine.
//! - [`ApiError`]: a failed call, with an HTTP status and a stable code.
//!
//! Views: the Worker's REST API, OpenAPI, UTCP manual, MCP server and A2A
//! card; the CLI's commands, `meet tools` and its local UTCP manual.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod error;
mod host;
pub mod registry;
mod rest;
pub mod shortlinks;
pub mod tools;

#[cfg(test)]
pub(crate) mod memory;

pub use error::ApiError;
pub use host::{Host, HostError};
pub use registry::{TOOLS, ToolDef, tool};
pub use rest::{Method, Query};

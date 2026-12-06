//! The Cloudflare Worker of meeting.mobayilo.com.
//!
//! - Static app from `dist/` with SPA fallback (Workers static assets).
//! - The old Pages Functions, same behaviour: `GET /geo`, `POST /api/share`,
//!   `GET /s/:id` ([`legacy`], [`shortlinks`]).
//! - The agent REST API under `/api/v1` ([`api`]), a view of the tool
//!   registry ([`registry`], [`tools`], from the `meet-tools` crate, which
//!   the `meet` CLI shares), described by OpenAPI ([`openapi`]).
//! - The agent surface, further views of the registry: the MCP server
//!   ([`mcp`]) and the UTCP manual, A2A agent card and `llms.txt` ([`agents`]).
//! - Usage metrics: one Analytics Engine data point per tool call, no
//!   personal data ([`metrics`]); MCP Registry domain verification
//!   ([`mcp_registry`]).
//!
//! Everything except `glue` is plain Rust over the [`host::Host`] trait and
//! is tested natively with `cargo test`. `glue` (wasm32 only) adapts the
//! Workers runtime to it.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod agents;
pub mod api;
pub mod error;
pub mod host;
pub mod http;
pub mod legacy;
pub mod mcp;
pub mod mcp_registry;
pub mod metrics;
pub mod openapi;
pub mod router;

pub use meet_tools::{registry, shortlinks, tools};

#[cfg(target_arch = "wasm32")]
mod glue;

//! JSON Schemas for the `jiff` types in the public serde types.
//!
//! `schemars` only knows jiff 0.2, so jiff 1.x fields use these through
//! `#[schemars(schema_with = "…")]`. The field's doc comment still becomes
//! the schema description.

use schemars::{Schema, SchemaGenerator, json_schema};

/// An RFC 3339 instant, for example `"2026-12-07T09:00:00+09:00"` or `"…Z"`.
pub(crate) fn instant(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "string", "format": "date-time" })
}

/// A local wall-clock date-time without offset, `"YYYY-MM-DDTHH:MM[:SS]"`.
pub(crate) fn local_date_time(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": "string",
        "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}(:[0-9]{2})?$",
    })
}

/// A local time of day `"HH:MM"`, `"00:00"` to `"24:00"`.
pub(crate) fn work_time() -> Schema {
    json_schema!({
        "type": "string",
        "pattern": "^(([01][0-9]|2[0-3]):[0-5][0-9]|24:00)$",
    })
}

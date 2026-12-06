//! `meet about`: version, licence and data sources.

use serde_json::json;

use super::Ctx;
use crate::error::CliError;
use crate::help::LONG_VERSION;
use crate::output::{Output, line};
use crate::places::index::{ATTRIBUTION, entries};

pub fn run(ctx: &Ctx) -> Result<(), CliError> {
    if ctx.out.json {
        return Output::json(&json!({
            "name": "meet",
            "version": env!("CARGO_PKG_VERSION"),
            "licence": "MIT",
            "source": "https://github.com/adusingi/world-time",
            "city_data": {
                "source": "GeoNames cities15000",
                "url": "https://www.geonames.org",
                "licence": "CC BY 4.0",
                "licence_url": "https://creativecommons.org/licenses/by/4.0/",
                "cities": entries().len(),
            },
            "time_zones": "IANA tz database, bundled (jiff)",
        }));
    }
    line(&format!("meet {LONG_VERSION}"));
    line(&format!(
        "{} cities bundled. {ATTRIBUTION}",
        entries().len()
    ));
    Ok(())
}

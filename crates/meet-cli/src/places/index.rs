//! The bundled city list: GeoNames `cities15000` (CC BY 4.0), built by
//! `scripts/cli-data/build_cities.py`. About 34 000 cities with more than
//! 15 000 people, gzipped into the binary (under 1 MB).

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use flate2::read::GzDecoder;

const CITIES_GZ: &[u8] = include_bytes!("../../data/cities.tsv.gz");
const COUNTRIES: &str = include_str!("../../data/countries.tsv");

/// The attribution the GeoNames licence asks for.
pub const ATTRIBUTION: &str = "City data: GeoNames (https://www.geonames.org), \
    licensed CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/); \
    converted by scripts/cli-data/build_cities.py.";

/// One bundled city.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// GeoNames id (Open-Meteo uses the same ids).
    pub id: u64,
    /// Name, for example "São Paulo".
    pub name: String,
    /// ISO 3166-1 alpha-2 country code.
    pub country_code: String,
    /// Country name, for example "Brazil".
    pub country: String,
    /// First-level region name, for example "California"; may be empty.
    pub region: String,
    /// GeoNames region code (US states: "CA", "OR"); may be empty.
    pub region_code: String,
    /// Latitude, 4 decimals.
    pub lat: f64,
    /// Longitude, 4 decimals.
    pub lng: f64,
    /// Population.
    pub population: u64,
    /// IANA time zone.
    pub tz: String,
    /// Folded names to match: name, ASCII name, aliases.
    keys: Vec<String>,
    /// How many of `keys` are the official names (the rest are aliases).
    official: usize,
}

/// How well a query matched an entry; lower is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchKind {
    /// The name or ASCII name, exactly.
    Name,
    /// An alias such as "Bombay" or "NYC", exactly.
    Alias,
    /// The beginning of a name or alias ("san fran").
    Prefix,
}

impl Entry {
    /// How `folded` (see [`fold`]) matches this entry, if it does.
    #[must_use]
    pub fn matches(&self, folded: &str) -> Option<MatchKind> {
        let exact = self.keys.iter().position(|k| k == folded);
        match exact {
            Some(i) if i < self.official => Some(MatchKind::Name),
            Some(_) => Some(MatchKind::Alias),
            None => self
                .keys
                .iter()
                .any(|k| k.starts_with(folded))
                .then_some(MatchKind::Prefix),
        }
    }

    /// True when `qualifier` names this entry's country (code or name) or
    /// region (name, or code such as "OR").
    #[must_use]
    pub fn in_area(&self, qualifier: &str) -> bool {
        let q = fold(qualifier);
        !q.is_empty()
            && [
                &self.country_code,
                &self.country,
                &self.region,
                &self.region_code,
            ]
            .iter()
            .any(|v| !v.is_empty() && fold(v) == q)
    }
}

/// Lower case, accents and punctuation removed, spaces collapsed:
/// "São-Paulo " and "sao paulo" fold the same.
#[must_use]
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = strip_accent(c);
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with(' ') && !matches!(c, '\'' | '’' | '.') {
            out.push(' ');
        }
    }
    out.trim_end().to_owned()
}

/// The base letter of common Latin accented letters.
fn strip_accent(c: char) -> char {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì'..='ï' | 'ī' | 'į' | 'ı' => 'i',
        'ľ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ț' | 'ť' | 'ţ' => 't',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

/// Every bundled city, parsed once per process.
///
/// # Panics
/// Never in practice: the data is checked by the tests at build time.
pub fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| parse(CITIES_GZ, COUNTRIES))
}

fn parse(gz: &[u8], countries: &str) -> Vec<Entry> {
    let names: HashMap<&str, &str> = countries
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .collect();
    let mut text = String::new();
    if GzDecoder::new(gz).read_to_string(&mut text).is_err() {
        return Vec::new();
    }
    text.lines()
        .filter_map(|line| parse_line(line, &names))
        .collect()
}

fn parse_line(line: &str, countries: &HashMap<&str, &str>) -> Option<Entry> {
    let f: Vec<&str> = line.split('\t').collect();
    let [
        id,
        name,
        ascii,
        cc,
        region,
        region_code,
        lat,
        lng,
        pop,
        tz,
        aliases,
    ] = f[..]
    else {
        return None;
    };
    let mut keys = vec![fold(name)];
    if !ascii.is_empty() {
        keys.push(fold(ascii));
    }
    let official = keys.len();
    keys.extend(aliases.split(';').filter(|a| !a.is_empty()).map(fold));
    Some(Entry {
        id: id.parse().ok()?,
        name: name.to_owned(),
        country_code: cc.to_owned(),
        country: countries.get(cc).copied().unwrap_or(cc).to_owned(),
        region: region.to_owned(),
        region_code: region_code.to_owned(),
        lat: lat.parse().ok()?,
        lng: lng.parse().ok()?,
        population: pop.parse().ok()?,
        tz: tz.to_owned(),
        keys,
        official,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_data_parses_completely() {
        let all = entries();
        assert!(all.len() > 30_000, "{}", all.len());
        let lines = {
            let mut t = String::new();
            GzDecoder::new(CITIES_GZ).read_to_string(&mut t).unwrap();
            t.lines().count()
        };
        assert_eq!(all.len(), lines, "every line parses");
        assert!(
            all.iter().all(|e| meet_core::tz::is_time_zone(&e.tz)),
            "known zones"
        );
        assert!(
            all.iter().all(|e| e.country != e.country_code),
            "country names"
        );
    }

    #[test]
    fn folding() {
        assert_eq!(fold("  São-Paulo "), "sao paulo");
        assert_eq!(fold("Zürich"), "zurich");
        assert_eq!(fold("St. John's"), "st johns");
        assert_eq!(fold("Kraków"), "krakow");
        assert_eq!(fold("東京"), "東京");
    }
}

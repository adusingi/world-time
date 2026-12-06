use super::*;

fn host() -> NativeHost {
    NativeHost::new("https://meeting.example", true)
}

fn tz(input: &str) -> String {
    resolve(input, Lookup::Offline, &host())
        .map(|p| p.tz)
        .unwrap_or_else(|e| format!("ERR {} {}", e.code, e.message))
}

#[test]
fn zones_and_well_known_cities() {
    for (input, want) in [
        ("Asia/Tokyo", "Asia/Tokyo"),
        ("UTC", "UTC"),
        ("Tokyo", "Asia/Tokyo"),
        ("tokyo", "Asia/Tokyo"),
        ("Paris", "Europe/Paris"),
        ("New York", "America/New_York"),
        ("NYC", "America/New_York"),
        ("Bombay", "Asia/Kolkata"),
        ("Mumbai", "Asia/Kolkata"),
        ("sao paulo", "America/Sao_Paulo"),
        ("São Paulo", "America/Sao_Paulo"),
        ("Kigali", "Africa/Kigali"),
        ("London", "Europe/London"),
        ("Sydney", "Australia/Sydney"),
        ("San Francisco", "America/Los_Angeles"),
    ] {
        assert_eq!(tz(input), want, "{input}");
    }
}

#[test]
fn qualifiers_pick_the_country_or_region() {
    assert_eq!(tz("Paris, TX"), "America/Chicago");
    assert_eq!(tz("Paris, Texas"), "America/Chicago");
    assert_eq!(tz("Paris, FR"), "Europe/Paris");
    assert_eq!(tz("Paris, France"), "Europe/Paris");
    assert_eq!(tz("Portland"), "America/Los_Angeles");
    assert_eq!(tz("Portland, ME"), "America/New_York");
    assert_eq!(tz("Portland, Maine"), "America/New_York");
}

#[test]
fn ambiguous_names_list_candidates() {
    let err = resolve("Springfield", Lookup::Offline, &host()).err();
    let err = err.expect("Springfield is ambiguous");
    assert_eq!(
        (err.code.as_str(), err.exit),
        ("ambiguous_place", EXIT_PLACE)
    );
    assert!(err.candidates.len() >= 3, "{:?}", err.candidates);
    assert!(err.candidates[0].contains("Springfield"));
    assert!(
        err.hint
            .is_some_and(|h| h.contains("\"Springfield, Missouri\""))
    );
    // The same answer every time: most populous first, then GeoNames id.
    let again = resolve("Springfield", Lookup::Offline, &host()).err();
    assert_eq!(again.map(|e| e.candidates), Some(err.candidates));
}

#[test]
fn unknown_places_fail_with_exit_4() {
    for input in ["Zzqxq", "Mars/Base", "x", "Paris, Atlantis"] {
        let err = resolve(input, Lookup::Offline, &host()).err();
        let err = err.unwrap_or_else(|| panic!("{input} resolved"));
        assert_eq!(
            (err.code.as_str(), err.exit),
            ("place_not_found", EXIT_PLACE),
            "{input}"
        );
        assert!(err.hint.is_some() || input == "x", "{input}");
    }
}

#[test]
fn offline_lookup_needs_no_network() {
    // Auto mode with a match never calls Open-Meteo; this host is offline.
    let place = resolve("Kyoto", Lookup::Auto, &host()).ok();
    assert_eq!(place.map(|p| p.tz).as_deref(), Some("Asia/Tokyo"));
    let err = resolve("Zzqxq", Lookup::Auto, &host()).err();
    assert!(err.is_some_and(|e| e.hint.is_some_and(|h| h.contains("online lookup failed"))));
    let err = resolve("Zzqxq", Lookup::Offline, &host()).err();
    assert!(err.is_some_and(|e| e.hint.is_some_and(|h| h.contains("drop --offline"))));
}

#[test]
fn cities_match_the_api_shape() {
    let found = offline_candidates("Kigali", None);
    let json = serde_json::to_string(&found[0]).unwrap_or_default();
    assert_eq!(
        json,
        r#"{"id":"geo-202061","city":"Kigali","country":"Rwanda","tz":"Africa/Kigali","lat":-1.95,"lng":30.0588,"region":"Kigali","country_code":"RW","population":1132686}"#
    );
}

#[test]
fn lists_split_on_commas_but_keep_qualifiers() {
    let split = |v: &[&str]| split_list(&v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
    assert_eq!(
        split(&["Tokyo,Paris,New York"]),
        ["Tokyo", "Paris", "New York"]
    );
    assert_eq!(split(&["Paris, FR"]), ["Paris, FR"]);
    assert_eq!(
        split(&["Tokyo, Paris, FR", "Lima"]),
        ["Tokyo", "Paris, FR", "Lima"]
    );
    assert_eq!(
        split(&["Portland, OR", "Asia/Tokyo,UTC"]),
        ["Portland, OR", "Asia/Tokyo", "UTC"]
    );
    assert_eq!(split(&["Tokyo", " ", ""]), ["Tokyo"]);
}

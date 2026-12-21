use std::collections::BTreeMap;

use super::*;

fn f(name: &str, ty: &str) -> DomainField {
    let (optional, inner) = unwrap_option(ty);
    DomainField {
        name: name.into(),
        ty: inner.into(),
        optional,
        planning_id: false,
    }
}

fn id(name: &str, ty: &str) -> DomainField {
    DomainField {
        planning_id: true,
        ..f(name, ty)
    }
}

fn domain() -> DomainView {
    let mut collections = BTreeMap::new();
    collections.insert(
        "locations".into(),
        Collection {
            item_type: "Location".into(),
            entity: false,
            lists: vec![],
            fields: Ok(vec![id("id", "String"), f("lat", "i64"), f("lon", "i64")]),
        },
    );
    collections.insert(
        "visits".into(),
        Collection {
            item_type: "Visit".into(),
            entity: false,
            lists: vec![],
            fields: Ok(vec![
                id("id", "String"),
                f("location_idx", "usize"),
                f("location_id", "String"),
                f("arrival", "Option<i64>"),
                f("service", "i64"),
                f("due", "NaiveDateTime"),
                f("name", "String"),
            ]),
        },
    );
    collections.insert(
        "vehicles".into(),
        Collection {
            item_type: "Vehicle".into(),
            entity: true,
            lists: vec!["visits".into()],
            fields: Ok(vec![id("id", "String"), f("depot_idx", "usize")]),
        },
    );
    DomainView {
        collections,
        constraints: ["late_visit".to_string()].into_iter().collect(),
    }
}

fn parse(raw: &str) -> BTreeMap<String, CollectionSemantics> {
    #[derive(serde::Deserialize)]
    struct Doc {
        semantics: BTreeMap<String, CollectionSemantics>,
    }
    toml::from_str::<Doc>(raw)
        .expect("semantics parse")
        .semantics
}

const ROUTES: &str = r#"
[semantics.locations]
place = { lat = "lat", lon = "lon", unit = "microdegrees" }

[semantics.visits]
late = "late_visit"
place = { via = "location_idx", collection = "locations" }
time = { arrival = "arrival", duration = "service", unit = "minutes" }

[semantics.vehicles]
start_place = { via = "depot_idx", collection = "locations" }
end_place = { via = "depot_idx", collection = "locations" }
"#;

#[test]
fn a_routing_model_declares_places_times_and_lateness() {
    let semantics = parse(ROUTES);
    assert_eq!(validate(&semantics, &domain()), Vec::<String>::new());
    assert_eq!(
        semantics["visits"].place,
        Some(Place::Reference(Reference {
            via: "location_idx".into(),
            collection: "locations".into(),
        }))
    );
}

#[test]
fn semantics_round_trip_through_toml() {
    let semantics = parse(ROUTES);
    #[derive(serde::Serialize)]
    struct Doc<'a> {
        semantics: &'a BTreeMap<String, CollectionSemantics>,
    }
    let raw = toml::to_string_pretty(&Doc {
        semantics: &semantics,
    })
    .expect("serialize");
    assert_eq!(parse(&raw), semantics, "{raw}");
}

#[test]
fn a_reference_may_name_the_target_planning_id() {
    let semantics = parse(
        r#"
[semantics.locations]
place = { lat = "lat", lon = "lon", unit = "microdegrees" }
[semantics.visits]
place = { via = "location_id", collection = "locations" }
"#,
    );
    assert_eq!(validate(&semantics, &domain()), Vec::<String>::new());
}

#[test]
fn every_wrong_reference_is_reported() {
    let semantics = parse(
        r#"
[semantics.depots]
place = { lat = "lat", lon = "lon", unit = "microdegrees" }

[semantics.visits]
late = "late_delivery"
place = { via = "due", collection = "locations" }
time = { end = "missing", duration = "service", unit = "seconds" }

[semantics.locations]
start_place = { lat = "lat", lon = "lon", unit = "microdegrees" }
"#,
    );
    let errors = validate(&semantics, &domain()).join("\n");
    for expected in [
        "semantics.depots: no fact or entity collection named 'depots'",
        "semantics.visits.place: semantics.locations.place is not declared",
        "semantics.visits.place: Visit.due is NaiveDateTime; a reference to Location (its index or #[planning_id]) must be one of usize, String",
        "semantics.visits.time: declare `arrival` or `start`",
        "semantics.visits.time: declare `end` or `duration`, not both",
        "semantics.visits.time: Visit has no field 'missing'",
        "semantics.visits.late: no constraint 'late_delivery' (known: late_visit)",
        "semantics.locations.start_place: only an entity that owns a list variable",
    ] {
        assert!(
            errors.contains(expected),
            "missing {expected:?} in:\n{errors}"
        );
    }
}

#[test]
fn a_reference_reaches_coordinates_in_one_step() {
    let semantics = parse(
        r#"
[semantics.locations]
place = { via = "id", collection = "visits" }
[semantics.visits]
place = { via = "location_idx", collection = "locations" }
"#,
    );
    let errors = validate(&semantics, &domain()).join("\n");
    assert!(errors.contains("is itself a reference"), "{errors}");
}

#[test]
fn time_types_follow_the_unit() {
    let semantics = parse(
        r#"
[semantics.visits]
time = { start = "due", unit = "minutes" }
"#,
    );
    let errors = validate(&semantics, &domain()).join("\n");
    assert!(
        errors.contains("Visit.due is NaiveDateTime; start (minutes) must be one of"),
        "{errors}"
    );
    let datetime = parse(
        r#"
[semantics.visits]
time = { start = "due", duration = "service", unit = "datetime", epoch = "unix" }
"#,
    );
    let errors = validate(&datetime, &domain()).join("\n");
    assert!(
        errors.contains("`epoch` applies to seconds and minutes"),
        "{errors}"
    );
}

#[test]
fn coordinates_are_integer_microdegrees() {
    let semantics = parse(
        r#"
[semantics.visits]
place = { lat = "location_idx", lon = "id", unit = "microdegrees" }
"#,
    );
    let errors = validate(&semantics, &domain()).join("\n");
    assert!(
        errors.contains("Visit.location_idx is usize; a latitude must be one of i64, i32"),
        "{errors}"
    );
    assert!(
        errors.contains("Visit.id is String; a longitude must be one of i64, i32"),
        "{errors}"
    );
    let unitless: Result<CollectionSemantics, _> =
        toml::from_str("place = { lat = \"lat\", lon = \"lon\" }");
    assert!(unitless.is_err(), "coordinates name their unit");
}

#[test]
fn unknown_keys_are_refused() {
    #[derive(serde::Deserialize, Debug)]
    #[allow(dead_code)]
    struct Doc {
        semantics: BTreeMap<String, CollectionSemantics>,
    }
    let error = toml::from_str::<Doc>(
        r#"
[semantics.visits]
colour = "red"
"#,
    )
    .expect_err("drawing instructions are not semantics");
    assert!(error.to_string().contains("colour"), "{error}");
}

#[test]
fn references_name_the_declaring_roles() {
    let semantics = parse(ROUTES);
    assert_eq!(
        references(&semantics, "locations"),
        vec![
            "semantics.vehicles.start_place",
            "semantics.vehicles.end_place",
            "semantics.visits.place"
        ]
    );
    assert!(references(&semantics, "visits").is_empty());
}

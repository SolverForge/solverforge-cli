use super::*;

#[test]
fn coordinates_take_two_fields() {
    assert_eq!(
        coordinates("place", "lat, lon").unwrap(),
        Place::Coordinates(Coordinates {
            lat: "lat".into(),
            lon: "lon".into(),
            unit: CoordinateUnit::Microdegrees,
        })
    );
    let error = coordinates("place", "lat").unwrap_err().to_string();
    assert!(
        error.contains("--place expects LAT_FIELD,LON_FIELD"),
        "{error}"
    );
}

#[test]
fn a_reference_names_field_and_collection() {
    assert_eq!(
        reference("place-via", "location_idx:locations").unwrap(),
        Place::Reference(Reference {
            via: "location_idx".into(),
            collection: "locations".into()
        })
    );
    let error = reference("place-via", "location_idx")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("--place-via expects FIELD:COLLECTION"),
        "{error}"
    );
}

#[test]
fn coordinates_and_a_reference_are_exclusive() {
    let error = place("start-place", Some("lat,lon"), Some("depot_idx:depots"))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("--start-place and --start-place-via are exclusive"),
        "{error}"
    );
    assert_eq!(place("place", None, None).unwrap(), None);
}

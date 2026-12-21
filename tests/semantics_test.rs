// End-to-end `generate semantics` / `destroy semantics` / `check` against a
// fresh CLI-shell project. No compilation: semantics live in
// solverforge.app.toml and never touch the Rust domain.

use std::path::Path;
use std::process::{Command, Output};

fn cli(project_dir: &Path, args: &[&str]) -> Output {
    Command::new("cargo")
        .args([
            "run",
            "--quiet",
            "--manifest-path",
            concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"),
            "--bin",
            "solverforge",
            "--",
        ])
        .args(args)
        .current_dir(project_dir)
        .output()
        .expect("failed to run solverforge")
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn ok(project_dir: &Path, args: &[&str]) -> String {
    let output = cli(project_dir, args);
    assert!(
        output.status.success(),
        "{args:?} failed:\n{}",
        text(&output)
    );
    text(&output)
}

fn fails(project_dir: &Path, args: &[&str]) -> String {
    let output = cli(project_dir, args);
    assert!(
        !output.status.success(),
        "{args:?} should fail:\n{}",
        text(&output)
    );
    text(&output)
}

fn manifest(project_dir: &Path) -> String {
    std::fs::read_to_string(project_dir.join("solverforge.app.toml")).expect("read manifest")
}

#[test]
fn test_semantics_declare_places_times_and_lateness_without_touching_rust() {
    let tmp = tempfile::tempdir().expect("temp dir");
    ok(
        tmp.path(),
        &[
            "new",
            "rounds",
            "--shell",
            "cli",
            "--skip-git",
            "--skip-readme",
            "--quiet",
        ],
    );
    let dir = tmp.path().join("rounds");
    for args in [
        &[
            "generate", "fact", "location", "--field", "lat:f64", "--field", "lon:f64",
        ][..],
        &[
            "generate",
            "fact",
            "visit",
            "--field",
            "location_idx:usize",
            "--field",
            "promised:i64",
            "--field",
            "service:i64",
        ],
        &[
            "generate",
            "entity",
            "vehicle",
            "--field",
            "depot_idx:usize",
        ],
        &[
            "generate",
            "variable",
            "visits",
            "--entity",
            "Vehicle",
            "--kind",
            "list",
            "--elements",
            "visits",
        ],
        &["generate", "constraint", "late_visit", "--unary", "--soft"],
    ] {
        ok(&dir, args);
    }
    let domain_before = std::fs::read_to_string(dir.join("src/domain/visit.rs")).unwrap();

    ok(
        &dir,
        &["generate", "semantics", "locations", "--place", "lat,lon"],
    );
    ok(
        &dir,
        &[
            "generate",
            "semantics",
            "visits",
            "--place-via",
            "location_idx:locations",
            "--start",
            "promised",
            "--duration",
            "service",
            "--time-unit",
            "minutes",
            "--late",
            "late_visit",
        ],
    );
    ok(
        &dir,
        &[
            "generate",
            "semantics",
            "vehicles",
            "--start-place-via",
            "depot_idx:locations",
            "--end-place-via",
            "depot_idx:locations",
        ],
    );
    let declared = manifest(&dir);
    for expected in [
        "[semantics.locations.place]",
        "[semantics.visits.place]\nvia = \"location_idx\"\ncollection = \"locations\"",
        "late = \"late_visit\"",
        "unit = \"minutes\"",
        "[semantics.vehicles.start_place]",
    ] {
        assert!(
            declared.contains(expected),
            "missing {expected:?}:\n{declared}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(dir.join("src/domain/visit.rs")).unwrap(),
        domain_before,
        "semantics must not change the Rust domain"
    );
    let checked = ok(&dir, &["check"]);
    assert!(
        checked
            .lines()
            .any(|line| line.contains("check") && line.trim_end().ends_with(" semantics")),
        "{checked}"
    );

    // Another generator syncs the manifest from Rust and keeps the semantics.
    ok(&dir, &["generate", "fact", "depot"]);
    assert!(manifest(&dir).contains("[semantics.visits.time]"));

    // An invalid declaration leaves the manifest as it was.
    let before = manifest(&dir);
    let refused = fails(
        &dir,
        &["generate", "semantics", "visits", "--place", "lat,lon"],
    );
    assert!(refused.contains("Visit has no field 'lat'"), "{refused}");
    let refused = fails(&dir, &["generate", "semantics", "visits", "--late", "nope"]);
    assert!(refused.contains("no constraint 'nope'"), "{refused}");
    assert_eq!(manifest(&dir), before);

    // A declared collection cannot be destroyed under its semantics.
    let refused = fails(&dir, &["destroy", "-y", "fact", "location"]);
    assert!(
        refused.contains("semantics.visits.place still declare collection 'locations'")
            || refused.contains("still declare collection 'locations'"),
        "{refused}"
    );

    // Hand edits that drift from the Rust domain fail the check.
    std::fs::write(
        dir.join("solverforge.app.toml"),
        before.replace("via = \"location_idx\"", "via = \"location\""),
    )
    .unwrap();
    let drifted = fails(&dir, &["check"]);
    assert!(
        drifted.contains("semantics.visits.place: Visit has no field 'location'"),
        "{drifted}"
    );
    std::fs::write(dir.join("solverforge.app.toml"), &before).unwrap();

    ok(
        &dir,
        &["destroy", "-y", "semantics", "visits", "--role", "late"],
    );
    assert!(!manifest(&dir).contains("late = "));
    ok(&dir, &["destroy", "-y", "semantics", "visits"]);
    ok(&dir, &["destroy", "-y", "semantics", "vehicles"]);
    ok(&dir, &["destroy", "-y", "semantics", "locations"]);
    assert!(!manifest(&dir).contains("semantics"));
    ok(&dir, &["check"]);
}

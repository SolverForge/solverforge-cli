//! `solverforge generate semantics` and `solverforge destroy semantics`:
//! declare or remove what a collection's records are, in
//! `solverforge.app.toml`. Every write is validated against the domain.

use std::path::Path;

use crate::app_spec;
use crate::commands::generate_constraint::domain::{list_constraints, parse_domain};
use crate::error::{CliError, CliResult};
use crate::output;
use crate::semantics::{
    self, CollectionSemantics, CoordinateUnit, Coordinates, DomainView, Epoch, Place, Reference,
    Time, TimeUnit,
};

/// One `generate semantics` call: every role given replaces that role.
#[derive(Debug, Default)]
pub(crate) struct SemanticsRequest {
    pub collection: String,
    pub place: Option<String>,
    pub place_via: Option<String>,
    pub start_place: Option<String>,
    pub start_place_via: Option<String>,
    pub end_place: Option<String>,
    pub end_place_via: Option<String>,
    pub arrival: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub duration: Option<String>,
    pub time_unit: Option<TimeUnit>,
    pub time_epoch: Option<Epoch>,
    pub late: Option<String>,
}

/// A role `destroy semantics --role` removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum SemanticsRole {
    Place,
    StartPlace,
    EndPlace,
    Time,
    Late,
}

fn coordinates(flag: &str, raw: &str) -> CliResult<Place> {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
    match parts.as_slice() {
        [lat, lon] if !lat.is_empty() && !lon.is_empty() => Ok(Place::Coordinates(Coordinates {
            lat: lat.to_string(),
            lon: lon.to_string(),
            unit: CoordinateUnit::Microdegrees,
        })),
        _ => Err(CliError::with_hint(
            format!("--{flag} expects LAT_FIELD,LON_FIELD, got '{raw}'"),
            format!("for example --{flag} lat,lon"),
        )),
    }
}

fn reference(flag: &str, raw: &str) -> CliResult<Place> {
    match raw.split_once(':') {
        Some((via, collection)) if !via.trim().is_empty() && !collection.trim().is_empty() => {
            Ok(Place::Reference(Reference {
                via: via.trim().to_string(),
                collection: collection.trim().to_string(),
            }))
        }
        _ => Err(CliError::with_hint(
            format!("--{flag} expects FIELD:COLLECTION, got '{raw}'"),
            format!("for example --{flag} location_idx:locations"),
        )),
    }
}

fn place(name: &str, direct: Option<&str>, via: Option<&str>) -> CliResult<Option<Place>> {
    match (direct, via) {
        (Some(_), Some(_)) => Err(CliError::general(format!(
            "--{name} and --{name}-via are exclusive: a {} is coordinates or a reference",
            name.replace('-', " ")
        ))),
        (Some(raw), None) => coordinates(name, raw).map(Some),
        (None, Some(raw)) => reference(&format!("{name}-via"), raw).map(Some),
        (None, None) => Ok(None),
    }
}

fn domain_view() -> CliResult<DomainView> {
    let domain = parse_domain().map_err(CliError::general)?;
    let constraints = list_constraints(Path::new(".")).map_err(CliError::general)?;
    Ok(DomainView::load(
        &domain,
        Path::new("src/domain"),
        &constraints,
    ))
}

fn save_validated(spec: &app_spec::AppSpec) -> CliResult {
    let errors = semantics::validate(&spec.semantics, &domain_view()?);
    if !errors.is_empty() {
        return Err(CliError::general(format!(
            "{} was not changed:\n  {}",
            app_spec::APP_SPEC_PATH,
            errors.join("\n  ")
        )));
    }
    app_spec::save(spec)
}

pub(crate) fn run_generate(request: SemanticsRequest) -> CliResult {
    if !Path::new("src/domain").exists() {
        return Err(CliError::NotInProject {
            missing: "src/domain/",
        });
    }
    app_spec::sync_from_project()?;
    let mut spec = app_spec::load()?;
    let mut entry = spec
        .semantics
        .get(&request.collection)
        .cloned()
        .unwrap_or_default();

    let mut changed = false;
    if let Some(p) = place(
        "place",
        request.place.as_deref(),
        request.place_via.as_deref(),
    )? {
        entry.place = Some(p);
        changed = true;
    }
    if let Some(p) = place(
        "start-place",
        request.start_place.as_deref(),
        request.start_place_via.as_deref(),
    )? {
        entry.start_place = Some(p);
        changed = true;
    }
    if let Some(p) = place(
        "end-place",
        request.end_place.as_deref(),
        request.end_place_via.as_deref(),
    )? {
        entry.end_place = Some(p);
        changed = true;
    }
    let time_given = request.arrival.is_some()
        || request.start.is_some()
        || request.end.is_some()
        || request.duration.is_some()
        || request.time_unit.is_some()
        || request.time_epoch.is_some();
    if time_given {
        let previous = entry.time.take();
        let unit = request
            .time_unit
            .or(previous.as_ref().map(|t| t.unit))
            .ok_or_else(|| {
                CliError::with_hint(
                    "time fields need a unit",
                    "add --time-unit seconds, minutes or datetime",
                )
            })?;
        let keep = |given: Option<String>, old: Option<&String>| given.or_else(|| old.cloned());
        let mut time = Time {
            arrival: keep(
                request.arrival,
                previous.as_ref().and_then(|t| t.arrival.as_ref()),
            ),
            start: keep(
                request.start,
                previous.as_ref().and_then(|t| t.start.as_ref()),
            ),
            end: keep(
                request.end.clone(),
                previous.as_ref().and_then(|t| t.end.as_ref()),
            ),
            duration: keep(
                request.duration.clone(),
                previous.as_ref().and_then(|t| t.duration.as_ref()),
            ),
            unit,
            epoch: request
                .time_epoch
                .or(previous.as_ref().and_then(|t| t.epoch)),
        };
        // A newly given end replaces a kept duration, and the other way round.
        if request.end.is_some() {
            time.duration = request.duration;
        } else if request.duration.is_some() {
            time.end = None;
        }
        if unit == TimeUnit::Datetime && request.time_epoch.is_none() {
            time.epoch = None;
        }
        entry.time = Some(time);
        changed = true;
    }
    if let Some(late) = request.late {
        entry.late = Some(late);
        changed = true;
    }
    if !changed {
        return Err(CliError::with_hint(
            format!("nothing to declare for '{}'", request.collection),
            "pass --place, --place-via, --start-place, --end-place, time fields or --late",
        ));
    }

    spec.semantics.insert(request.collection.clone(), entry);
    save_validated(&spec)?;
    output::print_update(&format!(
        "{} [semantics.{}]",
        app_spec::APP_SPEC_PATH,
        request.collection
    ));
    Ok(())
}

pub(crate) fn run_destroy(collection: &str, role: Option<SemanticsRole>) -> CliResult {
    let mut spec = app_spec::load()?;
    if !spec.semantics.contains_key(collection) {
        return Err(CliError::ResourceNotFound {
            kind: "semantics",
            name: collection.to_string(),
        });
    }
    let removing_place = matches!(role, None | Some(SemanticsRole::Place));
    if removing_place {
        let referenced = semantics::references(&spec.semantics, collection);
        if !referenced.is_empty() {
            return Err(CliError::general(format!(
                "cannot remove the place of '{collection}': {} reference it",
                referenced.join(", ")
            )));
        }
    }
    let entry = spec.semantics.get_mut(collection).expect("checked above");
    match role {
        None => *entry = CollectionSemantics::default(),
        Some(SemanticsRole::Place) => entry.place = None,
        Some(SemanticsRole::StartPlace) => entry.start_place = None,
        Some(SemanticsRole::EndPlace) => entry.end_place = None,
        Some(SemanticsRole::Time) => entry.time = None,
        Some(SemanticsRole::Late) => entry.late = None,
    }
    if entry.is_empty() {
        spec.semantics.remove(collection);
    }
    app_spec::save(&spec)?;
    output::print_remove(&format!(
        "{} [semantics.{collection}]{}",
        app_spec::APP_SPEC_PATH,
        role.map(|r| format!(" {}", r.key())).unwrap_or_default()
    ));
    Ok(())
}

/// Refuses to remove a collection that semantics still declare or reference.
pub(crate) fn ensure_undeclared(kind: &str, type_name: &str, plural: &str) -> CliResult {
    if !Path::new(app_spec::APP_SPEC_PATH).exists() {
        return Ok(());
    }
    let spec = app_spec::load()?;
    let mut uses = semantics::references(&spec.semantics, plural);
    if spec.semantics.contains_key(plural) {
        uses.insert(0, format!("semantics.{plural}"));
    }
    if uses.is_empty() {
        return Ok(());
    }
    Err(CliError::with_hint(
        format!(
            "cannot destroy {kind} '{type_name}': {} still declare collection '{plural}'",
            uses.join(", ")
        ),
        format!("run `solverforge destroy semantics {plural}` (and the referencing ones) first"),
    ))
}

impl SemanticsRole {
    fn key(self) -> &'static str {
        match self {
            Self::Place => "place",
            Self::StartPlace => "start_place",
            Self::EndPlace => "end_place",
            Self::Time => "time",
            Self::Late => "late",
        }
    }
}

#[cfg(test)]
#[path = "semantics_tests.rs"]
mod tests;

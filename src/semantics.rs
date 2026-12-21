//! Domain semantics in `solverforge.app.toml`: what a collection's records
//! are in the world (where they are, when they happen, which rule makes one
//! late). The Rust domain stays free of annotations; tools that draw or
//! operate on a plan (SolverForge Studio, generated shells) read these
//! declarations next to the collections the CLI already projects.
//!
//! The section is keyed by collection plural and never rebuilt from Rust, so
//! `solverforge generate` keeps it. `solverforge check` validates every field
//! and reference it names against the parsed domain.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use quote::ToTokens;
use serde::{Deserialize, Serialize};
use syn::{Fields, Item};

use crate::commands::generate_constraint::domain::{find_file_for_type, DomainModel};

/// What the records of one collection are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollectionSemantics {
    /// The constraint whose matches on a record mean the record is late.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late: Option<String>,
    /// Where a record is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// Where a list owner starts its sequence (a vehicle's depot).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_place: Option<Place>,
    /// Where a list owner ends its sequence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_place: Option<Place>,
    /// When a record happens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<Time>,
}

impl CollectionSemantics {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// A location: coordinates on the record, or a reference to a record of
/// another collection that has them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Place {
    Coordinates(Coordinates),
    Reference(Reference),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coordinates {
    /// Latitude field.
    pub lat: String,
    /// Longitude field.
    pub lon: String,
    /// What the fields count. SolverForge facts and entities derive `Eq`
    /// (entities `Hash` too), which floats do not implement, so coordinates
    /// are stored as integers.
    pub unit: CoordinateUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CoordinateUnit {
    /// Degrees × 1,000,000 (Bergamo is lat 45_698_264, lon 9_677_270).
    Microdegrees,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    /// Field holding the referenced record's index in `collection`, or its
    /// `#[planning_id]`.
    pub via: String,
    /// Plural of the referenced collection; its own `place` is coordinates.
    pub collection: String,
}

/// Time fields of a record. Numeric values count `unit`s from `epoch`;
/// `datetime` values are local date-times (`NaiveDateTime` or ISO strings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Time {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrival: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    pub unit: TimeUnit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epoch: Option<Epoch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum TimeUnit {
    Seconds,
    Minutes,
    Datetime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Epoch {
    /// Offsets from the plan's own zero.
    Relative,
    /// Offsets from 1970-01-01T00:00 UTC.
    Unix,
}

/// A field of a domain struct as declared in Rust.
#[derive(Debug, Clone)]
pub(crate) struct DomainField {
    pub name: String,
    /// The type with whitespace removed, `Option` unwrapped.
    pub ty: String,
    pub optional: bool,
    pub planning_id: bool,
}

/// The collections a semantics section may name, keyed by plural.
pub(crate) struct DomainView {
    collections: BTreeMap<String, Collection>,
    constraints: BTreeSet<String>,
}

struct Collection {
    item_type: String,
    entity: bool,
    /// List variable fields this collection owns.
    lists: Vec<String>,
    fields: Result<Vec<DomainField>, String>,
}

impl DomainView {
    pub(crate) fn load(domain: &DomainModel, domain_dir: &Path, constraints: &[String]) -> Self {
        let mut collections = BTreeMap::new();
        for fact in &domain.facts {
            collections.insert(
                fact.field_name.clone(),
                Collection {
                    item_type: fact.item_type.clone(),
                    entity: false,
                    lists: Vec::new(),
                    fields: struct_fields(domain_dir, &fact.item_type),
                },
            );
        }
        for entity in &domain.entities {
            collections.insert(
                entity.field_name.clone(),
                Collection {
                    item_type: entity.item_type.clone(),
                    entity: true,
                    lists: entity.list_vars.iter().map(|v| v.field.clone()).collect(),
                    fields: struct_fields(domain_dir, &entity.item_type),
                },
            );
        }
        Self {
            collections,
            constraints: constraints.iter().cloned().collect(),
        }
    }
}

/// Reads the named fields of `type_name` from `src/domain/`.
pub(crate) fn struct_fields(
    domain_dir: &Path,
    type_name: &str,
) -> Result<Vec<DomainField>, String> {
    let path = find_file_for_type(domain_dir, type_name)?;
    let src = std::fs::read_to_string(&path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let file = syn::parse_file(&src)
        .map_err(|err| format!("failed to parse {}: {err}", path.display()))?;
    let item = file
        .items
        .iter()
        .find_map(|item| match item {
            Item::Struct(s) if s.ident == type_name => Some(s),
            _ => None,
        })
        .ok_or_else(|| format!("struct '{type_name}' not found in {}", path.display()))?;
    let Fields::Named(named) = &item.fields else {
        return Err(format!("struct '{type_name}' has no named fields"));
    };
    Ok(named
        .named
        .iter()
        .filter_map(|field| {
            let name = field.ident.as_ref()?.to_string();
            let raw: String = field
                .ty
                .to_token_stream()
                .to_string()
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            let (optional, ty) = unwrap_option(&raw);
            let planning_id = field
                .attrs
                .iter()
                .any(|attr| attr.path().is_ident("planning_id"));
            Some(DomainField {
                name,
                ty: ty.to_string(),
                optional,
                planning_id,
            })
        })
        .collect())
}

fn unwrap_option(ty: &str) -> (bool, &str) {
    for prefix in ["Option<", "std::option::Option<", "core::option::Option<"] {
        if let Some(inner) = ty.strip_prefix(prefix).and_then(|t| t.strip_suffix('>')) {
            return (true, inner);
        }
    }
    (false, ty)
}

// Facts and entities derive `Eq`, so no field of one is a float.
const COORDINATE_TYPES: &[&str] = &["i64", "i32"];
const INDEX_TYPES: &[&str] = &["usize"];
const NUMBER_TYPES: &[&str] = &["i64", "i32", "i16", "u64", "u32", "u16", "usize", "isize"];
const DATETIME_TYPES: &[&str] = &["NaiveDateTime", "chrono::NaiveDateTime", "String"];

/// Every problem with `semantics` against the domain, one line each.
pub(crate) fn validate(
    semantics: &BTreeMap<String, CollectionSemantics>,
    domain: &DomainView,
) -> Vec<String> {
    let mut errors = Vec::new();
    for (plural, entry) in semantics {
        let at = format!("semantics.{plural}");
        let Some(collection) = domain.collections.get(plural) else {
            errors.push(format!(
                "{at}: no fact or entity collection named '{plural}' (known: {})",
                known(domain.collections.keys())
            ));
            continue;
        };
        let fields = match &collection.fields {
            Ok(fields) => fields,
            Err(err) => {
                errors.push(format!("{at}: {err}"));
                continue;
            }
        };
        if entry.is_empty() {
            errors.push(format!(
                "{at} declares nothing: remove it with `solverforge destroy semantics {plural}`"
            ));
        }
        if let Some(place) = &entry.place {
            check_place(
                &format!("{at}.place"),
                place,
                collection,
                fields,
                semantics,
                domain,
                &mut errors,
            );
        }
        for (role, place) in [
            ("start_place", &entry.start_place),
            ("end_place", &entry.end_place),
        ] {
            let Some(place) = place else { continue };
            let role_at = format!("{at}.{role}");
            if !collection.entity || collection.lists.is_empty() {
                errors.push(format!(
                    "{role_at}: only an entity that owns a list variable starts or ends a sequence; {} owns none",
                    collection.item_type
                ));
            }
            check_place(
                &role_at,
                place,
                collection,
                fields,
                semantics,
                domain,
                &mut errors,
            );
        }
        if let Some(time) = &entry.time {
            check_time(&format!("{at}.time"), time, collection, fields, &mut errors);
        }
        if let Some(late) = &entry.late {
            if !domain.constraints.contains(late) {
                errors.push(format!(
                    "{at}.late: no constraint '{late}' (known: {})",
                    known(domain.constraints.iter())
                ));
            }
        }
    }
    errors
}

fn known<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let names: Vec<&str> = names.map(String::as_str).collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

fn field<'a>(
    at: &str,
    collection: &Collection,
    fields: &'a [DomainField],
    name: &str,
    accepted: &[&str],
    what: &str,
    errors: &mut Vec<String>,
) -> Option<&'a DomainField> {
    let Some(found) = fields.iter().find(|f| f.name == name) else {
        errors.push(format!(
            "{at}: {} has no field '{name}'",
            collection.item_type
        ));
        return None;
    };
    if !accepted.contains(&found.ty.as_str()) {
        errors.push(format!(
            "{at}: {}.{name} is {}{}{}; {what} must be one of {}",
            collection.item_type,
            if found.optional { "Option<" } else { "" },
            found.ty,
            if found.optional { ">" } else { "" },
            accepted.join(", ")
        ));
        return None;
    }
    Some(found)
}

fn check_place(
    at: &str,
    place: &Place,
    collection: &Collection,
    fields: &[DomainField],
    semantics: &BTreeMap<String, CollectionSemantics>,
    domain: &DomainView,
    errors: &mut Vec<String>,
) {
    match place {
        Place::Coordinates(c) => {
            field(
                at,
                collection,
                fields,
                &c.lat,
                COORDINATE_TYPES,
                "a latitude",
                errors,
            );
            field(
                at,
                collection,
                fields,
                &c.lon,
                COORDINATE_TYPES,
                "a longitude",
                errors,
            );
        }
        Place::Reference(r) => {
            let Some(target) = domain.collections.get(&r.collection) else {
                errors.push(format!(
                    "{at}: no fact or entity collection named '{}' (known: {})",
                    r.collection,
                    known(domain.collections.keys())
                ));
                return;
            };
            match semantics.get(&r.collection).and_then(|s| s.place.as_ref()) {
                Some(Place::Coordinates(_)) => {}
                Some(Place::Reference(_)) => errors.push(format!(
                    "{at}: semantics.{}.place is itself a reference; a reference must reach coordinates in one step",
                    r.collection
                )),
                None => errors.push(format!(
                    "{at}: semantics.{}.place is not declared; declare its coordinates first",
                    r.collection
                )),
            }
            let id_type = target
                .fields
                .as_ref()
                .ok()
                .and_then(|f| f.iter().find(|f| f.planning_id))
                .map(|f| f.ty.clone());
            let mut accepted: Vec<&str> = INDEX_TYPES.to_vec();
            if let Some(id) = id_type.as_deref() {
                if !accepted.contains(&id) {
                    accepted.push(id);
                }
            }
            field(
                at,
                collection,
                fields,
                &r.via,
                &accepted,
                &format!(
                    "a reference to {} (its index{})",
                    target.item_type,
                    if id_type.is_some() {
                        " or #[planning_id]"
                    } else {
                        ""
                    }
                ),
                errors,
            );
        }
    }
}

fn check_time(
    at: &str,
    time: &Time,
    collection: &Collection,
    fields: &[DomainField],
    errors: &mut Vec<String>,
) {
    if time.arrival.is_none() && time.start.is_none() {
        errors.push(format!("{at}: declare `arrival` or `start`"));
    }
    if time.end.is_some() && time.duration.is_some() {
        errors.push(format!("{at}: declare `end` or `duration`, not both"));
    }
    if time.unit == TimeUnit::Datetime && time.epoch.is_some() {
        errors.push(format!(
            "{at}: `epoch` applies to seconds and minutes; datetime values carry their own date"
        ));
    }
    let instants: &[&str] = match time.unit {
        TimeUnit::Datetime => DATETIME_TYPES,
        TimeUnit::Seconds | TimeUnit::Minutes => NUMBER_TYPES,
    };
    for (role, name) in [
        ("arrival", &time.arrival),
        ("start", &time.start),
        ("end", &time.end),
    ] {
        if let Some(name) = name {
            field(
                at,
                collection,
                fields,
                name,
                instants,
                &format!("{role} ({:?})", time.unit).to_lowercase(),
                errors,
            );
        }
    }
    if let Some(name) = &time.duration {
        let what = match time.unit {
            TimeUnit::Datetime => "a duration (whole seconds)",
            TimeUnit::Seconds => "a duration (seconds)",
            TimeUnit::Minutes => "a duration (minutes)",
        };
        field(at, collection, fields, name, NUMBER_TYPES, what, errors);
    }
}

/// Collections a semantics section refers to, other than its own key.
pub(crate) fn references(
    semantics: &BTreeMap<String, CollectionSemantics>,
    plural: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    for (owner, entry) in semantics {
        for (role, place) in [
            ("place", &entry.place),
            ("start_place", &entry.start_place),
            ("end_place", &entry.end_place),
        ] {
            if let Some(Place::Reference(r)) = place {
                if r.collection == plural {
                    out.push(format!("semantics.{owner}.{role}"));
                }
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "semantics_tests.rs"]
mod tests;

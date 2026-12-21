//! `--field name:Type` handling shared by `generate fact` and `generate entity`.
//!
//! Generated domain files only import serde and the SolverForge prelude, so any
//! other type a user names in a `--field` must be resolved here: well-known std
//! collection and chrono types get `use` lines (and chrono gets a dependency),
//! and remaining bare type names are imported from the domain module.

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::{CliError, CliResult};

/// chrono release written into a generated `Cargo.toml` the first time a field
/// uses a chrono type; SolverForge itself does not depend on chrono.
pub(crate) const CHRONO_DEPENDENCY: &str = r#"{ version = "0.4.45", features = ["serde"] }"#;

const STD_COLLECTION_TYPES: &[&str] = &["BTreeMap", "BTreeSet", "HashMap", "HashSet", "VecDeque"];

const CHRONO_TYPES: &[&str] = &[
    "DateTime",
    "Duration",
    "NaiveDate",
    "NaiveDateTime",
    "NaiveTime",
    "Utc",
    "Weekday",
];

/// Names in scope without an import: primitives, the std prelude, and the
/// score types re-exported by `solverforge::prelude`.
const IN_SCOPE_TYPES: &[&str] = &[
    "bool",
    "char",
    "str",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "f32",
    "f64",
    "String",
    "Vec",
    "Option",
    "Box",
    "Result",
    "HardSoftScore",
    "HardSoftDecimalScore",
    "HardMediumSoftScore",
    "SoftScore",
    "BendableScore",
    "dyn",
    "mut",
    "const",
];

/// Rejects `--field` names that collide with a field the generator always
/// writes (`builtins`) or with an earlier `--field`; either collision would
/// emit a struct with a duplicated field that cannot compile.
pub(crate) fn reject_duplicate_fields(
    kind: &str,
    fields: &[(String, String)],
    builtins: &[&str],
) -> CliResult {
    let mut seen = BTreeSet::new();
    for (name, _) in fields {
        if builtins.contains(&name.as_str()) {
            return Err(CliError::with_hint(
                format!("--field '{name}' duplicates the built-in '{name}' field that generate {kind} already writes"),
                format!(
                    "drop --field {name}:...; generate {kind} already declares {}",
                    builtins
                        .iter()
                        .map(|builtin| format!("'{builtin}'"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
        if !seen.insert(name.as_str()) {
            return Err(CliError::general(format!(
                "--field '{name}' is given more than once"
            )));
        }
    }
    Ok(())
}

/// Rejects float `--field` types on a fact or entity: `#[problem_fact]`
/// derives `Eq` and `#[planning_entity]` derives `Eq` and `Hash`, which
/// `f32`/`f64` do not implement, so the generated struct could never compile.
pub(crate) fn reject_float_fields(kind: &str, fields: &[(String, String)]) -> CliResult {
    for (name, ty) in fields {
        let float = ty
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| word == "f32" || word == "f64");
        if float {
            return Err(CliError::with_hint(
                format!(
                    "--field '{name}:{ty}' holds a float, and a {kind} derives Eq, which f32/f64 do not implement"
                ),
                "store it as an integer in a fixed unit: coordinates in microdegrees (lat:i64 = degrees × 1,000,000), durations in seconds or minutes, loads in the smallest whole unit",
            ));
        }
    }
    Ok(())
}

/// Bare (unqualified) type names referenced by a field type, in source order.
/// Path-qualified segments such as `chrono::NaiveDate` and lifetimes are
/// skipped because they need no import.
fn bare_type_names(ty: &str) -> Vec<String> {
    let chars: Vec<char> = ty.chars().collect();
    let mut names = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let preceded_by_path = start >= 2 && chars[start - 1] == ':' && chars[start - 2] == ':';
            let preceded_by_lifetime = start >= 1 && chars[start - 1] == '\'';
            let followed_by_path = i + 1 < chars.len() && chars[i] == ':' && chars[i + 1] == ':';
            if !preceded_by_path && !preceded_by_lifetime && !followed_by_path {
                names.push(chars[start..i].iter().collect());
            }
        } else {
            i += 1;
        }
    }
    names
}

fn referenced_types(fields: &[(String, String)]) -> BTreeSet<String> {
    fields
        .iter()
        .flat_map(|(_, ty)| bare_type_names(ty))
        .collect()
}

/// Whether any field names a chrono type, so the app needs the chrono crate.
pub(crate) fn uses_chrono(fields: &[(String, String)]) -> bool {
    fields.iter().any(|(_, ty)| {
        ty.contains("chrono::")
            || bare_type_names(ty)
                .iter()
                .any(|name| CHRONO_TYPES.contains(&name.as_str()))
    })
}

/// Bare type names that are neither in scope nor well-known std/chrono types;
/// the generator imports them from the domain module.
pub(crate) fn domain_type_names(fields: &[(String, String)], own_type: &str) -> Vec<String> {
    referenced_types(fields)
        .into_iter()
        .filter(|name| {
            name != own_type
                && !IN_SCOPE_TYPES.contains(&name.as_str())
                && !STD_COLLECTION_TYPES.contains(&name.as_str())
                && !CHRONO_TYPES.contains(&name.as_str())
        })
        .collect()
}

/// `use` lines (each newline-terminated) that bring every field type into
/// scope for the generated domain file.
pub(crate) fn field_type_imports(fields: &[(String, String)], own_type: &str) -> String {
    let referenced = referenced_types(fields);
    let pick = |known: &[&str]| -> Vec<String> {
        known
            .iter()
            .filter(|name| referenced.contains(**name))
            .map(|name| name.to_string())
            .collect()
    };
    let mut imports = String::new();
    for (path, names) in [
        ("std::collections", pick(STD_COLLECTION_TYPES)),
        ("chrono", pick(CHRONO_TYPES)),
    ] {
        match names.as_slice() {
            [] => {}
            [single] => imports.push_str(&format!("use {path}::{single};\n")),
            many => imports.push_str(&format!("use {path}::{{{}}};\n", many.join(", "))),
        }
    }
    for name in domain_type_names(fields, own_type) {
        imports.push_str(&format!("use super::{name};\n"));
    }
    imports
}

/// Domain type names from `fields` that no file under `domain_dir` declares.
pub(crate) fn undefined_domain_types(
    fields: &[(String, String)],
    own_type: &str,
    domain_dir: &Path,
) -> Vec<String> {
    let sources: Vec<String> = std::fs::read_dir(domain_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect();
    domain_type_names(fields, own_type)
        .into_iter()
        .filter(|name| !sources.iter().any(|src| declares_type(src, name)))
        .collect()
}

fn declares_type(src: &str, name: &str) -> bool {
    src.lines().any(|line| {
        let mut words = line
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|word| !word.is_empty());
        while let Some(word) = words.next() {
            if matches!(word, "struct" | "enum" | "type" | "trait" | "union") {
                return words.next() == Some(name);
            }
        }
        false
    })
}

/// Warning printed after generation for each type that does not exist yet.
pub(crate) fn undefined_type_warning(name: &str) -> String {
    format!(
        "type '{name}' is not defined in src/domain and is not a known std/chrono type; \
the project will not compile until it is defined. Define `{name}` in a file under src/domain \
(for example `#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)] \
pub struct {name} {{ ... }}`) and \
export it inside the `@solverforge:begin domain-exports` block of src/domain/mod.rs \
(`mod <file>;` plus `pub use <file>::{name};`)"
    )
}

/// A concrete value for well-known field types that do not implement
/// `Default`, where `Default::default()` would not compile.
pub(crate) fn non_default_value(ty: &str) -> Option<&'static str> {
    match ty
        .trim()
        .trim_start_matches("::")
        .trim_start_matches("chrono::")
    {
        "Weekday" => Some("chrono::Weekday::Mon"),
        "Utc" => Some("chrono::Utc"),
        _ => None,
    }
}

/// Returns the rewritten `Cargo.toml` when `chrono` must be added, or `None`
/// when the manifest already declares it.
pub(crate) fn add_chrono_dependency(cargo_toml: &str) -> Result<Option<String>, String> {
    let mut doc: toml_edit::DocumentMut = cargo_toml
        .parse()
        .map_err(|err| format!("failed to parse Cargo.toml: {err}"))?;
    let deps = doc
        .get_mut("dependencies")
        .and_then(|item| item.as_table_like_mut())
        .ok_or_else(|| "Cargo.toml has no [dependencies] table".to_string())?;
    if deps.contains_key("chrono") {
        return Ok(None);
    }
    let value: toml_edit::Value = CHRONO_DEPENDENCY
        .parse()
        .map_err(|err| format!("invalid chrono dependency spec: {err}"))?;
    deps.insert("chrono", toml_edit::Item::Value(value));
    Ok(Some(doc.to_string()))
}

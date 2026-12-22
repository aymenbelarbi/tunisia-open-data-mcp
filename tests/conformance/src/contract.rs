//! What changed in the golden contract record since a release, and whether the changelog
//! says so (#202).
//!
//! `golden/tool-schemas/<binary>.json` holds every tool as served; `golden/instructions/`
//! holds what a server tells a model before the first call (#201). Comparing the record at
//! the last release with the record now says which tools and arguments were removed, which
//! changed type, which became required and which were marked deprecated. The convention in
//! `docs/01-program/COMPATIBILITY.md` (§ Deprecation convention) says what each of those owes
//! the reader: a `Breaking` or `Deprecated` entry in `CHANGELOG.md` that names the item.
//!
//! This module is the comparison and the entry check, with no git and no shell in it, so a
//! test can hand it two directories and a changelog. `scripts/check-contract-change.sh`
//! finds the baseline and runs the `contract-diff` binary over it.
//!
//! # The entry format that is checked
//!
//! ```text
//! ### Breaking — `old_tool` removed from `tn-opendata-mcp` (#123)
//!
//! Removed `old_tool` from `tn-opendata-mcp`. Use `new_tool` instead; argument `q` is now `query`.
//! ```
//!
//! The heading starts `### Breaking` or `### Deprecated`; the section names the binary and the
//! item in backticks (a tool `name`, an argument `tool.argument`, an output field
//! `tool.field`), and says what replaces it (`Use `name``) or that nothing does
//! (`No replacement`). That is a stable format a script can read; it is not a proof that the
//! note is right, only that one exists.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

/// One property of a tool's input or output schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The JSON Schema `type`, written as it appears (`"string"`, `["string","null"]`).
    pub ty: String,
    /// The property's description, which carries a deprecation marker when it has one.
    pub description: String,
}

/// One tool as the record holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolRecord {
    /// The tool's description.
    pub description: String,
    /// Input properties by dotted path (`a.b`, `list[]`).
    pub inputs: BTreeMap<String, Field>,
    /// Input properties the schema requires, top level.
    pub required: BTreeSet<String>,
    /// Output properties by dotted path.
    pub outputs: BTreeMap<String, Field>,
    /// Only the name is known (an older record kept names and nothing else).
    pub names_only: bool,
}

/// A whole contract record: tools per binary, and instructions per binary.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// `binary -> tool name -> record`.
    pub tools: BTreeMap<String, BTreeMap<String, ToolRecord>>,
    /// `binary -> instructions text`.
    pub instructions: BTreeMap<String, String>,
}

/// What kind of change a difference is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A tool is gone from a binary.
    ToolRemoved,
    /// A tool is new in a binary.
    ToolAdded,
    /// An input argument is gone.
    InputRemoved,
    /// An output field is gone.
    OutputRemoved,
    /// An argument or output field changed type.
    TypeChanged,
    /// An argument's type gained `null` and lost nothing, so every call that was valid
    /// still is. A required argument made optional reads this way.
    InputWidened,
    /// An argument that was optional is now required.
    NowRequired,
    /// A description now starts with the deprecation marker.
    Deprecated,
    /// A description starts with `DEPRECATED` but not in the convention's form.
    MalformedMarker,
    /// A description was reworded.
    DescriptionChanged,
    /// A server's instructions were reworded.
    InstructionsChanged,
}

/// One difference between the baseline and the current record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What kind.
    pub kind: Kind,
    /// The binary.
    pub binary: String,
    /// The tool, or empty for an instructions change.
    pub tool: String,
    /// The argument or field path, or empty.
    pub path: String,
    /// For a removal: whether the baseline already carried the deprecation marker.
    pub was_deprecated: bool,
}

impl Change {
    /// The heading kind the changelog must carry for this change, if it needs an entry.
    #[must_use]
    pub fn needs_entry(&self) -> Option<&'static str> {
        match self.kind {
            Kind::ToolRemoved
            | Kind::InputRemoved
            | Kind::OutputRemoved
            | Kind::TypeChanged
            | Kind::NowRequired => Some("breaking"),
            Kind::Deprecated => Some("deprecated"),
            _ => None,
        }
    }

    /// The item as the entry must write it, in backticks.
    #[must_use]
    pub fn item(&self) -> String {
        if self.path.is_empty() {
            self.tool.clone()
        } else {
            format!("{}.{}", self.tool, self.path)
        }
    }

    /// One line for a report.
    #[must_use]
    pub fn describe(&self) -> String {
        let what = match self.kind {
            Kind::ToolRemoved => "tool removed",
            Kind::ToolAdded => "tool added",
            Kind::InputRemoved => "argument removed",
            Kind::OutputRemoved => "output field removed",
            Kind::TypeChanged => "type changed",
            Kind::InputWidened => "argument type widened",
            Kind::NowRequired => "argument now required",
            Kind::Deprecated => "marked deprecated",
            Kind::MalformedMarker => "malformed deprecation marker",
            Kind::DescriptionChanged => "description reworded",
            Kind::InstructionsChanged => "instructions reworded",
        };
        if self.tool.is_empty() {
            format!("{what}: `{}`", self.binary)
        } else {
            format!("{what}: `{}` in `{}`", self.item(), self.binary)
        }
    }
}

/// Whether a description opens with the deprecation marker.
#[must_use]
pub fn is_deprecated(description: &str) -> bool {
    description.trim_start().starts_with("DEPRECATED")
}

/// Whether a description that opens with the marker does so in the convention's form:
/// `DEPRECATED since <major.minor.patch>: use <name>.` where `<name>` is a snake_case tool or
/// argument name, or `DEPRECATED since <version>: no replacement.`
#[must_use]
pub fn marker_is_well_formed(description: &str) -> bool {
    let Some(rest) = description.trim_start().strip_prefix("DEPRECATED since ") else {
        return false;
    };
    let Some((version, rest)) = rest.split_once(": ") else {
        return false;
    };
    let numeric = version.split('.').count() == 3
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    if !numeric {
        return false;
    }
    if rest.starts_with("no replacement.") {
        return true;
    }
    let Some(name) = rest.strip_prefix("use ") else {
        return false;
    };
    let name = name.split('.').next().unwrap_or_default();
    let name = name.trim_matches('`');
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn type_of(node: &Value) -> String {
    node.get("type").map_or_else(
        || {
            ["$ref", "enum", "anyOf", "oneOf", "allOf"]
                .iter()
                .find(|k| node.get(**k).is_some())
                .map_or_else(|| "any".to_owned(), |k| (*k).to_owned())
        },
        Value::to_string,
    )
}

/// The type names of a `type` keyword as [`type_of`] wrote it: one name or a list of names.
/// `None` for a keyword that is not a `type` (`anyOf`, `$ref`, ...).
fn type_names(ty: &str) -> Option<BTreeSet<String>> {
    match serde_json::from_str::<Value>(ty).ok()? {
        Value::String(name) => Some(BTreeSet::from([name])),
        Value::Array(names) => names
            .into_iter()
            .map(|name| name.as_str().map(str::to_owned))
            .collect(),
        _ => None,
    }
}

/// Whether `new` is `old` plus `null` and nothing else.
fn only_gained_null(old: &str, new: &str) -> bool {
    let (Some(old), Some(mut new)) = (type_names(old), type_names(new)) else {
        return false;
    };
    !old.contains("null") && new.remove("null") && new == old
}

/// Every property under `node`, by dotted path.
fn collect(node: &Value, prefix: &str, out: &mut BTreeMap<String, Field>) {
    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}.{name}")
            };
            out.insert(
                path.clone(),
                Field {
                    ty: type_of(property),
                    description: property
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                },
            );
            collect(property, &path, out);
        }
    }
    if let Some(items) = node.get("items") {
        collect(items, &format!("{prefix}[]"), out);
    }
    for key in ["anyOf", "oneOf", "allOf"] {
        if let Some(branches) = node.get(key).and_then(Value::as_array) {
            for branch in branches {
                collect(branch, prefix, out);
            }
        }
    }
}

impl Snapshot {
    /// Read a `golden/` directory: `tool-schemas/*.json`, `instructions/*.txt`, and, for a
    /// binary with no schema file, the names in `single-portal-surface.txt` and
    /// `tool-surface.txt`.
    ///
    /// # Errors
    ///
    /// A message when a schema file is not a list of tools.
    pub fn from_dir(golden: &Path) -> Result<Self, String> {
        let mut snapshot = Self::default();
        if let Ok(entries) = std::fs::read_dir(golden.join("tool-schemas")) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "json") {
                    continue;
                }
                let binary = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                let list: Value = serde_json::from_str(&text)
                    .map_err(|e| format!("{}: not JSON: {e}", path.display()))?;
                let tools = list
                    .as_array()
                    .ok_or_else(|| format!("{}: not a list of tools", path.display()))?;
                let mut records = BTreeMap::new();
                for tool in tools {
                    let name = tool
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or_else(|| format!("{}: a tool has no name", path.display()))?;
                    let mut record = ToolRecord {
                        description: tool
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        ..ToolRecord::default()
                    };
                    if let Some(input) = tool.get("inputSchema") {
                        collect(input, "", &mut record.inputs);
                        record.required = input
                            .get("required")
                            .and_then(Value::as_array)
                            .map(|r| {
                                r.iter()
                                    .filter_map(Value::as_str)
                                    .map(str::to_owned)
                                    .collect()
                            })
                            .unwrap_or_default();
                    }
                    if let Some(output) = tool.get("outputSchema") {
                        collect(output, "", &mut record.outputs);
                    }
                    records.insert(name.to_owned(), record);
                }
                snapshot.tools.insert(binary, records);
            }
        }
        // Names, for a binary the schema directory does not hold: before #201 the four
        // single-portal binaries were pinned by name only.
        for file in ["tool-surface.txt", "single-portal-surface.txt"] {
            let Ok(text) = std::fs::read_to_string(golden.join(file)) else {
                continue;
            };
            for line in text.lines().map(str::trim) {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((binary, tool)) = line.split_once(' ') {
                    if snapshot.tools.contains_key(binary) && !file.starts_with("single") {
                        continue;
                    }
                    let known_whole = snapshot
                        .tools
                        .get(binary)
                        .is_some_and(|tools| tools.values().any(|t| !t.names_only));
                    if known_whole {
                        continue;
                    }
                    snapshot.tools.entry(binary.to_owned()).or_default().insert(
                        tool.to_owned(),
                        ToolRecord {
                            names_only: true,
                            ..ToolRecord::default()
                        },
                    );
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir(golden.join("instructions")) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "txt") {
                    continue;
                }
                let binary = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if let Ok(text) = std::fs::read_to_string(&path) {
                    snapshot.instructions.insert(binary, text);
                }
            }
        }
        Ok(snapshot)
    }
}

/// Every difference between `baseline` and `current`, in a stable order.
#[must_use]
pub fn compare(baseline: &Snapshot, current: &Snapshot) -> Vec<Change> {
    let mut changes = Vec::new();
    let change = |kind, binary: &str, tool: &str, path: &str, was_deprecated| Change {
        kind,
        binary: binary.to_owned(),
        tool: tool.to_owned(),
        path: path.to_owned(),
        was_deprecated,
    };
    for (binary, old_tools) in &baseline.tools {
        let Some(new_tools) = current.tools.get(binary) else {
            for (tool, old) in old_tools {
                changes.push(change(
                    Kind::ToolRemoved,
                    binary,
                    tool,
                    "",
                    is_deprecated(&old.description),
                ));
            }
            continue;
        };
        for (tool, old) in old_tools {
            let Some(new) = new_tools.get(tool) else {
                changes.push(change(
                    Kind::ToolRemoved,
                    binary,
                    tool,
                    "",
                    is_deprecated(&old.description),
                ));
                continue;
            };
            if old.names_only || new.names_only {
                continue;
            }
            for (path, old_field) in &old.inputs {
                match new.inputs.get(path) {
                    None => changes.push(change(
                        Kind::InputRemoved,
                        binary,
                        tool,
                        path,
                        is_deprecated(&old_field.description),
                    )),
                    Some(new_field) if new_field.ty != old_field.ty => {
                        // An input that also accepts `null` refuses nothing it accepted
                        // before. An output is not treated this way: a field that may now
                        // be null is a weaker promise to the caller.
                        let kind = if only_gained_null(&old_field.ty, &new_field.ty) {
                            Kind::InputWidened
                        } else {
                            Kind::TypeChanged
                        };
                        changes.push(change(kind, binary, tool, path, false));
                    }
                    Some(_) => {}
                }
            }
            for path in new.required.difference(&old.required) {
                // A property that did not exist is a new required input, which is breaking
                // for the same reason: an existing call lacks it.
                changes.push(change(Kind::NowRequired, binary, tool, path, false));
            }
            for (path, old_field) in &old.outputs {
                match new.outputs.get(path) {
                    None => changes.push(change(Kind::OutputRemoved, binary, tool, path, false)),
                    Some(new_field) if new_field.ty != old_field.ty => {
                        changes.push(change(Kind::TypeChanged, binary, tool, path, false));
                    }
                    Some(_) => {}
                }
            }
            if is_deprecated(&new.description) && !is_deprecated(&old.description) {
                changes.push(change(Kind::Deprecated, binary, tool, "", false));
            }
            if new.description != old.description {
                changes.push(change(Kind::DescriptionChanged, binary, tool, "", false));
            }
        }
        for tool in new_tools.keys().filter(|t| !old_tools.contains_key(*t)) {
            changes.push(change(Kind::ToolAdded, binary, tool, "", false));
        }
    }
    for (binary, new_tools) in &current.tools {
        if !baseline.tools.contains_key(binary) {
            for tool in new_tools.keys() {
                changes.push(change(Kind::ToolAdded, binary, tool, "", false));
            }
        }
    }
    for (binary, new_text) in &current.instructions {
        if baseline
            .instructions
            .get(binary)
            .is_some_and(|old| old != new_text)
        {
            changes.push(change(Kind::InstructionsChanged, binary, "", "", false));
        }
    }
    changes
}

/// Every tool or argument description in `snapshot` that opens with `DEPRECATED` and is not
/// in the convention's form.
#[must_use]
pub fn malformed_markers(snapshot: &Snapshot) -> Vec<Change> {
    let mut found = Vec::new();
    for (binary, tools) in &snapshot.tools {
        for (tool, record) in tools {
            if is_deprecated(&record.description) && !marker_is_well_formed(&record.description) {
                found.push(Change {
                    kind: Kind::MalformedMarker,
                    binary: binary.clone(),
                    tool: tool.clone(),
                    path: String::new(),
                    was_deprecated: false,
                });
            }
            for (path, field) in record.inputs.iter().chain(&record.outputs) {
                if is_deprecated(&field.description) && !marker_is_well_formed(&field.description) {
                    found.push(Change {
                        kind: Kind::MalformedMarker,
                        binary: binary.clone(),
                        tool: tool.clone(),
                        path: path.clone(),
                        was_deprecated: false,
                    });
                }
            }
        }
    }
    found
}

/// One `###` section of a changelog.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The first word of the heading, lowercased (`breaking`, `deprecated`, `added`, ...).
    pub kind: String,
    /// The whole section, heading included.
    pub text: String,
}

/// The `###` sections of `changelog`.
#[must_use]
pub fn entries(changelog: &str) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    for line in changelog.lines() {
        if let Some(heading) = line.strip_prefix("### ") {
            let kind = heading
                .split(|c: char| !c.is_alphabetic())
                .next()
                .unwrap_or_default()
                .to_lowercase();
            found.push(Entry {
                kind,
                text: format!("{line}\n"),
            });
        } else if line.starts_with("## ") {
            // A new version heading ends the section before it.
            found.push(Entry {
                kind: String::new(),
                text: String::new(),
            });
        } else if let Some(last) = found.last_mut() {
            last.text.push_str(line);
            last.text.push('\n');
        }
    }
    found
}

/// Whether some entry satisfies `change`: the right heading kind, the binary and the item
/// in backticks, and a statement of what replaces it.
#[must_use]
pub fn is_noted(change: &Change, entries: &[Entry]) -> bool {
    let Some(kind) = change.needs_entry() else {
        return true;
    };
    let binary = format!("`{}`", change.binary);
    let item = format!("`{}`", change.item());
    entries.iter().any(|entry| {
        let lower = entry.text.to_lowercase();
        entry.kind == kind
            && entry.text.contains(&binary)
            && entry.text.contains(&item)
            && (lower.contains("use `") || lower.contains("no replacement"))
    })
}

/// The verdict of one comparison.
#[derive(Debug, Default)]
pub struct Report {
    /// Every difference found, for the reader.
    pub changes: Vec<Change>,
    /// Each reason the check fails, written for the person who must fix it.
    pub problems: Vec<String>,
}

/// Compare, and decide whether the changelog owes anything it does not have.
#[must_use]
pub fn check(baseline: &Snapshot, current: &Snapshot, changelog: &str) -> Report {
    let entries = entries(changelog);
    let changes = compare(baseline, current);
    let mut problems = Vec::new();
    for found in changes.iter().chain(&malformed_markers(current)) {
        if found.kind == Kind::MalformedMarker {
            problems.push(format!(
                "{}: a deprecation marker must read `DEPRECATED since <major.minor.patch>: use <name>.` \
                 or `DEPRECATED since <version>: no replacement.`",
                found.describe()
            ));
            continue;
        }
        if found.kind == Kind::ToolRemoved && !found.was_deprecated {
            problems.push(format!(
                "{}: it was not marked deprecated in the release it is compared with, so no \
                 release carried both the old and the new; mark it `DEPRECATED since <version>: \
                 use <name>.` and remove it in a later release",
                found.describe()
            ));
        }
        if let Some(kind) = found.needs_entry().filter(|_| !is_noted(found, &entries)) {
            problems.push(format!(
                    "{}: CHANGELOG.md has no `### {}` entry naming `{}` and `{}` and saying what replaces it \
                     (`Use `<name>`` or `No replacement`)",
                    found.describe(),
                    if kind == "breaking" { "Breaking" } else { "Deprecated" },
                    found.binary,
                    found.item(),
            ));
        }
    }
    Report { changes, problems }
}

#[cfg(test)]
mod tests {
    use super::{
        Change, Field, Kind, Snapshot, ToolRecord, compare, entries, is_noted,
        marker_is_well_formed, only_gained_null,
    };
    use std::collections::BTreeMap;

    fn one_tool(input: &str, output: &str, required: &[&str]) -> Snapshot {
        let field = |ty: &str| Field {
            ty: ty.to_owned(),
            description: String::new(),
        };
        let tool = ToolRecord {
            description: "Does a thing.".to_owned(),
            inputs: BTreeMap::from([("q".to_owned(), field(input))]),
            required: required.iter().map(|name| (*name).to_owned()).collect(),
            outputs: BTreeMap::from([("data.value".to_owned(), field(output))]),
            names_only: false,
        };
        Snapshot {
            tools: BTreeMap::from([(
                "tn-a-mcp".to_owned(),
                BTreeMap::from([("a_tool".to_owned(), tool)]),
            )]),
            instructions: BTreeMap::new(),
        }
    }

    #[test]
    fn an_argument_made_optional_is_a_widening_and_needs_no_entry() {
        let before = one_tool(r#""string""#, r#""string""#, &["q"]);
        let after = one_tool(r#"["string","null"]"#, r#""string""#, &[]);
        let changes = compare(&before, &after);
        assert_eq!(changes.len(), 1, "{changes:?}");
        let change = changes.first().expect("one change");
        assert_eq!(change.kind, Kind::InputWidened);
        assert_eq!(change.needs_entry(), None);
        assert_eq!(
            change.describe(),
            "argument type widened: `a_tool.q` in `tn-a-mcp`"
        );
    }

    #[test]
    fn an_output_that_may_now_be_null_and_an_input_of_another_type_stay_breaking() {
        let before = one_tool(r#""string""#, r#""string""#, &[]);
        let nullable_output = one_tool(r#""string""#, r#"["string","null"]"#, &[]);
        let retyped_input = one_tool(r#"["integer","null"]"#, r#""string""#, &[]);
        let narrowed_input = one_tool(r#""string""#, r#""string""#, &[]);
        for after in [&nullable_output, &retyped_input] {
            let changes = compare(&before, after);
            assert_eq!(changes.len(), 1, "{changes:?}");
            let change = changes.first().expect("one change");
            assert_eq!(change.kind, Kind::TypeChanged);
            assert_eq!(change.needs_entry(), Some("breaking"));
        }
        // Losing `null` is a narrowing: a call that sent null is now refused.
        let changes = compare(
            &one_tool(r#"["string","null"]"#, r#""string""#, &[]),
            &narrowed_input,
        );
        assert_eq!(
            changes.first().map(|change| &change.kind),
            Some(&Kind::TypeChanged)
        );
    }

    #[test]
    fn only_a_type_that_gains_null_and_keeps_the_rest_is_a_widening() {
        assert!(only_gained_null(r#""string""#, r#"["string","null"]"#));
        assert!(only_gained_null(
            r#"["string","integer"]"#,
            r#"["integer","null","string"]"#
        ));
        assert!(!only_gained_null(r#""string""#, r#"["integer","null"]"#));
        assert!(!only_gained_null(
            r#"["string","null"]"#,
            r#"["string","null"]"#
        ));
        assert!(!only_gained_null(
            r#""string""#,
            r#"["string","integer","null"]"#
        ));
        assert!(!only_gained_null("anyOf", r#"["string","null"]"#));
    }

    #[test]
    fn the_marker_has_one_form() {
        assert!(marker_is_well_formed(
            "DEPRECATED since 1.4.0: use find_things. Old text"
        ));
        assert!(marker_is_well_formed(
            "DEPRECATED since 1.4.0: no replacement."
        ));
        assert!(!marker_is_well_formed("DEPRECATED: use find_things."));
        assert!(!marker_is_well_formed(
            "DEPRECATED since 1.4: use find_things."
        ));
        assert!(!marker_is_well_formed(
            "DEPRECATED since 1.4.0: please use Find Things."
        ));
    }

    #[test]
    fn an_entry_must_name_the_binary_and_the_item() {
        let log =
            "### Breaking — gone (#1)\n\nRemoved `old` from `tn-a-mcp`. Use `new`.\n\n## v1.0.0\n";
        let found = entries(log);
        let change = |binary: &str, tool: &str| Change {
            kind: Kind::ToolRemoved,
            binary: binary.into(),
            tool: tool.into(),
            path: String::new(),
            was_deprecated: true,
        };
        assert!(is_noted(&change("tn-a-mcp", "old"), &found));
        assert!(!is_noted(&change("tn-b-mcp", "old"), &found));
        assert!(!is_noted(&change("tn-a-mcp", "other"), &found));
    }
}

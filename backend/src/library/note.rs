//! `note.md`: the normalized description file found in every project.
//!
//! ```markdown
//! ---
//! id: 01938f0e-8a0c-7cc1-b6a5-3c2b9d5e4f10
//! name: V8 engine
//! description: Working scale model of a V8 engine
//! tags: [car, engine]
//! source: https://example.com/v8
//! license: CC-BY-4.0
//! created: 2026-01-01T10:00:00Z
//! updated: 2026-01-02T10:00:00Z
//! ---
//!
//! Free markdown notes...
//! ```
//!
//! Unknown front matter keys are kept as they are when the file is rewritten.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_yaml_ng::Value;

pub const NOTE_FILE: &str = "note.md";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FrontMatter {
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "tag_list")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub license: Option<String>,
    /// Path of the file used as cover, relative to the project folder.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub created: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "scalar")]
    pub updated: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Note {
    pub front: FrontMatter,
    pub body: String,
}

#[derive(Debug, thiserror::Error)]
#[error("invalid front matter in note.md: {0}")]
pub struct NoteError(String);

/// Body written in new projects.
pub const NOTE_TEMPLATE: &str = "\
## Print settings

| Setting      | Value |
| ------------ | ----- |
| Printer      |       |
| Material     |       |
| Nozzle       |       |
| Layer height |       |
| Infill       |       |
| Supports     |       |

## Notes

";

impl Note {
    /// Parses a note. A file without front matter is accepted and its whole
    /// content becomes the body; malformed YAML is an error so that the file
    /// is never rewritten (and user content lost) by mistake.
    pub fn parse(content: &str) -> Result<Self, NoteError> {
        let content = content.strip_prefix('\u{feff}').unwrap_or(content);
        let Some((yaml, body)) = split_front_matter(content) else {
            return Ok(Note {
                front: FrontMatter::default(),
                body: content.to_string(),
            });
        };
        let front: FrontMatter = if yaml.trim().is_empty() {
            FrontMatter::default()
        } else {
            serde_yaml_ng::from_str(yaml).map_err(|e| NoteError(e.to_string()))?
        };
        Ok(Note {
            front,
            body: body.to_string(),
        })
    }

    pub fn render(&self) -> String {
        let yaml = serde_yaml_ng::to_string(&self.front).unwrap_or_default();
        let yaml = if yaml.trim() == "{}" { String::new() } else { yaml };
        let body = self.body.trim_start_matches(['\r', '\n']);
        let mut out = format!("---\n{yaml}---\n");
        if !body.is_empty() {
            out.push('\n');
            out.push_str(body);
            if !body.ends_with('\n') {
                out.push('\n');
            }
        }
        out
    }

    pub fn created_at(&self) -> Option<DateTime<Utc>> {
        self.front.created.as_deref().and_then(parse_date)
    }

    pub fn updated_at(&self) -> Option<DateTime<Utc>> {
        self.front.updated.as_deref().and_then(parse_date)
    }
}

/// Splits `---\n<yaml>\n---\n<body>`. Returns `None` without front matter.
fn split_front_matter(content: &str) -> Option<(&str, &str)> {
    let rest = content
        .strip_prefix("---\r\n")
        .or_else(|| content.strip_prefix("---\n"))?;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == "---" || trimmed == "..." {
            let yaml = &rest[..offset];
            let body = &rest[offset + line.len()..];
            let body = body
                .strip_prefix("\r\n")
                .or_else(|| body.strip_prefix('\n'))
                .unwrap_or(body);
            return Some((yaml, body));
        }
        offset += line.len();
    }
    None
}

/// Accepts RFC 3339 timestamps and plain dates.
pub fn parse_date(s: &str) -> Option<DateTime<Utc>> {
    let s = s.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
        return Some(dt.and_utc());
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|dt| dt.and_utc())
}

pub fn format_date(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn value_to_string(value: Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => Some(s),
        Value::Tagged(tagged) => value_to_string(tagged.value),
        Value::Sequence(_) | Value::Mapping(_) => None,
    }
}

/// Deserializes any YAML scalar as a string (`id: 42`, `created: 2024-01-01`).
fn scalar<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value_to_string(value).filter(|s| !s.trim().is_empty()))
}

/// Accepts `tags: [a, b]`, a YAML list or `tags: a, b`.
fn tag_list<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    let raw: Vec<String> = match value {
        Value::Sequence(items) => items.into_iter().filter_map(value_to_string).collect(),
        other => value_to_string(other)
            .map(|s| s.split(',').map(str::to_string).collect())
            .unwrap_or_default(),
    };
    Ok(crate::text::normalize_tags(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---
id: abc
name: V8 engine
description: Scale model
tags: [Car, engine, car]
printer: Prusa MK4
created: 2024-05-01
---

# Notes

Print with 0.2mm layers.
";

    #[test]
    fn parses_front_matter_and_body() {
        let note = Note::parse(SAMPLE).unwrap();
        assert_eq!(note.front.id.as_deref(), Some("abc"));
        assert_eq!(note.front.name.as_deref(), Some("V8 engine"));
        assert_eq!(note.front.tags, vec!["car", "engine"]);
        assert_eq!(
            note.front.extra.get("printer"),
            Some(&Value::String("Prusa MK4".into()))
        );
        assert_eq!(note.body, "# Notes\n\nPrint with 0.2mm layers.\n");
        assert_eq!(
            note.created_at().map(format_date).as_deref(),
            Some("2024-05-01T00:00:00Z")
        );
    }

    #[test]
    fn render_round_trips_and_keeps_unknown_keys() {
        let note = Note::parse(SAMPLE).unwrap();
        let rendered = note.render();
        assert!(rendered.starts_with("---\nid: abc\nname: V8 engine\n"));
        assert!(rendered.contains("printer: Prusa MK4"));
        assert_eq!(Note::parse(&rendered).unwrap(), note);
    }

    #[test]
    fn accepts_comma_separated_tags_and_scalars() {
        let note = Note::parse("---\nid: 42\ntags: Moteur Électrique, voiture\n---\nbody").unwrap();
        assert_eq!(note.front.id.as_deref(), Some("42"));
        assert_eq!(note.front.tags, vec!["moteur-électrique", "voiture"]);
        assert_eq!(note.body, "body");
    }

    #[test]
    fn file_without_front_matter_is_all_body() {
        let note = Note::parse("# Just notes\n").unwrap();
        assert_eq!(note.front, FrontMatter::default());
        assert_eq!(note.body, "# Just notes\n");
        let note = Note::parse("---\nnot closed").unwrap();
        assert_eq!(note.body, "---\nnot closed");
    }

    #[test]
    fn handles_crlf_bom_and_empty_front_matter() {
        let note = Note::parse("\u{feff}---\r\nname: Win\r\n---\r\nbody\r\n").unwrap();
        assert_eq!(note.front.name.as_deref(), Some("Win"));
        assert_eq!(note.body, "body\r\n");
        let note = Note::parse("---\n---\nbody").unwrap();
        assert_eq!(note.body, "body");
    }

    #[test]
    fn malformed_yaml_is_an_error() {
        assert!(Note::parse("---\nname: [unclosed\n---\n").is_err());
    }

    #[test]
    fn parses_dates() {
        assert!(parse_date("2024-05-01T10:00:00+02:00").is_some());
        assert!(parse_date("2024-05-01 10:00:00").is_some());
        assert!(parse_date("2024-05-01").is_some());
        assert!(parse_date("yesterday").is_none());
    }
}

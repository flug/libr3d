//! Data types returned by the library (REST API and MCP share them).

use chrono::{DateTime, Utc};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::file_kind::FileKind;

/// A project as listed in search results.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ProjectSummary {
    /// Stable identifier, stored in note.md.
    pub id: String,
    /// Folder name, used in URLs.
    pub slug: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub file_count: i64,
    /// Distinct file extensions found in the project.
    pub formats: Vec<String>,
    /// File used as cover picture, if any.
    pub cover_file_id: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A project with its notes and files.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ProjectDetail {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub source_url: Option<String>,
    pub license: Option<String>,
    /// Markdown body of note.md.
    pub notes: String,
    /// Path of the file chosen as cover, relative to the project folder.
    pub cover_path: Option<String>,
    pub cover_file_id: Option<i64>,
    pub files: Vec<FileInfo>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A file inside a project.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct FileInfo {
    pub id: i64,
    /// Path relative to the project folder, e.g. `models/engine-block.stl`.
    pub path: String,
    pub name: String,
    pub extension: String,
    pub kind: FileKind,
    /// Size in bytes.
    pub size: i64,
    pub modified_at: DateTime<Utc>,
    /// Mesh statistics, for formats the server can read.
    pub mesh: Option<MeshInfo>,
    /// True when the server can render a thumbnail of this file.
    pub has_thumbnail: bool,
}

#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
pub struct MeshInfo {
    pub triangles: i64,
    /// Bounding box size in millimetres.
    pub size_x: f64,
    pub size_y: f64,
    pub size_z: f64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TagCount {
    pub name: String,
    pub count: i64,
}

/// A page of results. `next_cursor` is `None` on the last page.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    pub total: i64,
}

#[derive(Debug, Clone, Default, Serialize, JsonSchema)]
pub struct ScanReport {
    pub projects_total: u64,
    pub projects_added: u64,
    pub projects_updated: u64,
    pub projects_removed: u64,
    pub files_indexed: u64,
    pub notes_created: u64,
    pub errors: Vec<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub struct NewProject {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Markdown notes. A template with print settings is used when empty.
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
}

/// Partial update of a project. Absent fields are left unchanged, an empty
/// string clears an optional field.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub struct ProjectPatch {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Replaces all the tags.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// Path of the cover file, relative to the project folder.
    #[serde(default)]
    pub cover_path: Option<String>,
}

//! MCP server: lets AI assistants search, read and add projects and files.
//!
//! Served over Streamable HTTP at `/mcp` by `libr3d serve`, and over stdio by
//! `libr3d mcp`.

use std::sync::Arc;

use base64::Engine as _;
use rmcp::{
    ErrorData as McpError, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{
        CallToolResult, ContentBlock, Implementation, ResourceContents, ServerCapabilities, ServerConfig,
    },
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::Error;
use crate::library::Library;
use crate::library::file_kind::mime_type;
use crate::library::model::{NewProject, ProjectPatch};
use crate::search::{SearchRequest, Sort};
use crate::text;

/// Largest file returned inline by `get_file`.
pub const MAX_INLINE_BYTES: u64 = 25 * 1024 * 1024;

/// Extensions returned as text when they hold valid UTF-8.
const TEXT_EXTENSIONS: &[&str] = &[
    "scad", "gcode", "gco", "g", "obj", "stl", "md", "txt", "svg", "dxf", "json", "ini", "gltf", "fcmacro",
];

const INSTRUCTIONS: &str = "libr3d is a library of 3D printing projects. Each project is a folder \
with a note.md (name, description, tags, markdown notes) and its files, sorted by kind: models/ \
(STL, 3MF, OBJ...), cad/ (OpenSCAD, STEP, Fusion 360...), gcode/ (sliced files), images/ and docs/. \
Use search_projects to find projects (fuzzy text plus filters such as `tags:car,engine`, \
`tags:car|truck`, `#car`, `-tags:wip`, `ext:stl,3mf`), get_project to read one, create_project and \
update_project to write note.md, upload_file to add a file (base64), get_file to read a file and \
get_preview to look at a rendered thumbnail.";

#[derive(Clone)]
pub struct Libr3dMcp {
    library: Arc<Library>,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchParams {
    /// Search query. Free text is matched with typo tolerance on names, tags, descriptions,
    /// file names and notes. Filters: `tags:a,b` (all of), `tags:a|b` (any of), `#tag`,
    /// `-tags:x` (exclude), `ext:stl,3mf` (file formats), `"exact phrase"`.
    /// Leave empty to list projects.
    #[serde(default)]
    pub query: String,
    /// Maximum number of results, 1 to 100 (default 20).
    #[serde(default)]
    pub limit: Option<u32>,
    /// `next_cursor` of a previous call, to read the next page.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Sort order: `relevance` (default when searching text), `updated`, `created` or `name`.
    #[serde(default)]
    pub sort: Option<Sort>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProjectParams {
    /// Project slug (folder name) or id.
    pub project: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateProjectParams {
    /// Project name.
    pub name: String,
    /// One line summary.
    #[serde(default)]
    pub description: Option<String>,
    /// Tags, e.g. ["car", "engine"].
    #[serde(default)]
    pub tags: Vec<String>,
    /// Markdown notes (print settings, instructions...). A template is used when empty.
    #[serde(default)]
    pub notes: Option<String>,
    /// Where the model comes from (Printables, Thingiverse, MakerWorld... URL).
    #[serde(default)]
    pub source_url: Option<String>,
    /// License, e.g. CC-BY-4.0.
    #[serde(default)]
    pub license: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateProjectParams {
    /// Project slug (folder name) or id.
    pub project: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One line summary. An empty string clears it.
    #[serde(default)]
    pub description: Option<String>,
    /// Replaces all the tags.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Tags to add to the current ones.
    #[serde(default)]
    pub add_tags: Vec<String>,
    /// Tags to remove from the current ones.
    #[serde(default)]
    pub remove_tags: Vec<String>,
    /// Replaces the markdown notes.
    #[serde(default)]
    pub notes: Option<String>,
    /// Markdown appended at the end of the notes.
    #[serde(default)]
    pub append_notes: Option<String>,
    /// An empty string clears it.
    #[serde(default)]
    pub source_url: Option<String>,
    /// An empty string clears it.
    #[serde(default)]
    pub license: Option<String>,
    /// Path of the file to use as cover picture (e.g. `images/photo.jpg`).
    #[serde(default)]
    pub cover_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UploadFileParams {
    /// Project slug (folder name) or id.
    pub project: String,
    /// File name with its extension, e.g. `engine block.stl`. It is normalized
    /// (`engine-block.stl`) and stored in the folder of its kind (`models/`).
    pub file_name: String,
    /// File content, base64 encoded.
    pub content_base64: String,
    /// Replace a file with the same name instead of adding a numbered copy.
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetFileParams {
    /// Project slug (folder name) or id.
    pub project: String,
    /// File path inside the project, as listed by get_project (e.g. `cad/engine.scad`).
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PreviewParams {
    /// Project slug (folder name) or id.
    pub project: String,
    /// File to render (STL, 3MF, OBJ or picture). Defaults to the project cover.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListTagsParams {
    /// Only tags starting with this text.
    #[serde(default)]
    pub prefix: Option<String>,
    /// Maximum number of tags (default 100).
    #[serde(default)]
    pub limit: Option<u32>,
}

fn json_result<T: Serialize>(value: &T) -> Result<CallToolResult, McpError> {
    let value = serde_json::to_value(value)
        .map_err(|e| McpError::internal_error(format!("cannot serialize result: {e}"), None))?;
    Ok(CallToolResult::structured(value))
}

/// Errors caused by the request are reported to the model as tool errors so
/// that it can correct itself; internal failures are protocol errors.
fn tool_error(err: Error) -> Result<CallToolResult, McpError> {
    if err.is_internal() {
        tracing::error!(error = %err, "MCP tool failed");
        Err(McpError::internal_error(err.to_string(), None))
    } else {
        Ok(CallToolResult::structured_error(json!({
            "error": { "code": err.code(), "message": err.to_string() }
        })))
    }
}

macro_rules! try_tool {
    ($expr:expr) => {
        match $expr {
            Ok(value) => value,
            Err(err) => return tool_error(err.into()),
        }
    };
}

#[tool_router]
impl Libr3dMcp {
    pub fn new(library: Arc<Library>) -> Self {
        Self {
            library,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Search the 3D printing project library. Returns a page of projects (id, slug, name, tags, formats) and a cursor for the next page.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn search_projects(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> Result<CallToolResult, McpError> {
        let request = SearchRequest {
            query: params.query,
            sort: params.sort,
            cursor: params.cursor,
            limit: Some(params.limit.unwrap_or(20)),
        };
        json_result(&try_tool!(self.library.search(&request).await))
    }

    #[tool(
        description = "Get a project: its note.md metadata, markdown notes and the list of its files (path, kind, size, mesh dimensions in mm).",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_project(
        &self,
        Parameters(params): Parameters<ProjectParams>,
    ) -> Result<CallToolResult, McpError> {
        json_result(&try_tool!(self.library.project(&params.project).await))
    }

    #[tool(
        description = "Create a new project folder with its note.md. Returns the project, including the slug to use with upload_file.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = false)
    )]
    async fn create_project(
        &self,
        Parameters(params): Parameters<CreateProjectParams>,
    ) -> Result<CallToolResult, McpError> {
        let input = NewProject {
            name: params.name,
            description: params.description,
            tags: params.tags,
            notes: params.notes,
            source_url: params.source_url,
            license: params.license,
        };
        json_result(&try_tool!(self.library.create_project(input).await))
    }

    #[tool(
        description = "Update the note.md of a project: name, description, tags (replace, add or remove), notes (replace or append), source URL, license, cover.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn update_project(
        &self,
        Parameters(params): Parameters<UpdateProjectParams>,
    ) -> Result<CallToolResult, McpError> {
        let needs_current =
            !params.add_tags.is_empty() || !params.remove_tags.is_empty() || params.append_notes.is_some();
        let mut tags = params.tags;
        let mut notes = params.notes;
        if needs_current {
            let current = try_tool!(self.library.project(&params.project).await);
            if !params.add_tags.is_empty() || !params.remove_tags.is_empty() {
                let removed: Vec<String> = text::normalize_tags(&params.remove_tags)
                    .iter()
                    .map(|t| text::tag_key(t))
                    .collect();
                let mut list = tags.unwrap_or(current.tags);
                list.extend(params.add_tags);
                list.retain(|t| !removed.contains(&text::tag_key(t)));
                tags = Some(list);
            }
            if let Some(extra) = params.append_notes {
                let mut body = notes.unwrap_or(current.notes);
                if !body.is_empty() && !body.ends_with('\n') {
                    body.push('\n');
                }
                if !body.is_empty() {
                    body.push('\n');
                }
                body.push_str(&extra);
                notes = Some(body);
            }
        }
        let patch = ProjectPatch {
            name: params.name,
            description: params.description,
            tags,
            notes,
            source_url: params.source_url,
            license: params.license,
            cover_path: params.cover_path,
        };
        json_result(&try_tool!(
            self.library.update_project(&params.project, patch).await
        ))
    }

    #[tool(
        description = "Upload a file (base64) into a project. Accepted: meshes (stl, 3mf, obj, ply...), CAD (scad, step, f3d, fcstd...), sliced files (gcode, bgcode...), pictures and documents.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = false)
    )]
    async fn upload_file(
        &self,
        Parameters(params): Parameters<UploadFileParams>,
    ) -> Result<CallToolResult, McpError> {
        let cleaned: String = params.content_base64.split_whitespace().collect();
        let bytes = match base64::engine::general_purpose::STANDARD.decode(cleaned.as_bytes()) {
            Ok(bytes) => bytes,
            Err(err) => {
                return tool_error(Error::bad_request(format!(
                    "content_base64 is not valid base64: {err}"
                )));
            }
        };
        let info = try_tool!(
            self.library
                .add_file_bytes(&params.project, &params.file_name, &bytes, params.overwrite)
                .await
        );
        json_result(&info)
    }

    #[tool(
        description = "Read a file of a project. Text formats (OpenSCAD, G-code, OBJ, ASCII STL, markdown...) are returned as text, other files as a base64 blob.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_file(
        &self,
        Parameters(params): Parameters<GetFileParams>,
    ) -> Result<CallToolResult, McpError> {
        let (info, path) = try_tool!(self.library.file_by_path(&params.project, &params.path).await);
        if info.size as u64 > MAX_INLINE_BYTES {
            return tool_error(Error::bad_request(format!(
                "file is too large to be returned inline ({} bytes, limit {MAX_INLINE_BYTES})",
                info.size
            )));
        }
        let bytes = try_tool!(tokio::fs::read(&path).await);
        let uri = format!("libr3d://projects/{}/{}", params.project, info.path);
        let mime = mime_type(&info.extension);
        let resource = match String::from_utf8(bytes) {
            Ok(text) if TEXT_EXTENSIONS.contains(&info.extension.as_str()) => {
                ResourceContents::text(text, uri).with_mime_type(mime)
            }
            Ok(text) => ResourceContents::blob(
                base64::engine::general_purpose::STANDARD.encode(text.as_bytes()),
                uri,
            )
            .with_mime_type(mime),
            Err(err) => ResourceContents::blob(
                base64::engine::general_purpose::STANDARD.encode(err.as_bytes()),
                uri,
            )
            .with_mime_type(mime),
        };
        let summary = serde_json::to_string(&info).unwrap_or_default();
        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary),
            ContentBlock::resource(resource),
        ]))
    }

    #[tool(
        description = "Render a preview picture of a project (its cover) or of one of its files, to see what a model looks like.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_preview(
        &self,
        Parameters(params): Parameters<PreviewParams>,
    ) -> Result<CallToolResult, McpError> {
        let thumbnail = match &params.path {
            Some(path) => {
                let (info, _) = try_tool!(self.library.file_by_path(&params.project, path).await);
                try_tool!(self.library.thumbnail(info.id).await)
            }
            None => try_tool!(self.library.cover(&params.project).await),
        };
        let Some((file, mime)) = thumbnail else {
            return tool_error(Error::not_found("preview (no picture or STL, 3MF, OBJ file)"));
        };
        let bytes = try_tool!(tokio::fs::read(&file).await);
        Ok(CallToolResult::success(vec![ContentBlock::image(
            base64::engine::general_purpose::STANDARD.encode(bytes),
            mime,
        )]))
    }

    #[tool(
        description = "List the tags of the library with the number of projects using each one.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn list_tags(
        &self,
        Parameters(params): Parameters<ListTagsParams>,
    ) -> Result<CallToolResult, McpError> {
        let tags = try_tool!(
            self.library
                .tags(params.prefix.as_deref(), params.limit.unwrap_or(100))
                .await
        );
        json_result(&json!({ "tags": tags }))
    }

    #[tool(
        description = "Rescan the library folder to index projects and files added or changed outside of libr3d.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn rescan_library(&self) -> Result<CallToolResult, McpError> {
        json_result(&try_tool!(self.library.scan().await))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Libr3dMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("libr3d", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}

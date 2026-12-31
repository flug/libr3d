//! REST API used by the web interface, mounted under `/api`.

use std::sync::Arc;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::error::{Error, Result};
use crate::library::Library;
use crate::library::file_kind::{FileKind, mime_type};
use crate::library::model::{
    FileInfo, NewProject, Page, ProjectDetail, ProjectPatch, ProjectSummary, ScanReport, TagCount,
};
use crate::search::{SearchRequest, Sort};

pub fn router(library: Arc<Library>) -> Router {
    let upload_limit = usize::try_from(library.config().max_upload_bytes).unwrap_or(usize::MAX);
    Router::new()
        .route("/health", get(health))
        .route("/info", get(info))
        .route("/projects", get(search_projects).post(create_project))
        .route(
            "/projects/{project}",
            get(get_project).patch(update_project).delete(delete_project),
        )
        .route(
            "/projects/{project}/files",
            post(upload_files).layer(DefaultBodyLimit::max(upload_limit)),
        )
        .route("/projects/{project}/cover", get(project_cover))
        .route("/files/{id}", get(get_file).delete(delete_file))
        .route("/files/{id}/content", get(file_content))
        .route("/files/{id}/thumbnail", get(file_thumbnail))
        .route("/tags", get(list_tags))
        .route("/library/scan", post(scan_library))
        .fallback(|| async { Error::not_found("API route") })
        .with_state(library)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}

/// Settings the UI needs: accepted extensions per kind and upload limit.
async fn info(State(library): State<Arc<Library>>) -> Json<Value> {
    let kinds: serde_json::Map<String, Value> = FileKind::ALL
        .iter()
        .map(|k| (k.as_str().to_string(), json!(k.extensions())))
        .collect();
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "max_upload_bytes": library.config().max_upload_bytes,
        "extensions": kinds,
    }))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    sort: Option<Sort>,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<u32>,
}

async fn search_projects(
    State(library): State<Arc<Library>>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Page<ProjectSummary>>> {
    let request = SearchRequest {
        query: query.q,
        sort: query.sort,
        cursor: query.cursor,
        limit: query.limit,
    };
    Ok(Json(library.search(&request).await?))
}

async fn create_project(
    State(library): State<Arc<Library>>,
    Json(input): Json<NewProject>,
) -> Result<(StatusCode, Json<ProjectDetail>)> {
    Ok((StatusCode::CREATED, Json(library.create_project(input).await?)))
}

async fn get_project(
    State(library): State<Arc<Library>>,
    Path(project): Path<String>,
) -> Result<Json<ProjectDetail>> {
    Ok(Json(library.project(&project).await?))
}

async fn update_project(
    State(library): State<Arc<Library>>,
    Path(project): Path<String>,
    Json(patch): Json<ProjectPatch>,
) -> Result<Json<ProjectDetail>> {
    Ok(Json(library.update_project(&project, patch).await?))
}

async fn delete_project(
    State(library): State<Arc<Library>>,
    Path(project): Path<String>,
) -> Result<StatusCode> {
    library.delete_project(&project).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
struct UploadQuery {
    #[serde(default)]
    overwrite: bool,
}

/// Multipart upload, one or more `file` fields.
async fn upload_files(
    State(library): State<Arc<Library>>,
    Path(project): Path<String>,
    Query(query): Query<UploadQuery>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Vec<FileInfo>>)> {
    let limit = library.config().max_upload_bytes;
    let mut uploaded = Vec::new();
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| Error::bad_request(format!("invalid upload: {e}")))?
    {
        let Some(file_name) = field.file_name().map(str::to_string) else {
            continue;
        };
        let tmp = library.temp_path();
        let mut file = tokio::fs::File::create(&tmp).await?;
        let mut written: u64 = 0;
        let copied: Result<()> = async {
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| Error::bad_request(format!("upload interrupted: {e}")))?
            {
                written += chunk.len() as u64;
                if written > limit {
                    return Err(Error::PayloadTooLarge { limit });
                }
                file.write_all(&chunk).await?;
            }
            file.flush().await?;
            Ok(())
        }
        .await;
        drop(file);
        let result = match copied {
            Ok(()) => {
                library
                    .add_file(&project, &file_name, &tmp, query.overwrite)
                    .await
            }
            Err(err) => Err(err),
        };
        match result {
            Ok(info) => uploaded.push(info),
            Err(err) => {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(err);
            }
        }
    }
    if uploaded.is_empty() {
        return Err(Error::bad_request("no file in upload"));
    }
    Ok((StatusCode::CREATED, Json(uploaded)))
}

async fn get_file(State(library): State<Arc<Library>>, Path(id): Path<i64>) -> Result<Json<FileInfo>> {
    Ok(Json(library.file(id).await?.0))
}

async fn delete_file(State(library): State<Arc<Library>>, Path(id): Path<i64>) -> Result<StatusCode> {
    library.delete_file(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
struct ContentQuery {
    #[serde(default)]
    download: bool,
}

/// Serves a file, with range requests and conditional caching.
async fn file_content(
    State(library): State<Arc<Library>>,
    Path(id): Path<i64>,
    Query(query): Query<ContentQuery>,
    request: Request,
) -> Result<Response> {
    let (info, path) = library.file(id).await?;
    let mime: mime_guess::mime::Mime = mime_type(&info.extension)
        .parse()
        .unwrap_or(mime_guess::mime::APPLICATION_OCTET_STREAM);
    let mut response = ServeFile::new_with_mime(&path, &mime)
        .oneshot(request)
        .await
        .unwrap_or_else(|never| match never {})
        .map(Body::new);
    if response.status() == StatusCode::NOT_FOUND {
        return Err(Error::not_found(format!("file {id}")));
    }
    let disposition = if query.download { "attachment" } else { "inline" };
    let ascii_name: String = info
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded: String = info
        .name
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    if let Ok(value) = HeaderValue::from_str(&format!(
        "{disposition}; filename=\"{ascii_name}\"; filename*=UTF-8''{encoded}"
    )) {
        response.headers_mut().insert(header::CONTENT_DISPOSITION, value);
    }
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-cache"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // Library files come from anywhere: an SVG opened directly must not run
    // scripts on this origin. PDFs keep working (browsers refuse to render
    // them in a sandboxed document).
    if info.extension != "pdf" {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'; sandbox",
            ),
        );
    }
    Ok(response)
}

fn image_response(bytes: Vec<u8>, mime: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, max-age=300"),
        ],
        bytes,
    )
        .into_response()
}

async fn file_thumbnail(State(library): State<Arc<Library>>, Path(id): Path<i64>) -> Result<Response> {
    match library.thumbnail(id).await? {
        Some((path, mime)) => Ok(image_response(tokio::fs::read(path).await?, mime)),
        None => Err(Error::not_found("thumbnail")),
    }
}

async fn project_cover(State(library): State<Arc<Library>>, Path(project): Path<String>) -> Result<Response> {
    match library.cover(&project).await? {
        Some((path, mime)) => Ok(image_response(tokio::fs::read(path).await?, mime)),
        None => Err(Error::not_found("cover")),
    }
}

#[derive(Debug, Deserialize)]
struct TagsQuery {
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    limit: Option<u32>,
}

async fn list_tags(
    State(library): State<Arc<Library>>,
    Query(query): Query<TagsQuery>,
) -> Result<Json<Vec<TagCount>>> {
    Ok(Json(
        library
            .tags(query.q.as_deref(), query.limit.unwrap_or(200))
            .await?,
    ))
}

async fn scan_library(State(library): State<Arc<Library>>) -> Result<Json<ScanReport>> {
    Ok(Json(library.scan().await?))
}

//! The library: project folders on disk, indexed in SQLite.
//!
//! The filesystem is the source of truth. Every change made through the API
//! or MCP is written to the project folder first (files, `note.md`), then the
//! project is re-indexed. Folders added or edited by hand are picked up by a
//! scan.

pub mod file_kind;
pub mod fsutil;
pub mod model;
pub mod note;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};
use tokio::sync::Mutex;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::search::{self, SearchRequest};
use crate::text;
use file_kind::FileKind;
use fsutil::ScannedFile;
use model::*;
use note::{NOTE_FILE, NOTE_TEMPLATE, Note};

/// Bump when indexing logic changes so that every project is re-indexed.
const INDEX_VERSION: &str = "1";
const THUMBNAIL_SIZE: u32 = 512;
const VOCABULARY_TTL: Duration = Duration::from_secs(30);

pub struct Library {
    config: Config,
    pool: SqlitePool,
    /// Serializes writes (folder changes and indexing) inside this process.
    write_lock: Mutex<()>,
    /// Bumped after every index change; invalidates the vocabulary cache.
    generation: AtomicU64,
    vocabulary: RwLock<Option<CachedVocabulary>>,
}

struct CachedVocabulary {
    generation: u64,
    loaded_at: Instant,
    terms: Arc<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndexOutcome {
    Added,
    Updated,
    Unchanged,
    Removed,
}

#[derive(FromRow)]
struct ProjectRow {
    id: i64,
    uid: String,
    slug: String,
    name: String,
    description: String,
    notes: String,
    source_url: Option<String>,
    license: Option<String>,
    cover_path: Option<String>,
    created_at: i64,
    updated_at: i64,
}

#[derive(FromRow)]
struct FileRow {
    id: i64,
    path: String,
    name: String,
    extension: String,
    kind: String,
    size: i64,
    modified_at: i64,
    triangles: Option<i64>,
    size_x: Option<f64>,
    size_y: Option<f64>,
    size_z: Option<f64>,
}

/// A file as currently indexed, compared with the disk to skip unchanged files.
#[derive(FromRow)]
struct IndexedFile {
    path: String,
    size: i64,
    modified_at: i64,
    triangles: Option<i64>,
    size_x: Option<f64>,
    size_y: Option<f64>,
    size_z: Option<f64>,
}

impl IndexedFile {
    fn is_current(&self, file: &ScannedFile) -> bool {
        self.size == file.size as i64 && self.modified_at == file.modified_ms
    }
}

impl FileRow {
    fn into_info(self) -> FileInfo {
        let mesh = match (self.triangles, self.size_x, self.size_y, self.size_z) {
            (Some(triangles), Some(size_x), Some(size_y), Some(size_z)) => Some(MeshInfo {
                triangles,
                size_x,
                size_y,
                size_z,
            }),
            _ => None,
        };
        FileInfo {
            has_thumbnail: file_kind::has_thumbnail(&self.extension),
            kind: FileKind::parse(&self.kind).unwrap_or(FileKind::Document),
            id: self.id,
            path: self.path,
            name: self.name,
            extension: self.extension,
            size: self.size,
            modified_at: from_ms(self.modified_at),
            mesh,
        }
    }
}

pub(crate) fn from_ms(ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(ms).unwrap_or_default()
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// File chosen to represent a project: the configured cover, else the first
/// picture, else the first mesh the server can render.
pub(crate) fn pick_cover(files: &[FileInfo], cover_path: Option<&str>) -> Option<i64> {
    cover_path
        .and_then(|p| files.iter().find(|f| f.path == p && f.has_thumbnail))
        .or_else(|| files.iter().find(|f| f.kind == FileKind::Image))
        .or_else(|| {
            files
                .iter()
                .find(|f| f.kind == FileKind::Model && f.has_thumbnail)
        })
        .map(|f| f.id)
}

impl Library {
    /// Opens (and creates when needed) the library and its index.
    pub async fn open(config: Config) -> Result<Arc<Self>> {
        let config = config.prepare()?;
        let pool = crate::db::connect(&config.db_path()).await?;
        Ok(Arc::new(Self {
            config,
            pool,
            write_lock: Mutex::new(()),
            generation: AtomicU64::new(0),
            vocabulary: RwLock::new(None),
        }))
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    // ----------------------------------------------------------------------
    // Scanning and indexing
    // ----------------------------------------------------------------------

    /// Indexes every project folder and removes folders that disappeared.
    pub async fn scan(&self) -> Result<ScanReport> {
        let _guard = self.write_lock.lock().await;
        let started = Instant::now();
        let mut report = ScanReport::default();

        let library_dir = self.config.library_dir.clone();
        let on_disk = tokio::task::spawn_blocking(move || fsutil::list_project_dirs(&library_dir)).await??;
        let in_db: Vec<String> = sqlx::query_scalar("SELECT slug FROM projects")
            .fetch_all(&self.pool)
            .await?;

        for slug in &on_disk {
            match self.index_project_locked(slug, &mut report).await {
                Ok(IndexOutcome::Added) => report.projects_added += 1,
                Ok(IndexOutcome::Updated) => report.projects_updated += 1,
                Ok(IndexOutcome::Unchanged | IndexOutcome::Removed) => {}
                Err(err) => {
                    tracing::warn!(project = %slug, error = %err, "failed to index project");
                    report.errors.push(format!("{slug}: {err}"));
                }
            }
        }
        let on_disk: HashSet<&String> = on_disk.iter().collect();
        for slug in in_db.iter().filter(|s| !on_disk.contains(s)) {
            self.remove_project_rows(slug).await?;
            report.projects_removed += 1;
        }
        self.remove_orphan_tags().await?;

        report.projects_total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM projects")
            .fetch_one(&self.pool)
            .await? as u64;
        report.duration_ms = started.elapsed().as_millis() as u64;
        tracing::info!(
            total = report.projects_total,
            added = report.projects_added,
            updated = report.projects_updated,
            removed = report.projects_removed,
            errors = report.errors.len(),
            duration_ms = report.duration_ms,
            "library scan finished"
        );
        Ok(report)
    }

    /// Re-indexes a single project folder.
    pub async fn reindex(&self, slug: &str) -> Result<()> {
        fsutil::validate_slug(slug)?;
        let _guard = self.write_lock.lock().await;
        self.index_project_locked(slug, &mut ScanReport::default())
            .await?;
        self.remove_orphan_tags().await
    }

    /// Indexes one project. Must be called with the write lock held.
    async fn index_project_locked(&self, slug: &str, report: &mut ScanReport) -> Result<IndexOutcome> {
        let dir = self.config.project_dir(slug);
        if !dir.is_dir() {
            self.remove_project_rows(slug).await?;
            return Ok(IndexOutcome::Removed);
        }

        let existing: Option<(i64, String, String)> =
            sqlx::query_as("SELECT id, uid, fingerprint FROM projects WHERE slug = ?")
                .bind(slug)
                .fetch_optional(&self.pool)
                .await?;

        // --- note.md: read, normalize, write back when something was missing.
        let note_path = dir.join(NOTE_FILE);
        let (mut note, note_is_valid, note_exists) = match tokio::fs::read(&note_path).await {
            Ok(bytes) => {
                let content = String::from_utf8_lossy(&bytes).into_owned();
                match Note::parse(&content) {
                    Ok(note) => (note, true, true),
                    Err(err) => {
                        tracing::warn!(project = %slug, error = %err, "note.md is not valid, it is indexed as plain text");
                        report.errors.push(format!("{slug}: {err}"));
                        (
                            Note {
                                front: Default::default(),
                                body: content,
                            },
                            false,
                            true,
                        )
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Note::default(), true, false),
            Err(err) => return Err(err.into()),
        };

        let mut uid = note
            .front
            .id
            .clone()
            .or_else(|| existing.as_ref().map(|(_, uid, _)| uid.clone()))
            .unwrap_or_else(new_uid);
        // A copied project folder keeps the id of the original: give it its own.
        let taken: Option<String> =
            sqlx::query_scalar("SELECT slug FROM projects WHERE uid = ? AND slug != ?")
                .bind(&uid)
                .bind(slug)
                .fetch_optional(&self.pool)
                .await?;
        if taken.is_some() {
            uid = new_uid();
        }

        if note_is_valid {
            let mut changed = !note_exists;
            if note.front.id.as_deref() != Some(uid.as_str()) {
                note.front.id = Some(uid.clone());
                changed = true;
            }
            if note.front.name.is_none() {
                note.front.name = Some(text::humanize(slug));
                changed = true;
            }
            if note.created_at().is_none() {
                let created = folder_created(&dir).unwrap_or_else(Utc::now);
                note.front.created = Some(note::format_date(created));
                changed = true;
            }
            if !note_exists && note.body.trim().is_empty() {
                note.body = NOTE_TEMPLATE.to_string();
            }
            if changed {
                fsutil::write_atomic(&note_path, note.render().as_bytes())?;
                if !note_exists {
                    report.notes_created += 1;
                }
            }
        }

        // --- files
        let scan_dir = dir.clone();
        let files = tokio::task::spawn_blocking(move || fsutil::scan_files(&scan_dir)).await??;
        report.files_indexed += files.len() as u64;

        let fingerprint = fingerprint(slug, &uid, &note, &files);
        if let Some((_, _, previous)) = &existing
            && *previous == fingerprint
        {
            return Ok(IndexOutcome::Unchanged);
        }

        let known: HashMap<String, IndexedFile> = match &existing {
            Some((project_id, _, _)) => sqlx::query_as::<_, IndexedFile>(
                "SELECT path, size, modified_at, triangles, size_x, size_y, size_z
                 FROM files WHERE project_id = ?",
            )
            .bind(project_id)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|f| (f.path.clone(), f))
            .collect(),
            None => HashMap::new(),
        };

        // Mesh statistics for new or modified files.
        let to_measure: Vec<(String, PathBuf, String)> = files
            .iter()
            .filter(|f| file_kind::has_mesh_support(&f.extension))
            .filter(|f| {
                known
                    .get(&f.path)
                    .is_none_or(|k| !k.is_current(f) || k.triangles.is_none())
            })
            .map(|f| (f.path.clone(), dir.join(&f.path), f.extension.clone()))
            .collect();
        let measured: HashMap<String, crate::mesh::MeshStats> = tokio::task::spawn_blocking(move || {
            to_measure
                .into_iter()
                .filter_map(|(rel, abs, ext)| match crate::mesh::load(&abs, &ext) {
                    Ok(mesh) => mesh.stats().map(|s| (rel, s)),
                    Err(err) => {
                        tracing::debug!(file = %abs.display(), error = %err, "cannot read mesh");
                        None
                    }
                })
                .collect()
        })
        .await?;

        // --- database
        let name = note.front.name.clone().unwrap_or_else(|| text::humanize(slug));
        let description = note.front.description.clone().unwrap_or_default();
        let tags = text::normalize_tags(&note.front.tags);
        let note_mtime = tokio::fs::metadata(&note_path)
            .await
            .map(|m| fsutil::mtime_ms(&m))
            .unwrap_or(0);
        let created_at = note
            .created_at()
            .map(|d| d.timestamp_millis())
            .unwrap_or_else(now_ms);
        let updated_at = files
            .iter()
            .map(|f| f.modified_ms)
            .chain([
                note_mtime,
                note.updated_at().map(|d| d.timestamp_millis()).unwrap_or(0),
            ])
            .max()
            .unwrap_or(created_at)
            .max(created_at);

        let mut tx = self.pool.begin().await?;
        let project_id: i64 = sqlx::query_scalar(
            "INSERT INTO projects (uid, slug, name, description, notes, source_url, license, cover_path,
                                   created_at, updated_at, indexed_at, fingerprint)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (slug) DO UPDATE SET
                uid = excluded.uid, name = excluded.name, description = excluded.description,
                notes = excluded.notes, source_url = excluded.source_url, license = excluded.license,
                cover_path = excluded.cover_path, created_at = excluded.created_at,
                updated_at = excluded.updated_at, indexed_at = excluded.indexed_at,
                fingerprint = excluded.fingerprint
             RETURNING id",
        )
        .bind(&uid)
        .bind(slug)
        .bind(&name)
        .bind(&description)
        .bind(&note.body)
        .bind(&note.front.source)
        .bind(&note.front.license)
        .bind(&note.front.cover)
        .bind(created_at)
        .bind(updated_at)
        .bind(now_ms())
        .bind(&fingerprint)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM project_tags WHERE project_id = ?")
            .bind(project_id)
            .execute(&mut *tx)
            .await?;
        for (position, tag) in tags.iter().enumerate() {
            let tag_id: i64 = sqlx::query_scalar(
                "INSERT INTO tags (name, key) VALUES (?, ?)
                 ON CONFLICT (key) DO UPDATE SET key = excluded.key RETURNING id",
            )
            .bind(tag)
            .bind(text::tag_key(tag))
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query(
                "INSERT INTO project_tags (project_id, tag_id, position) VALUES (?, ?, ?)
                 ON CONFLICT DO NOTHING",
            )
            .bind(project_id)
            .bind(tag_id)
            .bind(position as i64)
            .execute(&mut *tx)
            .await?;
        }

        let on_disk: HashSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
        for path in known.keys().filter(|p| !on_disk.contains(p.as_str())) {
            sqlx::query("DELETE FROM files WHERE project_id = ? AND path = ?")
                .bind(project_id)
                .bind(path)
                .execute(&mut *tx)
                .await?;
        }
        for file in &files {
            let stats = measured.get(&file.path).map(|s| {
                (
                    Some(s.triangles as i64),
                    Some(s.size[0]),
                    Some(s.size[1]),
                    Some(s.size[2]),
                )
            });
            let stats = stats.unwrap_or_else(|| match known.get(&file.path) {
                Some(k) if k.is_current(file) => (k.triangles, k.size_x, k.size_y, k.size_z),
                _ => (None, None, None, None),
            });
            sqlx::query(
                "INSERT INTO files (project_id, path, name, extension, kind, size, modified_at,
                                    triangles, size_x, size_y, size_z)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT (project_id, path) DO UPDATE SET
                    name = excluded.name, extension = excluded.extension, kind = excluded.kind,
                    size = excluded.size, modified_at = excluded.modified_at,
                    triangles = excluded.triangles, size_x = excluded.size_x,
                    size_y = excluded.size_y, size_z = excluded.size_z",
            )
            .bind(project_id)
            .bind(&file.path)
            .bind(&file.name)
            .bind(&file.extension)
            .bind(file.kind.as_str())
            .bind(file.size as i64)
            .bind(file.modified_ms)
            .bind(stats.0)
            .bind(stats.1)
            .bind(stats.2)
            .bind(stats.3)
            .execute(&mut *tx)
            .await?;
        }

        let file_names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        sqlx::query("DELETE FROM projects_fts WHERE rowid = ?")
            .bind(project_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO projects_fts (rowid, name, tags, description, files, notes) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(project_id)
            .bind(text::spaced_cjk(&name))
            .bind(text::spaced_cjk(&tags.join(" ")))
            .bind(text::spaced_cjk(&description))
            .bind(text::spaced_cjk(&file_names.join(" ")))
            .bind(text::spaced_cjk(&note.body))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.generation.fetch_add(1, Ordering::Relaxed);

        Ok(if existing.is_some() {
            IndexOutcome::Updated
        } else {
            IndexOutcome::Added
        })
    }

    async fn remove_project_rows(&self, slug: &str) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        if let Some(id) = sqlx::query_scalar::<_, i64>("SELECT id FROM projects WHERE slug = ?")
            .bind(slug)
            .fetch_optional(&mut *tx)
            .await?
        {
            sqlx::query("DELETE FROM projects_fts WHERE rowid = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM projects WHERE id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        self.generation.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    async fn remove_orphan_tags(&self) -> Result<()> {
        sqlx::query("DELETE FROM tags WHERE id NOT IN (SELECT tag_id FROM project_tags)")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ----------------------------------------------------------------------
    // Reading
    // ----------------------------------------------------------------------

    /// Searches projects, see [`crate::search`] for the query syntax.
    pub async fn search(&self, request: &SearchRequest) -> Result<Page<ProjectSummary>> {
        let vocabulary = self.vocabulary().await?;
        search::run(&self.pool, &vocabulary, request).await
    }

    /// Terms of the full-text index, cached between searches.
    async fn vocabulary(&self) -> Result<Arc<Vec<String>>> {
        let generation = self.generation.load(Ordering::Relaxed);
        if let Some(cached) = self.vocabulary.read().unwrap().as_ref()
            && cached.generation == generation
            && cached.loaded_at.elapsed() < VOCABULARY_TTL
        {
            return Ok(cached.terms.clone());
        }
        let terms: Vec<String> = sqlx::query_scalar("SELECT term FROM projects_fts_vocab")
            .fetch_all(&self.pool)
            .await?;
        let terms = Arc::new(terms);
        *self.vocabulary.write().unwrap() = Some(CachedVocabulary {
            generation,
            loaded_at: Instant::now(),
            terms: terms.clone(),
        });
        Ok(terms)
    }

    async fn find_project(&self, slug_or_id: &str) -> Result<ProjectRow> {
        sqlx::query_as::<_, ProjectRow>(
            "SELECT id, uid, slug, name, description, notes, source_url, license, cover_path, created_at, updated_at
             FROM projects WHERE slug = ? OR uid = ? LIMIT 1",
        )
        .bind(slug_or_id)
        .bind(slug_or_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| Error::not_found(format!("project '{slug_or_id}'")))
    }

    async fn project_files(&self, project_id: i64) -> Result<Vec<FileInfo>> {
        let rows = sqlx::query_as::<_, FileRow>(
            "SELECT id, path, name, extension, kind, size, modified_at, triangles, size_x, size_y, size_z
             FROM files WHERE project_id = ? ORDER BY path",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(FileRow::into_info).collect())
    }

    async fn project_tags(&self, project_id: i64) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT t.name FROM project_tags pt JOIN tags t ON t.id = pt.tag_id
             WHERE pt.project_id = ? ORDER BY pt.position",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await?)
    }

    /// A project by slug or id, with its notes and files.
    pub async fn project(&self, slug_or_id: &str) -> Result<ProjectDetail> {
        let row = self.find_project(slug_or_id).await?;
        let files = self.project_files(row.id).await?;
        let tags = self.project_tags(row.id).await?;
        Ok(ProjectDetail {
            cover_file_id: pick_cover(&files, row.cover_path.as_deref()),
            id: row.uid,
            slug: row.slug,
            name: row.name,
            description: row.description,
            tags,
            source_url: row.source_url,
            license: row.license,
            notes: row.notes,
            cover_path: row.cover_path,
            files,
            created_at: from_ms(row.created_at),
            updated_at: from_ms(row.updated_at),
        })
    }

    /// A file and its absolute path on disk.
    pub async fn file(&self, file_id: i64) -> Result<(FileInfo, PathBuf)> {
        let (row, slug) = self.file_row(file_id).await?;
        let path = self.config.project_dir(&slug).join(&row.path);
        Ok((row.into_info(), path))
    }

    /// A file by project and relative path.
    pub async fn file_by_path(&self, slug_or_id: &str, path: &str) -> Result<(FileInfo, PathBuf)> {
        fsutil::validate_relative_path(path)?;
        let project = self.find_project(slug_or_id).await?;
        let row = sqlx::query_as::<_, FileRow>(
            "SELECT id, path, name, extension, kind, size, modified_at, triangles, size_x, size_y, size_z
             FROM files WHERE project_id = ? AND path = ?",
        )
        .bind(project.id)
        .bind(path)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| Error::not_found(format!("file '{path}' in project '{}'", project.slug)))?;
        let abs = self.config.project_dir(&project.slug).join(&row.path);
        Ok((row.into_info(), abs))
    }

    async fn file_row(&self, file_id: i64) -> Result<(FileRow, String)> {
        #[derive(FromRow)]
        struct Row {
            #[sqlx(flatten)]
            file: FileRow,
            slug: String,
        }
        let row = sqlx::query_as::<_, Row>(
            "SELECT f.id, f.path, f.name, f.extension, f.kind, f.size, f.modified_at, f.triangles,
                    f.size_x, f.size_y, f.size_z, p.slug
             FROM files f JOIN projects p ON p.id = f.project_id WHERE f.id = ?",
        )
        .bind(file_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| Error::not_found(format!("file {file_id}")))?;
        Ok((row.file, row.slug))
    }

    /// Tags with the number of projects using them, most used first.
    /// `prefix` filters tags starting with the given text.
    pub async fn tags(&self, prefix: Option<&str>, limit: u32) -> Result<Vec<TagCount>> {
        let key = prefix.map(text::fold).unwrap_or_default();
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT t.name, COUNT(pt.project_id) AS count
             FROM tags t JOIN project_tags pt ON pt.tag_id = t.id
             WHERE ?1 = '' OR substr(t.key, 1, length(?1)) = ?1
             GROUP BY t.id ORDER BY count DESC, t.key LIMIT ?2",
        )
        .bind(&key)
        .bind(i64::from(limit.clamp(1, 1000)))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(name, count)| TagCount { name, count })
            .collect())
    }

    /// Path of a cached thumbnail (PNG for meshes, JPEG for pictures),
    /// rendered on first use. `None` when the format has no thumbnail.
    pub async fn thumbnail(&self, file_id: i64) -> Result<Option<(PathBuf, &'static str)>> {
        let (info, path) = self.file(file_id).await?;
        if !info.has_thumbnail {
            return Ok(None);
        }
        let is_image = info.kind == FileKind::Image;
        let (ext, mime) = if is_image {
            ("jpg", "image/jpeg")
        } else {
            ("png", "image/png")
        };
        let key = blake3::hash(
            format!(
                "{INDEX_VERSION}:{}:{}:{}",
                path.display(),
                info.size,
                info.modified_at.timestamp_millis()
            )
            .as_bytes(),
        );
        let cached = self
            .config
            .thumbnails_dir()
            .join(format!("{}.{ext}", &key.to_hex()[..32]));
        if cached.is_file() {
            return Ok(Some((cached, mime)));
        }
        let extension = info.extension.clone();
        let target = cached.clone();
        let rendered = tokio::task::spawn_blocking(move || -> std::result::Result<bool, String> {
            let bytes = if is_image {
                render_picture(&path).map_err(|e| e.to_string())?
            } else {
                let mesh = crate::mesh::load(&path, &extension).map_err(|e| e.to_string())?;
                crate::mesh::render_png(&mesh, THUMBNAIL_SIZE).map_err(|e| e.to_string())?
            };
            fsutil::write_atomic(&target, &bytes).map_err(|e| e.to_string())?;
            Ok(true)
        })
        .await?;
        match rendered {
            Ok(_) => Ok(Some((cached, mime))),
            Err(err) => {
                tracing::debug!(file_id, error = %err, "cannot render thumbnail");
                Ok(None)
            }
        }
    }

    /// Thumbnail of the cover file of a project.
    pub async fn cover(&self, slug_or_id: &str) -> Result<Option<(PathBuf, &'static str)>> {
        let project = self.project(slug_or_id).await?;
        match project.cover_file_id {
            Some(file_id) => self.thumbnail(file_id).await,
            None => Ok(None),
        }
    }

    // ----------------------------------------------------------------------
    // Writing
    // ----------------------------------------------------------------------

    /// Creates a project folder with its note.md.
    pub async fn create_project(&self, input: NewProject) -> Result<ProjectDetail> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(Error::bad_request("project name is required"));
        }
        if name.chars().count() > 200 {
            return Err(Error::bad_request(
                "project name is too long (200 characters max)",
            ));
        }
        let slug = {
            let _guard = self.write_lock.lock().await;
            let base = text::slugify(name);
            let base = if base.is_empty() {
                "project".to_string()
            } else {
                base
            };
            let slug = self.unique_slug(&base).await?;
            let dir = self.config.project_dir(&slug);
            tokio::fs::create_dir_all(&dir).await?;

            let now = note::format_date(Utc::now());
            let notes = input.notes.filter(|n| !n.trim().is_empty());
            let note = Note {
                front: note::FrontMatter {
                    id: Some(new_uid()),
                    name: Some(name.to_string()),
                    description: clean(input.description),
                    tags: text::normalize_tags(&input.tags),
                    source: clean(input.source_url),
                    license: clean(input.license),
                    created: Some(now.clone()),
                    updated: Some(now),
                    ..Default::default()
                },
                body: notes.unwrap_or_else(|| NOTE_TEMPLATE.to_string()),
            };
            fsutil::write_atomic(&dir.join(NOTE_FILE), note.render().as_bytes())?;
            self.index_project_locked(&slug, &mut ScanReport::default())
                .await?;
            slug
        };
        self.project(&slug).await
    }

    async fn unique_slug(&self, base: &str) -> Result<String> {
        for n in 1..10_000 {
            let candidate = if n == 1 {
                base.to_string()
            } else {
                format!("{base}-{n}")
            };
            let in_db: Option<i64> = sqlx::query_scalar("SELECT id FROM projects WHERE slug = ?")
                .bind(&candidate)
                .fetch_optional(&self.pool)
                .await?;
            if in_db.is_none() && !self.config.project_dir(&candidate).exists() {
                return Ok(candidate);
            }
        }
        Err(Error::Internal("cannot find a free folder name".into()))
    }

    /// Updates note.md of a project and re-indexes it.
    pub async fn update_project(&self, slug_or_id: &str, patch: ProjectPatch) -> Result<ProjectDetail> {
        let row = self.find_project(slug_or_id).await?;
        {
            let _guard = self.write_lock.lock().await;
            let note_path = self.config.project_dir(&row.slug).join(NOTE_FILE);
            let mut note = match tokio::fs::read_to_string(&note_path).await {
                Ok(content) => Note::parse(&content)
                    .map_err(|e| Error::bad_request(format!("{e}; fix the file by hand first")))?,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Note::default(),
                Err(err) => return Err(err.into()),
            };
            if let Some(name) = patch.name {
                let name = name.trim();
                if name.is_empty() {
                    return Err(Error::bad_request("project name is required"));
                }
                note.front.name = Some(name.to_string());
            }
            if let Some(description) = patch.description {
                note.front.description = clean(Some(description));
            }
            if let Some(tags) = patch.tags {
                note.front.tags = text::normalize_tags(&tags);
            }
            if let Some(notes) = patch.notes {
                note.body = notes;
            }
            if let Some(source) = patch.source_url {
                note.front.source = clean(Some(source));
            }
            if let Some(license) = patch.license {
                note.front.license = clean(Some(license));
            }
            if let Some(cover) = patch.cover_path {
                let cover = clean(Some(cover));
                if let Some(path) = &cover {
                    fsutil::validate_relative_path(path)?;
                    if !self.config.project_dir(&row.slug).join(path).is_file() {
                        return Err(Error::bad_request(format!("cover file '{path}' does not exist")));
                    }
                }
                note.front.cover = cover;
            }
            note.front.id.get_or_insert_with(|| row.uid.clone());
            note.front.updated = Some(note::format_date(Utc::now()));
            fsutil::write_atomic(&note_path, note.render().as_bytes())?;
            self.index_project_locked(&row.slug, &mut ScanReport::default())
                .await?;
            self.remove_orphan_tags().await?;
        }
        self.project(&row.slug).await
    }

    /// Moves a project folder to the trash.
    pub async fn delete_project(&self, slug_or_id: &str) -> Result<()> {
        let row = self.find_project(slug_or_id).await?;
        let _guard = self.write_lock.lock().await;
        let dir = self.config.project_dir(&row.slug);
        if dir.exists() {
            let target = self.trash_path(&row.slug);
            tokio::task::spawn_blocking(move || fsutil::move_path(&dir, &target)).await??;
        }
        self.remove_project_rows(&row.slug).await?;
        self.remove_orphan_tags().await
    }

    /// A free folder of the trash, named after the date and the project.
    fn trash_path(&self, name: &str) -> PathBuf {
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let trash = self.config.trash_dir();
        (1..)
            .map(|n| match n {
                1 => trash.join(format!("{stamp}-{name}")),
                n => trash.join(format!("{stamp}-{name}-{n}")),
            })
            .find(|p| !p.exists())
            .expect("a free trash folder")
    }

    /// Adds a file to a project. The file name is normalized and the file
    /// is stored in the folder of its kind (`models/`, `cad/`...). With
    /// `overwrite`, an existing file with the same name is replaced (the old
    /// one goes to the trash), otherwise a numbered name is used.
    pub async fn add_file(
        &self,
        slug_or_id: &str,
        file_name: &str,
        source: &Path,
        overwrite: bool,
    ) -> Result<FileInfo> {
        let (stem, ext) = text::normalize_file_name(file_name)
            .ok_or_else(|| Error::bad_request(format!("'{file_name}' has no valid file extension")))?;
        let kind = FileKind::from_extension(&ext).ok_or_else(|| Error::UnsupportedFileType(ext.clone()))?;
        let row = self.find_project(slug_or_id).await?;
        let relative = {
            let _guard = self.write_lock.lock().await;
            let folder = self.config.project_dir(&row.slug).join(kind.folder());
            tokio::fs::create_dir_all(&folder).await?;
            let target = if overwrite {
                folder.join(format!("{stem}.{ext}"))
            } else {
                fsutil::unique_file_path(&folder, &stem, &ext)
            };
            if target.is_file() {
                let previous = target.clone();
                let trashed = self
                    .trash_path(&row.slug)
                    .join(kind.folder())
                    .join(target.file_name().unwrap_or_default());
                tokio::task::spawn_blocking(move || fsutil::move_path(&previous, &trashed)).await??;
            }
            let source = source.to_path_buf();
            let destination = target.clone();
            tokio::task::spawn_blocking(move || fsutil::move_path(&source, &destination)).await??;
            self.index_project_locked(&row.slug, &mut ScanReport::default())
                .await?;
            format!(
                "{}/{}",
                kind.folder(),
                target.file_name().unwrap_or_default().to_string_lossy()
            )
        };
        Ok(self.file_by_path(&row.slug, &relative).await?.0)
    }

    /// Adds a file from memory (used by MCP uploads).
    pub async fn add_file_bytes(
        &self,
        slug_or_id: &str,
        file_name: &str,
        bytes: &[u8],
        overwrite: bool,
    ) -> Result<FileInfo> {
        if bytes.len() as u64 > self.config.max_upload_bytes {
            return Err(Error::PayloadTooLarge {
                limit: self.config.max_upload_bytes,
            });
        }
        let tmp = self.temp_path();
        tokio::fs::write(&tmp, bytes).await?;
        let result = self.add_file(slug_or_id, file_name, &tmp, overwrite).await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        result
    }

    /// A fresh path for a temporary upload.
    pub fn temp_path(&self) -> PathBuf {
        self.config
            .tmp_dir()
            .join(format!("upload-{}", uuid::Uuid::now_v7().simple()))
    }

    /// Moves a file to the trash.
    pub async fn delete_file(&self, file_id: i64) -> Result<()> {
        let (row, slug) = self.file_row(file_id).await?;
        let _guard = self.write_lock.lock().await;
        let path = self.config.project_dir(&slug).join(&row.path);
        if path.exists() {
            let target = self.trash_path(&slug).join(&row.path);
            tokio::task::spawn_blocking(move || fsutil::move_path(&path, &target)).await??;
        }
        self.index_project_locked(&slug, &mut ScanReport::default())
            .await?;
        Ok(())
    }
}

fn new_uid() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Trims an optional value, mapping empty strings to `None`.
fn clean(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn folder_created(dir: &Path) -> Option<DateTime<Utc>> {
    let meta = std::fs::metadata(dir).ok()?;
    let time = meta.created().or_else(|_| meta.modified()).ok()?;
    Some(DateTime::<Utc>::from(time))
}

fn fingerprint(slug: &str, uid: &str, note: &Note, files: &[ScannedFile]) -> String {
    let mut hasher = blake3::Hasher::new();
    for part in [INDEX_VERSION, slug, uid, &note.render()] {
        hasher.update(part.as_bytes());
        hasher.update(&[0]);
    }
    for f in files {
        hasher.update(format!("{}\0{}\0{}\0", f.path, f.size, f.modified_ms).as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

/// Resizes a picture to a JPEG thumbnail.
fn render_picture(path: &Path) -> std::result::Result<Vec<u8>, image::ImageError> {
    let picture = image::ImageReader::open(path)?.with_guessed_format()?.decode()?;
    let thumbnail = picture.thumbnail(THUMBNAIL_SIZE, THUMBNAIL_SIZE).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(&thumbnail)?;
    Ok(out)
}

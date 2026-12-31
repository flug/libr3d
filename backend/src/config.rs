//! Runtime configuration of a library.

use std::path::{Path, PathBuf};

/// Name of the folder created inside the library for internal data when no
/// data directory is given. Hidden folders are ignored by the scanner.
pub const DEFAULT_DATA_DIR: &str = ".libr3d";
/// Folder inside the library where deleted projects and files are moved.
pub const TRASH_DIR: &str = ".trash";

#[derive(Debug, Clone)]
pub struct Config {
    /// Folder holding one sub-folder per project.
    pub library_dir: PathBuf,
    /// Folder holding the SQLite index, thumbnails and temporary uploads.
    pub data_dir: PathBuf,
    /// Largest accepted upload, in bytes.
    pub max_upload_bytes: u64,
}

impl Config {
    pub const DEFAULT_MAX_UPLOAD_BYTES: u64 = 1024 * 1024 * 1024;

    pub fn new(library_dir: impl Into<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        let library_dir = library_dir.into();
        let data_dir = data_dir.unwrap_or_else(|| library_dir.join(DEFAULT_DATA_DIR));
        Self {
            library_dir,
            data_dir,
            max_upload_bytes: Self::DEFAULT_MAX_UPLOAD_BYTES,
        }
    }

    pub fn with_max_upload_bytes(mut self, bytes: u64) -> Self {
        self.max_upload_bytes = bytes;
        self
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("libr3d.db")
    }

    pub fn thumbnails_dir(&self) -> PathBuf {
        self.data_dir.join("thumbnails")
    }

    pub fn tmp_dir(&self) -> PathBuf {
        self.data_dir.join("tmp")
    }

    pub fn trash_dir(&self) -> PathBuf {
        self.library_dir.join(TRASH_DIR)
    }

    pub fn project_dir(&self, slug: &str) -> PathBuf {
        self.library_dir.join(slug)
    }

    /// Creates the folders used by the library and resolves them to
    /// absolute paths.
    pub fn prepare(mut self) -> std::io::Result<Self> {
        std::fs::create_dir_all(&self.library_dir)?;
        std::fs::create_dir_all(&self.data_dir)?;
        self.library_dir = std::fs::canonicalize(&self.library_dir)?;
        self.data_dir = std::fs::canonicalize(&self.data_dir)?;
        for dir in [self.thumbnails_dir(), self.tmp_dir()] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(self)
    }

    /// True when `path` is inside the library folder.
    pub fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.library_dir)
    }
}

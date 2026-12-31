//! Runtime configuration of a library.

use std::io;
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

    /// Creates the folders used by the library, resolves them to absolute
    /// paths and checks that the index can be written. Errors name the path
    /// and, for permission problems, who owns it.
    pub fn prepare(mut self) -> io::Result<Self> {
        create_dir(&self.library_dir)?;
        create_dir(&self.data_dir)?;
        self.library_dir = canonicalize(&self.library_dir)?;
        self.data_dir = canonicalize(&self.data_dir)?;
        for dir in [self.thumbnails_dir(), self.tmp_dir()] {
            create_dir(&dir)?;
        }
        // Fail now with a clear message rather than later with an SQLite
        // "unable to open database file".
        let probe = self.tmp_dir().join(".write-test");
        std::fs::write(&probe, b"").map_err(|err| context(err, "cannot write to", &self.tmp_dir()))?;
        let _ = std::fs::remove_file(&probe);
        let db = self.db_path();
        if db.exists() {
            std::fs::OpenOptions::new()
                .append(true)
                .open(&db)
                .map_err(|err| context(err, "cannot write to", &db))?;
        }
        Ok(self)
    }

    /// True when `path` is inside the library folder.
    pub fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.library_dir)
    }
}

fn create_dir(path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(path).map_err(|err| context(err, "cannot create", path))
}

fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    std::fs::canonicalize(path).map_err(|err| context(err, "cannot resolve", path))
}

/// Adds the path, and for permission errors a hint, to an I/O error.
fn context(err: io::Error, action: &str, path: &Path) -> io::Error {
    let mut message = format!("{action} {}: {err}", path.display());
    if err.kind() == io::ErrorKind::PermissionDenied {
        message.push_str(&permission_hint(path));
    }
    io::Error::new(err.kind(), message)
}

/// Says who owns the closest existing folder and who runs libr3d, which is
/// usually enough to fix a bind mount in a container.
#[cfg(unix)]
fn permission_hint(path: &Path) -> String {
    use std::os::unix::fs::MetadataExt;

    let mut hint = String::new();
    if let Some((folder, meta)) = path
        .ancestors()
        .find_map(|dir| std::fs::metadata(dir).ok().map(|meta| (dir, meta)))
    {
        hint.push_str(&format!(
            "\n{} belongs to uid {}, gid {}",
            folder.display(),
            meta.uid(),
            meta.gid()
        ));
        // On Linux, /proc/self belongs to the effective user of the process.
        if let Ok(me) = std::fs::metadata("/proc/self") {
            hint.push_str(&format!(" and libr3d runs as uid {}, gid {}", me.uid(), me.gid()));
        }
        hint.push('.');
    }
    hint.push_str(
        "\nMake the folder writable by this user (chown), or run libr3d as its owner \
         (Docker: PUID and PGID, or --user).",
    );
    hint
}

#[cfg(not(unix))]
fn permission_hint(_path: &Path) -> String {
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepares_folders() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config::new(dir.path().join("library"), None).prepare().unwrap();
        assert!(config.library_dir.is_absolute());
        assert!(config.thumbnails_dir().is_dir());
        assert!(config.tmp_dir().is_dir());
        assert!(!config.tmp_dir().join(".write-test").exists());
    }

    #[cfg(unix)]
    #[test]
    fn explains_permission_errors() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let library = dir.path().join("library");
        std::fs::create_dir(&library).unwrap();
        std::fs::set_permissions(&library, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = Config::new(&library, None).prepare();
        std::fs::set_permissions(&library, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Root ignores permissions: nothing to check then.
        let Err(err) = result else { return };
        let message = err.to_string();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert!(
            message.contains(&library.join(DEFAULT_DATA_DIR).display().to_string()),
            "{message}"
        );
        assert!(message.contains("belongs to uid"), "{message}");
        assert!(message.contains("chown"), "{message}");
    }
}

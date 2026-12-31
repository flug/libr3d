//! Filesystem helpers for the library layout.

use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};

use super::file_kind::FileKind;
use super::note::NOTE_FILE;
use crate::error::{Error, Result};

/// Deepest folder level explored inside a project.
const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct ScannedFile {
    /// Path relative to the project folder, `/` separated.
    pub path: String,
    pub name: String,
    pub extension: String,
    pub kind: FileKind,
    pub size: u64,
    pub modified_ms: i64,
}

pub fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

pub fn mtime_ms(meta: &Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Project folders of the library: visible, non symlinked directories.
pub fn list_project_dirs(library: &Path) -> io::Result<Vec<String>> {
    let mut slugs = Vec::new();
    for entry in std::fs::read_dir(library)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            tracing::warn!(path = %entry.path().display(), "skipping folder with a non UTF-8 name");
            continue;
        };
        if is_hidden(&name) || !entry.file_type()?.is_dir() {
            continue;
        }
        slugs.push(name);
    }
    slugs.sort();
    Ok(slugs)
}

/// Lists the accepted files of a project, sorted by path. Hidden entries,
/// symlinks, the root `note.md` and unknown file types are skipped.
pub fn scan_files(project_dir: &Path) -> io::Result<Vec<ScannedFile>> {
    let mut files = Vec::new();
    walk(project_dir, project_dir, 0, &mut files)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<ScannedFile>) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if is_hidden(&name) {
            continue;
        }
        let file_type = entry.file_type()?;
        let path = entry.path();
        if file_type.is_dir() {
            walk(root, &path, depth + 1, out)?;
            continue;
        }
        if !file_type.is_file() || (depth == 0 && name == NOTE_FILE) {
            continue;
        }
        let Some((_, ext)) = name.rsplit_once('.') else {
            continue;
        };
        let extension = ext.to_ascii_lowercase();
        let Some(kind) = FileKind::from_extension(&extension) else {
            continue;
        };
        let meta = entry.metadata()?;
        let relative = path
            .strip_prefix(root)
            .map_err(io::Error::other)?
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        out.push(ScannedFile {
            path: relative,
            name,
            extension,
            kind,
            size: meta.len(),
            modified_ms: mtime_ms(&meta),
        });
    }
    Ok(())
}

/// Writes a file through a temporary sibling and a rename.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", uuid::Uuid::now_v7().simple()));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Moves a file or folder, copying when a rename is not possible (for
/// example across file systems).
pub fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) if src.is_file() => {
            std::fs::copy(src, dst)?;
            std::fs::remove_file(src)
        }
        Err(err) => Err(err),
    }
}

/// `dir/stem.ext`, or `dir/stem-2.ext`, `dir/stem-3.ext`... when taken.
pub fn unique_file_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let candidate = dir.join(format!("{stem}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }
    (2..)
        .map(|n| dir.join(format!("{stem}-{n}.{ext}")))
        .find(|p| !p.exists())
        .expect("an unused file name")
}

/// Rejects folder names that could escape the library.
pub fn validate_slug(slug: &str) -> Result<()> {
    let valid =
        !slug.is_empty() && !is_hidden(slug) && !slug.contains(['/', '\\', '\0']) && slug.len() <= 255;
    if valid {
        Ok(())
    } else {
        Err(Error::not_found(format!("project '{slug}'")))
    }
}

/// Rejects relative paths that are absolute or climb out of a project.
pub fn validate_relative_path(path: &str) -> Result<()> {
    let valid = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != ".." && !is_hidden(part));
    if valid {
        Ok(())
    } else {
        Err(Error::bad_request(format!("invalid file path '{path}'")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_accepted_files_only() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("models/parts")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        std::fs::write(root.join("note.md"), "x").unwrap();
        std::fs::write(root.join("README.md"), "x").unwrap();
        std::fs::write(root.join("models/Engine.STL"), "x").unwrap();
        std::fs::write(root.join("models/parts/gear.3mf"), "xx").unwrap();
        std::fs::write(root.join("models/virus.exe"), "x").unwrap();
        std::fs::write(root.join(".hidden/secret.stl"), "x").unwrap();
        std::fs::write(root.join(".DS_Store"), "x").unwrap();

        let files = scan_files(root).unwrap();
        let paths: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["README.md", "models/Engine.STL", "models/parts/gear.3mf"]);
        assert_eq!(files[1].extension, "stl");
        assert_eq!(files[1].kind, FileKind::Model);
        assert_eq!(files[2].size, 2);
    }

    #[test]
    fn lists_visible_project_folders() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("b-project")).unwrap();
        std::fs::create_dir_all(dir.path().join("a-project")).unwrap();
        std::fs::create_dir_all(dir.path().join(".libr3d")).unwrap();
        std::fs::write(dir.path().join("loose.stl"), "x").unwrap();
        assert_eq!(list_project_dirs(dir.path()).unwrap(), ["a-project", "b-project"]);
    }

    #[test]
    fn unique_file_paths() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(unique_file_path(dir.path(), "a", "stl"), dir.path().join("a.stl"));
        std::fs::write(dir.path().join("a.stl"), "x").unwrap();
        std::fs::write(dir.path().join("a-2.stl"), "x").unwrap();
        assert_eq!(
            unique_file_path(dir.path(), "a", "stl"),
            dir.path().join("a-3.stl")
        );
    }

    #[test]
    fn validates_paths() {
        assert!(validate_slug("my-project").is_ok());
        assert!(validate_slug("Mon projet").is_ok());
        for bad in ["", ".", "..", ".libr3d", "a/b", "a\\b"] {
            assert!(validate_slug(bad).is_err(), "{bad}");
        }
        assert!(validate_relative_path("models/a.stl").is_ok());
        for bad in [
            "",
            "/etc/passwd",
            "../a.stl",
            "models/../../a",
            "a//b",
            ".hidden/a.stl",
            "a\\b",
        ] {
            assert!(validate_relative_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn atomic_write_and_move() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("note.md");
        write_atomic(&path, b"hello").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "hello");
        let dst = dir.path().join("sub/dir/note.md");
        move_path(&path, &dst).unwrap();
        assert!(!path.exists());
        assert_eq!(std::fs::read_to_string(&dst).unwrap(), "hello");
    }
}

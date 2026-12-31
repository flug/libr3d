//! Minimal mesh readers used to compute dimensions and render thumbnails.
//!
//! The browser does the real 3D preview (three.js); the server only needs
//! triangles to measure a model and draw a small picture of it.

mod obj;
mod render;
mod stl;
mod threemf;

use std::path::Path;

pub use render::render_png;

pub type Vec3 = [f32; 3];
pub type Triangle = [Vec3; 3];

/// Files above this size are not parsed (memory guard).
pub const MAX_MESH_FILE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid {format} file: {message}")]
    Invalid { format: &'static str, message: String },
    #[error("unsupported mesh format: {0}")]
    Unsupported(String),
    #[error("mesh file is too large")]
    TooLarge,
    #[error("mesh is empty")]
    Empty,
}

impl MeshError {
    pub(crate) fn invalid(format: &'static str, message: impl Into<String>) -> Self {
        Self::Invalid {
            format,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub triangles: Vec<Triangle>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshStats {
    pub triangles: u64,
    /// Bounding box size (x, y, z) in millimetres.
    pub size: [f64; 3],
}

impl Mesh {
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for v in self.triangles.iter().flatten() {
            if !v.iter().all(|c| c.is_finite()) {
                continue;
            }
            for i in 0..3 {
                min[i] = min[i].min(v[i]);
                max[i] = max[i].max(v[i]);
            }
        }
        min[0].is_finite().then_some((min, max))
    }

    pub fn stats(&self) -> Option<MeshStats> {
        let (min, max) = self.bounds()?;
        let round = |v: f32| (f64::from(v) * 1000.0).round() / 1000.0;
        Some(MeshStats {
            triangles: self.triangles.len() as u64,
            size: [
                round(max[0] - min[0]),
                round(max[1] - min[1]),
                round(max[2] - min[2]),
            ],
        })
    }
}

/// Reads a mesh from bytes, `ext` being the lowercase file extension.
pub fn parse(bytes: &[u8], ext: &str) -> Result<Mesh, MeshError> {
    let mesh = match ext {
        "stl" => stl::parse(bytes)?,
        "obj" => obj::parse(bytes)?,
        "3mf" => threemf::parse(bytes)?,
        other => return Err(MeshError::Unsupported(other.to_string())),
    };
    if mesh.triangles.is_empty() {
        return Err(MeshError::Empty);
    }
    Ok(mesh)
}

/// Reads a mesh file from disk.
pub fn load(path: &Path, ext: &str) -> Result<Mesh, MeshError> {
    if std::fs::metadata(path)?.len() > MAX_MESH_FILE_BYTES {
        return Err(MeshError::TooLarge);
    }
    parse(&std::fs::read(path)?, ext)
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::Triangle;

    /// The 12 triangles of an axis aligned box from the origin to `size`.
    pub fn cuboid(size: [f32; 3]) -> Vec<Triangle> {
        let [x, y, z] = size;
        let p = |i: usize| -> [f32; 3] {
            [
                if i & 1 != 0 { x } else { 0.0 },
                if i & 2 != 0 { y } else { 0.0 },
                if i & 4 != 0 { z } else { 0.0 },
            ]
        };
        let quads = [
            [0, 2, 3, 1], // bottom
            [4, 5, 7, 6], // top
            [0, 1, 5, 4], // front
            [2, 6, 7, 3], // back
            [0, 4, 6, 2], // left
            [1, 3, 7, 5], // right
        ];
        quads
            .iter()
            .flat_map(|q| [[p(q[0]), p(q[1]), p(q[2])], [p(q[0]), p(q[2]), p(q[3])]])
            .collect()
    }

    /// A binary STL of a box.
    pub fn binary_stl(size: [f32; 3]) -> Vec<u8> {
        let triangles = cuboid(size);
        let mut out = vec![0u8; 80];
        out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
        for t in triangles {
            out.extend_from_slice(&[0u8; 12]);
            for v in t {
                for c in v {
                    out.extend_from_slice(&c.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0u8; 2]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_of_a_box() {
        let mesh = Mesh {
            triangles: fixtures::cuboid([20.0, 10.0, 5.5]),
        };
        let stats = mesh.stats().unwrap();
        assert_eq!(stats.triangles, 12);
        assert_eq!(stats.size, [20.0, 10.0, 5.5]);
    }

    #[test]
    fn empty_mesh_has_no_bounds() {
        assert!(Mesh::default().bounds().is_none());
        assert!(matches!(parse(b"", "obj"), Err(MeshError::Empty)));
        assert!(matches!(parse(b"", "ply"), Err(MeshError::Unsupported(_))));
    }
}

//! Accepted file types and where they are stored inside a project.

use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

/// Category of a project file. Each category has its own sub-folder so that
/// every project in the library follows the same layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    /// Printable meshes: STL, 3MF, OBJ...
    Model,
    /// CAD sources: OpenSCAD, STEP, Fusion 360, FreeCAD...
    Cad,
    /// Sliced files ready to print: G-code, resin printer files...
    Gcode,
    /// Pictures of the project.
    Image,
    /// Documentation: PDF, text, markdown.
    Document,
}

const MODEL_EXTENSIONS: &[&str] = &["stl", "3mf", "obj", "ply", "amf", "glb", "gltf", "off"];

const CAD_EXTENSIONS: &[&str] = &[
    "scad",
    "step",
    "stp",
    "iges",
    "igs",
    "brep",
    "brp",
    "f3d",
    "f3z",
    "fcstd",
    "fcstd1",
    "sldprt",
    "sldasm",
    "slddrw",
    "ipt",
    "iam",
    "x_t",
    "x_b",
    "sat",
    "3dm",
    "skp",
    "blend",
    "dwg",
    "dxf",
    "svg",
    "fcmacro",
    "shapr",
    "onshape",
    "123dx",
    "catpart",
    "catproduct",
    "prt",
    "asm",
    "par",
    "psm",
];

const GCODE_EXTENSIONS: &[&str] = &[
    "gcode", "gco", "g", "bgcode", "ufp", "ctb", "cbddlp", "photon", "pwmo", "pwmx", "pwma", "pws", "pw0",
    "pwx", "sl1", "sl1s", "goo", "prz", "jxs", "zcode",
];

const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];

const DOCUMENT_EXTENSIONS: &[&str] = &["pdf", "md", "txt", "ini", "json"];

/// Mesh formats the server can read to compute dimensions and thumbnails.
pub const MESH_EXTENSIONS: &[&str] = &["stl", "obj", "3mf"];

impl FileKind {
    pub const ALL: [FileKind; 5] = [
        FileKind::Model,
        FileKind::Cad,
        FileKind::Gcode,
        FileKind::Image,
        FileKind::Document,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            FileKind::Model => "model",
            FileKind::Cad => "cad",
            FileKind::Gcode => "gcode",
            FileKind::Image => "image",
            FileKind::Document => "document",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            FileKind::Model => MODEL_EXTENSIONS,
            FileKind::Cad => CAD_EXTENSIONS,
            FileKind::Gcode => GCODE_EXTENSIONS,
            FileKind::Image => IMAGE_EXTENSIONS,
            FileKind::Document => DOCUMENT_EXTENSIONS,
        }
    }

    /// Kind of a file from its (lowercase) extension, `None` when the file
    /// type is not accepted in the library.
    pub fn from_extension(ext: &str) -> Option<Self> {
        let ext = ext.to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|k| k.extensions().contains(&ext.as_str()))
    }

    /// Sub-folder of a project where files of this kind are stored.
    pub fn folder(self) -> &'static str {
        match self {
            FileKind::Model => "models",
            FileKind::Cad => "cad",
            FileKind::Gcode => "gcode",
            FileKind::Image => "images",
            FileKind::Document => "docs",
        }
    }
}

/// True when the server can parse the mesh (dimensions, thumbnails).
pub fn has_mesh_support(ext: &str) -> bool {
    MESH_EXTENSIONS.contains(&ext)
}

/// True when the server can render a thumbnail for this extension.
pub fn has_thumbnail(ext: &str) -> bool {
    has_mesh_support(ext) || IMAGE_EXTENSIONS.contains(&ext)
}

/// MIME type used when serving a file.
pub fn mime_type(ext: &str) -> String {
    let known = match ext {
        "stl" => "model/stl",
        "3mf" => "model/3mf",
        "obj" => "model/obj",
        "ply" => "model/ply",
        "amf" => "application/x-amf",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        "step" | "stp" => "model/step",
        "iges" | "igs" => "model/iges",
        "scad" => "text/x-openscad",
        "gcode" | "gco" | "g" => "text/x-gcode",
        "md" => "text/markdown",
        "svg" => "image/svg+xml",
        _ => "",
    };
    if known.is_empty() {
        mime_guess::from_ext(ext)
            .first_or_octet_stream()
            .essence_str()
            .to_string()
    } else {
        known.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_map_to_kinds() {
        assert_eq!(FileKind::from_extension("STL"), Some(FileKind::Model));
        assert_eq!(FileKind::from_extension("3mf"), Some(FileKind::Model));
        assert_eq!(FileKind::from_extension("scad"), Some(FileKind::Cad));
        assert_eq!(FileKind::from_extension("step"), Some(FileKind::Cad));
        assert_eq!(FileKind::from_extension("bgcode"), Some(FileKind::Gcode));
        assert_eq!(FileKind::from_extension("jpg"), Some(FileKind::Image));
        assert_eq!(FileKind::from_extension("pdf"), Some(FileKind::Document));
        assert_eq!(FileKind::from_extension("exe"), None);
        assert_eq!(FileKind::from_extension("sh"), None);
    }

    #[test]
    fn every_extension_belongs_to_one_kind() {
        let mut seen = std::collections::HashSet::new();
        for kind in FileKind::ALL {
            for ext in kind.extensions() {
                assert!(seen.insert(*ext), "duplicate extension {ext}");
                assert_eq!(FileKind::from_extension(ext), Some(kind));
            }
        }
    }

    #[test]
    fn kinds_round_trip() {
        for kind in FileKind::ALL {
            assert_eq!(FileKind::parse(kind.as_str()), Some(kind));
        }
    }

    #[test]
    fn mime_types() {
        assert_eq!(mime_type("stl"), "model/stl");
        assert_eq!(mime_type("png"), "image/png");
        assert_eq!(mime_type("pdf"), "application/pdf");
        assert_eq!(mime_type("x_t"), "application/octet-stream");
    }
}

//! 3MF reader: a zip archive holding XML meshes, with components and build
//! items placed by affine transforms (including the "production" extension
//! used by PrusaSlicer, Bambu Studio and Orca Slicer, where objects live in
//! separate model files).

use std::collections::HashMap;
use std::io::{BufReader, Cursor, Read};

use quick_xml::{Reader, events::BytesStart, events::Event};

use super::{Mesh, MeshError, Triangle, Vec3};

/// Row-vector affine transform: m00 m01 m02 m10 m11 m12 m20 m21 m22 m30 m31 m32.
type Transform = [f32; 12];

const IDENTITY: Transform = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
const MAX_TRIANGLES: usize = 20_000_000;
const MAX_DEPTH: u32 = 16;
const DEFAULT_MODEL_PATH: &str = "3D/3dmodel.model";

#[derive(Default)]
struct Object {
    vertices: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    components: Vec<Reference>,
}

struct Reference {
    object_id: String,
    path: Option<String>,
    transform: Transform,
}

#[derive(Default)]
struct ModelFile {
    unit_scale: f32,
    objects: HashMap<String, Object>,
    build: Vec<Reference>,
}

pub fn parse(bytes: &[u8]) -> Result<Mesh, MeshError> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| MeshError::invalid("3MF", e.to_string()))?;

    let names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .map(|n| n.into_owned())
        .collect();
    let root = root_model_path(&mut archive)
        .filter(|p| names.iter().any(|n| n == p))
        .or_else(|| names.iter().find(|n| *n == DEFAULT_MODEL_PATH).cloned())
        .or_else(|| {
            names
                .iter()
                .find(|n| n.to_ascii_lowercase().ends_with(".model"))
                .cloned()
        })
        .ok_or_else(|| MeshError::invalid("3MF", "no 3D model in archive"))?;

    let mut files = HashMap::new();
    for name in names
        .iter()
        .filter(|n| n.to_ascii_lowercase().ends_with(".model"))
    {
        let entry = archive
            .by_name(name)
            .map_err(|e| MeshError::invalid("3MF", e.to_string()))?;
        files.insert(name.clone(), parse_model(BufReader::new(entry))?);
    }

    let root_file = &files[&root];
    let scale = root_file.unit_scale;
    let mut triangles = Vec::new();
    if root_file.build.is_empty() {
        for id in root_file.objects.keys() {
            instantiate(&files, &root, id, IDENTITY, 0, &mut triangles);
        }
    } else {
        for item in &root_file.build {
            let path = item.path.as_deref().unwrap_or(&root);
            instantiate(&files, path, &item.object_id, item.transform, 0, &mut triangles);
        }
    }
    if scale != 1.0 {
        for v in triangles.iter_mut().flatten() {
            for c in v.iter_mut() {
                *c *= scale;
            }
        }
    }
    Ok(Mesh { triangles })
}

/// Reads `_rels/.rels` to find the main model part.
fn root_model_path<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>) -> Option<String> {
    let mut rels = String::new();
    archive
        .by_name("_rels/.rels")
        .ok()?
        .read_to_string(&mut rels)
        .ok()?;
    let mut reader = Reader::from_str(&rels);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e) | Event::Start(e)) if e.local_name().as_ref() == "Relationship" => {
                let kind = attr(&e, "Type").unwrap_or_default();
                if kind.ends_with("/3dmodel") {
                    return attr(&e, "Target").map(|t| normalize_path(&t));
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

fn normalize_path(path: &str) -> String {
    path.trim_start_matches('/').to_string()
}

fn attr(e: &BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .map(|a| a.value.into_owned())
}

fn attr_f32(e: &BytesStart<'_>, name: &str) -> Option<f32> {
    attr(e, name).and_then(|v| v.trim().parse().ok())
}

fn parse_transform(value: Option<String>) -> Transform {
    let Some(value) = value else { return IDENTITY };
    let numbers: Vec<f32> = value.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    numbers.try_into().unwrap_or(IDENTITY)
}

fn unit_scale(unit: Option<String>) -> f32 {
    match unit.as_deref() {
        Some("micron") => 0.001,
        Some("centimeter") => 10.0,
        Some("inch") => 25.4,
        Some("foot") => 304.8,
        Some("meter") => 1000.0,
        _ => 1.0,
    }
}

fn reference(e: &BytesStart<'_>) -> Option<Reference> {
    Some(Reference {
        object_id: attr(e, "objectid")?,
        path: attr(e, "path").map(|p| normalize_path(&p)),
        transform: parse_transform(attr(e, "transform")),
    })
}

fn parse_model<R: std::io::BufRead>(input: R) -> Result<ModelFile, MeshError> {
    let mut reader = Reader::from_reader(input);
    let mut buf = Vec::new();
    let mut model = ModelFile {
        unit_scale: 1.0,
        ..Default::default()
    };
    let mut current: Option<(String, Object)> = None;
    loop {
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| MeshError::invalid("3MF", e.to_string()))?;
        match event {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "model" => model.unit_scale = unit_scale(attr(&e, "unit")),
                "object" => {
                    if let Some(id) = attr(&e, "id") {
                        current = Some((id, Object::default()));
                    }
                }
                "vertex" => {
                    if let Some((_, object)) = current.as_mut() {
                        let v = [
                            attr_f32(&e, "x").unwrap_or(0.0),
                            attr_f32(&e, "y").unwrap_or(0.0),
                            attr_f32(&e, "z").unwrap_or(0.0),
                        ];
                        object.vertices.push(v);
                    }
                }
                "triangle" => {
                    if let Some((_, object)) = current.as_mut() {
                        let index = |name: &str| attr(&e, name).and_then(|v| v.parse::<u32>().ok());
                        if let (Some(a), Some(b), Some(c)) = (index("v1"), index("v2"), index("v3")) {
                            object.triangles.push([a, b, c]);
                        }
                    }
                }
                "component" => {
                    if let (Some((_, object)), Some(r)) = (current.as_mut(), reference(&e)) {
                        object.components.push(r);
                    }
                }
                "item" => {
                    if let Some(r) = reference(&e) {
                        model.build.push(r);
                    }
                }
                _ => {}
            },
            Event::End(e) if e.local_name().as_ref() == "object" => {
                if let Some((id, object)) = current.take() {
                    model.objects.insert(id, object);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(model)
}

fn apply(t: &Transform, v: Vec3) -> Vec3 {
    [
        v[0] * t[0] + v[1] * t[3] + v[2] * t[6] + t[9],
        v[0] * t[1] + v[1] * t[4] + v[2] * t[7] + t[10],
        v[0] * t[2] + v[1] * t[5] + v[2] * t[8] + t[11],
    ]
}

/// Transform applying `inner` first, then `outer`.
fn compose(inner: &Transform, outer: &Transform) -> Transform {
    let mut out = [0.0; 12];
    for row in 0..3 {
        for col in 0..3 {
            out[row * 3 + col] = (0..3).map(|k| inner[row * 3 + k] * outer[k * 3 + col]).sum();
        }
    }
    let t = apply(outer, [inner[9], inner[10], inner[11]]);
    out[9..12].copy_from_slice(&t);
    out
}

fn instantiate(
    files: &HashMap<String, ModelFile>,
    path: &str,
    object_id: &str,
    transform: Transform,
    depth: u32,
    out: &mut Vec<Triangle>,
) {
    if depth > MAX_DEPTH || out.len() >= MAX_TRIANGLES {
        return;
    }
    let Some(object) = files.get(path).and_then(|f| f.objects.get(object_id)) else {
        return;
    };
    for [a, b, c] in &object.triangles {
        let vertex = |i: &u32| object.vertices.get(*i as usize).map(|v| apply(&transform, *v));
        if let (Some(a), Some(b), Some(c)) = (vertex(a), vertex(b), vertex(c)) {
            out.push([a, b, c]);
        }
    }
    for component in &object.components {
        let child_path = component.path.as_deref().unwrap_or(path);
        let child_transform = compose(&component.transform, &transform);
        instantiate(
            files,
            child_path,
            &component.object_id,
            child_transform,
            depth + 1,
            out,
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use super::*;

    const CUBE_OBJECT: &str = r#"<object id="1" type="model"><mesh><vertices>
<vertex x="0" y="0" z="0"/><vertex x="10" y="0" z="0"/><vertex x="10" y="10" z="0"/><vertex x="0" y="10" z="0"/>
<vertex x="0" y="0" z="10"/><vertex x="10" y="0" z="10"/><vertex x="10" y="10" z="10"/><vertex x="0" y="10" z="10"/>
</vertices><triangles>
<triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="3" v3="2"/>
<triangle v1="4" v2="5" v3="6"/><triangle v1="4" v2="6" v3="7"/>
</triangles></mesh></object>"#;

    pub(crate) fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in files {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    pub(crate) fn simple_3mf() -> Vec<u8> {
        let model = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<resources>{CUBE_OBJECT}</resources>
<build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 100 100 0"/></build>
</model>"#
        );
        archive(&[("3D/3dmodel.model", &model)])
    }

    #[test]
    fn reads_a_simple_model_with_build_transform() {
        let mesh = parse(&simple_3mf()).unwrap();
        assert_eq!(mesh.triangles.len(), 4);
        let (min, max) = mesh.bounds().unwrap();
        assert_eq!(min, [100.0, 100.0, 0.0]);
        assert_eq!(max, [110.0, 110.0, 10.0]);
    }

    #[test]
    fn resolves_components_across_files_and_units() {
        let object_file = format!(
            r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>{CUBE_OBJECT}</resources><build/></model>"#
        );
        let root = r#"<model unit="centimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
<resources><object id="5"><components>
  <component p:path="/3D/Objects/object_1.model" objectid="1" transform="2 0 0 0 2 0 0 0 2 0 0 0"/>
</components></object></resources>
<build><item objectid="5"/></build></model>"#;
        let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
        let bytes = archive(&[
            ("_rels/.rels", rels),
            ("3D/3dmodel.model", root),
            ("3D/Objects/object_1.model", &object_file),
        ]);
        let mesh = parse(&bytes).unwrap();
        assert_eq!(mesh.triangles.len(), 4);
        // 10 mm cube, scaled x2, in centimetres -> 200 mm.
        assert_eq!(mesh.stats().unwrap().size, [200.0, 200.0, 200.0]);
    }

    #[test]
    fn compose_applies_inner_then_outer() {
        let scale: Transform = [2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0];
        let translate: Transform = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 5.0, 0.0, 0.0];
        let t = compose(&translate, &scale);
        assert_eq!(apply(&t, [1.0, 1.0, 1.0]), [12.0, 2.0, 2.0]);
    }

    #[test]
    fn rejects_non_zip_data() {
        assert!(parse(b"not a zip").is_err());
    }
}

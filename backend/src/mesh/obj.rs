//! Wavefront OBJ reader (geometry only).

use super::{Mesh, MeshError};

pub fn parse(bytes: &[u8]) -> Result<Mesh, MeshError> {
    let text = String::from_utf8_lossy(bytes);
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut triangles = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => {
                let coords: Vec<f32> = parts.take(3).filter_map(|p| p.parse().ok()).collect();
                if coords.len() != 3 {
                    return Err(MeshError::invalid(
                        "OBJ",
                        format!("bad vertex on line {}", number + 1),
                    ));
                }
                vertices.push([coords[0], coords[1], coords[2]]);
            }
            Some("f") => {
                let mut face = Vec::with_capacity(4);
                for part in parts {
                    // "i", "i/t", "i//n" or "i/t/n"; negative indices are relative.
                    let index: i64 =
                        part.split('/')
                            .next()
                            .and_then(|i| i.parse().ok())
                            .ok_or_else(|| {
                                MeshError::invalid("OBJ", format!("bad face on line {}", number + 1))
                            })?;
                    let resolved = if index < 0 {
                        vertices.len() as i64 + index
                    } else {
                        index - 1
                    };
                    let vertex = usize::try_from(resolved)
                        .ok()
                        .and_then(|i| vertices.get(i))
                        .ok_or_else(|| {
                            MeshError::invalid(
                                "OBJ",
                                format!("face index out of range on line {}", number + 1),
                            )
                        })?;
                    face.push(*vertex);
                }
                for i in 1..face.len().saturating_sub(1) {
                    triangles.push([face[0], face[i], face[i + 1]]);
                }
            }
            _ => {}
        }
    }
    Ok(Mesh { triangles })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quads_and_relative_indices() {
        let obj = "# square
v 0 0 0
v 4 0 0
v 4 3 0
v 0 3 1
f 1/1/1 2/2/1 3/3/1 4/4/1
f -4 -3 -2
";
        let mesh = parse(obj.as_bytes()).unwrap();
        assert_eq!(mesh.triangles.len(), 3);
        assert_eq!(mesh.stats().unwrap().size, [4.0, 3.0, 1.0]);
    }

    #[test]
    fn rejects_out_of_range_faces() {
        assert!(parse(b"v 0 0 0\nf 1 2 3\n").is_err());
    }
}

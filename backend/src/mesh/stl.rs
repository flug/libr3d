//! STL reader (binary and ASCII).

use super::{Mesh, MeshError, Triangle};

const HEADER_LEN: usize = 80;
const TRIANGLE_LEN: usize = 50;

pub fn parse(bytes: &[u8]) -> Result<Mesh, MeshError> {
    if is_binary(bytes) {
        parse_binary(bytes)
    } else {
        parse_ascii(bytes)
    }
}

/// Some binary files start with "solid" too, so the size is checked first.
fn is_binary(bytes: &[u8]) -> bool {
    if bytes.len() >= HEADER_LEN + 4 {
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        if count
            .checked_mul(TRIANGLE_LEN)
            .and_then(|n| n.checked_add(HEADER_LEN + 4))
            == Some(bytes.len())
        {
            return true;
        }
    }
    let head = &bytes[..bytes.len().min(512)];
    let starts_with_solid = String::from_utf8_lossy(head)
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("solid");
    !starts_with_solid
}

fn parse_binary(bytes: &[u8]) -> Result<Mesh, MeshError> {
    if bytes.len() < HEADER_LEN + 4 {
        return Err(MeshError::invalid("STL", "file is too short"));
    }
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let body = &bytes[HEADER_LEN + 4..];
    // Be lenient with truncated files and trailing data.
    let available = body.len() / TRIANGLE_LEN;
    let count = count.min(available);
    let mut triangles = Vec::with_capacity(count);
    let (chunks, _) = body.as_chunks::<TRIANGLE_LEN>();
    for chunk in chunks.iter().take(count) {
        let f = |offset: usize| f32::from_le_bytes(chunk[offset..offset + 4].try_into().unwrap());
        let v = |base: usize| [f(base), f(base + 4), f(base + 8)];
        triangles.push([v(12), v(24), v(36)]);
    }
    Ok(Mesh { triangles })
}

fn parse_ascii(bytes: &[u8]) -> Result<Mesh, MeshError> {
    let text = String::from_utf8_lossy(bytes);
    let mut triangles = Vec::new();
    let mut current: Vec<[f32; 3]> = Vec::with_capacity(3);
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some(word) if word.eq_ignore_ascii_case("vertex") => {
                let coords: Vec<f32> = parts.take(3).filter_map(|p| p.parse().ok()).collect();
                if coords.len() != 3 {
                    return Err(MeshError::invalid("STL", format!("bad vertex line: {line}")));
                }
                current.push([coords[0], coords[1], coords[2]]);
            }
            Some(word) if word.eq_ignore_ascii_case("endloop") => {
                // Polygons with more than 3 vertices are triangulated as a fan.
                for i in 1..current.len().saturating_sub(1) {
                    let t: Triangle = [current[0], current[i], current[i + 1]];
                    triangles.push(t);
                }
                current.clear();
            }
            _ => {}
        }
    }
    Ok(Mesh { triangles })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::fixtures;

    #[test]
    fn reads_binary_stl() {
        let bytes = fixtures::binary_stl([10.0, 20.0, 30.0]);
        let mesh = parse(&bytes).unwrap();
        assert_eq!(mesh.triangles.len(), 12);
        assert_eq!(mesh.stats().unwrap().size, [10.0, 20.0, 30.0]);
    }

    #[test]
    fn reads_binary_stl_with_solid_header() {
        let mut bytes = fixtures::binary_stl([1.0, 1.0, 1.0]);
        bytes[..5].copy_from_slice(b"solid");
        assert_eq!(parse(&bytes).unwrap().triangles.len(), 12);
    }

    #[test]
    fn reads_ascii_stl() {
        let ascii = "solid test
  facet normal 0 0 1
    outer loop
      vertex 0 0 0
      vertex 10 0 0
      vertex 0 5 2.5
    endloop
  endfacet
endsolid test
";
        let mesh = parse(ascii.as_bytes()).unwrap();
        assert_eq!(mesh.triangles.len(), 1);
        assert_eq!(mesh.stats().unwrap().size, [10.0, 5.0, 2.5]);
    }

    #[test]
    fn truncated_binary_is_tolerated() {
        let bytes = fixtures::binary_stl([1.0, 1.0, 1.0]);
        let truncated = &bytes[..bytes.len() - 60];
        assert_eq!(parse_binary(truncated).unwrap().triangles.len(), 10);
        assert!(parse_binary(&bytes[..10]).is_err());
    }
}

//! Tiny software rasterizer producing isometric-like PNG thumbnails.

use image::{ImageFormat, Rgba, RgbaImage};

use super::{Mesh, MeshError, Vec3};

/// Supersampling factor used for anti-aliasing.
const SSAA: u32 = 2;
const MARGIN: f32 = 0.08;
const BASE_COLOR: [f32; 3] = [0.42, 0.52, 0.98];
const AMBIENT: f32 = 0.28;

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: Vec3) -> Vec3 {
    let len = dot(v, v).sqrt();
    if len > 0.0 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        v
    }
}

/// Camera basis looking at the model from the front-right, above (Z up).
fn camera() -> (Vec3, Vec3, Vec3) {
    let (azimuth, elevation) = (35f32.to_radians(), 28f32.to_radians());
    let eye = [
        elevation.cos() * azimuth.sin(),
        -elevation.cos() * azimuth.cos(),
        elevation.sin(),
    ];
    let forward = [-eye[0], -eye[1], -eye[2]];
    let right = normalize(cross(forward, [0.0, 0.0, 1.0]));
    let up = cross(right, forward);
    (right, up, eye)
}

/// Renders `mesh` into a `size` x `size` PNG with a transparent background.
pub fn render_png(mesh: &Mesh, size: u32) -> Result<Vec<u8>, MeshError> {
    let (min, max) = mesh.bounds().ok_or(MeshError::Empty)?;
    let center = [
        (min[0] + max[0]) / 2.0,
        (min[1] + max[1]) / 2.0,
        (min[2] + max[2]) / 2.0,
    ];
    let (right, up, eye) = camera();
    let project = |v: Vec3| {
        let p = sub(v, center);
        [dot(p, right), dot(p, up), dot(p, eye)]
    };

    // Screen-space extent of the projected model.
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    let projected: Vec<[Vec3; 3]> = mesh
        .triangles
        .iter()
        .filter(|t| t.iter().flatten().all(|c| c.is_finite()))
        .map(|t| {
            let p = [project(t[0]), project(t[1]), project(t[2])];
            for v in &p {
                lo[0] = lo[0].min(v[0]);
                lo[1] = lo[1].min(v[1]);
                hi[0] = hi[0].max(v[0]);
                hi[1] = hi[1].max(v[1]);
            }
            p
        })
        .collect();
    let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    if !extent.is_finite() || extent <= 0.0 {
        return Err(MeshError::Empty);
    }

    let canvas = (size * SSAA) as usize;
    let scale = canvas as f32 * (1.0 - 2.0 * MARGIN) / extent;
    let offset = [
        canvas as f32 / 2.0 - (lo[0] + hi[0]) / 2.0 * scale,
        canvas as f32 / 2.0 + (lo[1] + hi[1]) / 2.0 * scale,
    ];
    let to_screen = |v: Vec3| [v[0] * scale + offset[0], offset[1] - v[1] * scale, v[2]];

    let light = normalize([-0.45, 0.65, 0.6]);
    let half = normalize([light[0], light[1], light[2] + 1.0]);
    let mut depth = vec![f32::NEG_INFINITY; canvas * canvas];
    let mut color = vec![[0u8; 4]; canvas * canvas];

    for tri in &projected {
        let mut normal = normalize(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
        if normal[2] < 0.0 {
            // Two-sided lighting: always light the face seen by the camera.
            normal = [-normal[0], -normal[1], -normal[2]];
        }
        let diffuse = dot(normal, light).max(0.0);
        let specular = dot(normal, half).max(0.0).powi(48) * 0.35;
        let shade = AMBIENT + (1.0 - AMBIENT) * diffuse;
        let rgba = [
            ((BASE_COLOR[0] * shade + specular).min(1.0) * 255.0) as u8,
            ((BASE_COLOR[1] * shade + specular).min(1.0) * 255.0) as u8,
            ((BASE_COLOR[2] * shade + specular).min(1.0) * 255.0) as u8,
            255,
        ];

        let [a, b, c] = [to_screen(tri[0]), to_screen(tri[1]), to_screen(tri[2])];
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-9 {
            continue;
        }
        let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
        let max_x = (a[0].max(b[0]).max(c[0]).ceil() as usize).min(canvas - 1);
        let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
        let max_y = (a[1].max(b[1]).max(c[1]).ceil() as usize).min(canvas - 1);
        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let w0 = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                let w1 = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                let i = y * canvas + x;
                if z > depth[i] {
                    depth[i] = z;
                    color[i] = rgba;
                }
            }
        }
    }

    // Downsample (box filter, alpha weighted).
    let mut image = RgbaImage::new(size, size);
    let ssaa = SSAA as usize;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let mut sum = [0u32; 4];
        for dy in 0..ssaa {
            for dx in 0..ssaa {
                let c = color[(y as usize * ssaa + dy) * canvas + x as usize * ssaa + dx];
                let alpha = u32::from(c[3]);
                for k in 0..3 {
                    sum[k] += u32::from(c[k]) * alpha;
                }
                sum[3] += alpha;
            }
        }
        let channel = |k: usize| sum[k].checked_div(sum[3]).map(|v| v as u8);
        if let (Some(r), Some(g), Some(b)) = (channel(0), channel(1), channel(2)) {
            *pixel = Rgba([r, g, b, (sum[3] / (ssaa * ssaa) as u32) as u8]);
        }
    }

    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| MeshError::invalid("PNG", e.to_string()))?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::fixtures;

    #[test]
    fn renders_a_box() {
        let mesh = Mesh {
            triangles: fixtures::cuboid([30.0, 20.0, 10.0]),
        };
        let png = render_png(&mesh, 64).unwrap();
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(image.dimensions(), (64, 64));
        let opaque = image.pixels().filter(|p| p[3] == 255).count();
        let transparent = image.pixels().filter(|p| p[3] == 0).count();
        assert!(opaque > 500, "model should cover the center ({opaque} px)");
        assert!(transparent > 500, "background should stay transparent");
        // The center pixel belongs to the model.
        assert_eq!(image.get_pixel(32, 32)[3], 255);
    }

    #[test]
    fn empty_mesh_is_an_error() {
        assert!(render_png(&Mesh::default(), 64).is_err());
    }
}

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{CoreError, CoreResult};
use crate::geometry::Bounds;

/// Triangle soup in millimeters.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub triangles: Vec<[[f64; 3]; 3]>,
}

impl Mesh {
    pub fn bounds(&self) -> CoreResult<Bounds> {
        if self.triangles.is_empty() {
            return Err(CoreError::Message("The mesh has no triangles.".into()));
        }
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for triangle in &self.triangles {
            for vertex in triangle {
                if vertex.iter().any(|n| !n.is_finite()) {
                    return Err(CoreError::Message(
                        "The mesh contains a non-finite coordinate.".into(),
                    ));
                }
                for axis in 0..3 {
                    min[axis] = min[axis].min(vertex[axis]);
                    max[axis] = max[axis].max(vertex[axis]);
                }
            }
        }
        Ok(Bounds { min, max })
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }
}

pub fn cube_triangles(size: f64) -> Vec<[[f64; 3]; 3]> {
    let s = size;
    let faces = [
        ([0.0, 0.0, 0.0], [s, 0.0, 0.0], [s, s, 0.0], [0.0, s, 0.0]),
        ([0.0, 0.0, s], [0.0, s, s], [s, s, s], [s, 0.0, s]),
        ([0.0, 0.0, 0.0], [0.0, 0.0, s], [s, 0.0, s], [s, 0.0, 0.0]),
        ([0.0, s, 0.0], [s, s, 0.0], [s, s, s], [0.0, s, s]),
        ([0.0, 0.0, 0.0], [0.0, s, 0.0], [0.0, s, s], [0.0, 0.0, s]),
        ([s, 0.0, 0.0], [s, 0.0, s], [s, s, s], [s, s, 0.0]),
    ];
    let mut triangles = Vec::with_capacity(12);
    for (a, b, c, d) in faces {
        triangles.push([a, b, c]);
        triangles.push([a, c, d]);
    }
    triangles
}

pub fn read_stl(path: &Path) -> CoreResult<Mesh> {
    let mut file = File::open(path).map_err(|error| CoreError::read(path, error))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|error| CoreError::read(path, error))?;
    parse_stl(&bytes)
        .map_err(|message| CoreError::Message(format!("{path}: {message}", path = path.display())))
}

pub fn parse_stl(bytes: &[u8]) -> Result<Mesh, String> {
    if bytes.len() >= 84 {
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        let expected = 84usize.saturating_add(count.saturating_mul(50));
        if count > 0 && expected == bytes.len() {
            return parse_binary(bytes, count);
        }
    }
    let text = String::from_utf8_lossy(bytes);
    if text.trim_start().starts_with("solid") {
        return parse_ascii(&text);
    }
    Err("This file is neither a binary STL nor an ASCII STL.".into())
}

fn parse_binary(bytes: &[u8], count: usize) -> Result<Mesh, String> {
    const LIMIT: usize = 2_000_000;
    if count > LIMIT {
        return Err(format!(
            "This STL has {count} triangles, above the {LIMIT} triangle limit."
        ));
    }
    let mut triangles = Vec::with_capacity(count);
    let (chunks, _) = bytes[84..].as_chunks::<50>();
    for chunk in chunks.iter().take(count) {
        let mut tri = [[0.0; 3]; 3];
        for (vertex, coords) in tri.iter_mut().enumerate() {
            for (axis, slot) in coords.iter_mut().enumerate() {
                let offset = 12 + vertex * 12 + axis * 4;
                let raw =
                    f32::from_le_bytes(chunk[offset..offset + 4].try_into().expect("4 bytes"));
                *slot = f64::from(raw);
            }
        }
        triangles.push(tri);
    }
    Ok(Mesh { triangles })
}

fn parse_ascii(text: &str) -> Result<Mesh, String> {
    let mut triangles = Vec::new();
    let mut current = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("vertex") {
            let mut coords = [0.0; 3];
            let mut parts = rest.split_whitespace();
            for coord in &mut coords {
                let Some(token) = parts.next() else {
                    return Err("An ASCII STL vertex is missing a coordinate.".into());
                };
                *coord = token
                    .parse()
                    .map_err(|_| format!("Could not read STL coordinate '{token}'."))?;
            }
            current.push(coords);
            if current.len() == 3 {
                triangles.push([current[0], current[1], current[2]]);
                current.clear();
            }
        }
    }
    if triangles.is_empty() {
        return Err("The ASCII STL does not contain a triangle.".into());
    }
    Ok(Mesh { triangles })
}

pub fn write_preview_mesh(path: &Path, triangles: &[[[f64; 3]; 3]]) -> CoreResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| CoreError::write(path, error))?;
    }
    let vertex_count = u32::try_from(triangles.len().saturating_mul(3))
        .map_err(|_| CoreError::Message("The preview mesh has too many vertices.".into()))?;
    let mut bytes = Vec::with_capacity(12 + triangles.len() * 36);
    bytes.extend_from_slice(b"MYSL");
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&vertex_count.to_le_bytes());
    for triangle in triangles {
        for vertex in triangle {
            for coordinate in vertex {
                bytes.extend_from_slice(&(*coordinate as f32).to_le_bytes());
            }
        }
    }
    std::fs::write(path, bytes).map_err(|error| CoreError::write(path, error))
}

pub fn write_stl(path: &Path, name: &str, triangles: &[[[f64; 3]; 3]]) -> CoreResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| CoreError::write(path, error))?;
    }
    let mut bytes = Vec::with_capacity(84 + triangles.len() * 50);
    let mut header = [0u8; 80];
    let label = format!("MySlicer {name}");
    let copy = label.as_bytes();
    header[..copy.len().min(80)].copy_from_slice(&copy[..copy.len().min(80)]);
    bytes.extend_from_slice(&header);
    let count = u32::try_from(triangles.len()).map_err(|_| {
        CoreError::Message(format!(
            "Cannot write an STL with {} triangles.",
            triangles.len()
        ))
    })?;
    bytes.extend_from_slice(&count.to_le_bytes());
    for triangle in triangles {
        bytes.extend_from_slice(&0f32.to_le_bytes());
        bytes.extend_from_slice(&0f32.to_le_bytes());
        bytes.extend_from_slice(&0f32.to_le_bytes());
        for vertex in triangle {
            for axis in vertex {
                bytes.extend_from_slice(&(*axis as f32).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    let mut file = File::create(path).map_err(|error| CoreError::write(path, error))?;
    file.write_all(&bytes)
        .map_err(|error| CoreError::write(path, error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_cube_roundtrip() {
        let dir = std::env::temp_dir().join(format!("myslicer-stl-{}", std::process::id()));
        let path = dir.join("cube.stl");
        let triangles = cube_triangles(20.0);
        write_stl(&path, "cube", &triangles).unwrap();
        let mesh = read_stl(&path).unwrap();
        assert_eq!(mesh.triangle_count(), 12);
        let bounds = mesh.bounds().unwrap();
        assert!((bounds.max[0] - 20.0).abs() < 1e-3);
        assert!((bounds.min[2]).abs() < 1e-3);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_ascii_stl() {
        let ascii = "solid t\nfacet normal 0 0 0\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid t\n";
        let mesh = parse_stl(ascii.as_bytes()).unwrap();
        assert_eq!(mesh.triangle_count(), 1);
    }
}

//! Plane cuts and mesh booleans.
//!
//! A cut keeps both sides and caps each open boundary. Booleans go through
//! Manifold (`manifold-rust`), the same geometry library family OrcaSlicer's
//! mesh booleans belong to, so the inputs do not have to be convex.

use std::collections::HashMap;

use crate::error::{CoreError, CoreResult};
use crate::geometry::{transform_point, Vec3};

type Triangle = [[f64; 3]; 3];
type Mesh = Vec<Triangle>;

const EPS: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Difference,
    Intersection,
}

pub fn bake_mesh(
    triangles: &[Triangle],
    center: Vec3,
    rotation_deg: Vec3,
    scale: Vec3,
    position: Vec3,
) -> Mesh {
    triangles
        .iter()
        .map(|triangle| {
            triangle.map(|vertex| transform_point(vertex, center, rotation_deg, scale, position))
        })
        .collect()
}

pub fn cut_at_z(triangles: &[Triangle], z: f64) -> CoreResult<(Mesh, Mesh)> {
    if !z.is_finite() {
        return Err(CoreError::Message(
            "The cut height has to be a finite number.".into(),
        ));
    }
    cut_with_plane(triangles, [0.0, 0.0, z], [0.0, 0.0, 1.0])
}

pub fn cut_with_plane(
    triangles: &[Triangle],
    origin: Vec3,
    normal: Vec3,
) -> CoreResult<(Mesh, Mesh)> {
    let plane = unit_plane(origin, normal)?;
    let mut below = Vec::new();
    let mut above = Vec::new();
    for triangle in triangles {
        let (positive, negative) = split_triangle(*triangle, plane);
        above.extend(positive);
        below.extend(negative);
    }
    if below.is_empty() || above.is_empty() {
        return Err(CoreError::Message(
            "The plane misses this mesh. Choose a height that passes through it.".into(),
        ));
    }
    below.extend(caps_for(&below, plane, scale(plane.normal, -1.0)));
    above.extend(caps_for(&above, plane, plane.normal));
    Ok((below, above))
}

pub fn mesh_boolean(left: &[Triangle], right: &[Triangle], op: BooleanOp) -> CoreResult<Mesh> {
    let a = soup_to_manifold(left)?;
    let b = soup_to_manifold(right)?;
    let combined = match op {
        BooleanOp::Union => a.union(&b),
        BooleanOp::Difference => a.difference(&b),
        BooleanOp::Intersection => a.intersection(&b),
    };
    manifold_to_soup(&combined)
}

pub fn mesh_volume(triangles: &[Triangle]) -> CoreResult<f64> {
    let solid = soup_to_manifold(triangles)?;
    if solid.is_empty() {
        return Err(CoreError::Message(
            "This mesh has no closed volume to measure.".into(),
        ));
    }
    Ok(solid.volume())
}

fn soup_to_manifold(triangles: &[Triangle]) -> CoreResult<manifold_rust::manifold::Manifold> {
    use manifold_rust::manifold::Manifold;
    use manifold_rust::types::Error;
    use std::collections::HashMap;

    if triangles.is_empty() {
        return Err(CoreError::Message(
            "A Boolean solid needs triangles.".into(),
        ));
    }
    let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut verts = Vec::new();
    let mut indices = Vec::with_capacity(triangles.len() * 3);
    for triangle in triangles {
        for vertex in triangle {
            if vertex.iter().any(|n| !n.is_finite()) {
                return Err(CoreError::Message(
                    "The mesh contains a non-finite coordinate.".into(),
                ));
            }
            let key = (
                (vertex[0] * 1e5).round() as i64,
                (vertex[1] * 1e5).round() as i64,
                (vertex[2] * 1e5).round() as i64,
            );
            let id = if let Some(id) = map.get(&key) {
                *id
            } else {
                let id = u32::try_from(verts.len() / 3).map_err(|_| {
                    CoreError::Message("The mesh has too many vertices for a Boolean.".into())
                })?;
                verts.extend(vertex);
                map.insert(key, id);
                id
            };
            indices.push(id);
        }
    }
    // Manifold wants faces wound so the outside is on the left. A negative
    // signed volume means the soup is wound inward, which is how the STL
    // writer stores a cube, so those faces are reversed before import.
    if signed_volume(triangles) < 0.0 {
        let (chunks, _) = indices.as_chunks_mut::<3>();
        for chunk in chunks {
            chunk.swap(1, 2);
        }
    }
    if let Some(solid) = import_solid(&verts, &indices) {
        return Ok(solid);
    }
    let mut closed = indices.clone();
    if fill_boundary_loops(&mut closed) {
        if let Some(solid) = import_solid(&verts, &closed) {
            return Ok(solid);
        }
    }
    let robust = Manifold::from_mesh_glp_robust(&mesh_gl(&verts, &indices));
    if robust.status() == Error::NoError && !robust.is_empty() && robust.volume() > 1e-6 {
        return Ok(robust);
    }
    Err(CoreError::Message(format!(
        "Manifold could not repair this mesh into a solid ({:?}). Close the holes in your CAD app if the part is still open.",
        robust.status()
    )))
}

fn mesh_gl(verts: &[f64], indices: &[u32]) -> manifold_rust::types::MeshGLP<f64, u32> {
    use manifold_rust::types::MeshGLP;
    MeshGLP {
        num_prop: 3,
        vert_properties: verts.to_vec(),
        tri_verts: indices.to_vec(),
        ..MeshGLP::default()
    }
}

fn import_solid(verts: &[f64], indices: &[u32]) -> Option<manifold_rust::manifold::Manifold> {
    use manifold_rust::manifold::Manifold;
    use manifold_rust::types::Error;
    let solid = Manifold::from_mesh_glp(&mesh_gl(verts, indices));
    if solid.status() == Error::NoError && !solid.is_empty() && solid.volume() > 1e-6 {
        Some(solid)
    } else {
        None
    }
}

/// Fans each open boundary loop. This is the same hole close a mesh repair
/// does for a single missing face.
fn fill_boundary_loops(indices: &mut Vec<u32>) -> bool {
    use std::collections::HashMap;
    let (tris, _) = indices.as_chunks::<3>();
    let mut grouped: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::new();
    for tri in tris {
        for edge in 0..3 {
            let start = tri[edge];
            let end = tri[(edge + 1) % 3];
            let key = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            grouped.entry(key).or_default().push((start, end));
        }
    }
    let mut links: HashMap<u32, Vec<u32>> = HashMap::new();
    for instances in grouped.into_values() {
        if instances.len() == 1 {
            let (start, end) = instances[0];
            links.entry(start).or_default().push(end);
        }
    }
    if links.is_empty() {
        return false;
    }
    let mut added = Vec::new();
    let mut guard = 0;
    while let Some(start) = links.keys().next().copied() {
        guard += 1;
        if guard > 10_000 {
            break;
        }
        let mut loop_idx = Vec::new();
        let mut cursor = start;
        let mut closed = false;
        for _ in 0..links.len() + 1 {
            let Some(nexts) = links.get_mut(&cursor) else {
                break;
            };
            let Some(next) = nexts.pop() else {
                links.remove(&cursor);
                break;
            };
            if nexts.is_empty() {
                links.remove(&cursor);
            }
            loop_idx.push(cursor);
            cursor = next;
            if cursor == start {
                closed = true;
                break;
            }
        }
        if closed && loop_idx.len() >= 3 {
            for index in 1..loop_idx.len() - 1 {
                // Opposite the boundary walk, so the new face cancels the open edges.
                added.extend([loop_idx[0], loop_idx[index + 1], loop_idx[index]]);
            }
        }
    }
    if added.is_empty() {
        return false;
    }
    indices.extend(added);
    true
}

pub(crate) fn manifold_to_soup(solid: &manifold_rust::manifold::Manifold) -> CoreResult<Mesh> {
    use manifold_rust::types::Error;
    if solid.status() != Error::NoError || solid.is_empty() {
        return Err(CoreError::Message(
            "The Boolean result is empty. The solids need to overlap, and a difference cannot remove the whole part."
                .into(),
        ));
    }
    let mesh = solid.get_mesh_glp::<f64, u32>(-1);
    let stride = mesh.num_prop as usize;
    if stride < 3 {
        return Err(CoreError::Message(
            "Manifold returned a mesh without positions.".into(),
        ));
    }
    let mut triangles = Vec::with_capacity(mesh.tri_verts.len() / 3);
    let (chunks, _) = mesh.tri_verts.as_chunks::<3>();
    for chunk in chunks {
        let mut corners = [[0.0; 3]; 3];
        for (corner, index) in corners.iter_mut().zip(chunk) {
            let start = *index as usize * stride;
            if start + 2 >= mesh.vert_properties.len() {
                return Err(CoreError::Message(
                    "Manifold returned a triangle past its vertices.".into(),
                ));
            }
            *corner = [
                mesh.vert_properties[start],
                mesh.vert_properties[start + 1],
                mesh.vert_properties[start + 2],
            ];
        }
        triangles.push(corners);
    }
    if triangles.is_empty() {
        return Err(CoreError::Message(
            "The Boolean result is empty. The solids need to overlap.".into(),
        ));
    }
    Ok(triangles)
}

fn signed_volume(triangles: &[Triangle]) -> f64 {
    triangles
        .iter()
        .map(|triangle| dot(triangle[0], cross(triangle[1], triangle[2])) / 6.0)
        .sum()
}

pub fn parse_boolean_op(text: &str) -> CoreResult<BooleanOp> {
    match text {
        "union" => Ok(BooleanOp::Union),
        "difference" => Ok(BooleanOp::Difference),
        "intersection" => Ok(BooleanOp::Intersection),
        _ => Err(CoreError::Message(
            "Boolean operation must be union, difference, or intersection.".into(),
        )),
    }
}

#[derive(Clone, Copy)]
struct Plane {
    origin: Vec3,
    normal: Vec3,
}

fn unit_plane(origin: Vec3, normal: Vec3) -> CoreResult<Plane> {
    let len = length(normal);
    if len < 1e-12 || !origin.iter().all(|n| n.is_finite()) {
        return Err(CoreError::Message(
            "The cut plane needs a real point and a direction.".into(),
        ));
    }
    Ok(Plane {
        origin,
        normal: scale(normal, 1.0 / len),
    })
}

fn split_triangle(triangle: Triangle, plane: Plane) -> (Mesh, Mesh) {
    let distances = triangle.map(|vertex| distance(vertex, plane));
    let any_out = distances.iter().any(|d| *d < -EPS);
    let any_in = distances.iter().any(|d| *d > EPS);
    if !any_out {
        return (vec![triangle], Vec::new());
    }
    if !any_in {
        return (Vec::new(), vec![triangle]);
    }
    let inside = triangulate(&clip_polygon(&triangle, distances, plane, true));
    let outside = triangulate(&clip_polygon(&triangle, distances, plane, false));
    (inside, outside)
}

fn clip_polygon(
    triangle: &[[f64; 3]; 3],
    distances: [f64; 3],
    plane: Plane,
    keep_inside: bool,
) -> Vec<Vec3> {
    let mut output = Vec::new();
    for index in 0..3 {
        let next = (index + 1) % 3;
        let start = triangle[index];
        let end = triangle[next];
        let start_keep = kept(distances[index], keep_inside);
        let end_keep = kept(distances[next], keep_inside);
        if start_keep && end_keep {
            output.push(end);
        } else if start_keep && !end_keep {
            output.push(intersect(
                start,
                end,
                distances[index],
                distances[next],
                plane,
            ));
        } else if !start_keep && end_keep {
            output.push(intersect(
                start,
                end,
                distances[index],
                distances[next],
                plane,
            ));
            output.push(end);
        }
    }
    output
}

fn kept(distance: f64, keep_inside: bool) -> bool {
    if keep_inside {
        distance >= -EPS
    } else {
        distance <= EPS
    }
}

fn intersect(start: Vec3, end: Vec3, start_d: f64, end_d: f64, plane: Plane) -> Vec3 {
    let denom = start_d - end_d;
    if denom.abs() < 1e-15 {
        return start;
    }
    let t = start_d / denom;
    let point = add(start, scale(sub(end, start), t));
    // Snap onto the plane so cap detection sees the new edge.
    let correction = -distance(point, plane);
    add(point, scale(plane.normal, correction))
}

fn triangulate(polygon: &[Vec3]) -> Mesh {
    if polygon.len() < 3 {
        return Vec::new();
    }
    let mut triangles = Vec::new();
    for index in 1..polygon.len() - 1 {
        let triangle = [polygon[0], polygon[index], polygon[index + 1]];
        if triangle_area(triangle) > 1e-8 {
            triangles.push(triangle);
        }
    }
    triangles
}

fn caps_for(triangles: &[Triangle], plane: Plane, outward: Vec3) -> Mesh {
    let mut grouped: HashMap<(Quant, Quant), Vec<(Vec3, Vec3)>> = HashMap::new();
    for triangle in triangles {
        for edge in 0..3 {
            let start = triangle[edge];
            let end = triangle[(edge + 1) % 3];
            if distance(start, plane).abs() > 1e-4 || distance(end, plane).abs() > 1e-4 {
                continue;
            }
            let key = undirected(start, end);
            grouped.entry(key).or_default().push((start, end));
        }
    }
    let mut links: HashMap<Quant, Vec<(Quant, Vec3)>> = HashMap::new();
    for instances in grouped.into_values() {
        if instances.len() == 1 {
            let (start, end) = instances[0];
            links
                .entry(quant(start))
                .or_default()
                .push((quant(end), end));
        }
    }
    let mut caps = Vec::new();
    let mut guard = 0;
    while let Some(start_key) = links.keys().next().copied() {
        guard += 1;
        if guard > 10_000 {
            break;
        }
        let mut loop_points = Vec::new();
        let mut cursor = start_key;
        let mut closed = false;
        for _ in 0..links.len() + 1 {
            let Some(nexts) = links.get_mut(&cursor) else {
                break;
            };
            let Some((next_key, point)) = nexts.pop() else {
                links.remove(&cursor);
                break;
            };
            if nexts.is_empty() {
                links.remove(&cursor);
            }
            loop_points.push(point);
            cursor = next_key;
            if cursor == start_key {
                closed = true;
                break;
            }
        }
        if closed {
            caps.extend(fan(&loop_points, outward));
        }
    }
    caps
}

fn fan(points: &[Vec3], outward: Vec3) -> Mesh {
    let mut triangles = triangulate(points);
    if let Some(triangle) = triangles.first() {
        let normal = cross(sub(triangle[1], triangle[0]), sub(triangle[2], triangle[0]));
        if dot(normal, outward) < 0.0 {
            for triangle in &mut triangles {
                triangle.swap(1, 2);
            }
        }
    }
    triangles
}

fn triangle_area(triangle: [[f64; 3]; 3]) -> f64 {
    length(cross(
        sub(triangle[1], triangle[0]),
        sub(triangle[2], triangle[0]),
    )) * 0.5
}

fn distance(point: Vec3, plane: Plane) -> f64 {
    dot(sub(point, plane.origin), plane.normal)
}

type Quant = (i64, i64, i64);

fn quant(point: Vec3) -> Quant {
    (
        (point[0] * 1e5).round() as i64,
        (point[1] * 1e5).round() as i64,
        (point[2] * 1e5).round() as i64,
    )
}

fn undirected(start: Vec3, end: Vec3) -> (Quant, Quant) {
    let a = quant(start);
    let b = quant(end);
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: Vec3, factor: f64) -> Vec3 {
    [a[0] * factor, a[1] * factor, a[2] * factor]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stl::cube_triangles;

    fn translate(triangles: &[[[f64; 3]; 3]], by: Vec3) -> Vec<[[f64; 3]; 3]> {
        triangles
            .iter()
            .map(|triangle| triangle.map(|vertex| add(vertex, by)))
            .collect()
    }

    #[test]
    fn cuts_a_cube_into_two_closed_solids() {
        let cube = cube_triangles(10.0);
        let whole = signed_volume(&cube);
        let (below, above) = cut_at_z(&cube, 4.0).unwrap();
        let lower = signed_volume(&below);
        let upper = signed_volume(&above);
        assert!(
            (lower + upper - whole).abs() < 1.0,
            "{lower} + {upper} vs {whole}"
        );
        assert!((lower.abs() - 400.0).abs() < 5.0, "lower {lower}");
        assert!((upper.abs() - 600.0).abs() < 5.0, "upper {upper}");
    }

    #[test]
    fn boolean_on_overlapping_cubes() {
        let left = cube_triangles(10.0);
        let right = translate(&left, [5.0, 5.0, 5.0]);
        let intersection = mesh_boolean(&left, &right, BooleanOp::Intersection).unwrap();
        let difference = mesh_boolean(&left, &right, BooleanOp::Difference).unwrap();
        let union = mesh_boolean(&left, &right, BooleanOp::Union).unwrap();
        assert!((mesh_volume(&intersection).unwrap() - 125.0).abs() < 8.0);
        assert!((mesh_volume(&difference).unwrap() - 875.0).abs() < 8.0);
        assert!((mesh_volume(&union).unwrap() - 1875.0).abs() < 8.0);
    }

    #[test]
    fn boolean_accepts_a_non_convex_result() {
        let cube = cube_triangles(10.0);
        let bite = translate(&cube_triangles(4.0), [6.0, 6.0, 6.0]);
        let bitten = mesh_boolean(&cube, &bite, BooleanOp::Difference).unwrap();
        let extra = translate(&cube_triangles(4.0), [14.0, 0.0, 0.0]);
        let joined = mesh_boolean(&bitten, &extra, BooleanOp::Union).unwrap();
        assert!((mesh_volume(&joined).unwrap() - 1000.0).abs() < 8.0);
    }

    #[test]
    fn repairs_a_cube_that_is_missing_a_face() {
        let mut open = cube_triangles(10.0);
        open.truncate(10);
        let volume = mesh_volume(&open).unwrap();
        assert!((volume - 1000.0).abs() < 8.0, "repaired volume {volume}");
    }

    #[test]
    fn rejects_a_plane_that_misses() {
        let error = cut_at_z(&cube_triangles(10.0), 40.0).unwrap_err();
        assert!(error.to_string().contains("misses"));
    }
}

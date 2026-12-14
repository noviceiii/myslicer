//! Plane cuts and convex mesh booleans.
//!
//! A cut keeps both sides and caps each open boundary. Boolean operations
//! require convex inputs (a cube qualifies). The half-spaces come from each
//! triangle, oriented so the mesh centroid is inside.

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
    let left_planes = convex_planes(left)?;
    let right_planes = convex_planes(right)?;
    let result = match op {
        BooleanOp::Intersection => {
            let mut out = clip_inside(left, &right_planes);
            out.extend(clip_inside(right, &left_planes));
            out
        }
        BooleanOp::Difference => {
            let mut out = clip_outside(left, &right_planes);
            out.extend(flip_mesh(&clip_inside(right, &left_planes)));
            out
        }
        BooleanOp::Union => {
            let mut out = clip_outside(left, &right_planes);
            out.extend(clip_outside(right, &left_planes));
            out
        }
    };
    let result = drop_tiny(result);
    if result.is_empty() {
        return Err(CoreError::Message(
            "The Boolean result is empty. The solids need to overlap, and neither one can cover the other completely for a difference."
                .into(),
        ));
    }
    Ok(result)
}

#[cfg(test)]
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

fn convex_planes(triangles: &[Triangle]) -> CoreResult<Vec<Plane>> {
    if triangles.is_empty() {
        return Err(CoreError::Message(
            "A Boolean solid needs triangles.".into(),
        ));
    }
    let centroid = centroid(triangles);
    let mut planes = Vec::new();
    for triangle in triangles {
        if let Some(plane) = plane_facing(*triangle, centroid) {
            planes.push(plane);
        }
    }
    if planes.is_empty() {
        return Err(CoreError::Message("The mesh has no usable faces.".into()));
    }
    let vertices = triangles.iter().flatten();
    for vertex in vertices {
        for plane in &planes {
            if distance(*vertex, *plane) < -1e-3 {
                return Err(CoreError::Message(
                    "Boolean tools need convex solids, such as the 20 mm cube. Use Cut for a non-convex part."
                        .into(),
                ));
            }
        }
    }
    Ok(planes)
}

fn plane_facing(triangle: [[f64; 3]; 3], interior: Vec3) -> Option<Plane> {
    let normal = cross(sub(triangle[1], triangle[0]), sub(triangle[2], triangle[0]));
    let len = length(normal);
    if len < 1e-12 {
        return None;
    }
    let mut normal = scale(normal, 1.0 / len);
    if dot(sub(interior, triangle[0]), normal) < 0.0 {
        normal = scale(normal, -1.0);
    }
    Some(Plane {
        origin: triangle[0],
        normal,
    })
}

fn centroid(triangles: &[Triangle]) -> Vec3 {
    let mut sum = [0.0, 0.0, 0.0];
    let mut count = 0.0;
    for vertex in triangles.iter().flatten() {
        sum = add(sum, *vertex);
        count += 1.0;
    }
    scale(sum, 1.0 / count)
}

fn clip_inside(triangles: &[Triangle], planes: &[Plane]) -> Mesh {
    let mut current: Mesh = triangles.to_vec();
    for plane in planes {
        let mut next = Vec::new();
        for triangle in current {
            next.extend(split_triangle(triangle, *plane).0);
        }
        current = next;
        if current.is_empty() {
            break;
        }
    }
    current
}

fn clip_outside(triangles: &[Triangle], planes: &[Plane]) -> Mesh {
    let mut remaining: Mesh = triangles.to_vec();
    let mut outside = Vec::new();
    for plane in planes {
        let mut next = Vec::new();
        for triangle in remaining {
            let (inside, out) = split_triangle(triangle, *plane);
            outside.extend(out);
            next.extend(inside);
        }
        remaining = next;
    }
    outside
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

fn flip_mesh(triangles: &[Triangle]) -> Mesh {
    triangles
        .iter()
        .map(|triangle| [triangle[0], triangle[2], triangle[1]])
        .collect()
}

fn drop_tiny(triangles: Mesh) -> Mesh {
    triangles
        .into_iter()
        .filter(|triangle| triangle_area(*triangle) > 1e-8)
        .collect()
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
        let base = signed_volume(&left).abs();
        assert!((signed_volume(&intersection).abs() - 125.0).abs() < 8.0);
        assert!((signed_volume(&difference).abs() - (base - 125.0)).abs() < 8.0);
        assert!((signed_volume(&union).abs() - (base * 2.0 - 125.0)).abs() < 8.0);
    }

    #[test]
    fn rejects_a_plane_that_misses() {
        let error = cut_at_z(&cube_triangles(10.0), 40.0).unwrap_err();
        assert!(error.to_string().contains("misses"));
    }
}

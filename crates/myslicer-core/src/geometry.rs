//! Right-handed millimeters, Z up.
//!
//! A vertex `v` maps to `R(S(v - center)) + position`.
//! `R` is `Rz * Ry * Rx` with degrees. `position` is where `center` lands.

use crate::error::{CoreError, CoreResult};

pub type Vec3 = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    pub fn center(self) -> Vec3 {
        [
            (self.min[0] + self.max[0]) / 2.0,
            (self.min[1] + self.max[1]) / 2.0,
            (self.min[2] + self.max[2]) / 2.0,
        ]
    }

    pub fn size(self) -> Vec3 {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
}

pub fn transform_point(
    point: Vec3,
    center: Vec3,
    rotation_deg: Vec3,
    scale: Vec3,
    position: Vec3,
) -> Vec3 {
    let scaled = [
        (point[0] - center[0]) * scale[0],
        (point[1] - center[1]) * scale[1],
        (point[2] - center[2]) * scale[2],
    ];
    let rotated = rotate(rotation_deg, scaled);
    [
        rotated[0] + position[0],
        rotated[1] + position[1],
        rotated[2] + position[2],
    ]
}

fn rotate(rotation_deg: Vec3, v: Vec3) -> Vec3 {
    let x = rotation_deg[0].to_radians();
    let y = rotation_deg[1].to_radians();
    let z = rotation_deg[2].to_radians();

    let (cx, sx) = (x.cos(), x.sin());
    let y1 = v[1] * cx - v[2] * sx;
    let z1 = v[1] * sx + v[2] * cx;
    let x1 = v[0];

    let (cy, sy) = (y.cos(), y.sin());
    let x2 = x1 * cy + z1 * sy;
    let z2 = -x1 * sy + z1 * cy;
    let y2 = y1;

    let (cz, sz) = (z.cos(), z.sin());
    let x3 = x2 * cz - y2 * sz;
    let y3 = x2 * sz + y2 * cz;
    [x3, y3, z2]
}

pub fn world_bounds(
    raw: Bounds,
    rotation_deg: Vec3,
    scale: Vec3,
    position: Vec3,
) -> CoreResult<Bounds> {
    let center = raw.center();
    let corners = [
        [raw.min[0], raw.min[1], raw.min[2]],
        [raw.max[0], raw.min[1], raw.min[2]],
        [raw.min[0], raw.max[1], raw.min[2]],
        [raw.max[0], raw.max[1], raw.min[2]],
        [raw.min[0], raw.min[1], raw.max[2]],
        [raw.max[0], raw.min[1], raw.max[2]],
        [raw.min[0], raw.max[1], raw.max[2]],
        [raw.max[0], raw.max[1], raw.max[2]],
    ];
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for corner in corners {
        let world = transform_point(corner, center, rotation_deg, scale, position);
        if !world.iter().all(|n| n.is_finite()) {
            return Err(CoreError::Message(
                "The object transform produced a non-finite coordinate.".into(),
            ));
        }
        for axis in 0..3 {
            min[axis] = min[axis].min(world[axis]);
            max[axis] = max[axis].max(world[axis]);
        }
    }
    Ok(Bounds { min, max })
}

/// Move `position` so the transformed mesh's lowest Z is 0. X and Y stay put.
pub fn seat_on_bed(
    raw: Bounds,
    rotation_deg: Vec3,
    scale: Vec3,
    position: Vec3,
) -> CoreResult<Vec3> {
    let world = world_bounds(raw, rotation_deg, scale, position)?;
    Ok([position[0], position[1], position[2] - world.min[2]])
}

/// 3MF item transform: row-major 3x3 then translation, matching an identity of
/// `1 0 0 0 1 0 0 0 1 tx ty tz`.
pub fn threemf_transform(
    center: Vec3,
    rotation_deg: Vec3,
    scale: Vec3,
    position: Vec3,
) -> [f64; 12] {
    let origin = transform_point([0.0, 0.0, 0.0], center, rotation_deg, scale, position);
    let ex = sub(
        transform_point([1.0, 0.0, 0.0], center, rotation_deg, scale, position),
        origin,
    );
    let ey = sub(
        transform_point([0.0, 1.0, 0.0], center, rotation_deg, scale, position),
        origin,
    );
    let ez = sub(
        transform_point([0.0, 0.0, 1.0], center, rotation_deg, scale, position),
        origin,
    );
    [
        ex[0], ey[0], ez[0], ex[1], ey[1], ez[1], ex[2], ey[2], ez[2], origin[0], origin[1],
        origin[2],
    ]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    struct Case {
        name: String,
        #[serde(rename = "rotationDeg")]
        rotation_deg: Vec3,
        scale: Vec3,
        position: Vec3,
        center: Vec3,
        points: Vec<Vec3>,
        expected: Vec<Vec3>,
    }

    #[test]
    fn shared_transform_fixture() {
        let fixture: Fixture =
            serde_json::from_str(include_str!("../../../shared/fixtures/transforms.json"))
                .expect("transform fixture");
        for case in fixture.cases {
            for (point, expected) in case.points.iter().zip(&case.expected) {
                let got = transform_point(
                    *point,
                    case.center,
                    case.rotation_deg,
                    case.scale,
                    case.position,
                );
                for axis in 0..3 {
                    assert!(
                        (got[axis] - expected[axis]).abs() < 1e-6,
                        "{} axis {axis}: {got:?} != {expected:?}",
                        case.name
                    );
                }
            }
        }
    }

    #[test]
    fn seats_a_lifted_box() {
        let raw = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [10.0, 10.0, 10.0],
        };
        let seated = seat_on_bed(raw, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [5.0, 5.0, 20.0]).unwrap();
        let world = world_bounds(raw, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], seated).unwrap();
        assert!((world.min[2]).abs() < 1e-6);
        assert!((seated[0] - 5.0).abs() < 1e-9);
    }

    #[test]
    fn identity_3mf_transform_is_a_translation() {
        let m = threemf_transform(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
            [4.0, 5.0, 6.0],
        );
        let expected = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 4.0, 5.0, 6.0];
        for (got, exp) in m.iter().zip(expected) {
            assert!((got - exp).abs() < 1e-9);
        }
    }
}

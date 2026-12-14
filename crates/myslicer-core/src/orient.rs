use crate::geometry::{world_bounds, Vec3};
use crate::stl::Mesh;

/// Rotation, in degrees, that lays the mesh's shortest axis-aligned dimension
/// upward. Identity wins ties, so a cube is not spun for no reason.
pub fn lay_flat_rotation(mesh: &Mesh) -> Result<Vec3, crate::error::CoreError> {
    let raw = mesh.bounds()?;
    let candidates = [0.0_f64, 90.0, 180.0, 270.0];
    let mut best: Option<(f64, f64, f64, Vec3)> = None;
    for rx in candidates {
        for ry in candidates {
            let rotation = [rx, ry, 0.0];
            let world = world_bounds(raw, rotation, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0])?;
            let size = world.size();
            let height = size[2];
            let base = size[0] * size[1];
            let tilt = rx.abs() + ry.abs();
            let replace = match best {
                None => true,
                Some((best_height, best_base, best_tilt, _)) => {
                    if height < best_height - 1e-4 {
                        true
                    } else if height > best_height + 1e-4 {
                        false
                    } else if base > best_base + 1e-4 {
                        true
                    } else if base < best_base - 1e-4 {
                        false
                    } else {
                        tilt < best_tilt
                    }
                }
            };
            if replace {
                best = Some((height, base, tilt, rotation));
            }
        }
    }
    Ok(best
        .map(|(_, _, _, rotation)| rotation)
        .unwrap_or([0.0, 0.0, 0.0]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stl::cube_triangles;

    fn box_mesh(x: f64, y: f64, z: f64) -> Mesh {
        let mut triangles = cube_triangles(1.0);
        for triangle in &mut triangles {
            for vertex in triangle.iter_mut() {
                vertex[0] *= x;
                vertex[1] *= y;
                vertex[2] *= z;
            }
        }
        Mesh { triangles }
    }

    #[test]
    fn a_cube_stays_unrotated() {
        let mesh = Mesh {
            triangles: cube_triangles(10.0),
        };
        let rotation = lay_flat_rotation(&mesh).unwrap();
        assert_eq!(rotation, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_tall_box_is_laid_on_its_side() {
        let mesh = box_mesh(10.0, 20.0, 40.0);
        let rotation = lay_flat_rotation(&mesh).unwrap();
        let raw = mesh.bounds().unwrap();
        let before = world_bounds(raw, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.0, 0.0, 0.0])
            .unwrap()
            .size()[2];
        let after = world_bounds(raw, rotation, [1.0, 1.0, 1.0], [0.0, 0.0, 0.0])
            .unwrap()
            .size()[2];
        assert!(
            after < before - 1.0,
            "height {after} should be below {before}"
        );
        assert!(after < 15.0, "laid-flat height was {after}");
    }
}

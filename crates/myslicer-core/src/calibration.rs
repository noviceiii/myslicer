//! Printable calibration meshes. Each one is a solid the X2D can slice.
//! Temperatures and speeds are chosen in the slicer; the mesh only marks the bands.

use crate::error::{CoreError, CoreResult};

/// A box from `min` to `max`, in millimeters.
pub fn box_triangles(min: [f64; 3], max: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
    let (x0, y0, z0) = (min[0], min[1], min[2]);
    let (x1, y1, z1) = (max[0], max[1], max[2]);
    let faces = [
        ([x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]),
        ([x0, y0, z1], [x0, y1, z1], [x1, y1, z1], [x1, y0, z1]),
        ([x0, y0, z0], [x0, y0, z1], [x1, y0, z1], [x1, y0, z0]),
        ([x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]),
        ([x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]),
        ([x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]),
    ];
    let mut triangles = Vec::with_capacity(12);
    for (a, b, c, d) in faces {
        triangles.push([a, b, c]);
        triangles.push([a, c, d]);
    }
    triangles
}

fn append(into: &mut Vec<[[f64; 3]; 3]>, extra: Vec<[[f64; 3]; 3]>) {
    into.extend(extra);
}

/// Five bridge bands. Slice it, then set the nozzle temperature per band in the preview notes.
/// Bands from the bed: 190, 200, 210, 220, 230 °C, each 12 mm tall.
pub fn temperature_tower() -> Vec<[[f64; 3]; 3]> {
    let temps = [190, 200, 210, 220, 230];
    let mut triangles = Vec::new();
    for (index, _) in temps.iter().enumerate() {
        let z = index as f64 * 12.0;
        append(
            &mut triangles,
            box_triangles([0.0, 0.0, z], [40.0, 20.0, z + 2.0]),
        );
        append(
            &mut triangles,
            box_triangles([0.0, 0.0, z + 2.0], [8.0, 20.0, z + 10.0]),
        );
        append(
            &mut triangles,
            box_triangles([32.0, 0.0, z + 2.0], [40.0, 20.0, z + 10.0]),
        );
        append(
            &mut triangles,
            box_triangles([0.0, 0.0, z + 10.0], [40.0, 20.0, z + 12.0]),
        );
    }
    triangles
}

/// A hollow square. Compare the wall thickness with the slicer's flow ratio.
pub fn flow_square() -> Vec<[[f64; 3]; 3]> {
    let mut triangles = Vec::new();
    append(
        &mut triangles,
        box_triangles([0.0, 0.0, 0.0], [40.0, 8.0, 20.0]),
    );
    append(
        &mut triangles,
        box_triangles([0.0, 32.0, 0.0], [40.0, 40.0, 20.0]),
    );
    append(
        &mut triangles,
        box_triangles([0.0, 8.0, 0.0], [8.0, 32.0, 20.0]),
    );
    append(
        &mut triangles,
        box_triangles([32.0, 8.0, 0.0], [40.0, 32.0, 20.0]),
    );
    triangles
}

/// Two pillars with a gap, so the nozzle travels and retracts between them.
pub fn retraction_pillars() -> Vec<[[f64; 3]; 3]> {
    let mut triangles = Vec::new();
    append(
        &mut triangles,
        box_triangles([0.0, 0.0, 0.0], [12.0, 12.0, 30.0]),
    );
    append(
        &mut triangles,
        box_triangles([28.0, 0.0, 0.0], [40.0, 12.0, 30.0]),
    );
    triangles
}

/// A stepped wall. Raise outer-wall speed on the upper steps to see pressure advance.
pub fn pressure_advance_steps() -> Vec<[[f64; 3]; 3]> {
    let mut triangles = Vec::new();
    for index in 0..5 {
        let z = index as f64 * 8.0;
        let inset = index as f64 * 3.0;
        append(
            &mut triangles,
            box_triangles([inset, 0.0, z], [50.0 - inset, 8.0, z + 8.0]),
        );
    }
    triangles
}

/// A widening tower. The upper bands need more flow, which shows a volumetric-speed limit.
pub fn volumetric_tower() -> Vec<[[f64; 3]; 3]> {
    let mut triangles = Vec::new();
    for index in 0..4 {
        let z = index as f64 * 15.0;
        let half = 8.0 + index as f64 * 6.0;
        append(
            &mut triangles,
            box_triangles(
                [20.0 - half, 20.0 - half, z],
                [20.0 + half, 20.0 + half, z + 15.0],
            ),
        );
    }
    triangles
}

/// A square ring. Sharp corners show whether the printer rounds them.
pub fn cornering_ring() -> Vec<[[f64; 3]; 3]> {
    let mut triangles = Vec::new();
    append(
        &mut triangles,
        box_triangles([0.0, 0.0, 0.0], [40.0, 8.0, 12.0]),
    );
    append(
        &mut triangles,
        box_triangles([0.0, 32.0, 0.0], [40.0, 40.0, 12.0]),
    );
    append(
        &mut triangles,
        box_triangles([0.0, 8.0, 0.0], [8.0, 32.0, 12.0]),
    );
    append(
        &mut triangles,
        box_triangles([32.0, 8.0, 0.0], [40.0, 32.0, 12.0]),
    );
    triangles
}

/// A thin wall with a step. The step is what input shaping is tuned against.
pub fn input_shaping_wall() -> Vec<[[f64; 3]; 3]> {
    let mut triangles = Vec::new();
    append(
        &mut triangles,
        box_triangles([0.0, 0.0, 0.0], [50.0, 3.0, 20.0]),
    );
    append(
        &mut triangles,
        box_triangles([0.0, 0.0, 20.0], [30.0, 3.0, 40.0]),
    );
    triangles
}

/// A tall thin wall. Vertical fine artifacts show up as repeating bands.
pub fn vfa_wall() -> Vec<[[f64; 3]; 3]> {
    box_triangles([0.0, 0.0, 0.0], [40.0, 3.0, 80.0])
}

/// A plate with a square hole and a slightly smaller peg beside it.
pub fn tolerance_pair() -> CoreResult<Vec<[[f64; 3]; 3]>> {
    use crate::meshops::{mesh_boolean, BooleanOp};
    let plate = box_triangles([0.0, 0.0, 0.0], [46.0, 20.0, 4.0]);
    let cutter = box_triangles([6.0, 6.0, -0.2], [14.0, 14.0, 4.2]);
    let opened = mesh_boolean(&plate, &cutter, BooleanOp::Difference)?;
    let peg = box_triangles([24.0, 6.4, 4.0], [31.2, 13.6, 12.0]);
    mesh_boolean(&opened, &peg, BooleanOp::Union)
}

pub fn calibration_mesh(kind: &str) -> CoreResult<(&'static str, Vec<[[f64; 3]; 3]>)> {
    let (name, mesh) = match kind {
        "temperature" => ("Temperature tower 190-230", temperature_tower()),
        "flow" => ("Flow square", flow_square()),
        "retraction" => ("Retraction pillars", retraction_pillars()),
        "pressure-advance" => ("Pressure advance steps", pressure_advance_steps()),
        "volumetric" => ("Volumetric speed tower", volumetric_tower()),
        "cornering" => ("Cornering ring", cornering_ring()),
        "input-shaping" => ("Input shaping wall", input_shaping_wall()),
        "vfa" => ("VFA wall", vfa_wall()),
        "tolerance" => ("Tolerance peg and hole", tolerance_pair()?),
        other => {
            return Err(CoreError::Message(format!(
                "Unknown calibration '{other}'. Use temperature, flow, retraction, pressure-advance, volumetric, cornering, input-shaping, vfa, or tolerance."
            )));
        }
    };
    if mesh.is_empty() {
        return Err(CoreError::Message("The calibration mesh is empty.".into()));
    }
    Ok((name, mesh))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stl::Mesh;

    #[test]
    fn every_generator_is_a_solid_on_the_bed() {
        for kind in [
            "temperature",
            "flow",
            "retraction",
            "pressure-advance",
            "volumetric",
            "cornering",
            "input-shaping",
            "vfa",
            "tolerance",
        ] {
            let (name, triangles) = calibration_mesh(kind).unwrap();
            assert!(!name.is_empty());
            let mesh = Mesh { triangles };
            let bounds = mesh.bounds().unwrap();
            assert!(
                bounds.min[2].abs() < 1e-6,
                "{kind} does not start on the bed"
            );
            assert!(bounds.max[2] > 10.0, "{kind} is too short");
            assert!(bounds.max[0] <= 60.0, "{kind} is wider than a small test");
        }
    }

    #[test]
    fn temperature_tower_has_five_bands() {
        let (_, triangles) = calibration_mesh("temperature").unwrap();
        let mesh = Mesh { triangles };
        let height = mesh.bounds().unwrap().max[2];
        assert!((height - 60.0).abs() < 1e-6);
    }
}

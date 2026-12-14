use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{CoreError, CoreResult};
use crate::preset::{filament_preset, printer_profile, X2D_ID};
use crate::settings::{catalog, defaults_for, validate_values};

pub const FILAMENT_MATERIALS: &[&str] = &["PLA", "PETG", "ABS", "ASA", "TPU"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub printer_id: String,
    pub plate: Plate,
    #[serde(default = "default_work_plates")]
    pub plates: Vec<WorkPlate>,
    pub objects: Vec<ModelObject>,
    pub process: BTreeMap<String, Value>,
    pub filaments: Vec<Filament>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkPlate {
    pub id: String,
    pub name: String,
}

fn default_work_plates() -> Vec<WorkPlate> {
    vec![WorkPlate {
        id: "plate-1".into(),
        name: "Plate 1".into(),
    }]
}

fn default_plate_id() -> String {
    "plate-1".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plate {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    /// Front-left corner is (0, 0). Z is up.
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelObject {
    pub id: String,
    pub name: String,
    /// Path relative to the project package, or absolute while a session is open.
    pub source_path: String,
    pub position: [f64; 3],
    pub rotation_deg: [f64; 3],
    pub scale: [f64; 3],
    pub center: [f64; 3],
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
    pub filament_index: usize,
    #[serde(default = "default_plate_id")]
    pub plate_id: String,
    /// Painted support facets. `state` 1 enforces, 2 blocks. The 3MF writer
    /// stores these as OrcaSlicer's `slic3rpe:custom_supports` nibble.
    #[serde(default)]
    pub support_paint: Vec<FacetPaint>,
    /// Triangles forced to be the seam. Stored as `slic3rpe:custom_seam`.
    #[serde(default)]
    pub seam_paint: Vec<u32>,
    /// Triangles that receive fuzzy skin. Stored as `slic3rpe:fuzzy_skin`.
    #[serde(default)]
    pub fuzzy_paint: Vec<u32>,
    /// Filament index painted on a triangle, starting at 1. Stored as
    /// `slic3rpe:mmu_segmentation`.
    #[serde(default)]
    pub color_paint: Vec<FacetPaint>,
    /// Mouse-ear brim points in the mesh's own coordinates: x, y, z, radius.
    #[serde(default)]
    pub brim_ears: Vec<BrimEar>,
    /// Inclusive Z bands, in millimeters from the bed, with a layer height.
    #[serde(default)]
    pub layer_bands: Vec<LayerBand>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FacetPaint {
    pub triangle: u32,
    pub state: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerBand {
    pub z_low: f64,
    pub z_high: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrimEar {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub radius: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filament {
    pub id: String,
    pub material: String,
    pub color: String,
    pub spool_id: Option<String>,
    pub settings: BTreeMap<String, Value>,
}

impl Project {
    pub fn default_x2d() -> CoreResult<Self> {
        let profile = printer_profile(X2D_ID)?;
        let cat = catalog()?;
        let mut filament = filament_preset("PLA", "")?;
        filament.id = "filament-1".into();
        Ok(Self {
            version: 1,
            name: "Untitled".into(),
            printer_id: X2D_ID.into(),
            plate: Plate {
                width: profile.bed_width_mm,
                depth: profile.bed_depth_mm,
                height: profile.bed_height_mm,
                origin: "front-left".into(),
            },
            plates: default_work_plates(),
            objects: Vec::new(),
            process: defaults_for(&cat, "process"),
            filaments: vec![filament],
        })
    }
}

pub fn validate_project(project: &Project) -> CoreResult<()> {
    if project.version != 1 {
        return Err(CoreError::Message(format!(
            "This project uses version {}, and MySlicer 0.1.5 opens version 1.",
            project.version
        )));
    }
    if project.name.trim().is_empty() {
        return Err(CoreError::Message(
            "Name the project before saving it.".into(),
        ));
    }
    if project.printer_id == X2D_ID {
        let profile = printer_profile(&project.printer_id)?;
        let height_ok = (project.plate.height - profile.bed_height_mm).abs() <= 0.01
            || (project.plate.height - 260.0).abs() <= 0.01;
        if (project.plate.width - profile.bed_width_mm).abs() > 0.01
            || (project.plate.depth - profile.bed_depth_mm).abs() > 0.01
            || !height_ok
        {
            return Err(CoreError::Message(format!(
                "The plate is {}×{}×{} mm, but the {} build volume is {}×{}×{} mm.",
                project.plate.width,
                project.plate.depth,
                project.plate.height,
                profile.name,
                profile.bed_width_mm,
                profile.bed_depth_mm,
                profile.bed_height_mm
            )));
        }
    } else if project.printer_id.trim().is_empty()
        || !project.plate.width.is_finite()
        || !project.plate.depth.is_finite()
        || !project.plate.height.is_finite()
        || project.plate.width <= 0.0
        || project.plate.depth <= 0.0
        || project.plate.height <= 0.0
    {
        return Err(CoreError::Message(
            "Choose a printer from the profile library. The plate size has to be a positive number of millimetres."
                .into(),
        ));
    }
    if project.filaments.is_empty() {
        return Err(CoreError::Message(
            "Add at least one filament before slicing.".into(),
        ));
    }
    let cat = catalog()?;
    validate_values(&cat, "process", &project.process)?;
    for filament in &project.filaments {
        if filament.material.trim().is_empty() {
            return Err(CoreError::Message(
                "Each filament needs a material, such as PLA.".into(),
            ));
        }
        if !is_hex_color(&filament.color) {
            return Err(CoreError::Message(format!(
                "Filament color '{}' is not a #RRGGBB color.",
                filament.color
            )));
        }
        validate_values(&cat, "filament", &filament.settings)?;
    }
    for plate in &project.plates {
        if plate.id.trim().is_empty() || plate.name.trim().is_empty() {
            return Err(CoreError::Message(
                "Every plate needs an id and a name.".into(),
            ));
        }
    }
    for object in &project.objects {
        if !project
            .plates
            .iter()
            .any(|plate| plate.id == object.plate_id)
        {
            return Err(CoreError::Message(format!(
                "'{}' is on plate '{}', which is not in this project.",
                object.name, object.plate_id
            )));
        }
        if object.filament_index >= project.filaments.len() {
            return Err(CoreError::Message(format!(
                "'{}' points at a filament that is not on this project.",
                object.name
            )));
        }
        if object.source_path.trim().is_empty() {
            return Err(CoreError::Message(format!(
                "'{}' has no mesh file.",
                object.name
            )));
        }
        for (label, value) in [("scale", object.scale), ("position", object.position)] {
            if value.iter().any(|n| !n.is_finite()) {
                return Err(CoreError::Message(format!(
                    "'{}' has a non-finite {label}.",
                    object.name
                )));
            }
        }
        if object.scale.iter().any(|n| *n <= 0.0) {
            return Err(CoreError::Message(format!(
                "'{}' has a scale that is not positive. Use the rotate controls to turn it.",
                object.name
            )));
        }
        for paint in &object.support_paint {
            if paint.state != 1 && paint.state != 2 {
                return Err(CoreError::Message(format!(
                    "Support paint on '{}' must enforce or block. State {} is neither.",
                    object.name, paint.state
                )));
            }
        }
        for paint in &object.color_paint {
            if !(1..=32).contains(&paint.state) {
                return Err(CoreError::Message(format!(
                    "Color paint on '{}' must name a filament from 1 to 32.",
                    object.name
                )));
            }
        }
        for ear in &object.brim_ears {
            if ![ear.x, ear.y, ear.z, ear.radius]
                .into_iter()
                .all(f64::is_finite)
                || ear.radius <= 0.0
                || ear.radius > 40.0
            {
                return Err(CoreError::Message(format!(
                    "A brim ear on '{}' needs a radius between 0 and 40 mm.",
                    object.name
                )));
            }
        }
        for band in &object.layer_bands {
            if !band.z_low.is_finite() || !band.z_high.is_finite() || !band.height.is_finite() {
                return Err(CoreError::Message(format!(
                    "A layer-height band on '{}' is not a finite number.",
                    object.name
                )));
            }
            if band.z_high <= band.z_low {
                return Err(CoreError::Message(format!(
                    "A layer-height band on '{}' ends at or below where it starts.",
                    object.name
                )));
            }
            if !(0.04..=0.32).contains(&band.height) {
                return Err(CoreError::Message(format!(
                    "Layer height {} mm on '{}' is outside 0.04–0.32 mm.",
                    band.height, object.name
                )));
            }
        }
    }
    Ok(())
}

impl Project {
    pub fn objects_on_plate(&self, plate_id: &str) -> Vec<ModelObject> {
        self.objects
            .iter()
            .filter(|object| object.plate_id == plate_id)
            .cloned()
            .collect()
    }
}

pub fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_project_is_a_valid_x2d_pla_job() {
        let project = Project::default_x2d().unwrap();
        validate_project(&project).unwrap();
        assert_eq!(project.plate.height, 261.0);
        assert_eq!(project.filaments[0].material, "PLA");
        assert_eq!(project.process["layer_height"], 0.2);
        assert_eq!(project.process["enable_support"], false);
    }

    #[test]
    fn rejects_a_bad_color_with_a_specific_message() {
        let mut project = Project::default_x2d().unwrap();
        project.filaments[0].color = "red".into();
        let message = validate_project(&project).unwrap_err().to_string();
        assert!(message.contains("#RRGGBB"));
    }

    #[test]
    fn objects_stay_on_their_plate() {
        let mut project = Project::default_x2d().unwrap();
        project.plates.push(WorkPlate {
            id: "plate-2".into(),
            name: "Plate 2".into(),
        });
        project.objects.push(sample_object("a", "plate-1"));
        project.objects.push(sample_object("b", "plate-2"));
        assert_eq!(project.objects_on_plate("plate-2").len(), 1);
        assert_eq!(project.objects_on_plate("plate-2")[0].name, "b");
    }

    fn sample_object(name: &str, plate_id: &str) -> ModelObject {
        ModelObject {
            id: name.into(),
            name: name.into(),
            source_path: "models/x.stl".into(),
            position: [0.0, 0.0, 0.0],
            rotation_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            center: [0.0, 0.0, 0.0],
            bounds_min: [0.0, 0.0, 0.0],
            bounds_max: [1.0, 1.0, 1.0],
            filament_index: 0,
            plate_id: plate_id.into(),
            support_paint: Vec::new(),
            seam_paint: Vec::new(),
            fuzzy_paint: Vec::new(),
            color_paint: Vec::new(),
            brim_ears: Vec::new(),
            layer_bands: Vec::new(),
        }
    }
}

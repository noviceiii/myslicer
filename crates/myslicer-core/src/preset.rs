use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::error::{CoreError, CoreResult};
use crate::model::Filament;
use crate::settings::{catalog, defaults_for, number};

pub const X2D_ID: &str = "bambu-x2d";

#[derive(Debug, Clone, PartialEq)]
pub struct PrinterProfile {
    pub id: &'static str,
    pub name: &'static str,
    pub bed_width_mm: f64,
    pub bed_depth_mm: f64,
    pub bed_height_mm: f64,
    pub max_nozzle_c: f64,
    pub max_bed_c: f64,
    pub max_chamber_c: f64,
    pub nozzle_diameter_mm: f64,
    pub dual_nozzle: bool,
    /// Enclosed X1-class printers stream the chamber camera as RTSPS on this port.
    pub camera_rtsps_port: u16,
}

pub fn printer_profile(id: &str) -> CoreResult<PrinterProfile> {
    if id == X2D_ID {
        Ok(PrinterProfile {
            id: X2D_ID,
            name: "Bambu Lab X2D",
            bed_width_mm: 256.0,
            bed_depth_mm: 256.0,
            bed_height_mm: 261.0,
            max_nozzle_c: 300.0,
            max_bed_c: 120.0,
            max_chamber_c: 65.0,
            nozzle_diameter_mm: 0.4,
            dual_nozzle: true,
            camera_rtsps_port: 322,
        })
    } else {
        Err(CoreError::Message(format!(
            "No built-in printer profile is named '{id}'. Choose a machine from the OrcaSlicer profile library, or use the Bambu Lab X2D profile."
        )))
    }
}

pub fn printer_orca_json(profile: &PrinterProfile) -> Value {
    printer_limits_json(
        profile.name,
        profile.bed_width_mm,
        profile.bed_depth_mm,
        profile.bed_height_mm,
        profile.nozzle_diameter_mm,
    )
}

pub fn printer_limits_json(
    name: &str,
    width_mm: f64,
    depth_mm: f64,
    height_mm: f64,
    nozzle_mm: f64,
) -> Value {
    json!({
        "printer_model": name,
        "nozzle_diameter": [format!("{nozzle_mm}")],
        "printable_area": [
            "0x0",
            format!("{width_mm}x0"),
            format!("{width_mm}x{depth_mm}"),
            format!("0x{depth_mm}"),
        ],
        "printable_height": format!("{height_mm}"),
    })
}

pub fn filament_preset(material: &str, color: &str) -> CoreResult<Filament> {
    let known = [
        ("PLA", 220.0, 55.0, "#F4F4F0"),
        ("PETG", 255.0, 70.0, "#3D7A5A"),
        ("ABS", 270.0, 100.0, "#D6C37A"),
        ("ASA", 270.0, 100.0, "#C4C7CE"),
        ("TPU", 230.0, 35.0, "#E07A3D"),
    ];
    let Some((_, nozzle, bed, default_color)) = known.iter().find(|(name, ..)| *name == material)
    else {
        return Err(CoreError::Message(format!(
            "No built-in preset for '{material}'. Choose PLA, PETG, ABS, ASA, or TPU, or keep the material name and set temperatures yourself."
        )));
    };
    let chosen = if color.is_empty() {
        *default_color
    } else {
        color
    };
    let cat = catalog()?;
    let mut settings = defaults_for(&cat, "filament");
    settings.insert("nozzle_temperature".into(), number(*nozzle));
    settings.insert("nozzle_temperature_initial_layer".into(), number(*nozzle));
    settings.insert("bed_temperature".into(), number(*bed));
    settings.insert("bed_temperature_initial_layer".into(), number(*bed));
    Ok(Filament {
        id: String::new(),
        material: material.to_string(),
        color: chosen.to_string(),
        spool_id: None,
        settings,
    })
}

pub fn filament_orca_extras(material: &str, color: &str) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("filament_type".into(), Value::String(material.to_string()));
    map.insert(
        "filament_colour".into(),
        Value::String(color.trim_start_matches('#').to_string()),
    );
    map.insert("filament_diameter".into(), Value::String("1.75".into()));
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x2d_matches_the_published_main_nozzle_volume() {
        let profile = printer_profile(X2D_ID).unwrap();
        assert_eq!(profile.bed_width_mm, 256.0);
        assert_eq!(profile.bed_depth_mm, 256.0);
        assert_eq!(profile.bed_height_mm, 261.0);
        assert!(profile.dual_nozzle);
        assert_eq!(profile.max_nozzle_c, 300.0);
        let json = printer_orca_json(&profile);
        assert_eq!(json["printable_height"], "261");
        assert_eq!(json["printable_area"][2], "256x256");
    }

    #[test]
    fn pla_preset_stays_inside_x2d_limits() {
        let filament = filament_preset("PLA", "").unwrap();
        assert_eq!(filament.settings["nozzle_temperature"], 220.0);
        assert_eq!(filament.settings["bed_temperature"], 55.0);
        assert!(filament.settings["bed_temperature"].as_f64().unwrap() <= 120.0);
    }
}

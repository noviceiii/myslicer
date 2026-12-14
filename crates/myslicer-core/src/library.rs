//! Printer, filament, and process names from an OrcaSlicer profile library.
//!
//! Vendor indexes live next to their folders (`BBL.json` and `BBL/`). Bed size
//! comes from the nozzle preset that belongs to a machine model. MySlicer does
//! not invent a second list of printers.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq)]
pub struct LibraryMachine {
    pub id: String,
    pub vendor: String,
    pub name: String,
    pub bed_width_mm: f64,
    pub bed_depth_mm: f64,
    pub bed_height_mm: f64,
    pub filament_count: u32,
    pub process_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedProfile {
    pub kind: String,
    pub vendor: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileLibrary {
    pub machines: Vec<LibraryMachine>,
    pub profiles: Vec<NamedProfile>,
    pub errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct VendorFile {
    #[serde(default)]
    name: String,
    #[serde(default)]
    machine_model_list: Vec<VendorEntry>,
    #[serde(default)]
    filament_list: Vec<VendorEntry>,
    #[serde(default)]
    process_list: Vec<VendorEntry>,
}

#[derive(Debug, Deserialize)]
struct VendorEntry {
    name: String,
    #[serde(default)]
    sub_path: String,
}

pub fn load_profile_library(root: &Path) -> CoreResult<ProfileLibrary> {
    if !root.is_dir() {
        return Err(CoreError::Message(format!(
            "The OrcaSlicer profile library {} is not a directory.",
            root.display()
        )));
    }
    let mut machines = Vec::new();
    let mut profiles = Vec::new();
    let mut errors = Vec::new();
    let mut indexes = fs::read_dir(root)
        .map_err(|error| CoreError::read(root, error))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .collect::<Vec<_>>();
    indexes.sort();
    for index in indexes {
        match read_vendor(&index) {
            Ok(Some(vendor)) => {
                let folder = index.with_extension("");
                let filament_count = vendor.filament_list.len() as u32;
                let process_count = vendor.process_list.len() as u32;
                for entry in &vendor.filament_list {
                    profiles.push(NamedProfile {
                        kind: "filament".into(),
                        vendor: vendor.name.clone(),
                        name: entry.name.clone(),
                    });
                }
                for entry in &vendor.process_list {
                    profiles.push(NamedProfile {
                        kind: "process".into(),
                        vendor: vendor.name.clone(),
                        name: entry.name.clone(),
                    });
                }
                for model in &vendor.machine_model_list {
                    let model_path = folder.join(&model.sub_path);
                    match bed_for_model(&model_path) {
                        Ok(bed) => machines.push(LibraryMachine {
                            id: format!("{}/{}", vendor.name, model.name),
                            vendor: vendor.name.clone(),
                            name: model.name.clone(),
                            bed_width_mm: bed.0,
                            bed_depth_mm: bed.1,
                            bed_height_mm: bed.2,
                            filament_count,
                            process_count,
                        }),
                        Err(error) => errors.push(error.to_string()),
                    }
                }
            }
            Ok(None) => {}
            Err(error) => errors.push(error.to_string()),
        }
    }
    machines.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(ProfileLibrary {
        machines,
        profiles,
        errors,
    })
}

fn read_vendor(path: &Path) -> CoreResult<Option<VendorFile>> {
    let text = fs::read_to_string(path).map_err(|error| CoreError::read(path, error))?;
    let vendor: VendorFile = serde_json::from_str(&text).map_err(|error| {
        CoreError::Message(format!(
            "Could not read the vendor index {}: {error}",
            path.display()
        ))
    })?;
    if vendor.machine_model_list.is_empty()
        && vendor.filament_list.is_empty()
        && vendor.process_list.is_empty()
    {
        return Ok(None);
    }
    if vendor.name.is_empty() {
        return Err(CoreError::Message(format!(
            "The vendor index {} has no name.",
            path.display()
        )));
    }
    Ok(Some(vendor))
}

fn bed_for_model(model_path: &Path) -> CoreResult<(f64, f64, f64)> {
    let candidates = nozzle_candidates(model_path);
    let mut last_error = None;
    for candidate in &candidates {
        if !candidate.is_file() {
            continue;
        }
        match read_bed(candidate) {
            Ok(bed) => return Ok(bed),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| {
        CoreError::Message(format!(
            "No nozzle preset with a printable area was found for {}.",
            model_path.display()
        ))
    }))
}

fn nozzle_candidates(model_path: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let (Some(dir), Some(stem)) = (model_path.parent(), model_path.file_stem()) {
        let stem = stem.to_string_lossy();
        paths.push(dir.join(format!("{stem} 0.4 nozzle.json")));
        if let Ok(entries) = fs::read_dir(dir) {
            let mut extras = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension().and_then(|ext| ext.to_str()) == Some("json")
                        && path
                            .file_stem()
                            .and_then(|name| name.to_str())
                            .is_some_and(|name| name.starts_with(stem.as_ref()) && name != stem)
                })
                .collect::<Vec<_>>();
            extras.sort();
            paths.extend(extras);
        }
    }
    paths.push(model_path.to_path_buf());
    paths
}

fn read_bed(path: &Path) -> CoreResult<(f64, f64, f64)> {
    let text = fs::read_to_string(path).map_err(|error| CoreError::read(path, error))?;
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        CoreError::Message(format!(
            "Could not read the machine preset {}: {error}",
            path.display()
        ))
    })?;
    let area = value
        .get("printable_area")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            CoreError::Message(format!(
                "The machine preset {} has no printable_area.",
                path.display()
            ))
        })?;
    let mut width = 0.0_f64;
    let mut depth = 0.0_f64;
    for point in area {
        let Some(text) = point.as_str() else {
            continue;
        };
        let (x, y) = parse_point(text).map_err(|error| {
            CoreError::Message(format!(
                "The machine preset {} has a printable_area point '{text}' that {error}",
                path.display()
            ))
        })?;
        width = width.max(x);
        depth = depth.max(y);
    }
    let height = value
        .get("printable_height")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            CoreError::Message(format!(
                "The machine preset {} has no printable_height.",
                path.display()
            ))
        })?;
    let height = height.trim().parse::<f64>().map_err(|_| {
        CoreError::Message(format!(
            "The machine preset {} has a printable_height of '{height}', which is not a number.",
            path.display()
        ))
    })?;
    if width <= 0.0 || depth <= 0.0 || height <= 0.0 {
        return Err(CoreError::Message(format!(
            "The machine preset {} has a bed of {width}×{depth}×{height} mm.",
            path.display()
        )));
    }
    Ok((width, depth, height))
}

fn parse_point(text: &str) -> Result<(f64, f64), String> {
    let (x, y) = text
        .trim()
        .split_once('x')
        .ok_or_else(|| "is not an XxY pair.".to_string())?;
    let x = x
        .trim()
        .parse::<f64>()
        .map_err(|_| "has a non-numeric X.".to_string())?;
    let y = y
        .trim()
        .parse::<f64>()
        .map_err(|_| "has a non-numeric Y.".to_string())?;
    Ok((x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("myslicer-profiles-{nanos}"));
        fs::create_dir_all(path.join("Mini/machine")).unwrap();
        path
    }

    #[test]
    fn reads_bed_filament_and_process_names_from_a_vendor_index() {
        let root = temp_dir();
        fs::write(
            root.join("Mini.json"),
            r#"{
                "name": "Mini",
                "machine_model_list": [{"name": "Mini One", "sub_path": "machine/Mini One.json"}],
                "filament_list": [{"name": "Generic PLA", "sub_path": "filament/pla.json"}],
                "process_list": [{"name": "0.20mm Standard", "sub_path": "process/standard.json"}]
            }"#,
        )
        .unwrap();
        fs::write(
            root.join("Mini/machine/Mini One.json"),
            r#"{"type":"machine_model","name":"Mini One"}"#,
        )
        .unwrap();
        fs::write(
            root.join("Mini/machine/Mini One 0.4 nozzle.json"),
            r#"{
                "printable_area": ["0x0", "120x0", "120x100", "0x100"],
                "printable_height": "150"
            }"#,
        )
        .unwrap();
        let library = load_profile_library(&root).unwrap();
        assert!(library.errors.is_empty(), "{:?}", library.errors);
        assert_eq!(library.machines.len(), 1);
        let machine = &library.machines[0];
        assert_eq!(machine.id, "Mini/Mini One");
        assert_eq!(machine.bed_width_mm, 120.0);
        assert_eq!(machine.bed_depth_mm, 100.0);
        assert_eq!(machine.bed_height_mm, 150.0);
        assert_eq!(machine.filament_count, 1);
        assert_eq!(machine.process_count, 1);
        assert!(library
            .profiles
            .iter()
            .any(|profile| profile.kind == "filament" && profile.name == "Generic PLA"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn orca_vendor_library_includes_x2d_and_another_vendor() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../third_party/OrcaSlicer/resources/profiles");
        if !root.join("BBL.json").is_file() {
            return;
        }
        let library = load_profile_library(&root).unwrap();
        let x2d = library
            .machines
            .iter()
            .find(|machine| machine.name == "Bambu Lab X2D")
            .expect("X2D");
        assert_eq!(x2d.bed_height_mm, 261.0);
        assert!(x2d.filament_count > 0);
        assert!(library
            .machines
            .iter()
            .any(|machine| machine.vendor != x2d.vendor));
        assert!(
            library.errors.len() < library.machines.len(),
            "vendor errors: {:?}",
            library.errors
        );
    }

    #[test]
    fn orca_x2d_nozzle_preset_is_256_by_256_by_261() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../third_party/OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab X2D 0.4 nozzle.json",
        );
        if !path.is_file() {
            return;
        }
        assert_eq!(read_bed(&path).unwrap(), (256.0, 256.0, 261.0));
    }
}
